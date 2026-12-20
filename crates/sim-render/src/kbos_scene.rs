//! KBOS (Boston Logan International Airport) static mesh builder:
//! - Real `KBOS_apt.dat` curved pavement polygons & yellow centerlines
//! - Sculpted Terminals A, B, C, and iconic orange-roofed Terminal E (International)
//! - Iconic 87 m cantilevered Logan ATC Tower & Central Parking Garage

use glam::{Mat4, Vec3};
use sim_airport::MaterialId;

use crate::kbos_pavements::{
    KBOS_ASPHALT_LIGHT_TRIS, KBOS_ASPHALT_TRIS, KBOS_CONCRETE_TRIS, KBOS_HOLD_SEGS,
    KBOS_YELLOW_SEGS,
};
use crate::meshes::MeshBuilder;

fn push_flat_tris(
    m: &mut MeshBuilder,
    tris: &[[f32; 6]],
    y: f32,
    color: [f32; 4],
    rough: f32,
    metal: f32,
    mat: MaterialId,
) {
    let n = Vec3::Y;
    for &[x0, z0, x1, z1, x2, z2] in tris {
        let p0 = Vec3::new(x0, y, z0);
        let p1 = Vec3::new(x1, y, z1);
        let p2 = Vec3::new(x2, y, z2);
        if (p1 - p0).cross(p2 - p0).y >= 0.0 {
            m.push_tri_normals(p0, p1, p2, n, n, n, color, rough, metal, mat);
        } else {
            m.push_tri_normals(p0, p2, p1, n, n, n, color, rough, metal, mat);
        }
    }
}

fn push_line_segs(
    m: &mut MeshBuilder,
    segs: &[[f32; 4]],
    y: f32,
    width: f32,
    color: [f32; 4],
    rough: f32,
) {
    for &[x0, z0, x1, z1] in segs {
        let p0 = Vec3::new(x0, y, z0);
        let p1 = Vec3::new(x1, y, z1);
        let d = p1 - p0;
        let len = d.length();
        if len < 0.8 {
            continue;
        }
        let mid = (p0 + p1) * 0.5;
        let yaw = d.x.atan2(d.z);
        let xf = Mat4::from_translation(mid) * Mat4::from_rotation_y(yaw);
        m.add_box_xform(xf, Vec3::new(width, 0.016, len + width * 0.3), color, rough, 0.0, MaterialId::Marking);
    }
}

