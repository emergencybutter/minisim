//! Real curved KLGA taxiways, flared runway-exit fillets, concrete aprons, and painted markings
//! rendered directly from X-Plane Scenery Gateway `data/klga/KLGA_apt.dat` (`110` Bezier pavement
//! polygons and `120` painted linear features).
//!
//! Elevation stack (strictly ordered for zero z-fighting):
//!   - Ortho imagery:          y = -0.140 m
//!   - Concrete aprons (`110`): y = -0.055 m
//!   - Asphalt shoulders (`110`): y = -0.025 m
//!   - Asphalt taxiways (`110`):  y = -0.005 m  (merges smoothly under runways!)
//!   - Painted lines (`120`):     y = +0.030..+0.036 m (cleanly below runway top +0.18 m!)
//!   - Runway deck top:           y = +0.180 m
//!   - Runway markings:           y = +0.230 m

use glam::{Mat4, Vec3};
use sim_airport::MaterialId;

use crate::apt_pavements::{
    ASPHALT_LIGHT_TRIS, ASPHALT_TRIS, CONCRETE_TRIS, HOLD_SEGS, WHITE_SEGS, YELLOW_SEGS,
};
use crate::meshes::MeshBuilder;

fn push_flat_tris(
    m: &mut MeshBuilder,
    tris: &[[f32; 6]],
    y: f32,
    color: [f32; 4],
    roughness: f32,
    metallic: f32,
    mat: MaterialId,
) {
    let n = Vec3::Y;
    for &[x0, z0, x1, z1, x2, z2] in tris {
        let p0 = Vec3::new(x0, y, z0);
        let p1 = Vec3::new(x1, y, z1);
        let p2 = Vec3::new(x2, y, z2);
        // Ensure upward-facing CCW winding regardless of input order
        if (p1 - p0).cross(p2 - p0).y >= 0.0 {
            m.push_tri_normals(p0, p1, p2, n, n, n, color, roughness, metallic, mat);
        } else {
            m.push_tri_normals(p0, p2, p1, n, n, n, color, roughness, metallic, mat);
        }
    }
}

fn push_line_segs(
    m: &mut MeshBuilder,
    segs: &[[f32; 4]],
    y: f32,
    width: f32,
    color: [f32; 4],
    roughness: f32,
) {
    for &[x0, z0, x1, z1] in segs {
        let p0 = Vec3::new(x0, y, z0);
        let p1 = Vec3::new(x1, y, z1);
        let d = p1 - p0;
        let len = d.length();
        if len < 0.25 {
            continue;
        }
        let mid = (p0 + p1) * 0.5;
        let yaw = d.x.atan2(d.z);
        let xf = Mat4::from_translation(mid) * Mat4::from_rotation_y(yaw);
        m.add_box_xform(
            xf,
            Vec3::new(width, 0.016, len + width * 0.35),
            color,
            roughness,
            0.0,
            MaterialId::Marking,
        );
    }
}

pub fn append_klga_taxiways_and_aprons(m: &mut MeshBuilder) {
    // 1. Concrete aprons & terminal stands (apt.dat 110 codes 2, 50, 51)
    push_flat_tris(
        m,
        CONCRETE_TRIS,
        -0.055,
        [0.49, 0.475, 0.445, 1.0],
        0.84,
        0.02,
        MaterialId::Concrete,
    );

    // 2. Lighter/weathered asphalt shoulders & transition pads (apt.dat 110 codes 27, 30, 31, 35)
    push_flat_tris(
        m,
        ASPHALT_LIGHT_TRIS,
        -0.025,
        [0.215, 0.22, 0.23, 1.0],
        0.82,
        0.02,
        MaterialId::Asphalt,
    );

    // 3. Main dark asphalt taxiways & smooth flared runway-exit fillets (apt.dat 110)
    push_flat_tris(
        m,
        ASPHALT_TRIS,
        -0.005,
        [0.135, 0.14, 0.15, 1.0],
        0.80,
        0.02,
        MaterialId::Asphalt,
    );

    // 4. Official painted linear features (apt.dat 120 Bezier-subdivided centerlines/edges/holds)
    push_line_segs(m, WHITE_SEGS, 0.028, 0.28, [0.94, 0.94, 0.92, 1.0], 0.68);
    push_line_segs(m, YELLOW_SEGS, 0.032, 0.44, [0.98, 0.78, 0.10, 1.0], 0.64);
    push_line_segs(m, HOLD_SEGS, 0.036, 1.00, [0.99, 0.80, 0.08, 1.0], 0.62);
}
