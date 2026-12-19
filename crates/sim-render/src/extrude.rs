//! Ear-clipping polygon triangulator and building extruder for exact NYC Open Data footprints.
//!
//! Separates flat roof materials (concrete/membrane, zero window grids!) from vertical wall facades
//! so every Queens, Rikers Island, and industrial building reads cleanly at ramp and approach altitude.

use glam::Vec3;
use sim_airport::MaterialId;

use crate::meshes::MeshBuilder;
use crate::nyc_footprints::BuildingPoly;

/// Extrudes all baked NYC Open Data building footprints into `m`, skipping polygons inside the
/// 5 Hero Sculpted Landmark zones so our sculpted glass/steel skybridges, Tower, and garages shine!
pub fn append_nyc_footprints(m: &mut MeshBuilder, footprints: &[BuildingPoly]) {
    let hero_skip: &[(f32, f32, f32, f32)] = &[
        (-190.0, 560.0, 80.0, 540.0),  // Terminal B headhouse, parking garage, boomerang/Y concourses, skybridges, ATC Tower
        (650.0, 1200.0, 310.0, 740.0), // Full multi-finger Terminal C Delta hub
        (-840.0, -740.0, 110.0, 210.0), // Terminal A Marine Air Terminal
    ];

    for fp in footprints {
        if fp.pts.len() < 3 {
            continue;
        }
        let cx = fp.pts.iter().map(|p| p.0).sum::<f32>() / fp.pts.len() as f32;
        let cz = fp.pts.iter().map(|p| p.1).sum::<f32>() / fp.pts.len() as f32;
        if hero_skip.iter().any(|&(x0, x1, z0, z1)| cx >= x0 && cx <= x1 && cz >= z0 && cz <= z1) {
            continue;
        }
        // Deterministic per-building hash for authentic Queens/Astoria/Flushing material variety
        let h = ((cx * 12.9898 + cz * 78.233).sin() * 43758.5453).fract().abs();
        let (wall_col, roof_col, wall_mat, rough) = match fp.kind {
            // Rikers Island / taller institutional/commercial
            1 => {
                let wall = if h < 0.35 {
                    [0.58, 0.54, 0.49, 1.0] // warm precast limestone
                } else if h < 0.70 {
                    [0.52, 0.36, 0.30, 1.0] // classic NYC institutional brick
                } else {
                    [0.48, 0.52, 0.56, 1.0] // muted blue-gray commercial
                };
                let roof = [0.24 + h * 0.08, 0.25 + h * 0.07, 0.27 + h * 0.06, 1.0];
                (wall, roof, MaterialId::TerminalFacade, 0.74)
            }
            // Large industrial / warehouse
            2 => {
                let wall = if h < 0.5 {
                    [0.56, 0.58, 0.60, 1.0] // weathered corrugated steel/concrete
                } else {
                    [0.64, 0.61, 0.56, 1.0] // tan tilt-up concrete
                };
                let roof = [0.30 + h * 0.09, 0.31 + h * 0.08, 0.33 + h * 0.07, 1.0];
                (wall, roof, MaterialId::Concrete, 0.80)
            }
            // Queens residential / mixed masonry blocks (varied red/brown brick, cream, limestone, terracotta)
            _ => {
                let wall = match (h * 5.0) as u32 {
                    0 => [0.56, 0.33, 0.27, 1.0], // Queens red brick
                    1 => [0.52, 0.41, 0.33, 1.0], // warm brownstone
                    2 => [0.68, 0.63, 0.54, 1.0], // cream stucco / limestone
                    3 => [0.62, 0.52, 0.42, 1.0], // tan brick
                    _ => [0.54, 0.55, 0.57, 1.0], // cool gray residential
                };
                let roof = [0.22 + h * 0.09, 0.21 + h * 0.08, 0.20 + h * 0.08, 1.0];
                (wall, roof, MaterialId::TerminalFacade, 0.82)
            }
        };

        let y0 = -2.2_f32; // Deep foundation skirt so shoreline buildings never float over marsh/water
        let y1 = fp.height_m;
        let pts = fp.pts;
        let n = pts.len();

        // 1. Vertical exterior wall quads (outward normals)
        for i in 0..n {
            let (x0, z0) = pts[i];
            let (x1, z1) = pts[(i + 1) % n];
            let edge_x = x1 - x0;
            let edge_z = z1 - z0;
            let len = (edge_x * edge_x + edge_z * edge_z).sqrt();
            if len < 0.1 {
                continue;
            }
            // Outward normal for CCW polygon in XZ (y up) + CCW front-face winding!
            let normal = Vec3::new(-edge_z / len, 0.0, edge_x / len);
            let p00 = Vec3::new(x0, y0, z0);
            let p10 = Vec3::new(x1, y0, z1);
            let p11 = Vec3::new(x1, y1, z1);
            let p01 = Vec3::new(x0, y1, z0);
            m.push_tri_normals(p00, p01, p11, normal, normal, normal, wall_col, rough, 0.06, wall_mat);
            m.push_tri_normals(p00, p11, p10, normal, normal, normal, wall_col, rough, 0.06, wall_mat);
        }

        // 2. Flat roof via ear-clipping (separate membrane/concrete material — NO window grids!)
        let tris = ear_clip_triangulate(pts);
        let roof_n = Vec3::Y;
        for (a, b, c) in tris {
            let pa = Vec3::new(pts[a].0, y1, pts[a].1);
            let pb = Vec3::new(pts[b].0, y1, pts[b].1);
            let pc = Vec3::new(pts[c].0, y1, pts[c].1);
            m.push_tri_normals(pa, pc, pb, roof_n, roof_n, roof_n, roof_col, 0.88, 0.02, MaterialId::Concrete);
        }

        // 3. Subtle rooftop HVAC unit on larger footprints
        if fp.kind != 0 && n >= 4 && fp.height_m > 7.5 {
            let cx = pts.iter().map(|p| p.0).sum::<f32>() / n as f32;
            let cz = pts.iter().map(|p| p.1).sum::<f32>() / n as f32;
            m.add_box(
                Vec3::new(cx, y1 + 1.1, cz),
                Vec3::new(3.6, 2.2, 2.8),
                [0.58, 0.60, 0.62, 1.0],
                0.65,
                0.28,
                MaterialId::Steel,
            );
        }
    }
}

