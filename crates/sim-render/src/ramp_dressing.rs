//! High-impact ramp & apron dressing for KLGA:
//! - 16 high-mast apron floodlight towers (plinth, tapered steel mast, 4-panel LED luminaire rack)
//! - Corrugated steel jet blast fences with vertical I-beam posts along apron/highway edges
//! - Gate ground-support furniture snapped to every occupied `KLGA_apt.dat` gate (GPU power cart,
//!   baggage belt loader, safety cone ring)
//! - Terminal B & C rooftop HVAC units, elevator penthouses, and skylight strips

use glam::{Mat4, Vec3};
use sim_airport::MaterialId;

use crate::apt_data::APT_GATES;
use crate::meshes::MeshBuilder;

/// Coordinates of the 16 high-mast apron floodlight towers `(x, z, yaw_deg_facing_apron)`.
pub const FLOODLIGHT_MASTS: &[(f32, f32, f32)] = &[
    // Terminal B West Concourse & ramp edge
    (12.0, 210.0, 120.0),
    (52.0, 275.0, 145.0),
    (162.0, 122.0, 235.0),
    (218.0, 196.0, 250.0),
    // Terminal B East Concourse & ramp edge
    (315.0, 265.0, 125.0),
    (385.0, 210.0, 210.0),
    (495.0, 285.0, 235.0),
    (535.0, 395.0, 285.0),
    // Terminal C Delta hub (Piers E, F, G)
    (668.0, 440.0, 125.0),
    (790.0, 428.0, 175.0),
    (935.0, 455.0, 195.0),
    (1125.0, 560.0, 230.0),
    (1025.0, 695.0, 320.0),
    // Terminal A / West Hangar ramp
    (-710.0, 115.0, 85.0),
    (-625.0, 55.0, 110.0),
    (-225.0, 285.0, 130.0),
];

