//! Official KLGA airport surface props from X-Plane Scenery Gateway `KLGA_apt.dat`:
//! ALL 241 lighted taxiway signs (`20`), 4 windsocks (`19`), Helipad H1 (`102`),
//! 4 PAPI-4 glideslope boxes (`21`), and 64 runway guard wig-wag fixtures (`21` type 6).
//!
//! Parked & taxiing commercial airliners are GPU-instanced directly with the textured `A320.glb`
//! model via `klga_parked_airliner_spots()` (single draw call + full CSM shadows!).

use glam::{Mat4, Vec3};
use sim_airport::MaterialId;

use crate::apt_data::APT_GATES;
use crate::apt_extras::{
    ALL_APT_SIGNS, HELIPAD_H1, PAPI_UNITS, TAXI_ROUTE_0, TAXI_ROUTE_1, TAXI_ROUTE_2,
    WIGWAG_LIGHTS, WINDSOCKS,
};
use crate::meshes::MeshBuilder;

/// Returns `(x, z, yaw_rad)` for all parked & active-taxiway KLGA airliners.
pub fn klga_parked_airliner_spots() -> Vec<(f32, f32, f32)> {
    let mut out = Vec::with_capacity(48);
    let hero_x = 195.0_f32;
    let hero_z = 252.0_f32;
    let mut placed = 0usize;

    for (idx, g) in APT_GATES.iter().enumerate() {
        if idx % 2 == 1 {
            continue;
        }
        let dx = g.x - hero_x;
        let dz = g.z - hero_z;
        if dx * dx + dz * dz < 68.0 * 68.0 {
            continue;
        }
        if g.z < 55.0 && g.x > -400.0 && g.x < 1200.0 {
            continue;
        }
        out.push((g.x, g.z, -(g.hdg_deg.to_radians())));
        placed += 1;
        if placed >= 44 {
            break;
        }
    }

    let taxi_spots: &[(&[(f32, f32)], usize)] = &[
        (TAXI_ROUTE_0, 6),
        (TAXI_ROUTE_1, 0),
        (TAXI_ROUTE_2, 8),
    ];
    for &(route, idx) in taxi_spots {
        if route.len() < 2 {
            continue;
        }
        let i0 = idx.min(route.len() - 2);
        let (x0, z0) = route[i0];
        let (x1, z1) = route[i0 + 1];
        let yaw = (-(x1 - x0)).atan2(-(z1 - z0));
        out.push(((x0 + x1) * 0.5, (z0 + z1) * 0.5, yaw));
    }
    out
}

/// Returns `(x, z, yaw_rad)` for parked Delta/partner airliners along KDTW McNamara & Evans concourses.
pub fn kdtw_parked_airliner_spots() -> Vec<(f32, f32, f32)> {
    let mut out = Vec::with_capacity(48);
    let mcn_xf = Mat4::from_translation(Vec3::new(-40.0, 0.0, 380.0))
        * Mat4::from_rotation_y((-28.7_f32).to_radians());
    let base_yaw = (-28.7_f32).to_radians();

    // Concourse A west side (nose facing +X toward concourse)
    for i in 0..14 {
        let z = -640.0 + i as f32 * 96.0;
        let p = mcn_xf.transform_point3(Vec3::new(-56.0, 0.0, z));
        out.push((p.x, p.z, base_yaw - std::f32::consts::FRAC_PI_2));
    }
    // Concourse A east side (avoiding central departure hall z=-130..130)
    for i in 0..12 {
        let z = -640.0 + i as f32 * 112.0;
        if z > -150.0 && z < 150.0 {
            continue;
        }
        let p = mcn_xf.transform_point3(Vec3::new(56.0, 0.0, z));
        out.push((p.x, p.z, base_yaw + std::f32::consts::FRAC_PI_2));
    }
    // Concourses B/C both sides
    for i in 0..7 {
        let z = -420.0 + i as f32 * 94.0;
        let pw = mcn_xf.transform_point3(Vec3::new(-214.0, 0.0, z));
        out.push((pw.x, pw.z, base_yaw - std::f32::consts::FRAC_PI_2));
        let pe = mcn_xf.transform_point3(Vec3::new(-116.0, 0.0, z));
        out.push((pe.x, pe.z, base_yaw + std::f32::consts::FRAC_PI_2));
    }
    out
}