/// Simple robust ear-clipping triangulation for a CCW polygon in XZ plane.
fn ear_clip_triangulate(pts: &[(f32, f32)]) -> Vec<(usize, usize, usize)> {
    let mut indices: Vec<usize> = (0..pts.len()).collect();
    let mut tris = Vec::with_capacity(pts.len().saturating_sub(2));
    if indices.len() < 3 {
        return tris;
    }

    // Ensure CCW winding
    let area: f32 = (0..pts.len())
        .map(|i| {
            let (x1, z1) = pts[i];
            let (x2, z2) = pts[(i + 1) % pts.len()];
            x1 * z2 - x2 * z1
        })
        .sum();
    if area < 0.0 {
        indices.reverse();
    }

    let mut guard = pts.len() * pts.len() + 16;
    while indices.len() > 3 && guard > 0 {
        guard -= 1;
        let len = indices.len();
        let mut clipped = false;
        for i in 0..len {
            let i_prev = indices[(i + len - 1) % len];
            let i_curr = indices[i];
            let i_next = indices[(i + 1) % len];
            let a = pts[i_prev];
            let b = pts[i_curr];
            let c = pts[i_next];

            if cross_2d(a, b, c) <= 1e-4 {
                continue;
            }
            let any_inside = indices.iter().any(|&idx| {
                if idx == i_prev || idx == i_curr || idx == i_next {
                    return false;
                }
                point_in_tri(pts[idx], a, b, c)
            });
            if !any_inside {
                tris.push((i_prev, i_curr, i_next));
                indices.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }

    if indices.len() == 3 {
        tris.push((indices[0], indices[1], indices[2]));
    }
    tris
}

#[inline]
fn cross_2d(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

#[inline]
fn point_in_tri(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let c1 = cross_2d(a, b, p);
    let c2 = cross_2d(b, c, p);
    let c3 = cross_2d(c, a, p);
    c1 >= 0.0 && c2 >= 0.0 && c3 >= 0.0
}