pub fn build_kbos_landmarks_mesh() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let glass = [0.16, 0.28, 0.40, 1.0];
    let concrete = [0.72, 0.72, 0.70, 1.0];
    let dark_steel = [0.20, 0.23, 0.27, 1.0];
    let roof_slate = [0.30, 0.32, 0.36, 1.0];
    let term_e_orange = [0.84, 0.26, 0.14, 1.0];

    // 1. Real KBOS curved pavements (exact elevation stack matching KLGA/KDTW)
    push_flat_tris(&mut m, KBOS_CONCRETE_TRIS, -0.055, [0.49, 0.475, 0.445, 1.0], 0.84, 0.02, MaterialId::Concrete);
    push_flat_tris(&mut m, KBOS_ASPHALT_LIGHT_TRIS, -0.025, [0.215, 0.22, 0.23, 1.0], 0.82, 0.02, MaterialId::Asphalt);
    push_flat_tris(&mut m, KBOS_ASPHALT_TRIS, -0.005, [0.135, 0.14, 0.15, 1.0], 0.80, 0.02, MaterialId::Asphalt);
    push_line_segs(&mut m, KBOS_YELLOW_SEGS, 0.032, 0.46, [0.98, 0.78, 0.10, 1.0], 0.64);
    push_line_segs(&mut m, KBOS_HOLD_SEGS, 0.036, 1.05, [0.99, 0.80, 0.08, 1.0], 0.62);

    // 2. Sculpted Terminal E (iconic curved orange International Terminal roof!)
    let te_xf = Mat4::from_translation(Vec3::new(-1180.0, 0.0, -490.0)) * Mat4::from_rotation_y((28.0_f32).to_radians());
    m.add_box_xform(te_xf * Mat4::from_translation(Vec3::new(0.0, 11.5, 0.0)), Vec3::new(56.0, 23.0, 420.0), glass, 0.16, 0.52, MaterialId::GlassTerminal);
    m.add_box_xform(te_xf * Mat4::from_translation(Vec3::new(0.0, 23.8, 0.0)), Vec3::new(62.0, 2.2, 430.0), term_e_orange, 0.42, 0.35, MaterialId::Painted);

    // 3. Terminal C (JetBlue hub)
    let tc_xf = Mat4::from_translation(Vec3::new(-860.0, 0.0, -160.0)) * Mat4::from_rotation_y((-35.0_f32).to_radians());
    m.add_box_xform(tc_xf * Mat4::from_translation(Vec3::new(0.0, 10.5, 0.0)), Vec3::new(48.0, 21.0, 390.0), glass, 0.18, 0.50, MaterialId::GlassTerminal);
    m.add_box_xform(tc_xf * Mat4::from_translation(Vec3::new(0.0, 21.6, 0.0)), Vec3::new(52.0, 1.6, 398.0), roof_slate, 0.62, 0.28, MaterialId::Concrete);

    // 4. Terminal B (horseshoe pier complex)
    let tb_xf = Mat4::from_translation(Vec3::new(-980.0, 0.0, 240.0)) * Mat4::from_rotation_y((-62.0_f32).to_radians());
    m.add_box_xform(tb_xf * Mat4::from_translation(Vec3::new(0.0, 9.5, 0.0)), Vec3::new(44.0, 19.0, 360.0), concrete, 0.68, 0.14, MaterialId::TerminalFacade);
    m.add_box_xform(tb_xf * Mat4::from_translation(Vec3::new(0.0, 19.6, 0.0)), Vec3::new(46.0, 1.4, 364.0), roof_slate, 0.64, 0.22, MaterialId::Concrete);

    // 5. Terminal A (Delta main + satellite concourse)
    let ta_xf = Mat4::from_translation(Vec3::new(-820.0, 0.0, 560.0)) * Mat4::from_rotation_y((14.0_f32).to_radians());
    m.add_box_xform(ta_xf * Mat4::from_translation(Vec3::new(0.0, 10.5, 0.0)), Vec3::new(42.0, 21.0, 330.0), glass, 0.16, 0.52, MaterialId::GlassTerminal);
    m.add_box_xform(ta_xf * Mat4::from_translation(Vec3::new(0.0, 21.5, 0.0)), Vec3::new(46.0, 1.6, 336.0), roof_slate, 0.62, 0.28, MaterialId::Concrete);

    // 6. Central Parking Garage massing
    m.add_box_xform(Mat4::from_translation(Vec3::new(-1210.0, 16.0, 120.0)), Vec3::new(150.0, 32.0, 280.0), concrete, 0.78, 0.06, MaterialId::Concrete);

    // 7. Iconic 87 m cantilevered Logan ATC Tower
    let tx = -1110.0_f32;
    let tz = -40.0_f32;
    m.add_box_xform(Mat4::from_translation(Vec3::new(tx, 34.0, tz)), Vec3::new(13.0, 68.0, 13.0), concrete, 0.65, 0.12, MaterialId::Concrete);
    m.add_box_xform(Mat4::from_translation(Vec3::new(tx, 71.0, tz)), Vec3::new(18.0, 6.0, 18.0), dark_steel, 0.36, 0.72, MaterialId::Steel);
    m.add_box_xform(Mat4::from_translation(Vec3::new(tx, 78.5, tz)), Vec3::new(22.0, 9.0, 22.0), [0.14, 0.30, 0.38, 1.0], 0.12, 0.65, MaterialId::GlassTerminal);
    m.add_box_xform(Mat4::from_translation(Vec3::new(tx, 84.5, tz)), Vec3::new(26.0, 2.6, 26.0), concrete, 0.60, 0.20, MaterialId::Concrete);

    m
}
