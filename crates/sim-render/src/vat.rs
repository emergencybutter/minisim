//! Smooth 24-frame Vertex Animation Texture (VAT) skinned humanoid system for ramp crew & pedestrians.
//!
//! Includes boots, tapered legs, belt/pelvis, torso with high-vis reflective vest stripes,
//! neck + head + safety hard hat + hearing-protection earmuffs, and arms + gloves.
//! Width is padded to a multiple of 16 texels so `bytes_per_row` (width * 16) is always 256-byte aligned.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

pub const VAT_CLIPS: usize = 3;
pub const VAT_FRAMES_PER_CLIP: usize = 24;
pub const VAT_TOTAL_ROWS: usize = VAT_CLIPS * VAT_FRAMES_PER_CLIP;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct VatVertex {
    pub uv_index: u32,
    pub color: [f32; 4],
    pub part_kind: u32, // 0 = base clothing, 1 = high-vis vest (tinted by instance), 2 = skin, 3 = reflective stripe
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct VatInstance {
    pub rel_pos: [f32; 3],
    pub yaw_rad: f32,
    pub vest_color: [f32; 4],
    pub anim_params: [f32; 4], // x = clip_idx, y = phase [0..1], z = scale, w = unused
}

struct BonePart {
    bone_id: u32, // 0=pelvis, 1=torso, 2=head, 3=l_arm, 4=r_arm, 5=l_leg, 6=r_leg
    local_center: Vec3,
    size: Vec3,
    color: [f32; 4],
    part_kind: u32,
}

pub struct VatAsset {
    pub vertices: Vec<VatVertex>,
    pub indices: Vec<u32>,
    pub vat_data: Vec<[f32; 4]>,
    pub tex_width: u32,
    pub tex_height: u32,
}

/// Generates a detailed articulated ramp crew / pedestrian mesh + baked 3-clip x 24-frame VAT texture.
pub fn build_vat_humanoid() -> VatAsset {
    let silver = [0.90, 0.93, 0.96, 1.0];
    let dark_pant = [0.13, 0.16, 0.21, 1.0];
    let boot_col = [0.08, 0.08, 0.09, 1.0];
    let helmet_col = [0.96, 0.96, 0.92, 1.0];
    let muff_col = [0.18, 0.18, 0.20, 1.0];

    let parts = [
        // Pelvis / utility belt
        BonePart { bone_id: 0, local_center: Vec3::new(0.0, 0.87, 0.0), size: Vec3::new(0.38, 0.14, 0.22), color: boot_col, part_kind: 0 },
        // Torso (high-vis vest tinted per instance)
        BonePart { bone_id: 1, local_center: Vec3::new(0.0, 1.17, 0.0), size: Vec3::new(0.42, 0.50, 0.23), color: [0.85, 0.96, 0.16, 1.0], part_kind: 1 },
        // High-vis reflective silver vest bands
        BonePart { bone_id: 1, local_center: Vec3::new(0.0, 1.06, 0.0), size: Vec3::new(0.44, 0.055, 0.245), color: silver, part_kind: 3 },
        BonePart { bone_id: 1, local_center: Vec3::new(0.0, 1.24, 0.0), size: Vec3::new(0.44, 0.055, 0.245), color: silver, part_kind: 3 },
        // Neck + head + safety helmet + hearing-protection earmuffs
        BonePart { bone_id: 2, local_center: Vec3::new(0.0, 1.46, 0.0), size: Vec3::new(0.12, 0.10, 0.12), color: [0.82, 0.66, 0.54, 1.0], part_kind: 2 },
        BonePart { bone_id: 2, local_center: Vec3::new(0.0, 1.60, 0.0), size: Vec3::new(0.22, 0.23, 0.22), color: [0.84, 0.68, 0.56, 1.0], part_kind: 2 },
        BonePart { bone_id: 2, local_center: Vec3::new(0.0, 1.72, 0.0), size: Vec3::new(0.27, 0.09, 0.29), color: helmet_col, part_kind: 0 },
        BonePart { bone_id: 2, local_center: Vec3::new(-0.13, 1.60, 0.0), size: Vec3::new(0.05, 0.09, 0.08), color: muff_col, part_kind: 0 },
        BonePart { bone_id: 2, local_center: Vec3::new(0.13, 1.60, 0.0), size: Vec3::new(0.05, 0.09, 0.08), color: muff_col, part_kind: 0 },
        // Left & right arms + gloves
        BonePart { bone_id: 3, local_center: Vec3::new(-0.29, 1.15, 0.0), size: Vec3::new(0.12, 0.44, 0.12), color: [0.18, 0.22, 0.28, 1.0], part_kind: 0 },
        BonePart { bone_id: 3, local_center: Vec3::new(-0.29, 0.90, 0.0), size: Vec3::new(0.10, 0.11, 0.10), color: [0.84, 0.68, 0.56, 1.0], part_kind: 2 },
        BonePart { bone_id: 4, local_center: Vec3::new(0.29, 1.15, 0.0), size: Vec3::new(0.12, 0.44, 0.12), color: [0.18, 0.22, 0.28, 1.0], part_kind: 0 },
        BonePart { bone_id: 4, local_center: Vec3::new(0.29, 0.90, 0.0), size: Vec3::new(0.10, 0.11, 0.10), color: [0.84, 0.68, 0.56, 1.0], part_kind: 2 },
        // Left & right legs + work boots
        BonePart { bone_id: 5, local_center: Vec3::new(-0.11, 0.46, 0.0), size: Vec3::new(0.14, 0.72, 0.16), color: dark_pant, part_kind: 0 },
        BonePart { bone_id: 5, local_center: Vec3::new(-0.11, 0.06, -0.04), size: Vec3::new(0.14, 0.12, 0.24), color: boot_col, part_kind: 0 },
        BonePart { bone_id: 6, local_center: Vec3::new(0.11, 0.46, 0.0), size: Vec3::new(0.14, 0.72, 0.16), color: dark_pant, part_kind: 0 },
        BonePart { bone_id: 6, local_center: Vec3::new(0.11, 0.06, -0.04), size: Vec3::new(0.14, 0.12, 0.24), color: boot_col, part_kind: 0 },
    ];

    let mut base_positions: Vec<(Vec3, u32)> = Vec::new();
    let mut vertices: Vec<VatVertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for p in &parts {
        let h = p.size * 0.5;
        let corners = [
            Vec3::new(-h.x, -h.y, h.z), Vec3::new(h.x, -h.y, h.z), Vec3::new(h.x, h.y, h.z), Vec3::new(-h.x, h.y, h.z),
            Vec3::new(h.x, -h.y, -h.z), Vec3::new(-h.x, -h.y, -h.z), Vec3::new(-h.x, h.y, -h.z), Vec3::new(h.x, h.y, -h.z),
        ];
        let base_idx = vertices.len() as u32;
        for c in corners {
            let idx = vertices.len() as u32;
            base_positions.push((p.local_center + c, p.bone_id));
            vertices.push(VatVertex {
                uv_index: idx,
                color: p.color,
                part_kind: p.part_kind,
            });
        }
        let quad_faces: [[u32; 4]; 6] = [
            [0, 1, 2, 3], [4, 5, 6, 7], [1, 4, 7, 2],
            [5, 0, 3, 6], [3, 2, 7, 6], [5, 4, 1, 0],
        ];
        for f in quad_faces {
            indices.extend_from_slice(&[
                base_idx + f[0], base_idx + f[1], base_idx + f[2],
                base_idx + f[0], base_idx + f[2], base_idx + f[3],
            ]);
        }
    }

    // Pad width up to a multiple of 16 texels so `bytes_per_row` (width * 16) is always 256-byte aligned.
    let raw_width = vertices.len() as u32;
    let tex_width = ((raw_width + 15) / 16) * 16;
    let tex_height = VAT_TOTAL_ROWS as u32;
    let mut vat_data = vec![[0.0_f32; 4]; (tex_width * tex_height) as usize];

    for clip in 0..VAT_CLIPS {
        for frame in 0..VAT_FRAMES_PER_CLIP {
            let t = frame as f32 / VAT_FRAMES_PER_CLIP as f32;
            let phase = t * std::f32::consts::TAU;
            let row = (clip * VAT_FRAMES_PER_CLIP + frame) as u32;

            for (v_idx, &(pos, bone)) in base_positions.iter().enumerate() {
                let xform = bone_transform(clip, bone, phase);
                let animated = xform.transform_point3(pos);
                vat_data[(row * tex_width + v_idx as u32) as usize] = [
                    animated.x,
                    animated.y,
                    animated.z,
                    1.0,
                ];
            }
        }
    }

    VatAsset {
        vertices,
        indices,
        vat_data,
        tex_width,
        tex_height,
    }
}

fn bone_transform(clip: usize, bone: u32, phase: f32) -> Mat4 {
    let s = phase.sin();
    let bob = s.abs() * 0.045;
    match clip {
        // Clip 0: Smooth walk cycle
        0 => match bone {
            0 => Mat4::from_translation(Vec3::new(0.0, bob * 0.65, 0.0)),
            1 => Mat4::from_translation(Vec3::new(0.0, bob, 0.0)) * Mat4::from_rotation_y(s * 0.08),
            2 => Mat4::from_translation(Vec3::new(0.0, bob * 1.1, 0.0)),
            3 => rotate_around(Vec3::new(-0.29, 1.37, 0.0), Mat4::from_rotation_x(s * 0.56)),
            4 => rotate_around(Vec3::new(0.29, 1.37, 0.0), Mat4::from_rotation_x(-s * 0.56)),
            5 => rotate_around(Vec3::new(-0.11, 0.84, 0.0), Mat4::from_rotation_x(-s * 0.64)),
            6 => rotate_around(Vec3::new(0.11, 0.84, 0.0), Mat4::from_rotation_x(s * 0.64)),
            _ => Mat4::IDENTITY,
        },
        // Clip 1: Marshalling overhead wave signal!
        1 => match bone {
            1 => Mat4::from_translation(Vec3::new(0.0, s.abs() * 0.028, 0.0)),
            2 => Mat4::from_rotation_x(-0.10 + s * 0.05),
            3 => rotate_around(
                Vec3::new(-0.29, 1.37, 0.0),
                Mat4::from_rotation_z(-2.35 + s * 0.52),
            ),
            4 => rotate_around(
                Vec3::new(0.29, 1.37, 0.0),
                Mat4::from_rotation_z(2.35 - s * 0.52),
            ),
            _ => Mat4::IDENTITY,
        },
        // Clip 2: Idle / subtle breathing & look around
        _ => match bone {
            1 => Mat4::from_translation(Vec3::new(0.0, s * 0.015, 0.0)),
            2 => Mat4::from_rotation_y(s * 0.22),
            _ => Mat4::IDENTITY,
        },
    }
}

fn rotate_around(pivot: Vec3, rot: Mat4) -> Mat4 {
    Mat4::from_translation(pivot) * rot * Mat4::from_translation(-pivot)
}