pub fn append_parked_airliners_and_signs(m: &mut MeshBuilder) {
    // 1. ALL 241 real lighted taxiway signs from KLGA_apt.dat (mandatory red vs. direction yellow)
    for &(sx, sz, hdg_deg, is_mandatory) in ALL_APT_SIGNS {
        let xf = Mat4::from_translation(Vec3::new(sx, 0.85, sz))
            * Mat4::from_rotation_y(-(hdg_deg.to_radians()));
        let col = if is_mandatory {
            [0.86, 0.14, 0.10, 1.0]
        } else {
            [0.95, 0.78, 0.12, 1.0]
        };
        m.add_box_xform(xf, Vec3::new(2.8, 0.95, 0.30), col, 0.42, 0.15, MaterialId::Painted);
        m.add_box_xform(
            xf * Mat4::from_translation(Vec3::new(0.0, -0.58, 0.0)),
            Vec3::new(0.30, 0.45, 0.22),
            [0.32, 0.34, 0.36, 1.0],
            0.65,
            0.45,
            MaterialId::Steel,
        );
    }

    // 2. Real KLGA Windsocks (`19` records)
    for &(wx, wz, _lit) in WINDSOCKS {
        m.add_vertical_cylinder(Vec3::new(wx, 0.04, wz), 2.8, 2.8, 0.12, 16, [0.88, 0.88, 0.86, 1.0], 0.82, 0.02, MaterialId::Concrete);
        m.add_vertical_cylinder(Vec3::new(wx, 3.2, wz), 0.10, 0.07, 6.4, 8, [0.76, 0.78, 0.80, 1.0], 0.48, 0.65, MaterialId::Steel);
        let cone_xf = Mat4::from_translation(Vec3::new(wx + 0.2, 6.0, wz)) * Mat4::from_rotation_y(0.55);
        for seg in 0..5 {
            let t = seg as f32;
            let col = if seg % 2 == 0 { [0.95, 0.36, 0.06, 1.0] } else { [0.96, 0.96, 0.94, 1.0] };
            let r = 0.44 - t * 0.055;
            m.add_box_xform(
                cone_xf * Mat4::from_translation(Vec3::new(0.0, -t * 0.08, 0.55 + t * 0.58)),
                Vec3::new(r * 1.9, r * 1.9, 0.58),
                col,
                0.78,
                0.0,
                MaterialId::Painted,
            );
        }
    }

    // 3. Real Helipad H1 (`102` record: 18.3 m pad, painted white circle & 'H' + green edge LEDs)
    {
        let (hx, hz, hdg, size) = HELIPAD_H1;
        let hxf = Mat4::from_translation(Vec3::new(hx, 0.04, hz)) * Mat4::from_rotation_y(-(hdg.to_radians()));
        m.add_vertical_cylinder(Vec3::new(hx, 0.02, hz), size * 0.58, size * 0.58, 0.08, 24, [0.22, 0.23, 0.25, 1.0], 0.80, 0.02, MaterialId::Asphalt);
        m.add_vertical_cylinder(Vec3::new(hx, 0.065, hz), size * 0.46, size * 0.46, 0.02, 24, [0.92, 0.92, 0.90, 1.0], 0.72, 0.0, MaterialId::Marking);
        m.add_vertical_cylinder(Vec3::new(hx, 0.078, hz), size * 0.41, size * 0.41, 0.02, 24, [0.22, 0.23, 0.25, 1.0], 0.80, 0.02, MaterialId::Asphalt);
        for side in [-2.4_f32, 2.4] {
            m.add_box_xform(hxf * Mat4::from_translation(Vec3::new(side, 0.06, 0.0)), Vec3::new(1.1, 0.04, 8.2), [0.94, 0.94, 0.92, 1.0], 0.70, 0.0, MaterialId::Marking);
        }
        m.add_box_xform(hxf * Mat4::from_translation(Vec3::new(0.0, 0.06, 0.0)), Vec3::new(4.8, 0.04, 1.2), [0.94, 0.94, 0.92, 1.0], 0.70, 0.0, MaterialId::Marking);
        for i in 0..8 {
            let a = (i as f32 / 8.0) * std::f32::consts::TAU;
            let lx = hx + a.cos() * (size * 0.54);
            let lz = hz + a.sin() * (size * 0.54);
            m.add_vertical_cylinder(Vec3::new(lx, 0.16, lz), 0.22, 0.18, 0.28, 6, [0.16, 0.96, 0.42, 1.0], 0.20, 0.1, MaterialId::Emissive);
        }
    }

    // 4. Real 4-box PAPI units (`21` type 2/3)
    for &(px, pz, hdg) in PAPI_UNITS {
        let pxf = Mat4::from_translation(Vec3::new(px, 0.0, pz)) * Mat4::from_rotation_y(-(hdg.to_radians()));
        for i in 0..4 {
            let off_x = (i as f32 - 1.5) * 4.2;
            let lens_col = if i < 2 { [1.0, 0.96, 0.88, 1.0] } else { [1.0, 0.14, 0.10, 1.0] };
            let bxf = pxf * Mat4::from_translation(Vec3::new(off_x, 0.48, 0.0));
            m.add_box_xform(bxf, Vec3::new(1.15, 0.62, 0.85), [0.18, 0.19, 0.21, 1.0], 0.62, 0.45, MaterialId::Steel);
            m.add_box_xform(bxf * Mat4::from_translation(Vec3::new(0.0, 0.0, -0.45)), Vec3::new(0.88, 0.36, 0.08), lens_col, 0.12, 0.05, MaterialId::Emissive);
        }
    }

    // 5. Real runway guard wig-wag fixtures (`21` type 6)
    for &(gx, gz, hdg) in WIGWAG_LIGHTS {
        let gxf = Mat4::from_translation(Vec3::new(gx, 0.0, gz)) * Mat4::from_rotation_y(-(hdg.to_radians()));
        m.add_box_xform(gxf * Mat4::from_translation(Vec3::new(0.0, 0.38, 0.0)), Vec3::new(0.92, 0.42, 0.32), [0.92, 0.72, 0.10, 1.0], 0.48, 0.20, MaterialId::Painted);
        for sx in [-0.24_f32, 0.24] {
            m.add_box_xform(gxf * Mat4::from_translation(Vec3::new(sx, 0.38, -0.18)), Vec3::new(0.28, 0.28, 0.08), [1.0, 0.76, 0.10, 1.0], 0.15, 0.05, MaterialId::Emissive);
        }
    }
}
