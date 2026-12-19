//! Procedural 3D road, elevated viaduct, and overwater bridge geometry builder for KLGA.
//!
//! Covers:
//! - Grand Central Parkway (smooth Catmull-Rom 3+3 lane ribbon, Jersey barrier, dashed lane dividers,
//!   yellow median lines, outer guardrails, sound walls, and steel streetlight poles)
//! - Rikers Island Bridge (arched elevated concrete span across Bowery Bay / East River with
//!   side safety barriers, twin-column concrete piers standing in animated water, and lamp posts)
//! - Terminal B elevated curbside departure viaduct hugging the headhouse & parking garage

use glam::{Mat4, Vec3};
use sim_airport::MaterialId;

use crate::meshes::MeshBuilder;

/// Exact pixel-verified Grand Central Parkway control points (local KLGA meters).
pub const GCP_POINTS: &[(f32, f32)] = &[
    (-1899.3, 1185.3),
    (-1207.8, 1024.3),
    (-608.5, 811.8),
    (-216.7, 608.3),
    (152.1, 547.6),
    (509.4, 656.9),
    (889.7, 863.4),
    (1085.7, 1167.1),
];

/// Exact pixel-verified Rikers Island Bridge endpoints across Bowery Bay / East River.
pub const RIKERS_START: (f32, f32) = (-1525.9, 165.0);
pub const RIKERS_END: (f32, f32) = (-931.2, -1237.9);

pub fn append_klga_roads(m: &mut MeshBuilder) {
    build_grand_central_parkway(m);
    build_rikers_island_bridge(m);
    build_terminal_b_viaduct(m);
}

fn build_grand_central_parkway(m: &mut MeshBuilder) {
    let samples = sample_catmull_rom(GCP_POINTS, 7);
    let asphalt = [0.16, 0.165, 0.175, 1.0];
    let concrete = [0.64, 0.63, 0.61, 1.0];
    let wall_col = [0.56, 0.54, 0.50, 1.0];
    let steel = [0.68, 0.70, 0.73, 1.0];
    let white = [0.92, 0.92, 0.90, 1.0];
    let yellow = [0.95, 0.76, 0.14, 1.0];

    let road_w = 27.0_f32;
    let half_w = road_w * 0.5;
    let y_deck = 0.28_f32;
    let mut dist_accum = 0.0_f32;
    let mut next_pole = 40.0_f32;

    for i in 0..samples.len().saturating_sub(1) {
        let p0 = samples[i];
        let p1 = samples[i + 1];
        let d = p1 - p0;
        let seg_len = d.length();
        if seg_len < 0.5 {
            continue;
        }
        let mid = (p0 + p1) * 0.5;
        let yaw = d.x.atan2(d.z);
        let base_xf = Mat4::from_translation(Vec3::new(mid.x, y_deck, mid.z)) * Mat4::from_rotation_y(yaw);

        // Main 3+3 lane asphalt deck
        m.add_box_xform(base_xf, Vec3::new(road_w, 0.36, seg_len + 1.2), asphalt, 0.84, 0.02, MaterialId::Road);

        // Central concrete Jersey barrier
        m.add_box_xform(
            base_xf * Mat4::from_translation(Vec3::new(0.0, 0.62, 0.0)),
            Vec3::new(1.15, 1.05, seg_len + 1.0),
            concrete,
            0.88,
            0.0,
            MaterialId::Concrete,
        );

        // Solid yellow inner median lines
        for side in [-1.0_f32, 1.0_f32] {
            m.add_box_xform(
                base_xf * Mat4::from_translation(Vec3::new(side * 1.1, 0.20, 0.0)),
                Vec3::new(0.28, 0.02, seg_len + 0.5),
                yellow,
                0.70,
                0.0,
                MaterialId::Marking,
            );
            // Solid white outer shoulder edge lines
            m.add_box_xform(
                base_xf * Mat4::from_translation(Vec3::new(side * (half_w - 1.2), 0.20, 0.0)),
                Vec3::new(0.28, 0.02, seg_len + 0.5),
                white,
                0.70,
                0.0,
                MaterialId::Marking,
            );
            // Outer metal guardrail
            m.add_box_xform(
                base_xf * Mat4::from_translation(Vec3::new(side * (half_w + 0.3), 0.55, 0.0)),
                Vec3::new(0.32, 0.65, seg_len + 0.8),
                steel,
                0.55,
                0.55,
                MaterialId::Steel,
            );
        }

        // Acoustic sound wall along south Queens residential side
        m.add_box_xform(
            base_xf * Mat4::from_translation(Vec3::new(half_w + 1.4, 1.9, 0.0)),
            Vec3::new(0.5, 3.4, seg_len + 0.8),
            wall_col,
            0.86,
            0.04,
            MaterialId::Concrete,
        );

        // Dashed white lane dividers (2 per carriageway)
        if (dist_accum % 16.0) < 6.0 {
            for lane_x in [-8.4_f32, -4.8, 4.8, 8.4] {
                m.add_box_xform(
                    base_xf * Mat4::from_translation(Vec3::new(lane_x, 0.21, 0.0)),
                    Vec3::new(0.22, 0.02, (seg_len * 0.55).min(6.0)),
                    white,
                    0.70,
                    0.0,
                    MaterialId::Marking,
                );
            }
        }

        // Steel center-median streetlight poles with twin arms
        if dist_accum >= next_pole {
            next_pole += 75.0;
            m.add_box_xform(
                base_xf * Mat4::from_translation(Vec3::new(0.0, 5.2, 0.0)),
                Vec3::new(0.36, 9.6, 0.36),
                steel,
                0.48,
                0.65,
                MaterialId::Steel,
            );
            m.add_box_xform(
                base_xf * Mat4::from_translation(Vec3::new(0.0, 9.9, 0.0)),
                Vec3::new(7.2, 0.24, 0.28),
                steel,
                0.48,
                0.65,
                MaterialId::Steel,
            );
        }

        dist_accum += seg_len;
    }
}

