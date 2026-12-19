//! Parked commercial airliners (A320 / B737 / A220 / E175 class) snapped onto exact real KLGA
//! gate coordinates from X-Plane Scenery Gateway `KLGA_apt.dat`, plus lighted taxiway signs.

use glam::{Mat4, Vec3};
use sim_airport::MaterialId;

use crate::apt_data::APT_GATES;
use crate::apt_extras::{
    ALL_APT_SIGNS, HELIPAD_H1, PAPI_UNITS, TAXI_ROUTE_0, TAXI_ROUTE_1, TAXI_ROUTE_2,
    WIGWAG_LIGHTS, WINDSOCKS,
};
use crate::meshes::MeshBuilder;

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
        m.add_box_xform(xf * Mat4::from_translation(Vec3::new(0.0, -0.58, 0.0)), Vec3::new(0.30, 0.45, 0.22), [0.32, 0.34, 0.36, 1.0], 0.65, 0.45, MaterialId::Steel);
    }

    // 1b. Real KLGA Windsocks (`19` records: white/orange segmented cone on steel pole + segmented circle)
    for &(wx, wz, _lit) in WINDSOCKS {
        // White concrete base ring
        m.add_vertical_cylinder(Vec3::new(wx, 0.04, wz), 2.8, 2.8, 0.12, 16, [0.88, 0.88, 0.86, 1.0], 0.82, 0.02, MaterialId::Concrete);
        // Steel mast
        m.add_vertical_cylinder(Vec3::new(wx, 3.2, wz), 0.10, 0.07, 6.4, 8, [0.76, 0.78, 0.80, 1.0], 0.48, 0.65, MaterialId::Steel);
        // Orange/white striped wind cone tilted gently in harbor breeze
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

    // 1c. Real Helipad H1 (`102` record: 18.3 m pad, painted white circle & crisp 'H' + green edge LEDs)
    {
        let (hx, hz, hdg, size) = HELIPAD_H1;
        let hxf = Mat4::from_translation(Vec3::new(hx, 0.04, hz)) * Mat4::from_rotation_y(-(hdg.to_radians()));
        m.add_vertical_cylinder(Vec3::new(hx, 0.02, hz), size * 0.58, size * 0.58, 0.08, 24, [0.22, 0.23, 0.25, 1.0], 0.80, 0.02, MaterialId::Asphalt);
        // White ring border
        m.add_vertical_cylinder(Vec3::new(hx, 0.065, hz), size * 0.46, size * 0.46, 0.02, 24, [0.92, 0.92, 0.90, 1.0], 0.72, 0.0, MaterialId::Marking);
        m.add_vertical_cylinder(Vec3::new(hx, 0.078, hz), size * 0.41, size * 0.41, 0.02, 24, [0.22, 0.23, 0.25, 1.0], 0.80, 0.02, MaterialId::Asphalt);
        // White 'H'
        for side in [-2.4_f32, 2.4] {
            m.add_box_xform(hxf * Mat4::from_translation(Vec3::new(side, 0.06, 0.0)), Vec3::new(1.1, 0.04, 8.2), [0.94, 0.94, 0.92, 1.0], 0.70, 0.0, MaterialId::Marking);
        }
        m.add_box_xform(hxf * Mat4::from_translation(Vec3::new(0.0, 0.06, 0.0)), Vec3::new(4.8, 0.04, 1.2), [0.94, 0.94, 0.92, 1.0], 0.70, 0.0, MaterialId::Marking);
        // 8 green perimeter helipad lights
        for i in 0..8 {
            let a = (i as f32 / 8.0) * std::f32::consts::TAU;
            let lx = hx + a.cos() * (size * 0.54);
            let lz = hz + a.sin() * (size * 0.54);
            m.add_vertical_cylinder(Vec3::new(lx, 0.16, lz), 0.22, 0.18, 0.28, 6, [0.16, 0.96, 0.42, 1.0], 0.20, 0.1, MaterialId::Emissive);
        }
    }

    // 1d. Real 4-box PAPI units (`21` type 2/3) flanking RWY 04, 22, 13, 31 (2 white + 2 red on glideslope!)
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

    // 1e. Real runway guard wig-wag fixtures (`21` type 6) at hold-short lines
    for &(gx, gz, hdg) in WIGWAG_LIGHTS {
        let gxf = Mat4::from_translation(Vec3::new(gx, 0.0, gz)) * Mat4::from_rotation_y(-(hdg.to_radians()));
        m.add_box_xform(gxf * Mat4::from_translation(Vec3::new(0.0, 0.38, 0.0)), Vec3::new(0.92, 0.42, 0.32), [0.92, 0.72, 0.10, 1.0], 0.48, 0.20, MaterialId::Painted);
        for sx in [-0.24_f32, 0.24] {
            m.add_box_xform(gxf * Mat4::from_translation(Vec3::new(sx, 0.38, -0.18)), Vec3::new(0.28, 0.28, 0.08), [1.0, 0.76, 0.10, 1.0], 0.15, 0.05, MaterialId::Emissive);
        }
    }

    // 2. Crisp parked narrowbody / regional jets at real Terminal A, B, and C gates!
    // Skip any gate near the player C172 ramp spot (195, 252) so nothing overlaps.
    let c172_x = 195.0_f32;
    let c172_z = 252.0_f32;
    let mut placed = 0usize;

    for (idx, g) in APT_GATES.iter().enumerate() {
        // Place ~half the gates (every other gate -> realistic ~50% active ramp occupancy, ~42 jets!)
        if idx % 2 == 1 {
            continue;
        }
        let dx = g.x - c172_x;
        let dz = g.z - c172_z;
        if dx * dx + dz * dz < 58.0 * 58.0 {
            continue;
        }
        // Keep well clear of Runways 13/31 & 04/22 active strips
        if g.z < 55.0 && g.x > -400.0 && g.x < 1200.0 {
            continue;
        }

        let (tail_col, belly_col, engine_col) = match g.airline_idx {
            // Delta (navy/red — dominant at Terminal C!)
            0 => ([0.08, 0.14, 0.34, 1.0], [0.94, 0.95, 0.97, 1.0], [0.09, 0.16, 0.38, 1.0]),
            // American (silver/red/blue)
            1 => ([0.78, 0.18, 0.16, 1.0], [0.80, 0.82, 0.85, 1.0], [0.76, 0.78, 0.82, 1.0]),
            // United (globe blue/gold)
            2 => ([0.08, 0.24, 0.56, 1.0], [0.94, 0.95, 0.97, 1.0], [0.10, 0.28, 0.62, 1.0]),
            // JetBlue (deep navy)
            3 => ([0.06, 0.18, 0.44, 1.0], [0.94, 0.95, 0.97, 1.0], [0.08, 0.20, 0.48, 1.0]),
            // Southwest (bold canyon blue / gold accent)
            _ => ([0.14, 0.34, 0.74, 1.0], [0.92, 0.66, 0.14, 1.0], [0.86, 0.22, 0.16, 1.0]),
        };

        let yaw = -(g.hdg_deg.to_radians());
        let xf = Mat4::from_translation(Vec3::new(g.x, 0.0, g.z)) * Mat4::from_rotation_y(yaw);
        add_airliner(m, xf, tail_col, belly_col, engine_col);
        placed += 1;
        if placed >= 44 {
            break;
        }
    }

    // 3. Active taxiing airliners placed cleanly on official `1201`/`1202` routing paths
    let taxi_spots: &[(&[(f32, f32)], usize, usize)] = &[
        (TAXI_ROUTE_0, 6, 0), // Delta near Terminal B skybridges
        (TAXI_ROUTE_1, 0, 2), // United near Terminal C Taxiway A
        (TAXI_ROUTE_2, 8, 1), // American along parallel West taxiway
    ];
    for &(route, idx, livery) in taxi_spots {
        if route.len() < 2 {
            continue;
        }
        let i0 = idx.min(route.len() - 2);
        let (x0, z0) = route[i0];
        let (x1, z1) = route[i0 + 1];
        let dx = x1 - x0;
        let dz = z1 - z0;
        let yaw = (-dx).atan2(-dz);
        let (tail_col, belly_col, engine_col) = match livery {
            0 => ([0.08, 0.14, 0.34, 1.0], [0.94, 0.95, 0.97, 1.0], [0.09, 0.16, 0.38, 1.0]),
            1 => ([0.78, 0.18, 0.16, 1.0], [0.80, 0.82, 0.85, 1.0], [0.76, 0.78, 0.82, 1.0]),
            _ => ([0.08, 0.24, 0.56, 1.0], [0.94, 0.95, 0.97, 1.0], [0.10, 0.28, 0.62, 1.0]),
        };
        let xf = Mat4::from_translation(Vec3::new((x0 + x1) * 0.5, 0.0, (z0 + z1) * 0.5))
            * Mat4::from_rotation_y(yaw);
        add_airliner(m, xf, tail_col, belly_col, engine_col);
    }
}

