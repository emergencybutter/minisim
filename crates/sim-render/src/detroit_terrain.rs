//! 3D coastline & elevation heightfield mesh for the Detroit metro area (KDTW),
//! Detroit River, Windsor, Grosse Ile, Lake Erie western shore & Lake St. Clair.
//! Uses real AWS Open Data Terrarium DEM elevations (`detroit_terrain_data.rs`) textured with
//! the matching Esri `web/assets/region/detroit_metro_ortho.jpg` satellite mosaic.

use glam::Vec3;
use sim_airport::{
    KDTW_ORTHO_MAX_X, KDTW_ORTHO_MAX_Z, KDTW_ORTHO_MIN_X, KDTW_ORTHO_MIN_Z,
};
use sim_core::BAY_WATER_Y;
use sim_math::{GeoPoint, LocalOrigin};

use crate::detroit_terrain_data::{
    DETROIT_GRID_H, DETROIT_GRID_W, DETROIT_HEIGHTS_M, DETROIT_LAT_MAX, DETROIT_LAT_MIN,
    DETROIT_LON_MAX, DETROIT_LON_MIN,
};
use crate::gltf_loader::TexMeshVertex;

const KDTW_LAT_DEG: f64 = 42.2124;
const KDTW_LON_DEG: f64 = -83.3534;
const KDTW_ELEV_M: f64 = 196.6;

pub struct DetroitTerrainMesh {
    pub verts: Vec<TexMeshVertex>,
    pub indices: Vec<u32>,
}

/// Builds the static 3D heightfield in absolute KDTW local ENU meters.
pub fn build_detroit_terrain_mesh() -> DetroitTerrainMesh {
    let origin = LocalOrigin::new(GeoPoint {
        lat_deg: KDTW_LAT_DEG,
        lon_deg: KDTW_LON_DEG,
        alt_m: KDTW_ELEV_M,
    });
    let water_y = BAY_WATER_Y as f32;
    let w = DETROIT_GRID_W;
    let h = DETROIT_GRID_H;
    let mut positions = Vec::with_capacity(w * h);
    let mut uvs = Vec::with_capacity(w * h);
    let mut submerged = Vec::with_capacity(w * h);

    for r in 0..h {
        let v = r as f64 / (h - 1) as f64;
        let lat = DETROIT_LAT_MAX - v * (DETROIT_LAT_MAX - DETROIT_LAT_MIN);
        for c in 0..w {
            let u = c as f64 / (w - 1) as f64;
            let lon = DETROIT_LON_MIN + u * (DETROIT_LON_MAX - DETROIT_LON_MIN);
            let local = origin.geo_to_local(GeoPoint {
                lat_deg: lat,
                lon_deg: lon,
                alt_m: KDTW_ELEV_M,
            });
            let x = local.x as f32;
            let z = local.z as f32;

            let raw_h = DETROIT_HEIGHTS_M[r * w + c];
            let is_water = raw_h <= -30;

            let mut y = if is_water {
                water_y - 18.0
            } else {
                // Keep KDTW datum (~0 m) at -0.45 m, crisp shoreline shelf above water_y (zero z-fighting), hills 1.15x.
                (raw_h as f32 * 1.15 - 0.45).max(water_y + 3.2)
            };

            // Keep strictly beneath KDTW's crisp 2K ortho footprint (-0.14 m) with zero moat and zero z-fighting.
            let inside_ortho = x > KDTW_ORTHO_MIN_X + 120.0
                && x < KDTW_ORTHO_MAX_X - 120.0
                && z > KDTW_ORTHO_MIN_Z + 120.0
                && z < KDTW_ORTHO_MAX_Z - 120.0;
            if inside_ortho {
                y = -5.5;
            } else if !is_water {
                let dx = (KDTW_ORTHO_MIN_X - x).max(x - KDTW_ORTHO_MAX_X).max(0.0);
                let dz = (KDTW_ORTHO_MIN_Z - z).max(z - KDTW_ORTHO_MAX_Z).max(0.0);
                let dist = (dx * dx + dz * dz).sqrt();
                if dist < 650.0 {
                    let t = (dist / 650.0).clamp(0.0, 1.0);
                    let s = t * t * (3.0 - 2.0 * t);
                    let blend_y = -0.35_f32;
                    y = blend_y * (1.0 - s) + y * s;
                }
            }

            positions.push(Vec3::new(x, y, z));
            uvs.push([u as f32, v as f32]);
            submerged.push(is_water);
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

    DetroitTerrainMesh { verts, indices }
}
