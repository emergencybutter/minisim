//! 3D coastline & elevation heightfield mesh for NYC, Long Island, and NJ across the Hudson.
//! Uses real AWS Open Data Terrarium DEM elevations (`nyc_terrain_data.rs`) textured with the
//! matching Esri `web/assets/region/nyc_metro_ortho.jpg` satellite mosaic.

use glam::Vec3;
use sim_core::BAY_WATER_Y;
use sim_math::{GeoPoint, LocalOrigin};

use crate::gltf_loader::TexMeshVertex;
use crate::nyc_terrain_data::{
    NYC_GRID_H, NYC_GRID_W, NYC_HEIGHTS_M, NYC_LAT_MAX, NYC_LAT_MIN, NYC_LON_MAX, NYC_LON_MIN,
};
use crate::{ORTHO_MAX_X, ORTHO_MAX_Z, ORTHO_MIN_X, ORTHO_MIN_Z};

pub struct NycTerrainMesh {
    pub verts: Vec<TexMeshVertex>,
    pub indices: Vec<u32>,
}

/// Builds the static 3D heightfield in absolute KLGA local ENU meters.
pub fn build_nyc_terrain_mesh() -> NycTerrainMesh {
    let origin = LocalOrigin::klga();
    let water_y = BAY_WATER_Y as f32;
    let w = NYC_GRID_W;
    let h = NYC_GRID_H;
    let mut positions = Vec::with_capacity(w * h);
    let mut uvs = Vec::with_capacity(w * h);
    let mut submerged = Vec::with_capacity(w * h);

    for r in 0..h {
        let v = r as f64 / (h - 1) as f64;
        let lat = NYC_LAT_MAX - v * (NYC_LAT_MAX - NYC_LAT_MIN);
        for c in 0..w {
            let u = c as f64 / (w - 1) as f64;
            let lon = NYC_LON_MIN + u * (NYC_LON_MAX - NYC_LON_MIN);
            let local = origin.geo_to_local(GeoPoint { lat_deg: lat, lon_deg: lon, alt_m: 0.0 });
            let x = local.x as f32;
            let z = local.z as f32;

            let raw_h = NYC_HEIGHTS_M[r * w + c];
            let is_water = raw_h <= -10;

            let mut y = if is_water {
                water_y - 16.0
            } else {
                // Slight vertical relief boost (1.15x) so NJ Palisades & Staten Island hills read clearly.
                let elev = (raw_h as f32).max(1.2) * 1.15;
                water_y + elev
            };

            // Keep lower/midtown Manhattan slightly below our sculpted skyline slabs so bases sit clean.
            if !is_water && lon > -74.022 && lon < -73.925 && lat > 40.695 && lat < 40.825 {
                y = y.min(water_y + 3.0);
            }

            // Smoothly depress the terrain beneath KLGA's crisp 2K ortho footprint so there is zero z-fighting.
            let inside_ortho = x > ORTHO_MIN_X + 180.0
                && x < ORTHO_MAX_X - 180.0
                && z > ORTHO_MIN_Z + 180.0
                && z < ORTHO_MAX_Z - 180.0;
            if inside_ortho {
                y = water_y - 14.0;
            } else if !is_water {
                let dx = (ORTHO_MIN_X - x).max(x - ORTHO_MAX_X).max(0.0);
                let dz = (ORTHO_MIN_Z - z).max(z - ORTHO_MAX_Z).max(0.0);
                let dist = (dx * dx + dz * dz).sqrt();
                if dist < 600.0 {
                    let t = (dist / 600.0).clamp(0.0, 1.0);
                    let s = t * t * (3.0 - 2.0 * t);
                    let blend_y = -0.35_f32;
                    y = blend_y * (1.0 - s) + y * s;
                }
            }

            positions.push(Vec3::new(x, y, z));
            uvs.push([u as f32, v as f32]);
            submerged.push(is_water || inside_ortho);
        }
    }

    let mut indices = Vec::with_capacity((w - 1) * (h - 1) * 6);
    let mut normals = vec![Vec3::ZERO; w * h];

    let mut push_tri = |a: usize, b: usize, c: usize| {
        if submerged[a] && submerged[b] && submerged[c] {
            return;
        }
        let p0 = positions[a];
        let p1 = positions[b];
        let p2 = positions[c];
        let n = (p1 - p0).cross(p2 - p0);
        normals[a] += n;
        normals[b] += n;
        normals[c] += n;
        indices.push(a as u32);
        indices.push(b as u32);
        indices.push(c as u32);
    };

    for r in 0..(h - 1) {
        for c in 0..(w - 1) {
            let i00 = r * w + c;
            let i10 = i00 + 1;
            let i01 = i00 + w;
            let i11 = i01 + 1;
            // CCW with +Y up in ENU (SW-NW x NE-NW = +Z x +X = +Y)
            push_tri(i00, i01, i10);
            push_tri(i10, i01, i11);
        }
    }

    let verts = positions
        .into_iter()
        .zip(normals)
        .zip(uvs)
        .map(|((pos, n), uv)| {
            let normal = if n.length_squared() > 1e-6 { n.normalize() } else { Vec3::Y };
            TexMeshVertex {
                pos: pos.to_array(),
                normal: normal.to_array(),
                uv,
            }
        })
        .collect();

    NycTerrainMesh { verts, indices }
}
