//! Lightweight pure-Rust glTF 2.0 binary (`.glb`) loader with zero filesystem/network deps,
//! compatible with both native (`sim-snapshot`) and WebAssembly (`sim-web`).
//!
//! Converts any glTF 2.0 `.glb` mesh into `MeshBuilder` (`MeshVertex` format), automatically
//! normalizing scale to `target_length_m` and centering horizontally with optional `yaw_fix_rad`
//! so dropped-in CC0/CC-BY airliner models (A320, B737, E175, C172) align to `-Z` forward.

use glam::{Mat4, Vec3};
use gltf::Gltf;
use sim_airport::MaterialId;

use crate::meshes::MeshBuilder;

/// Loads a glTF 2.0 binary `.glb` buffer into a normalized `MeshBuilder`.
///
/// - `target_length_m`: desired horizontal nose-to-tail span (e.g. `37.6` for an A320).
/// - `yaw_fix_rad`: rotation around `+Y` to align the model's forward axis with `-Z`.
pub fn load_glb_into_mesh(
    bytes: &[u8],
    target_length_m: f32,
    yaw_fix_rad: f32,
) -> Result<MeshBuilder, String> {
    let gltf = Gltf::from_slice(bytes).map_err(|e| format!("GLB parse error: {e}"))?;
    let blob = gltf
        .blob
        .as_deref()
        .ok_or_else(|| "GLB file has no embedded binary buffer chunk".to_string())?;

    let mut raw_positions: Vec<Vec3> = Vec::new();
    let mut raw_normals: Vec<Vec3> = Vec::new();
    let mut raw_colors: Vec<[f32; 4]> = Vec::new();
    let mut raw_props: Vec<(f32, f32, MaterialId)> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let rot = Mat4::from_rotation_y(yaw_fix_rad);

    // Traverse scene nodes (or all meshes if scene is empty)
    let mut nodes_to_visit: Vec<(gltf::Node<'_>, Mat4)> = Vec::new();
    if let Some(scene) = gltf.default_scene().or_else(|| gltf.scenes().next()) {
        for node in scene.nodes() {
            nodes_to_visit.push((node, Mat4::IDENTITY));
        }
    }

    while let Some((node, parent_xf)) = nodes_to_visit.pop() {
        let local_xf = Mat4::from_cols_array_2d(&node.transform().matrix());
        let world_xf = parent_xf * local_xf;

        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                if prim.mode() != gltf::mesh::Mode::Triangles {
                    continue;
                }
                let reader = prim.reader(|_buf| Some(blob));
                let Some(pos_iter) = reader.read_positions() else {
                    continue;
                };

                let mat = prim.material();
                let pbr = mat.pbr_metallic_roughness();
                let base_color = pbr.base_color_factor();
                let rough = pbr.roughness_factor().clamp(0.05, 0.98);
                let metal = pbr.metallic_factor().clamp(0.0, 1.0);
                let mat_id = if rough < 0.22 && metal < 0.5 && base_color[0] < 0.35 {
                    MaterialId::GlassTerminal
                } else if metal > 0.6 {
                    MaterialId::Steel
                } else {
                    MaterialId::Painted
                };

                let base_vert = raw_positions.len() as u32;
                let prim_positions: Vec<Vec3> = pos_iter
                    .map(|p| rot.transform_point3(world_xf.transform_point3(Vec3::from_array(p))))
                    .collect();

                let prim_normals: Vec<Vec3> = if let Some(n_iter) = reader.read_normals() {
                    n_iter
                        .map(|n| {
                            rot.transform_vector3(world_xf.transform_vector3(Vec3::from_array(n)))
                                .normalize_or_zero()
                        })
                        .collect()
                } else {
                    vec![Vec3::ZERO; prim_positions.len()]
                };

                let prim_colors: Vec<[f32; 4]> = if let Some(c_iter) = reader.read_colors(0) {
                    c_iter
                        .into_rgba_f32()
                        .map(|c| {
                            [
                                c[0] * base_color[0],
                                c[1] * base_color[1],
                                c[2] * base_color[2],
                                c[3] * base_color[3],
                            ]
                        })
                        .collect()
                } else {
                    vec![base_color; prim_positions.len()]
                };

                let vcount = prim_positions.len();
                raw_positions.extend(prim_positions);
                raw_normals.extend(prim_normals);
                raw_colors.extend(prim_colors);
                raw_props.extend(std::iter::repeat_n((rough, metal, mat_id), vcount));

                if let Some(idx_iter) = reader.read_indices() {
                    for i in idx_iter.into_u32() {
                        indices.push(base_vert + i);
                    }
                } else {
                    for i in 0..vcount as u32 {
                        indices.push(base_vert + i);
                    }
                }
            }
        }

        for child in node.children() {
            nodes_to_visit.push((child, world_xf));
        }
    }

    if raw_positions.is_empty() || indices.len() < 3 {
        return Err("GLB contained no renderable triangle geometry".to_string());
    }

    // Compute bounds to center horizontally and scale cleanly to `target_length_m`
    let mut min_p = Vec3::splat(f32::INFINITY);
    let mut max_p = Vec3::splat(f32::NEG_INFINITY);
    for &p in &raw_positions {
        min_p = min_p.min(p);
        max_p = max_p.max(p);
    }
    let size = max_p - min_p;
    let center = (min_p + max_p) * 0.5;
    let max_horiz = size.x.max(size.z).max(1e-3);
    let scale = if target_length_m > 0.0 {
        target_length_m / max_horiz
    } else {
        1.0
    };

    let mut m = MeshBuilder::new();
    for tri in indices.chunks_exact(3) {
        let (ia, ib, ic) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if ia >= raw_positions.len() || ib >= raw_positions.len() || ic >= raw_positions.len() {
            continue;
        }
        let a = (raw_positions[ia] - center) * scale;
        let b = (raw_positions[ib] - center) * scale;
        let c = (raw_positions[ic] - center) * scale;

        let face_n = (b - a).cross(c - a).normalize_or_zero();
        let na = if raw_normals[ia].length_squared() > 0.01 { raw_normals[ia] } else { face_n };
        let nb = if raw_normals[ib].length_squared() > 0.01 { raw_normals[ib] } else { face_n };
        let nc = if raw_normals[ic].length_squared() > 0.01 { raw_normals[ic] } else { face_n };
        let (rough, metal, mat_id) = raw_props[ia];
        m.push_tri_normals(a, b, c, na, nb, nc, raw_colors[ia], rough, metal, mat_id);
    }

    Ok(m)
}