fn build_rikers_island_bridge(m: &mut MeshBuilder) {
    let p_start = Vec3::new(RIKERS_START.0, 0.0, RIKERS_START.1);
    let p_end = Vec3::new(RIKERS_END.0, 0.0, RIKERS_END.1);
    let d_total = p_end - p_start;
    let total_len = d_total.length();
    let yaw = d_total.x.atan2(d_total.z);

    let concrete = [0.64, 0.63, 0.60, 1.0];
    let asphalt = [0.17, 0.175, 0.185, 1.0];
    let steel = [0.70, 0.72, 0.75, 1.0];
    let yellow = [0.95, 0.76, 0.14, 1.0];
    let white = [0.92, 0.92, 0.90, 1.0];

    let segs = 28;
    let bridge_w = 18.0_f32;
    let half_w = bridge_w * 0.5;

    for i in 0..segs {
        let t0 = i as f32 / segs as f32;
        let t1 = (i + 1) as f32 / segs as f32;
        let tm = 0.5 * (t0 + t1);
        let h = 0.6 + (tm * std::f32::consts::PI).sin() * 8.2;
        let seg_len = total_len / segs as f32 + 0.8;
        let pm = p_start.lerp(p_end, tm);
        let base_xf = Mat4::from_translation(Vec3::new(pm.x, h, pm.z)) * Mat4::from_rotation_y(yaw);

        // Structural concrete box girder deck (top=-0.02 so asphalt sits cleanly above!)
        m.add_box_xform(base_xf * Mat4::from_translation(Vec3::new(0.0, -0.72, 0.0)), Vec3::new(bridge_w + 1.4, 1.4, seg_len), concrete, 0.82, 0.06, MaterialId::Concrete);
        // Asphalt roadway surface (bottom=0.0, top=0.22)
        m.add_box_xform(base_xf * Mat4::from_translation(Vec3::new(0.0, 0.11, 0.0)), Vec3::new(bridge_w - 2.2, 0.22, seg_len), asphalt, 0.82, 0.02, MaterialId::Road);
        // Double yellow centerline (raised cleanly to 0.26)
        m.add_box_xform(base_xf * Mat4::from_translation(Vec3::new(0.0, 0.26, 0.0)), Vec3::new(0.55, 0.03, seg_len), yellow, 0.70, 0.0, MaterialId::Marking);

        // Side concrete parapet barriers + white edge lines
        for side in [-1.0_f32, 1.0_f32] {
            m.add_box_xform(
                base_xf * Mat4::from_translation(Vec3::new(side * (half_w - 0.1), 0.75, 0.0)),
                Vec3::new(0.85, 1.35, seg_len),
                concrete,
                0.84,
                0.04,
                MaterialId::Concrete,
            );
            m.add_box_xform(
                base_xf * Mat4::from_translation(Vec3::new(side * (half_w - 1.5), 0.26, 0.0)),
                Vec3::new(0.24, 0.03, seg_len),
                white,
                0.70,
                0.0,
                MaterialId::Marking,
            );
        }

        // Twin-column concrete piers standing deep into animated East River / Bowery Bay water!
        if i % 2 == 1 {
            let pier_top = h - 1.3;
            let pier_bot = -7.2;
            let pier_h = pier_top - pier_bot;
            let pier_cy = 0.5 * (pier_top + pier_bot);
            for side in [-1.0_f32, 1.0_f32] {
                let col_pos = base_xf.transform_point3(Vec3::new(side * (half_w - 3.0), 0.0, 0.0));
                m.add_vertical_cylinder(
                    Vec3::new(col_pos.x, pier_cy, col_pos.z),
                    1.35,
                    1.15,
                    pier_h,
                    10,
                    concrete,
                    0.86,
                    0.04,
                    MaterialId::Concrete,
                );
            }
            // Cross-beam pier cap
            m.add_box_xform(
                base_xf * Mat4::from_translation(Vec3::new(0.0, -1.7, 0.0)),
                Vec3::new(bridge_w - 2.0, 1.2, 2.2),
                concrete,
                0.84,
                0.04,
                MaterialId::Concrete,
            );
            // Bridge lamp posts
            for side in [-1.0_f32, 1.0_f32] {
                m.add_box_xform(
                    base_xf * Mat4::from_translation(Vec3::new(side * (half_w + 0.1), 4.6, 0.0)),
                    Vec3::new(0.26, 7.2, 0.26),
                    steel,
                    0.48,
                    0.65,
                    MaterialId::Steel,
                );
            }
        }
    }
}