fn add_airliner(
    m: &mut MeshBuilder,
    xf: Mat4,
    tail_col: [f32; 4],
    fuselage_col: [f32; 4],
    engine_col: [f32; 4],
) {
    let white = [0.94, 0.95, 0.97, 1.0];
    let wing_gray = [0.78, 0.80, 0.83, 1.0];
    let glass = [0.12, 0.20, 0.28, 1.0];
    let gear_col = [0.12, 0.12, 0.14, 1.0];

    // Main fuselage (~34 m long, 3.8 m wide, raised on gear to y = 3.4 m)
    m.add_box_xform(xf * Mat4::from_translation(Vec3::new(0.0, 3.55, 0.0)), Vec3::new(3.7, 3.8, 25.0), fuselage_col, 0.24, 0.18, MaterialId::Painted);
    // Tapered nose cone (-Z forward)
    m.add_box_xform(xf * Mat4::from_translation(Vec3::new(0.0, 3.25, -14.2)), Vec3::new(2.7, 2.7, 4.6), white, 0.24, 0.18, MaterialId::Painted);
    // Cockpit windshield band
    m.add_box_xform(xf * Mat4::from_translation(Vec3::new(0.0, 4.15, -13.2)), Vec3::new(2.85, 0.95, 2.2), glass, 0.08, 0.72, MaterialId::GlassTerminal);
    // Tapered tail cone (+Z aft)
    m.add_box_xform(xf * Mat4::from_translation(Vec3::new(0.0, 3.75, 14.4)), Vec3::new(2.4, 2.6, 5.2), white, 0.24, 0.18, MaterialId::Painted);

    // Swept main wings (32 m wingspan)
    for side in [-1.0_f32, 1.0_f32] {
        let wxf = xf
            * Mat4::from_translation(Vec3::new(side * 8.4, 2.75, 0.8))
            * Mat4::from_rotation_y(-side * 0.34);
        m.add_box_xform(wxf, Vec3::new(15.2, 0.45, 3.6), wing_gray, 0.34, 0.28, MaterialId::Painted);
        // Winglets
        let wl = xf * Mat4::from_translation(Vec3::new(side * 15.8, 3.55, 3.3));
        m.add_box_xform(wl, Vec3::new(0.28, 1.85, 1.25), tail_col, 0.30, 0.25, MaterialId::Painted);
        // Under-wing turbofan engine nacelle
        let eng = xf * Mat4::from_translation(Vec3::new(side * 5.2, 1.85, -1.6));
        m.add_box_xform(eng, Vec3::new(2.15, 2.05, 4.2), engine_col, 0.28, 0.42, MaterialId::Steel);
    }

    // Horizontal stabilizer
    for side in [-1.0_f32, 1.0_f32] {
        let hxf = xf
            * Mat4::from_translation(Vec3::new(side * 3.8, 4.05, 15.4))
            * Mat4::from_rotation_y(-side * 0.38);
        m.add_box_xform(hxf, Vec3::new(6.8, 0.28, 2.0), wing_gray, 0.34, 0.28, MaterialId::Painted);
    }

    // Vertical tail fin with airline livery color!
    let vxf = xf
        * Mat4::from_translation(Vec3::new(0.0, 6.85, 14.6))
        * Mat4::from_rotation_x(-0.32);
    m.add_box_xform(vxf, Vec3::new(0.52, 6.2, 4.4), tail_col, 0.28, 0.22, MaterialId::Painted);

    // Tricycle landing gear struts
    for (gx, gz) in [(0.0_f32, -10.5_f32), (-3.2, 0.6), (3.2, 0.6)] {
        m.add_box_xform(xf * Mat4::from_translation(Vec3::new(gx, 1.1, gz)), Vec3::new(0.55, 2.2, 0.65), gear_col, 0.72, 0.35, MaterialId::Steel);
    }
}
