//! KDTW (Detroit Metro Wayne County) static mesh builder:
//! - All 871 real `KDTW_apt.dat` curved pavement polygons & 1,409 yellow centerlines
//! - Sculpted McNamara Terminal (1.6 km linear Delta hub + Concourses B/C)
//! - Sculpted Evans Terminal (north terminal)
//! - Midfield 80 m ATC Tower & South Parking Deck / Westin Hotel massing

use glam::{Mat4, Vec3};
use sim_airport::MaterialId;

use crate::kdtw_pavements::{
    KDTW_ASPHALT_LIGHT_TRIS, KDTW_ASPHALT_TRIS, KDTW_CONCRETE_TRIS, KDTW_HOLD_SEGS,
    KDTW_YELLOW_SEGS,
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
        m.add_box_xform(
            xf,
            Vec3::new(width, 0.016, len + width * 0.3),
            color,
            rough,
            0.0,
            MaterialId::Marking,
        );
    }
}

pub fn build_kdtw_landmarks_mesh() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let glass = [0.16, 0.28, 0.40, 1.0];
    let concrete = [0.72, 0.72, 0.70, 1.0];
    let dark_steel = [0.22, 0.25, 0.29, 1.0];
    let roof_slate = [0.30, 0.32, 0.36, 1.0];

    // 1. Real KDTW curved pavements (strict elevation stack matching KLGA)
    push_flat_tris(&mut m, KDTW_CONCRETE_TRIS, -0.055, [0.49, 0.475, 0.445, 1.0], 0.84, 0.02, MaterialId::Concrete);
    push_flat_tris(&mut m, KDTW_ASPHALT_LIGHT_TRIS, -0.025, [0.215, 0.22, 0.23, 1.0], 0.82, 0.02, MaterialId::Asphalt);
    push_flat_tris(&mut m, KDTW_ASPHALT_TRIS, -0.005, [0.135, 0.14, 0.15, 1.0], 0.80, 0.02, MaterialId::Asphalt);
    push_line_segs(&mut m, KDTW_YELLOW_SEGS, 0.032, 0.46, [0.98, 0.78, 0.10, 1.0], 0.64);
    push_line_segs(&mut m, KDTW_HOLD_SEGS, 0.036, 1.05, [0.99, 0.80, 0.08, 1.0], 0.62);

    // 2. Sculpted McNamara Terminal (iconic 1.6 km linear Delta hub between RWY 04R/22L & 03L/21R)
    let mcn_xf = Mat4::from_translation(Vec3::new(-40.0, 0.0, 380.0)) * Mat4::from_rotation_y((-28.7_f32).to_radians());
    // Concourse A main linear glass spine (~1,520 m!)
    m.add_box_xform(mcn_xf * Mat4::from_translation(Vec3::new(0.0, 11.0, 0.0)), Vec3::new(42.0, 22.0, 1520.0), glass, 0.14, 0.55, MaterialId::GlassTerminal);
    m.add_box_xform(mcn_xf * Mat4::from_translation(Vec3::new(0.0, 22.8, 0.0)), Vec3::new(46.0, 1.8, 1530.0), roof_slate, 0.62, 0.30, MaterialId::Concrete);
    // Central departure hall vault & Westin Hotel tower
    m.add_box_xform(mcn_xf * Mat4::from_translation(Vec3::new(62.0, 16.0, 0.0)), Vec3::new(72.0, 32.0, 210.0), glass, 0.16, 0.52, MaterialId::GlassTerminal);
    m.add_box_xform(mcn_xf * Mat4::from_translation(Vec3::new(98.0, 24.0, 15.0)), Vec3::new(38.0, 48.0, 110.0), concrete, 0.68, 0.15, MaterialId::TerminalFacade);
    // Parallel Concourses B/C (across east ramp)
    m.add_box_xform(mcn_xf * Mat4::from_translation(Vec3::new(-165.0, 9.5, -140.0)), Vec3::new(28.0, 19.0, 680.0), glass, 0.16, 0.50, MaterialId::GlassTerminal);
    m.add_box_xform(mcn_xf * Mat4::from_translation(Vec3::new(-165.0, 19.6, -140.0)), Vec3::new(31.0, 1.2, 686.0), roof_slate, 0.64, 0.25, MaterialId::Concrete);
    // Iconic underground tunnel connector plaza deck
    m.add_box_xform(mcn_xf * Mat4::from_translation(Vec3::new(185.0, 12.0, -40.0)), Vec3::new(110.0, 24.0, 420.0), concrete, 0.78, 0.08, MaterialId::Concrete);

    // Modular jetways snapping out from Concourse A west & east sides toward parked airliners
    let jetway_col = [0.76, 0.77, 0.79, 1.0];
    for i in 0..14 {
        let z = -640.0 + i as f32 * 96.0;
        m.add_box_xform(mcn_xf * Mat4::from_translation(Vec3::new(-30.0, 5.2, z)), Vec3::new(22.0, 3.2, 3.4), jetway_col, 0.58, 0.28, MaterialId::TerminalFacade);
    }
    for i in 0..12 {
        let z = -640.0 + i as f32 * 112.0;
        if z > -150.0 && z < 150.0 {
            continue;
        }
        m.add_box_xform(mcn_xf * Mat4::from_translation(Vec3::new(30.0, 5.2, z)), Vec3::new(22.0, 3.2, 3.4), jetway_col, 0.58, 0.28, MaterialId::TerminalFacade);
    }

    // 3. Sculpted Evans Terminal (North Terminal, Concourse D)
    let ev_xf = Mat4::from_translation(Vec3::new(450.0, 0.0, -1420.0)) * Mat4::from_rotation_y((-28.7_f32).to_radians());
    m.add_box_xform(ev_xf * Mat4::from_translation(Vec3::new(0.0, 10.0, 0.0)), Vec3::new(38.0, 20.0, 760.0), glass, 0.16, 0.52, MaterialId::GlassTerminal);
    m.add_box_xform(ev_xf * Mat4::from_translation(Vec3::new(0.0, 20.8, 0.0)), Vec3::new(42.0, 1.6, 768.0), roof_slate, 0.64, 0.28, MaterialId::Concrete);
    m.add_box_xform(ev_xf * Mat4::from_translation(Vec3::new(110.0, 11.0, 0.0)), Vec3::new(95.0, 22.0, 320.0), concrete, 0.78, 0.08, MaterialId::Concrete);

    // 4. Midfield ATC Tower (80 m tall)
    let tx = -15.0_f32;
    let tz = -180.0_f32;
    m.add_vertical_cylinder(Vec3::new(tx, 34.0, tz), 6.2, 4.4, 68.0, 12, concrete, 0.74, 0.08, MaterialId::Concrete);
    m.add_vertical_cylinder(Vec3::new(tx, 70.0, tz), 4.6, 8.2, 4.5, 10, dark_steel, 0.48, 0.55, MaterialId::Steel);
    m.add_vertical_cylinder(Vec3::new(tx, 75.5, tz), 8.0, 9.6, 6.2, 10, [0.22, 0.46, 0.48, 1.0], 0.10, 0.68, MaterialId::GlassTerminal);
    m.add_vertical_cylinder(Vec3::new(tx, 79.4, tz), 10.4, 6.0, 2.2, 10, dark_steel, 0.48, 0.58, MaterialId::Steel);

    m
}