fn build_terminal_b_viaduct(m: &mut MeshBuilder) {
    // Elevated upper-level departure loop hugging Terminal B headhouse & open-deck parking garage
    let pts: &[(f32, f32)] = &[
        (-225.0, 520.0),
        (-95.0, 515.0),
        (60.0, 482.0),
        (215.0, 468.0),
        (375.0, 498.0),
        (515.0, 580.0),
    ];
    let samples = sample_catmull_rom(pts, 6);
    let concrete = [0.68, 0.67, 0.64, 1.0];
    let asphalt = [0.18, 0.185, 0.195, 1.0];
    let w = 13.5_f32;
    let y = 5.4_f32;

    for i in 0..samples.len().saturating_sub(1) {
        let p0 = samples[i];
        let p1 = samples[i + 1];
        let d = p1 - p0;
        let len = d.length();
        if len < 0.5 {
            continue;
        }
        let mid = (p0 + p1) * 0.5;
        let yaw = d.x.atan2(d.z);
        let xf = Mat4::from_translation(Vec3::new(mid.x, y, mid.z)) * Mat4::from_rotation_y(yaw);

        m.add_box_xform(xf * Mat4::from_translation(Vec3::new(0.0, -0.45, 0.0)), Vec3::new(w + 1.0, 0.9, len + 0.8), concrete, 0.80, 0.06, MaterialId::Concrete);
        m.add_box_xform(xf * Mat4::from_translation(Vec3::new(0.0, 0.06, 0.0)), Vec3::new(w - 1.2, 0.14, len + 0.6), asphalt, 0.82, 0.02, MaterialId::Road);
        for side in [-1.0_f32, 1.0_f32] {
            m.add_box_xform(
                xf * Mat4::from_translation(Vec3::new(side * (w * 0.5), 0.55, 0.0)),
                Vec3::new(0.65, 1.05, len + 0.8),
                concrete,
                0.82,
                0.04,
                MaterialId::Concrete,
            );
        }
        if i % 3 == 0 {
            for side in [-1.0_f32, 1.0_f32] {
                let col = xf.transform_point3(Vec3::new(side * (w * 0.36), 0.0, 0.0));
                m.add_vertical_cylinder(Vec3::new(col.x, (y - 0.9) * 0.5, col.z), 0.72, 0.62, y - 0.9, 10, concrete, 0.84, 0.04, MaterialId::Concrete);
            }
        }
    }
}

fn sample_catmull_rom(pts: &[(f32, f32)], subdivs: usize) -> Vec<Vec3> {
    if pts.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity((pts.len() - 1) * subdivs + 1);
    let get = |idx: isize| -> Vec3 {
        let clamped = idx.clamp(0, (pts.len() - 1) as isize) as usize;
        Vec3::new(pts[clamped].0, 0.0, pts[clamped].1)
    };
    for i in 0..(pts.len() - 1) {
        let p0 = get(i as isize - 1);
        let p1 = get(i as isize);
        let p2 = get(i as isize + 1);
        let p3 = get(i as isize + 2);
        for s in 0..subdivs {
            let t = s as f32 / subdivs as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let p = 0.5
                * ((2.0 * p1)
                    + (-p0 + p2) * t
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                    + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
            out.push(p);
        }
    }
    out.push(get(pts.len() as isize - 1));
    out
}
