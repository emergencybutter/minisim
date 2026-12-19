//! Detailed multi-part smooth-shaded meshes for the Cessna 172 Skyhawk and
//! iconic KLGA architecture (Terminal B arched skybridges, Terminal C canopies, ATC Tower).
//!
//! Uses a clean glTF-compatible vertex layout so external `.glb` assets can share this exact pipeline.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use sim_airport::MaterialId;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct MeshVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
    pub props: [f32; 4], // x = roughness, y = metallic, z = mat_id (f32), w = reserved
}

pub struct MeshBuilder {
    pub verts: Vec<MeshVertex>,
    pub indices: Vec<u32>,
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self {
            verts: Vec::new(),
            indices: Vec::new(),
        }
    }

    pub fn push_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: [f32; 4], rough: f32, metal: f32, mat: MaterialId) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        self.push_tri_normals(a, b, c, n, n, n, color, rough, metal, mat);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_tri_normals(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        na: Vec3,
        nb: Vec3,
        nc: Vec3,
        color: [f32; 4],
        rough: f32,
        metal: f32,
        mat: MaterialId,
    ) {
        let base = self.verts.len() as u32;
        let props = [rough, metal, mat as u32 as f32, 0.0];
        self.verts.push(MeshVertex { pos: a.to_array(), normal: na.to_array(), color, props });
        self.verts.push(MeshVertex { pos: b.to_array(), normal: nb.to_array(), color, props });
        self.verts.push(MeshVertex { pos: c.to_array(), normal: nc.to_array(), color, props });
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_box(
        &mut self,
        center: Vec3,
        size: Vec3,
        color: [f32; 4],
        rough: f32,
        metal: f32,
        mat: MaterialId,
    ) {
        self.add_box_xform(Mat4::from_translation(center), size, color, rough, metal, mat);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_box_xform(
        &mut self,
        xform: Mat4,
        size: Vec3,
        color: [f32; 4],
        rough: f32,
        metal: f32,
        mat: MaterialId,
    ) {
        let h = size * 0.5;
        let faces: [(Vec3, [Vec3; 4]); 6] = [
            (Vec3::Z, [Vec3::new(-h.x, -h.y, h.z), Vec3::new(h.x, -h.y, h.z), Vec3::new(h.x, h.y, h.z), Vec3::new(-h.x, h.y, h.z)]),
            (Vec3::NEG_Z, [Vec3::new(h.x, -h.y, -h.z), Vec3::new(-h.x, -h.y, -h.z), Vec3::new(-h.x, h.y, -h.z), Vec3::new(h.x, h.y, -h.z)]),
            (Vec3::X, [Vec3::new(h.x, -h.y, h.z), Vec3::new(h.x, -h.y, -h.z), Vec3::new(h.x, h.y, -h.z), Vec3::new(h.x, h.y, h.z)]),
            (Vec3::NEG_X, [Vec3::new(-h.x, -h.y, -h.z), Vec3::new(-h.x, -h.y, h.z), Vec3::new(-h.x, h.y, h.z), Vec3::new(-h.x, h.y, -h.z)]),
            (Vec3::Y, [Vec3::new(-h.x, h.y, h.z), Vec3::new(h.x, h.y, h.z), Vec3::new(h.x, h.y, -h.z), Vec3::new(-h.x, h.y, -h.z)]),
            (Vec3::NEG_Y, [Vec3::new(-h.x, -h.y, -h.z), Vec3::new(h.x, -h.y, -h.z), Vec3::new(h.x, -h.y, h.z), Vec3::new(-h.x, -h.y, h.z)]),
        ];
        for (n_local, c) in faces {
            let n = xform.transform_vector3(n_local).normalize_or_zero();
            let p0 = xform.transform_point3(c[0]);
            let p1 = xform.transform_point3(c[1]);
            let p2 = xform.transform_point3(c[2]);
            let p3 = xform.transform_point3(c[3]);
            self.push_tri_normals(p0, p1, p2, n, n, n, color, rough, metal, mat);
            self.push_tri_normals(p0, p2, p3, n, n, n, color, rough, metal, mat);
        }
    }

    /// Adds a smooth tapered cylinder / frustum between `p0` and `p1`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_tapered_tube(
        &mut self,
        p0: Vec3,
        r0: Vec3, // elliptical radii (x, y) in local perp plane
        p1: Vec3,
        r1: Vec3,
        segments: usize,
        color: [f32; 4],
        rough: f32,
        metal: f32,
        mat: MaterialId,
        cap_ends: bool,
    ) {
        let axis = (p1 - p0).normalize_or_zero();
        let ref_up = if axis.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
        let right = axis.cross(ref_up).normalize_or_zero();
        let up = right.cross(axis).normalize_or_zero();

        let tau = std::f32::consts::TAU;
        for i in 0..segments {
            let a0 = (i as f32 / segments as f32) * tau;
            let a1 = ((i + 1) as f32 / segments as f32) * tau;
            let d0 = Vec3::new(a0.cos(), a0.sin(), 0.0);
            let d1 = Vec3::new(a1.cos(), a1.sin(), 0.0);

            let v00 = p0 + right * (d0.x * r0.x) + up * (d0.y * r0.y);
            let v01 = p0 + right * (d1.x * r0.x) + up * (d1.y * r0.y);
            let v10 = p1 + right * (d0.x * r1.x) + up * (d0.y * r1.y);
            let v11 = p1 + right * (d1.x * r1.x) + up * (d1.y * r1.y);

            let n0 = (right * d0.x + up * d0.y).normalize_or_zero();
            let n1 = (right * d1.x + up * d1.y).normalize_or_zero();
            self.push_tri_normals(v00, v01, v11, n0, n1, n1, color, rough, metal, mat);
            self.push_tri_normals(v00, v11, v10, n0, n1, n0, color, rough, metal, mat);

            if cap_ends {
                self.push_tri_normals(p0, v01, v00, -axis, -axis, -axis, color, rough, metal, mat);
                self.push_tri_normals(p1, v10, v11, axis, axis, axis, color, rough, metal, mat);
            }
        }
    }

    /// Adds a vertical smooth cylinder (great for ATC Tower shaft, radome, tires).
    #[allow(clippy::too_many_arguments)]
    pub fn add_vertical_cylinder(
        &mut self,
        center: Vec3,
        r_bottom: f32,
        r_top: f32,
        height: f32,
        segments: usize,
        color: [f32; 4],
        rough: f32,
        metal: f32,
        mat: MaterialId,
    ) {
        self.add_tapered_tube(
            center - Vec3::Y * (height * 0.5),
            Vec3::new(r_bottom, r_bottom, 0.0),
            center + Vec3::Y * (height * 0.5),
            Vec3::new(r_top, r_top, 0.0),
            segments,
            color,
            rough,
            metal,
            mat,
            true,
        );
    }

    /// Adds a sculpted cambered airfoil wing spanning from `root` to `tip`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_wing_section(
        &mut self,
        root: Vec3,
        root_chord: f32,
        root_thick: f32,
        tip: Vec3,
        tip_chord: f32,
        tip_thick: f32,
        color: [f32; 4],
        rough: f32,
        metal: f32,
        mat: MaterialId,
    ) {
        let profile = [
            (0.0, 0.0),
            (0.15, 0.62),
            (0.40, 0.54),
            (0.75, 0.25),
            (1.0, 0.0),
            (0.75, -0.14),
            (0.40, -0.22),
            (0.15, -0.20),
        ];
        let n_pts = profile.len();
        for i in 0..n_pts {
            let (u0, v0) = profile[i];
            let (u1, v1) = profile[(i + 1) % n_pts];
            let r0 = root + Vec3::new(0.0, v0 * root_thick, (u0 - 0.35) * root_chord);
            let r1 = root + Vec3::new(0.0, v1 * root_thick, (u1 - 0.35) * root_chord);
            let t0 = tip + Vec3::new(0.0, v0 * tip_thick, (u0 - 0.35) * tip_chord);
            let t1 = tip + Vec3::new(0.0, v1 * tip_thick, (u1 - 0.35) * tip_chord);
            if tip.x >= root.x {
                self.push_tri(r0, t0, t1, color, rough, metal, mat);
                self.push_tri(r0, t1, r1, color, rough, metal, mat);
            } else {
                self.push_tri(r0, t1, t0, color, rough, metal, mat);
                self.push_tri(r0, r1, t1, color, rough, metal, mat);
            }
        }
    }
}

