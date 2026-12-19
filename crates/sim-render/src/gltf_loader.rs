//! Lightweight pure-Rust glTF 2.0 binary (`.glb`) loader with zero filesystem/network deps,
//! compatible with both native (`sim-snapshot`) and WebAssembly (`sim-web`).
//!
//! Supports both vertex/factor-colored meshes (`load_glb_into_mesh`) and UV-textured PBR meshes
//! (`load_glb_textured`) with embedded JPEG/PNG base color textures (e.g. `amvlab/aircraft-models`).

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use gltf::Gltf;
use sim_airport::MaterialId;

use crate::meshes::MeshBuilder;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct TexMeshVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

pub struct TexturedMesh {
    pub verts: Vec<TexMeshVertex>,
    pub indices: Vec<u32>,
    pub image_bytes: Option<Vec<u8>>,
    pub roughness: f32,
    pub metallic: f32,
    pub min_y: f32,
}

/// Loads a glTF 2.0 binary `.glb` buffer preserving `TEXCOORD_0` UVs and embedded base color image bytes.
pub fn load_glb_textured(
    bytes: &[u8],
    target_length_m: f32,
    yaw_fix_rad: f32,
) -> Result<TexturedMesh, String> {
    let gltf = Gltf::from_slice(bytes).map_err(|e| format!("GLB parse error: {e}"))?;
    let blob = gltf
        .blob
        .as_deref()
        .ok_or_else(|| "GLB file has no embedded binary buffer chunk".to_string())?;

    let mut raw_positions: Vec<Vec3> = Vec::new();
    let mut raw_normals: Vec<Vec3> = Vec::new();
    let mut raw_uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut image_bytes: Option<Vec<u8>> = None;
    let mut roughness = 0.22_f32;
    let mut metallic = 0.32_f32;

    let rot = Mat4::from_rotation_y(yaw_fix_rad);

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
                roughness = pbr.roughness_factor().clamp(0.08, 0.95);
                metallic = pbr.metallic_factor().clamp(0.0, 0.95);
                if image_bytes.is_none()
                    && let Some(info) = pbr.base_color_texture()
                    && let gltf::image::Source::View { view, .. } = info.texture().source().source()
                {
                    let start = view.offset();
                    let end = start + view.length();
                    if end <= blob.len() {
                        image_bytes = Some(blob[start..end].to_vec());
                    }
                }

                let base_vert = raw_positions.len() as u32;
                let prim_pos: Vec<Vec3> = pos_iter
                    .map(|p| rot.transform_point3(world_xf.transform_point3(Vec3::from_array(p))))
                    .collect();
                let prim_norm: Vec<Vec3> = if let Some(n_iter) = reader.read_normals() {
                    n_iter
                        .map(|n| {
                            rot.transform_vector3(world_xf.transform_vector3(Vec3::from_array(n)))
                                .normalize_or_zero()
                        })
                        .collect()
                } else {
                    vec![Vec3::Y; prim_pos.len()]
                };
                let prim_uv: Vec<[f32; 2]> = if let Some(uv_iter) = reader.read_tex_coords(0) {
                    uv_iter.into_f32().collect()
                } else {
                    vec![[0.5, 0.5]; prim_pos.len()]
                };

                let vcount = prim_pos.len();
                raw_positions.extend(prim_pos);
                raw_normals.extend(prim_norm);
                raw_uvs.extend(prim_uv);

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

    let verts: Vec<TexMeshVertex> = raw_positions
        .iter()
        .enumerate()
        .map(|(i, &p)| TexMeshVertex {
            pos: ((p - center) * scale).to_array(),
            normal: raw_normals[i].to_array(),
            uv: raw_uvs[i],
        })
        .collect();

    Ok(TexturedMesh {
        verts,
        indices,
        image_bytes,
        roughness,
        metallic,
        min_y: (min_p.y - center.y) * scale,
    })
}

/// Loads a glTF 2.0 binary `.glb` buffer into a normalized vertex-colored `MeshBuilder`.
#[allow(dead_code)]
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