pub fn append_klga_ramp_dressing(m: &mut MeshBuilder) {
    let steel = [0.60, 0.63, 0.67, 1.0];
    let dark_steel = [0.22, 0.25, 0.29, 1.0];
    let concrete = [0.58, 0.57, 0.54, 1.0];
    let gpu_yellow = [0.92, 0.68, 0.10, 1.0];
    let belt_white = [0.86, 0.87, 0.89, 1.0];
    let belt_orange = [0.88, 0.36, 0.08, 1.0];
    let cone_orange = [0.95, 0.34, 0.06, 1.0];
    let tire_dark = [0.10, 0.10, 0.12, 1.0];
    let skylight_glass = [0.20, 0.34, 0.48, 1.0];

    // 1. High-mast apron floodlight towers
    for &(mx, mz, yaw_deg) in FLOODLIGHT_MASTS {
        let base_xf = Mat4::from_translation(Vec3::new(mx, 0.0, mz))
            * Mat4::from_rotation_y(yaw_deg.to_radians());
        // Concrete anchor plinth
        m.add_box_xform(
            base_xf * Mat4::from_translation(Vec3::new(0.0, 0.6, 0.0)),
            Vec3::new(1.5, 1.2, 1.5),
            concrete,
            0.84,
            0.04,
            MaterialId::Concrete,
        );
        // Tapered steel mast (22 m tall)
        m.add_vertical_cylinder(
            Vec3::new(mx, 12.2, mz),
            0.34,
            0.16,
            22.0,
            8,
            steel,
            0.44,
            0.65,
            MaterialId::Steel,
        );
        // Cross-arm head rack + 4 angled LED luminaire pods
        m.add_box_xform(
            base_xf * Mat4::from_translation(Vec3::new(0.0, 23.0, 0.0)),
            Vec3::new(5.6, 0.32, 0.45),
            dark_steel,
            0.42,
            0.70,
            MaterialId::Steel,
        );
        for sx in [-2.1_f32, -0.7, 0.7, 2.1] {
            let pod_xf = base_xf
                * Mat4::from_translation(Vec3::new(sx, 22.8, 0.55))
                * Mat4::from_rotation_x(0.45);
            m.add_box_xform(
                pod_xf,
                Vec3::new(1.05, 0.48, 0.32),
                dark_steel,
                0.38,
                0.68,
                MaterialId::Steel,
            );
            // Emissive-looking bright LED face plate
            m.add_box_xform(
                pod_xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.18)),
                Vec3::new(0.92, 0.36, 0.06),
                [0.96, 0.97, 1.0, 1.0],
                0.15,
                0.05,
                MaterialId::Emissive,
            );
        }
    }

    // 2. Corrugated steel jet blast fences along GCP / apron perimeters
    let fences: &[((f32, f32), (f32, f32))] = &[
        ((240.0, 448.0), (415.0, 488.0)),   // Behind Terminal B Headhouse
        ((745.0, 685.0), (960.0, 775.0)),   // Behind Terminal C Headhouse
        ((-325.0, 250.0), (-210.0, 200.0)), // West Hangar / RWY 04 buffer
    ];
    for &((x0, z0), (x1, z1)) in fences {
        let p0 = Vec3::new(x0, 0.0, z0);
        let p1 = Vec3::new(x1, 0.0, z1);
        let d = p1 - p0;
        let len = d.length();
        let yaw = d.x.atan2(d.z);
        let mid = (p0 + p1) * 0.5;
        let xf = Mat4::from_translation(mid) * Mat4::from_rotation_y(yaw);
        // Angled steel louver deflector wall
        m.add_box_xform(
            xf * Mat4::from_translation(Vec3::new(0.0, 2.2, 0.0)) * Mat4::from_rotation_z(-0.22),
            Vec3::new(0.28, 4.5, len),
            steel,
            0.52,
            0.58,
            MaterialId::Steel,
        );
        // Vertical support I-beam posts every 12 m
        let posts = (len / 12.0).max(2.0) as i32;
        for i in 0..=posts {
            let t = i as f32 / posts as f32 - 0.5;
            m.add_box_xform(
                xf * Mat4::from_translation(Vec3::new(-0.6, 2.0, t * len)),
                Vec3::new(1.1, 4.0, 0.35),
                dark_steel,
                0.55,
                0.62,
                MaterialId::Steel,
            );
        }
    }

    // 3. Gate ground-support furniture snapped to every occupied `KLGA_apt.dat` gate
    let c172_x = 195.0_f32;
    let c172_z = 252.0_f32;
    let mut placed = 0usize;
    for (idx, g) in APT_GATES.iter().enumerate() {
        if idx % 2 == 1 {
            continue;
        }
        let dx = g.x - c172_x;
        let dz = g.z - c172_z;
        if dx * dx + dz * dz < 58.0 * 58.0 {
            continue;
        }
        if g.z < 55.0 && g.x > -400.0 && g.x < 1200.0 {
            continue;
        }
        let yaw = -(g.hdg_deg.to_radians());
        let gxf = Mat4::from_translation(Vec3::new(g.x, 0.0, g.z)) * Mat4::from_rotation_y(yaw);

        // GPU / Ground Power Unit cart near starboard nose
        let gpu_xf = gxf * Mat4::from_translation(Vec3::new(6.8, 0.0, -9.2)) * Mat4::from_rotation_y(0.32);
        m.add_box_xform(gpu_xf * Mat4::from_translation(Vec3::new(0.0, 0.92, 0.0)), Vec3::new(1.35, 1.05, 2.45), gpu_yellow, 0.42, 0.25, MaterialId::Painted);
        m.add_box_xform(gpu_xf * Mat4::from_translation(Vec3::new(0.0, 0.32, 0.0)), Vec3::new(1.45, 0.42, 2.55), tire_dark, 0.85, 0.08, MaterialId::Steel);

        // Baggage belt loader angled beside aft cargo door
        let bl_xf = gxf * Mat4::from_translation(Vec3::new(5.6, 0.0, 6.2)) * Mat4::from_rotation_y(-0.55);
        m.add_box_xform(bl_xf * Mat4::from_translation(Vec3::new(0.0, 0.72, 0.0)), Vec3::new(1.6, 0.85, 4.6), belt_white, 0.45, 0.20, MaterialId::Painted);
        m.add_box_xform(
            bl_xf * Mat4::from_translation(Vec3::new(0.0, 1.48, -0.35)) * Mat4::from_rotation_x(-0.24),
            Vec3::new(0.95, 0.28, 6.2),
            belt_orange,
            0.52,
            0.18,
            MaterialId::Painted,
        );
        m.add_box_xform(bl_xf * Mat4::from_translation(Vec3::new(0.0, 0.30, 0.0)), Vec3::new(1.68, 0.42, 3.8), tire_dark, 0.88, 0.05, MaterialId::Steel);

        // 4 bright orange safety cones framing nose & wingtip clearance
        for (cx, cz) in [(-2.8_f32, -16.8_f32), (2.8, -16.8), (15.8, -1.8), (-15.8, -1.8)] {
            m.add_vertical_cylinder(
                gxf.transform_point3(Vec3::new(cx, 0.42, cz)),
                0.24,
                0.06,
                0.84,
                6,
                cone_orange,
                0.50,
                0.05,
                MaterialId::Painted,
            );
        }

        placed += 1;
        if placed >= 44 {
            break;
        }
    }

    // 4. Terminal B & C rooftop HVAC units, elevator penthouses & skylight strips
    let roofs: &[(f32, f32, f32, f32, f32, usize)] = &[
        // (cx, cz, roof_y, len, yaw_deg, unit_count)
        (66.8, 149.8, 19.0, 130.0, 78.0, 5),   // Terminal B West Concourse
        (444.9, 347.2, 19.0, 185.0, 40.3, 6),  // Terminal B East Concourse
        (897.8, 669.1, 23.0, 360.0, 63.3, 10), // Terminal C Headhouse spine
        (719.2, 404.9, 19.0, 118.0, 119.1, 4), // Pier E North
        (748.0, 505.1, 19.0, 136.0, 23.1, 5),  // Pier E South
        (887.4, 514.2, 19.0, 152.0, 44.3, 5),  // Pier F
        (1082.2, 623.5, 19.0, 185.0, 57.0, 6), // Pier G
    ];
    for &(cx, cz, roof_y, len, yaw_deg, count) in roofs {
        let rxf = Mat4::from_translation(Vec3::new(cx, roof_y, cz))
            * Mat4::from_rotation_y(yaw_deg.to_radians());
        // Longitudinal skylight strip down spine
        m.add_box_xform(
            rxf * Mat4::from_translation(Vec3::new(-4.5, 0.45, 0.0)),
            Vec3::new(4.2, 0.9, len * 0.72),
            skylight_glass,
            0.14,
            0.62,
            MaterialId::GlassTerminal,
        );
        // Mechanical HVAC air handlers + exhaust stacks
        for i in 0..count {
            let t = if count <= 1 {
                0.0
            } else {
                (i as f32 / (count - 1) as f32 - 0.5) * (len * 0.78)
            };
            let is_penthouse = i == count / 2;
            let (w, h, d, col) = if is_penthouse {
                (9.2, 4.4, 12.0, [0.44, 0.46, 0.49, 1.0])
            } else {
                (6.4, 2.3, 4.6, steel)
            };
            m.add_box_xform(
                rxf * Mat4::from_translation(Vec3::new(5.2, h * 0.5, t)),
                Vec3::new(w, h, d),
                col,
                0.56,
                0.35,
                MaterialId::Steel,
            );
        }
    }
}