/// Builds a high-detail Cessna 172 Skyhawk local-space mesh (-Z forward, +Y up, tire bottom at -1.42 m).
pub fn build_c172_mesh() -> MeshBuilder {
    // Detailed smooth-shaded American Airlines-inspired Airbus A320-200 (37.6 m x 35.8 m)
    let mut m = MeshBuilder::new();
    let silver = [0.80, 0.82, 0.85, 1.0];      // Signature AA pearlescent silver-gray
    let belly_gray = [0.64, 0.67, 0.71, 1.0];  // Slightly darker wing-box fairing & belly
    let wing_gray = [0.76, 0.78, 0.81, 1.0];
    let aa_navy = [0.06, 0.14, 0.34, 1.0];
    let aa_blue = [0.10, 0.30, 0.66, 1.0];
    let aa_red = [0.80, 0.12, 0.12, 1.0];
    let white = [0.95, 0.96, 0.98, 1.0];
    let glass = [0.08, 0.14, 0.22, 1.0];
    let steel = [0.68, 0.71, 0.75, 1.0];
    let dark_metal = [0.14, 0.15, 0.18, 1.0];
    let tire = [0.08, 0.08, 0.09, 1.0];

    // 1. Smooth cylindrical fuselage (24 segments) with tapered nose & tailcone (-Z forward)
    // Radome tip
    m.add_tapered_tube(
        Vec3::new(0.0, -0.35, -18.8),
        Vec3::new(0.18, 0.18, 0.0),
        Vec3::new(0.0, -0.18, -17.6),
        Vec3::new(0.95, 0.92, 0.0),
        20, silver, 0.20, 0.32, MaterialId::Painted, true,
    );
    // Forward nose slope up to cockpit brow
    m.add_tapered_tube(
        Vec3::new(0.0, -0.18, -17.6),
        Vec3::new(0.95, 0.92, 0.0),
        Vec3::new(0.0, 0.0, -14.2),
        Vec3::new(1.96, 2.04, 0.0),
        24, silver, 0.20, 0.34, MaterialId::Painted, false,
    );
    // Main constant-section cabin cylinder
    m.add_tapered_tube(
        Vec3::new(0.0, 0.0, -14.2),
        Vec3::new(1.96, 2.04, 0.0),
        Vec3::new(0.0, 0.0, 8.8),
        Vec3::new(1.96, 2.04, 0.0),
        24, silver, 0.20, 0.34, MaterialId::Painted, false,
    );
    // Tapered aft tailcone rising slightly for tailstrike clearance
    m.add_tapered_tube(
        Vec3::new(0.0, 0.0, 8.8),
        Vec3::new(1.96, 2.04, 0.0),
        Vec3::new(0.0, 0.65, 16.5),
        Vec3::new(0.68, 0.78, 0.0),
        20, silver, 0.20, 0.34, MaterialId::Painted, false,
    );
    // APU exhaust tip
    m.add_tapered_tube(
        Vec3::new(0.0, 0.65, 16.5),
        Vec3::new(0.68, 0.78, 0.0),
        Vec3::new(0.0, 0.85, 18.8),
        Vec3::new(0.22, 0.26, 0.0),
        14, dark_metal, 0.38, 0.75, MaterialId::Steel, true,
    );

    // Subtle contoured belly wing-root fairing (tucked cleanly under cylindrical fuselage)
    m.add_tapered_tube(
        Vec3::new(0.0, -1.48, -5.2),
        Vec3::new(1.15, 0.58, 0.0),
        Vec3::new(0.0, -1.42, 3.8),
        Vec3::new(1.45, 0.72, 0.0),
        16, belly_gray, 0.30, 0.24, MaterialId::Painted, true,
    );

    // 2. Signature AA cockpit windshield mask + cabin windows along both sides
    m.add_box_xform(
        Mat4::from_translation(Vec3::new(0.0, 0.78, -15.35)) * Mat4::from_rotation_x(0.42),
        Vec3::new(2.05, 0.52, 0.95),
        glass, 0.06, 0.78, MaterialId::GlassTerminal,
    );
    for side in [-1.0_f32, 1.0_f32] {
        // Side cockpit window
        m.add_box(Vec3::new(side * 1.48, 0.78, -14.5), Vec3::new(0.32, 0.56, 1.65), glass, 0.06, 0.78, MaterialId::GlassTerminal);
        // Cabin passenger window line
        m.add_box(Vec3::new(side * 1.95, 0.42, -2.2), Vec3::new(0.08, 0.38, 22.8), glass, 0.08, 0.70, MaterialId::GlassTerminal);
        // Crisp AA red/blue forward accent stripe
        m.add_box(Vec3::new(side * 1.96, 0.02, -9.2), Vec3::new(0.06, 0.20, 6.2), aa_red, 0.22, 0.26, MaterialId::Painted);
        m.add_box(Vec3::new(side * 1.96, -0.18, -8.5), Vec3::new(0.06, 0.14, 7.6), aa_blue, 0.22, 0.26, MaterialId::Painted);
    }

    // 3. Swept main wings (35.8 m wingspan) with dihedral & curved upward sharklets
    for side in [-1.0_f32, 1.0_f32] {
        // Inner wing root -> mid
        m.add_wing_section(
            Vec3::new(side * 1.6, -1.15, -2.8), 6.4, 0.72,
            Vec3::new(side * 8.6, -0.58, 0.2), 4.2, 0.44,
            wing_gray, 0.26, 0.30, MaterialId::Painted,
        );
        // Outer wing -> tip
        m.add_wing_section(
            Vec3::new(side * 8.6, -0.58, 0.2), 4.2, 0.44,
            Vec3::new(side * 17.6, 0.38, 4.4), 1.75, 0.20,
            wing_gray, 0.26, 0.30, MaterialId::Painted,
        );
        // Wingtip sharklet (AA navy + red trim)
        let wl_xf = Mat4::from_translation(Vec3::new(side * 17.75, 1.48, 4.85))
            * Mat4::from_rotation_z(-side * 0.18)
            * Mat4::from_rotation_x(0.28);
        m.add_box_xform(wl_xf, Vec3::new(0.18, 2.35, 1.45), aa_navy, 0.24, 0.28, MaterialId::Painted);
        m.add_box_xform(
            wl_xf * Mat4::from_translation(Vec3::new(side * 0.02, 0.65, 0.0)),
            Vec3::new(0.20, 0.75, 1.40),
            aa_red, 0.24, 0.26, MaterialId::Painted,
        );

        // 4. Cylindrical CFM56 / LEAP turbofan engine nacelles + pylon + dark intake cone
        let ex = side * 5.8;
        let ey = -2.05;
        // Engine pylon
        m.add_box_xform(
            Mat4::from_translation(Vec3::new(ex, ey + 1.05, -2.5)) * Mat4::from_rotation_x(0.18),
            Vec3::new(0.42, 1.35, 3.8),
            belly_gray, 0.34, 0.38, MaterialId::Steel,
        );
        // Outer silver cowling
        m.add_tapered_tube(
            Vec3::new(ex, ey, -5.25),
            Vec3::new(1.18, 1.18, 0.0),
            Vec3::new(ex, ey, -1.65),
            Vec3::new(1.24, 1.24, 0.0),
            18, silver, 0.22, 0.38, MaterialId::Painted, false,
        );
        // Bright lip intake ring
        m.add_tapered_tube(
            Vec3::new(ex, ey, -5.45),
            Vec3::new(1.06, 1.06, 0.0),
            Vec3::new(ex, ey, -5.18),
            Vec3::new(1.18, 1.18, 0.0),
            18, steel, 0.14, 0.88, MaterialId::Steel, false,
        );
        // Dark fan face interior
        m.add_tapered_tube(
            Vec3::new(ex, ey, -5.15),
            Vec3::new(1.02, 1.02, 0.0),
            Vec3::new(ex, ey, -4.90),
            Vec3::new(1.02, 1.02, 0.0),
            16, dark_metal, 0.45, 0.55, MaterialId::Steel, true,
        );
        // Rear exhaust nozzle cone
        m.add_tapered_tube(
            Vec3::new(ex, ey, -1.65),
            Vec3::new(1.02, 1.02, 0.0),
            Vec3::new(ex, ey, -0.35),
            Vec3::new(0.56, 0.56, 0.0),
            16, dark_metal, 0.34, 0.78, MaterialId::Steel, true,
        );

        // 5. Swept horizontal stabilizers
        m.add_wing_section(
            Vec3::new(side * 0.8, 0.65, 13.8), 3.4, 0.32,
            Vec3::new(side * 6.2, 1.05, 16.4), 1.35, 0.14,
            wing_gray, 0.26, 0.30, MaterialId::Painted,
        );

        // Nav lights on wingtips (red port, green starboard)
        let nav_col = if side < 0.0 { [1.0, 0.14, 0.08, 1.0] } else { [0.12, 1.0, 0.34, 1.0] };
        m.add_box(Vec3::new(side * 17.8, 0.42, 4.1), Vec3::new(0.32, 0.22, 0.42), nav_col, 0.10, 0.05, MaterialId::Emissive);
    }

    // 6. Signature American Airlines swept Flag Tail (positive X rotation sweeps AFT!)
    let fin_xf = Mat4::from_translation(Vec3::new(0.0, 4.15, 14.9)) * Mat4::from_rotation_x(0.48);
    m.add_box_xform(fin_xf, Vec3::new(0.32, 6.4, 4.4), aa_navy, 0.22, 0.28, MaterialId::Painted);
    // Bold red, white, blue flag bands wrapping cleanly flush over the swept vertical fin
    m.add_box_xform(
        fin_xf * Mat4::from_translation(Vec3::new(0.0, 1.25, 0.15)),
        Vec3::new(0.35, 1.15, 4.15),
        aa_red, 0.22, 0.26, MaterialId::Painted,
    );
    m.add_box_xform(
        fin_xf * Mat4::from_translation(Vec3::new(0.0, 0.10, 0.08)),
        Vec3::new(0.35, 0.78, 4.25),
        white, 0.22, 0.24, MaterialId::Painted,
    );
    m.add_box_xform(
        fin_xf * Mat4::from_translation(Vec3::new(0.0, -1.05, 0.0)),
        Vec3::new(0.35, 1.05, 4.30),
        aa_blue, 0.22, 0.26, MaterialId::Painted,
    );

    // Bright white tail strobe/nav light
    m.add_box(Vec3::new(0.0, 0.92, 18.8), Vec3::new(0.28, 0.28, 0.28), [1.0, 0.98, 0.92, 1.0], 0.1, 0.0, MaterialId::Emissive);

    // 7. Tricycle landing gear (tires touch y = -3.45 m -> gear_height_m = 3.45)
    // Nose gear
    m.add_tapered_tube(
        Vec3::new(0.0, -1.55, -13.0),
        Vec3::new(0.16, 0.16, 0.0),
        Vec3::new(0.0, -3.02, -13.0),
        Vec3::new(0.13, 0.13, 0.0),
        10, steel, 0.32, 0.72, MaterialId::Steel, true,
    );
    for side in [-1.0_f32, 1.0_f32] {
        m.add_tapered_tube(
            Vec3::new(side * 0.22 - 0.12, -3.02, -13.0),
            Vec3::new(0.43, 0.43, 0.0),
            Vec3::new(side * 0.22 + 0.12, -3.02, -13.0),
            Vec3::new(0.43, 0.43, 0.0),
            12, tire, 0.88, 0.0, MaterialId::Rubber, true,
        );
    }
    // Dual main gear bogies
    for side in [-1.0_f32, 1.0_f32] {
        let gx = side * 3.85;
        m.add_tapered_tube(
            Vec3::new(gx, -1.15, 1.35),
            Vec3::new(0.22, 0.22, 0.0),
            Vec3::new(gx, -2.90, 1.35),
            Vec3::new(0.18, 0.18, 0.0),
            10, steel, 0.32, 0.72, MaterialId::Steel, true,
        );
        for woff in [-0.36_f32, 0.36_f32] {
            m.add_tapered_tube(
                Vec3::new(gx + woff - 0.16, -2.90, 1.35),
                Vec3::new(0.55, 0.55, 0.0),
                Vec3::new(gx + woff + 0.16, -2.90, 1.35),
                Vec3::new(0.55, 0.55, 0.0),
                12, tire, 0.88, 0.0, MaterialId::Rubber, true,
            );
        }
    }

    m
}

/// Builds the 5 Hero Sculpted KLGA landmark buildings + modular jetways, rooftop HVAC/skylights,
/// open-deck louvered parking garage, and barrel-roofed West Hangars.
pub fn build_klga_landmarks_mesh() -> MeshBuilder {
    let mut m = MeshBuilder::new();
    let concrete = [0.74, 0.74, 0.72, 1.0];
    let dark_concrete = [0.22, 0.24, 0.26, 1.0];
    let steel = [0.80, 0.82, 0.85, 1.0];
    let dark_steel = [0.26, 0.29, 0.33, 1.0];
    let glass = [0.46, 0.64, 0.78, 1.0];
    let limestone = [0.84, 0.79, 0.70, 1.0];

    // 1. === KLGA CENTRAL ATC TOWER ===
    let tx = -9.2;
    let tz = 347.2;
    // Tapered cylindrical concrete shaft + structural ribs
    m.add_vertical_cylinder(Vec3::new(tx, 30.0, tz), 7.6, 4.6, 60.0, 18, concrete, 0.74, 0.08, MaterialId::Concrete);
    m.add_vertical_cylinder(Vec3::new(tx, 3.0, tz), 9.6, 7.6, 6.0, 18, dark_steel, 0.52, 0.45, MaterialId::Steel);
    // Flared equipment collar
    m.add_vertical_cylinder(Vec3::new(tx, 59.5, tz), 5.4, 8.8, 4.8, 14, dark_steel, 0.48, 0.48, MaterialId::Steel);
    // Canted 10-sided green-tinted cab glass
    m.add_vertical_cylinder(Vec3::new(tx, 66.2, tz), 8.2, 10.2, 8.8, 10, [0.20, 0.46, 0.48, 1.0], 0.10, 0.76, MaterialId::GlassTerminal);
    // Cantilevered roof overhang + radome + radar pedestal
    m.add_vertical_cylinder(Vec3::new(tx, 71.2, tz), 11.4, 10.4, 1.8, 12, steel, 0.38, 0.58, MaterialId::Steel);
    m.add_vertical_cylinder(Vec3::new(tx, 73.2, tz), 2.8, 1.8, 2.4, 12, [0.92, 0.92, 0.90, 1.0], 0.42, 0.22, MaterialId::Painted);

    // Helper: sculpted terminal wing with curtain glass, dark slate roof membrane,
    // crisp brushed-steel parapet overhang, and rooftop HVAC/skylight penthouses!
    let add_wing = |m: &mut MeshBuilder, cx: f32, cz: f32, len: f32, width: f32, height: f32, yaw_deg: f32, add_hvac: bool| {
        let slate = [0.28, 0.30, 0.34, 1.0];
        let xf = Mat4::from_translation(Vec3::new(cx, height * 0.5, cz))
            * Mat4::from_rotation_y(yaw_deg.to_radians());
        // Curtain glass volume
        m.add_box_xform(xf, Vec3::new(width, height, len), glass, 0.12, 0.65, MaterialId::GlassTerminal);
        // Dark membrane flat roof (high contrast vs. pale apron from overhead!)
        m.add_box_xform(xf * Mat4::from_translation(Vec3::new(0.0, height * 0.5 + 0.35, 0.0)), Vec3::new(width + 1.2, 0.7, len + 1.2), slate, 0.78, 0.12, MaterialId::Concrete);
        // Crisp steel cantilevered parapet overhang rim
        m.add_box_xform(xf * Mat4::from_translation(Vec3::new(0.0, height * 0.5 + 0.9, 0.0)), Vec3::new(width + 4.8, 0.65, len + 4.8), steel, 0.34, 0.62, MaterialId::Steel);
        if add_hvac {
            let units = ((len / 48.0).floor() as i32).clamp(2, 5);
            for i in 0..units {
                let t = (i as f32 / (units - 1) as f32 - 0.5) * (len - 26.0);
                m.add_box_xform(
                    xf * Mat4::from_translation(Vec3::new(0.0, height * 0.5 + 2.0, t)),
                    Vec3::new(width * 0.42, 1.8, 12.0),
                    [0.48, 0.50, 0.54, 1.0],
                    0.62,
                    0.35,
                    MaterialId::Steel,
                );
            }
        }
    };

    // 2. === TERMINAL B: Exact swept crescent Headhouse + Boomerang West & Y East Concourses ===
    add_wing(&mut m, 144.1, 395.8, 149.7, 46.0, 24.0, 75.9, true);   // Headhouse West
    add_wing(&mut m, 313.5, 471.7, 255.4, 46.0, 24.0, 60.0, true);   // Headhouse East
    add_wing(&mut m, 66.8, 149.8, 146.1, 30.0, 19.0, 78.0, true);    // West Concourse Arm A
    add_wing(&mut m, 163.7, 131.6, 110.2, 30.0, 19.0, 127.3, true);  // West Concourse Arm B (boomerang!)
    add_wing(&mut m, 394.2, 250.0, 114.2, 30.0, 19.0, 148.3, true);  // East Concourse Stem
    add_wing(&mut m, 444.9, 347.2, 206.9, 30.0, 19.0, 40.3, true);   // East Concourse Long Wing

    // Open-deck Parking Garage (stacked horizontal concrete louver bands + dark interior shadow!)
    let pg_xf = Mat4::from_translation(Vec3::new(-101.4, 0.0, 456.5)) * Mat4::from_rotation_y(16.0_f32.to_radians());
    m.add_box_xform(pg_xf * Mat4::from_translation(Vec3::new(0.0, 11.0, 0.0)), Vec3::new(146.0, 21.6, 100.0), dark_concrete, 0.90, 0.05, MaterialId::Concrete);
    for level in 0..6 {
        let y = 1.8 + level as f32 * 3.6;
        m.add_box_xform(pg_xf * Mat4::from_translation(Vec3::new(0.0, y, 0.0)), Vec3::new(152.0, 1.15, 106.0), concrete, 0.78, 0.08, MaterialId::Concrete);
    }
    for (sx, sz) in [(-72.0_f32, -48.0_f32), (72.0, -48.0), (-72.0, 48.0), (72.0, 48.0)] {
        m.add_box_xform(pg_xf * Mat4::from_translation(Vec3::new(sx, 12.2, sz)), Vec3::new(10.0, 24.4, 10.0), steel, 0.50, 0.40, MaterialId::Concrete);
    }

    // Modular jetway bellows + rotunda cabs along Terminal B West & East concourses
    for (cx, cz, len, yaw_deg, gates) in [
        (66.8_f32, 149.8_f32, 146.1_f32, 78.0_f32, 4usize),
        (444.9_f32, 347.2_f32, 206.9_f32, 40.3_f32, 5usize),
    ] {
        let c_xf = Mat4::from_translation(Vec3::new(cx, 9.5, cz)) * Mat4::from_rotation_y(yaw_deg.to_radians());
        for g in 0..gates {
            let t = (g as f32 / (gates - 1) as f32 - 0.5) * (len - 28.0);
            let jbase = c_xf * Mat4::from_translation(Vec3::new(-16.0, -4.6, t));
            m.add_vertical_cylinder(jbase.transform_point3(Vec3::ZERO), 2.3, 2.3, 3.6, 10, steel, 0.42, 0.50, MaterialId::Steel);
            m.add_box_xform(c_xf * Mat4::from_translation(Vec3::new(-27.0, -4.6, t)), Vec3::new(22.0, 3.0, 3.2), steel, 0.48, 0.38, MaterialId::Steel);
            m.add_box_xform(c_xf * Mat4::from_translation(Vec3::new(-37.0, -7.2, t)), Vec3::new(1.2, 4.2, 1.2), dark_steel, 0.55, 0.55, MaterialId::Steel);
        }
    }

    // Both Iconic Arched Glass Pedestrian Skybridges spanning active taxiways!
    for (p0, p1) in [
        (Vec3::new(87.6, 0.0, 335.1), Vec3::new(117.6, 0.0, 177.2)),
        (Vec3::new(285.8, 0.0, 420.1), Vec3::new(368.8, 0.0, 274.3)),
    ] {
        let mid = (p0 + p1) * 0.5;
        let d = p1 - p0;
        let len = d.length();
        let angle = d.x.atan2(d.z);
        let base_xf = Mat4::from_translation(Vec3::new(mid.x, 18.4, mid.z)) * Mat4::from_rotation_y(angle);
        m.add_box_xform(base_xf, Vec3::new(14.5, 5.2, len), glass, 0.14, 0.62, MaterialId::GlassTerminal);
        let deck_xf = Mat4::from_translation(Vec3::new(mid.x, 15.6, mid.z)) * Mat4::from_rotation_y(angle);
        m.add_box_xform(deck_xf, Vec3::new(15.6, 0.9, len + 2.0), concrete, 0.72, 0.10, MaterialId::Concrete);
        let strip_xf = Mat4::from_translation(Vec3::new(mid.x, 16.3, mid.z)) * Mat4::from_rotation_y(angle);
        m.add_box_xform(strip_xf, Vec3::new(3.0, 0.35, len - 4.0), [1.0, 0.88, 0.66, 1.0], 0.25, 0.0, MaterialId::Emissive);
        let rib_count = 8;
        for i in 0..rib_count {
            let t = i as f32 / (rib_count - 1) as f32;
            let rp = p0.lerp(p1, t);
            let arch_h = (t * std::f32::consts::PI).sin() * 2.4;
            let rib_h = 0.8 + arch_h;
            let rib_xf = Mat4::from_translation(Vec3::new(rp.x, 21.0 + rib_h * 0.5, rp.z)) * Mat4::from_rotation_y(angle);
            m.add_box_xform(rib_xf, Vec3::new(16.4, rib_h, 1.8), steel, 0.36, 0.62, MaterialId::Steel);
            for side in [-1.0_f32, 1.0_f32] {
                let m_xf = Mat4::from_translation(Vec3::new(rp.x, 18.4, rp.z))
                    * Mat4::from_rotation_y(angle)
                    * Mat4::from_translation(Vec3::new(side * 7.6, 0.0, 0.0));
                m.add_box_xform(m_xf, Vec3::new(0.7, 5.6, 0.9), dark_steel, 0.42, 0.60, MaterialId::Steel);
            }
        }
        for pier in [p0, p1] {
            m.add_vertical_cylinder(Vec3::new(pier.x, 7.8, pier.z), 3.6, 2.8, 15.6, 12, concrete, 0.74, 0.10, MaterialId::Concrete);
        }
    }

    // 3. === TERMINAL C (Full Multi-Finger Delta Hub: Headhouse + Piers E, F, G!) ===
    add_wing(&mut m, 897.8, 669.1, 405.2, 46.0, 23.0, 63.3, true);  // Headhouse spine
    add_wing(&mut m, 719.2, 404.9, 137.2, 28.0, 19.0, 119.1, true); // Pier E North
    add_wing(&mut m, 748.0, 505.1, 158.5, 28.0, 19.0, 23.1, true);  // Pier E South
    add_wing(&mut m, 887.4, 514.2, 178.2, 28.0, 19.0, 44.3, true);  // Pier F
    add_wing(&mut m, 1082.2, 623.5, 211.7, 28.0, 19.0, 57.0, true); // Pier G

    // 4. === TERMINAL A (Historic Art Deco Marine Air Terminal) ===
    m.add_vertical_cylinder(Vec3::new(-792.9, 10.0, 158.9), 29.0, 28.0, 12.0, 24, limestone, 0.72, 0.05, MaterialId::TerminalFacade);
    m.add_vertical_cylinder(Vec3::new(-792.9, 17.5, 158.9), 24.0, 24.0, 3.4, 24, glass, 0.16, 0.55, MaterialId::GlassTerminal);
    m.add_vertical_cylinder(Vec3::new(-792.9, 21.0, 158.9), 25.0, 18.0, 4.0, 24, limestone, 0.68, 0.08, MaterialId::Concrete);
    m.add_vertical_cylinder(Vec3::new(-792.9, 24.2, 158.9), 16.0, 6.0, 3.2, 24, [0.72, 0.70, 0.66, 1.0], 0.56, 0.22, MaterialId::Steel);

    // 5. === WEST HANGARS: Barrel/gable corrugated roofs + dark recessed hangar bay doors ===
    for (hx, hz, yaw_deg) in [(-297.3_f32, 347.2_f32, 34.0_f32), (-365.0_f32, 425.0_f32, 34.0_f32)] {
        let h_xf = Mat4::from_translation(Vec3::new(hx, 0.0, hz)) * Mat4::from_rotation_y(yaw_deg.to_radians());
        // Main hangar shell
        m.add_box_xform(h_xf * Mat4::from_translation(Vec3::new(0.0, 7.8, 0.0)), Vec3::new(108.0, 15.6, 44.0), [0.72, 0.74, 0.76, 1.0], 0.58, 0.36, MaterialId::Concrete);
        // Dark recessed hangar bay door panel facing apron
        m.add_box_xform(h_xf * Mat4::from_translation(Vec3::new(0.0, 6.0, -22.2)), Vec3::new(92.0, 11.4, 0.8), [0.12, 0.14, 0.16, 1.0], 0.65, 0.45, MaterialId::Steel);
        // Sculpted curved barrel-arch roof segments
        for r in -2..=2 {
            let off_z = r as f32 * 8.4;
            let arch = (1.0 - (r as f32 / 2.6).powi(2)).max(0.0) * 3.8;
            m.add_box_xform(h_xf * Mat4::from_translation(Vec3::new(0.0, 16.0 + arch * 0.5, off_z)), Vec3::new(112.0, 1.4 + arch, 9.2), steel, 0.46, 0.50, MaterialId::Steel);
        }
    }

    // Add real extruded NYC Open Data Building Footprints (Queens, Rikers Island, commercial/industrial)!
    crate::extrude::append_nyc_footprints(&mut m, crate::nyc_footprints::NYC_FOOTPRINTS);

    // Add crisp vector taxiway ribbons, concrete apron pads, yellow centerlines & hold-short bars!
    crate::taxiways::append_klga_taxiways_and_aprons(&mut m);

    // Add parked airliners snapped to real X-Plane Gateway `KLGA_apt.dat` gates + lighted taxiway signs!
    crate::airliners::append_parked_airliners_and_signs(&mut m);

    // Add 3D roads, elevated Terminal B departure viaduct, and arched Rikers Island Bridge over the bay!
    crate::roads::append_klga_roads(&mut m);

    // Add high-mast floodlight towers, blast fences, gate GPU/belt loaders/cones & rooftop HVAC!
    crate::ramp_dressing::append_klga_ramp_dressing(&mut m);

    m
}
