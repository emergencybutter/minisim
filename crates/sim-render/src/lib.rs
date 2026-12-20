//! Pure Rust `wgpu` WebGPU renderer for minisim:
//! - Sky dome (Rayleigh/Mie, cirrus, night stars)
//! - Animated bay water (Bowery Bay, Flushing Bay, East River)
//! - Real 2K USGS orthoimagery ground projection aligned to KLGA WGS84 bounds
//! - 3-cascade texel-snapped directional shadow maps (CSM + 3x3 PCF)
//! - Detailed multi-part smooth-shaded meshes (Cessna 172 Skyhawk, Terminal B/C, ATC Tower)
//! - VAT-skinned GPU-instanced ramp crew & Terminal B skybridge pedestrians

mod airliners;
mod apt_data;
mod apt_extras;
mod apt_pavements;
mod csm;
mod detroit_terrain;
mod detroit_terrain_data;
mod extrude;
mod gltf_loader;
pub use gltf_loader::load_glb_textured;
mod kbos_pavements;
mod kbos_scene;
mod kdtw_pavements;
mod kdtw_scene;
mod meshes;
mod nyc_footprints;
mod nyc_terrain;
mod nyc_terrain_data;
mod ramp_dressing;
mod roads;
mod taxiways;
mod vat;

use bytemuck::{Pod, Zeroable};
use csm::{CSM_CASCADE_COUNT, CSM_SIZE, CSM_SPLITS, CsmMatrices};
use glam::{DQuat, DVec3, Mat4};
use meshes::{MeshVertex, build_c172_mesh, build_klga_landmarks_mesh};
use sim_actors::ActorWorld;
use sim_airport::{BoxPart, KlgaScene, LightFixture, MaterialId};
use sim_core::{BAY_WATER_Y, SimState};
use vat::{VatInstance, build_vat_humanoid};
#[cfg(target_arch = "wasm32")]
use web_sys::HtmlCanvasElement;
use wgpu::util::DeviceExt;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const MAX_INSTANCES: usize = 8192;
const MAX_VAT_INSTANCES: usize = 128;

/// Exact WGS84-aligned bounds of `web/assets/klga/klga_ortho.jpg` in local KLGA meters
/// (ArcGIS Server exports square-degree EPSG:4326 extent: 0.056° lon × 0.056° lat!).
const ORTHO_MIN_X: f32 = -2360.3;
const ORTHO_MAX_X: f32 = 2360.3;
const ORTHO_MIN_Z: f32 = -3120.5;
const ORTHO_MAX_Z: f32 = 3098.3;
const ORTHO_Y: f32 = -0.14;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniforms {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    light_vp_0: [[f32; 4]; 4],
    light_vp_1: [[f32; 4]; 4],
    light_vp_2: [[f32; 4]; 4],
    sun_dir: [f32; 4],
    cam_pos: [f32; 4],
    day_factor: [f32; 4], // w = has_ortho (0 or 1)
    csm_splits: [f32; 4],
    model_pos: [f32; 4], // xyz rel pos, w = yaw_rad
    model_rot: [f32; 4], // x = pitch, y = roll, z = prop_angle, w = 0
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CascadeUniform {
    cascade_idx: u32,
    pad: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CubeVertex {
    pos: [f32; 3],
    normal: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WaterVertex {
    rel_pos: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OrthoVertex {
    rel_pos: [f32; 3],
    uv: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ParkedAirlinerInstance {
    rel_pos: [f32; 3],
    yaw_rad: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BoxInstance {
    rel_center: [f32; 3],
    mat_id: u32,
    size: [f32; 3],
    yaw_rad: f32,
    color: [f32; 4],
    props: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostParams {
    texel_size: [f32; 2],
    bloom_threshold: f32,
    bloom_strength: f32,
    exposure: f32,
    pad: [f32; 3],
}

pub struct RendererCore {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    depth_view: wgpu::TextureView,
    hdr_view: wgpu::TextureView,
    bloom_a_view: wgpu::TextureView,
    bloom_b_view: wgpu::TextureView,
    bloom_w: u32,
    bloom_h: u32,

    post_bgl: wgpu::BindGroupLayout,
    post_sampler: wgpu::Sampler,
    post_params_buf: wgpu::Buffer,
    post_bg_prefilter: wgpu::BindGroup,
    post_bg_blur_h: wgpu::BindGroup,
    post_bg_blur_v: wgpu::BindGroup,
    post_bg_composite: wgpu::BindGroup,

    bloom_prefilter_pipeline: wgpu::RenderPipeline,
    bloom_blur_h_pipeline: wgpu::RenderPipeline,
    bloom_blur_v_pipeline: wgpu::RenderPipeline,
    post_composite_pipeline: wgpu::RenderPipeline,

    frame_buffer: wgpu::Buffer,
    frame_bind_group: wgpu::BindGroup,

    csm_views: [wgpu::TextureView; CSM_CASCADE_COUNT],
    csm_array_view: wgpu::TextureView,
    csm_sampler: wgpu::Sampler,
    shadow_bgs: [wgpu::BindGroup; CSM_CASCADE_COUNT],

    scene_tex_bgl: wgpu::BindGroupLayout,
    scene_tex_bg: wgpu::BindGroup,
    ortho_sampler: wgpu::Sampler,
    has_ortho: bool,

    vat_vb: wgpu::Buffer,
    vat_ib: wgpu::Buffer,
    vat_index_count: u32,
    vat_inst_vb: wgpu::Buffer,

    sky_pipeline: wgpu::RenderPipeline,
    water_pipeline: wgpu::RenderPipeline,
    ortho_pipeline: wgpu::RenderPipeline,
    scene_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    mesh_static_pipeline: wgpu::RenderPipeline,
    mesh_c172_pipeline: wgpu::RenderPipeline,
    hero_tex_pipeline: wgpu::RenderPipeline,
    parked_tex_pipeline: wgpu::RenderPipeline,
    vat_pipeline: wgpu::RenderPipeline,

    csm_box_pipeline: wgpu::RenderPipeline,
    csm_mesh_static_pipeline: wgpu::RenderPipeline,
    csm_c172_pipeline: wgpu::RenderPipeline,
    csm_hero_tex_pipeline: wgpu::RenderPipeline,
    csm_parked_tex_pipeline: wgpu::RenderPipeline,
    csm_vat_pipeline: wgpu::RenderPipeline,

    hero_tex_bgl: wgpu::BindGroupLayout,
    hero_tex_bg: wgpu::BindGroup,
    hero_tex_sampler: wgpu::Sampler,
    hero_tex_vb: Option<wgpu::Buffer>,
    hero_tex_ib: Option<wgpu::Buffer>,
    hero_tex_index_count: u32,
    has_hero_tex: bool,
    parked_inst_vb: wgpu::Buffer,
    parked_spots: Vec<(f32, f32, f32)>,
    scratch_parked: Vec<ParkedAirlinerInstance>,
    region_pipeline: wgpu::RenderPipeline,
    region_bg: wgpu::BindGroup,
    region_vb: wgpu::Buffer,
    has_region: bool,
    nyc_terrain_pipeline: wgpu::RenderPipeline,
    nyc_terrain_bg: wgpu::BindGroup,
    nyc_terrain_vb: wgpu::Buffer,
    nyc_terrain_ib: wgpu::Buffer,
    nyc_terrain_index_count: u32,
    has_nyc_terrain: bool,
    detroit_terrain_bg: wgpu::BindGroup,
    detroit_terrain_vb: wgpu::Buffer,
    detroit_terrain_ib: wgpu::Buffer,
    detroit_terrain_index_count: u32,
    has_detroit_terrain: bool,
    ortho_bounds: [f32; 4],
    active_airport: sim_core::AirportId,

    cube_vb: wgpu::Buffer,
    cube_ib: wgpu::Buffer,
    cube_index_count: u32,
    water_vb: wgpu::Buffer,
    ortho_vb: wgpu::Buffer,
    instance_vb: wgpu::Buffer,
    shadow_vb: wgpu::Buffer,

    landmarks_vb: wgpu::Buffer,
    landmarks_ib: wgpu::Buffer,
    landmarks_index_count: u32,

    c172_vb: wgpu::Buffer,
    c172_ib: wgpu::Buffer,
    c172_index_count: u32,

    scratch_instances: Vec<BoxInstance>,
    scratch_shadow_instances: Vec<BoxInstance>,
    scratch_vat_instances: Vec<VatInstance>,
    scratch_boxes: Vec<BoxPart>,
    scratch_lights: Vec<LightFixture>,
}

impl RendererCore {
    pub fn from_device(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let depth_view = create_depth_view(&device, width, height);
        let (hdr_view, bloom_a_view, bloom_b_view, bloom_w, bloom_h) = create_hdr_targets(&device, width, height);

        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("minisim-post"),
            source: wgpu::ShaderSource::Wgsl(include_str!("post.wgsl").into()),
        });
        let post_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let post_params_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post-params"),
            size: std::mem::size_of::<PostParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let post_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post-layout"),
            bind_group_layouts: &[Some(&post_bgl)],
            immediate_size: 0,
        });
        let bloom_prefilter_pipeline = make_post_pipeline(&device, "bloom-prefilter", &post_layout, &post_shader, "fs_bloom_prefilter", HDR_FORMAT);
        let bloom_blur_h_pipeline = make_post_pipeline(&device, "bloom-blur-h", &post_layout, &post_shader, "fs_bloom_blur_h", HDR_FORMAT);
        let bloom_blur_v_pipeline = make_post_pipeline(&device, "bloom-blur-v", &post_layout, &post_shader, "fs_bloom_blur_v", HDR_FORMAT);
        let post_composite_pipeline = make_post_pipeline(&device, "post-composite", &post_layout, &post_shader, "fs_post_composite", format);

        let (post_bg_prefilter, post_bg_blur_h, post_bg_blur_v, post_bg_composite) = make_post_bgs(
            &device, &post_bgl, &hdr_view, &bloom_a_view, &bloom_b_view, &post_sampler, &post_params_buf,
        );

        // --- 3-Cascade Shadow Map Texture Array ---
        let csm_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("csm-depth-array"),
            size: wgpu::Extent3d {
                width: CSM_SIZE,
                height: CSM_SIZE,
                depth_or_array_layers: CSM_CASCADE_COUNT as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        let csm_array_view = csm_tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let csm_views = std::array::from_fn(|i| {
            csm_tex.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        let csm_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("csm-sampler"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        // --- Placeholder 1x1 Orthoimagery Texture (replaced once USGS JPEG loads) ---
        let ortho_placeholder = create_rgba_texture(&device, &queue, 1, 1, &[110, 120, 108, 255]);
        let ortho_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ortho-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        // --- VAT Humanoid Texture (Rgba32Float, non-filterable textureLoad) ---
        let vat_asset = build_vat_humanoid();
        let vat_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vat-humanoid-tex"),
            size: wgpu::Extent3d {
                width: vat_asset.tex_width,
                height: vat_asset.tex_height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &vat_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&vat_asset.vat_data),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(vat_asset.tex_width * 16),
                rows_per_image: Some(vat_asset.tex_height),
            },
            wgpu::Extent3d {
                width: vat_asset.tex_width,
                height: vat_asset.tex_height,
                depth_or_array_layers: 1,
            },
        );
        let vat_view = vat_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let vat_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("vat-vb"),
            contents: bytemuck::cast_slice(&vat_asset.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let vat_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("vat-ib"),
            contents: bytemuck::cast_slice(&vat_asset.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let vat_inst_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vat-inst-vb"),
            size: (MAX_VAT_INSTANCES * std::mem::size_of::<VatInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("minisim-shaders"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders.wgsl").into()),
        });

        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame-uniforms"),
            size: std::mem::size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // @group(0): frame uniforms + VAT vertex texture (safe for BOTH CSM shadow & main passes!)
        let frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame-bg"),
            layout: &frame_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame_buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&vat_view) },
            ],
        });

        // @group(1) for MAIN pass: CSM depth array + orthoimagery (never bound during CSM write pass!)
        let scene_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene-tex-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let scene_tex_bg = make_scene_tex_bg(
            &device,
            &scene_tex_bgl,
            &csm_array_view,
            &csm_sampler,
            &ortho_placeholder,
            &ortho_sampler,
        );

        let shadow_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shadow_bgs = std::array::from_fn(|i| {
            let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("cascade-uniform"),
                contents: bytemuck::bytes_of(&CascadeUniform {
                    cascade_idx: i as u32,
                    pad: [0; 3],
                }),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shadow-bg"),
                layout: &shadow_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                }],
            })
        });

        let main_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("main-layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&scene_tex_bgl)],
            immediate_size: 0,
        });
        let csm_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("csm-layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&shadow_bgl)],
            immediate_size: 0,
        });

        let cube_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<CubeVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
        };
        let inst_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<BoxInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![
                2 => Float32x3, 3 => Uint32, 4 => Float32x3, 5 => Float32, 6 => Float32x4, 7 => Float32x4,
            ],
        };
        let mesh_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<MeshVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x4,
            ],
        };
        let vat_vert_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<vat::VatVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Uint32, 1 => Float32x4, 2 => Uint32],
        };
        let vat_inst_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<VatInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![3 => Float32x3, 4 => Float32, 5 => Float32x4, 6 => Float32x4],
        };

        let sky_pipeline = make_color_pipeline(&device, "sky", &main_layout, &shader, "vs_sky", "fs_sky", &[], HDR_FORMAT, None, false, wgpu::CompareFunction::Always);
        let water_pipeline = make_color_pipeline(
            &device, "water", &main_layout, &shader, "vs_water", "fs_water",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<WaterVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3],
            })],
            HDR_FORMAT, None, true, wgpu::CompareFunction::Less,
        );
        let ortho_pipeline = make_color_pipeline_blended(
            &device, "ortho", &main_layout, &shader, "vs_ortho", "fs_ortho",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<OrthoVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
            })],
            HDR_FORMAT, false, wgpu::CompareFunction::LessEqual,
        );
        let scene_pipeline = make_color_pipeline(
            &device, "scene", &main_layout, &shader, "vs_scene", "fs_scene",
            &[Some(cube_layout.clone()), Some(inst_layout.clone())],
            HDR_FORMAT, Some(wgpu::Face::Back), true, wgpu::CompareFunction::Less,
        );
        let shadow_pipeline = make_color_pipeline_blended(
            &device, "shadow-quads", &main_layout, &shader, "vs_scene", "fs_scene",
            &[Some(cube_layout.clone()), Some(inst_layout.clone())],
            HDR_FORMAT, false, wgpu::CompareFunction::LessEqual,
        );
        let mesh_static_pipeline = make_color_pipeline(
            &device, "mesh-static", &main_layout, &shader, "vs_mesh_static", "fs_scene",
            &[Some(mesh_layout.clone())],
            HDR_FORMAT, Some(wgpu::Face::Back), true, wgpu::CompareFunction::Less,
        );
        let mesh_c172_pipeline = make_color_pipeline(
            &device, "mesh-c172", &main_layout, &shader, "vs_mesh_c172", "fs_scene",
            &[Some(mesh_layout.clone())],
            HDR_FORMAT, Some(wgpu::Face::Back), true, wgpu::CompareFunction::Less,
        );
        let vat_pipeline = make_color_pipeline(
            &device, "vat-crew", &main_layout, &shader, "vs_vat", "fs_vat",
            &[Some(vat_vert_layout.clone()), Some(vat_inst_layout.clone())],
            HDR_FORMAT, None, true, wgpu::CompareFunction::Less,
        );

        let hero_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hero-tex-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let hero_tex_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("hero-tex-sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let hero_placeholder = create_rgba_texture(&device, &queue, 1, 1, &[220, 224, 230, 255]);
        let hero_tex_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hero-tex-bg"),
            layout: &hero_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&hero_placeholder) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&hero_tex_sampler) },
            ],
        });
        let hero_tex_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hero-tex-layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&scene_tex_bgl), Some(&hero_tex_bgl)],
            immediate_size: 0,
        });
        let hero_tex_vert_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<gltf_loader::TexMeshVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
        };
        let hero_tex_pipeline = make_color_pipeline(
            &device, "hero-tex", &hero_tex_layout, &shader, "vs_hero_tex", "fs_hero_tex",
            &[Some(hero_tex_vert_layout.clone())],
            HDR_FORMAT, None, true, wgpu::CompareFunction::Less,
        );
        let csm_hero_tex_pipeline = make_depth_pipeline(
            &device, "csm-hero-tex", &csm_layout, &shader, "vs_shadow_hero_tex",
            &[Some(hero_tex_vert_layout.clone())],
        );
        let parked_inst_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ParkedAirlinerInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![3 => Float32x3, 4 => Float32],
        };
        let parked_tex_pipeline = make_color_pipeline(
            &device, "parked-tex", &hero_tex_layout, &shader, "vs_parked_tex", "fs_hero_tex",
            &[Some(hero_tex_vert_layout.clone()), Some(parked_inst_layout.clone())],
            HDR_FORMAT, None, true, wgpu::CompareFunction::Less,
        );
        let csm_parked_tex_pipeline = make_depth_pipeline(
            &device, "csm-parked-tex", &csm_layout, &shader, "vs_shadow_parked_tex",
            &[Some(hero_tex_vert_layout), Some(parked_inst_layout)],
        );
        let region_pipeline = make_color_pipeline_blended(
            &device, "region-ortho", &hero_tex_layout, &shader, "vs_ortho", "fs_region",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<OrthoVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
            })],
            HDR_FORMAT, false, wgpu::CompareFunction::LessEqual,
        );
        let region_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("region-vb"),
            size: (6 * std::mem::size_of::<OrthoVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let region_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("region-bg"),
            layout: &hero_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&hero_placeholder) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&hero_tex_sampler) },
            ],
        });
        let nyc_terrain_mesh = nyc_terrain::build_nyc_terrain_mesh();
        let nyc_terrain_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("nyc-terrain-vb"),
            contents: bytemuck::cast_slice(&nyc_terrain_mesh.verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let nyc_terrain_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("nyc-terrain-ib"),
            contents: bytemuck::cast_slice(&nyc_terrain_mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let nyc_terrain_index_count = nyc_terrain_mesh.indices.len() as u32;
        let nyc_terrain_pipeline = make_color_pipeline(
            &device,
            "nyc-terrain",
            &hero_tex_layout,
            &shader,
            "vs_nyc_terrain",
            "fs_nyc_terrain",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<gltf_loader::TexMeshVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
            })],
            HDR_FORMAT,
            None,
            true,
            wgpu::CompareFunction::LessEqual,
        );
        let nyc_terrain_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("nyc-terrain-bg"),
            layout: &hero_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&hero_placeholder) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&hero_tex_sampler) },
            ],
        });
        let detroit_terrain_mesh = detroit_terrain::build_detroit_terrain_mesh();
        let detroit_terrain_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("detroit-terrain-vb"),
            contents: bytemuck::cast_slice(&detroit_terrain_mesh.verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let detroit_terrain_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("detroit-terrain-ib"),
            contents: bytemuck::cast_slice(&detroit_terrain_mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let detroit_terrain_index_count = detroit_terrain_mesh.indices.len() as u32;
        let detroit_terrain_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("detroit-terrain-bg"),
            layout: &hero_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&hero_placeholder) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&hero_tex_sampler) },
            ],
        });
        let parked_spots = airliners::klga_parked_airliner_spots();
        let parked_inst_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("parked-inst-vb"),
            size: (64 * std::mem::size_of::<ParkedAirlinerInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let csm_box_pipeline = make_depth_pipeline(&device, "csm-box", &csm_layout, &shader, "vs_shadow_box", &[Some(cube_layout), Some(inst_layout)]);
        let csm_mesh_static_pipeline = make_depth_pipeline(&device, "csm-mesh-static", &csm_layout, &shader, "vs_shadow_mesh_static", &[Some(mesh_layout.clone())]);
        let csm_c172_pipeline = make_depth_pipeline(&device, "csm-c172", &csm_layout, &shader, "vs_shadow_c172", &[Some(mesh_layout)]);
        let csm_vat_pipeline = make_depth_pipeline(&device, "csm-vat", &csm_layout, &shader, "vs_shadow_vat", &[Some(vat_vert_layout), Some(vat_inst_layout)]);

        let (verts, indices) = unit_cube_geometry();
        let cube_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cube-vb"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let cube_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cube-ib"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let water_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water-vb"),
            size: (6 * std::mem::size_of::<WaterVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ortho_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ortho-vb"),
            size: (6 * std::mem::size_of::<OrthoVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instance_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instance-vb"),
            size: (MAX_INSTANCES * std::mem::size_of::<BoxInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow-vb"),
            size: (512 * std::mem::size_of::<BoxInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Sculpted static KLGA landmark meshes (Tower, Terminal B skybridges, Terminal C canopies, Term A rotunda)
        let lm = build_klga_landmarks_mesh();
        let landmarks_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("landmarks-vb"),
            contents: bytemuck::cast_slice(&lm.verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let landmarks_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("landmarks-ib"),
            contents: bytemuck::cast_slice(&lm.indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        // Sculpted Cessna 172 Skyhawk mesh
        let c172 = build_c172_mesh();
        let c172_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("c172-vb"),
            contents: bytemuck::cast_slice(&c172.verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let c172_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("c172-ib"),
            contents: bytemuck::cast_slice(&c172.indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        Self {
            device,
            queue,
            format,
            width,
            height,
            depth_view,
            hdr_view,
            bloom_a_view,
            bloom_b_view,
            bloom_w,
            bloom_h,
            post_bgl,
            post_sampler,
            post_params_buf,
            post_bg_prefilter,
            post_bg_blur_h,
            post_bg_blur_v,
            post_bg_composite,
            bloom_prefilter_pipeline,
            bloom_blur_h_pipeline,
            bloom_blur_v_pipeline,
            post_composite_pipeline,
            frame_buffer,
            frame_bind_group,
            csm_views,
            csm_array_view,
            csm_sampler,
            shadow_bgs,
            scene_tex_bgl,
            scene_tex_bg,
            ortho_sampler,
            has_ortho: false,
            vat_vb,
            vat_ib,
            vat_index_count: vat_asset.indices.len() as u32,
            vat_inst_vb,
            sky_pipeline,
            water_pipeline,
            ortho_pipeline,
            scene_pipeline,
            shadow_pipeline,
            mesh_static_pipeline,
            mesh_c172_pipeline,
            hero_tex_pipeline,
            parked_tex_pipeline,
            vat_pipeline,
            csm_box_pipeline,
            csm_mesh_static_pipeline,
            csm_c172_pipeline,
            csm_hero_tex_pipeline,
            csm_parked_tex_pipeline,
            csm_vat_pipeline,
            hero_tex_bgl,
            hero_tex_bg,
            hero_tex_sampler,
            hero_tex_vb: None,
            hero_tex_ib: None,
            hero_tex_index_count: 0,
            has_hero_tex: false,
            parked_inst_vb,
            parked_spots,
            scratch_parked: Vec::with_capacity(64),
            region_pipeline,
            region_bg,
            region_vb,
            has_region: false,
            nyc_terrain_pipeline,
            nyc_terrain_bg,
            nyc_terrain_vb,
            nyc_terrain_ib,
            nyc_terrain_index_count,
            has_nyc_terrain: false,
            detroit_terrain_bg,
            detroit_terrain_vb,
            detroit_terrain_ib,
            detroit_terrain_index_count,
            has_detroit_terrain: false,
            ortho_bounds: [ORTHO_MIN_X, ORTHO_MAX_X, ORTHO_MIN_Z, ORTHO_MAX_Z],
            active_airport: sim_core::AirportId::Klga,
            cube_vb,
            cube_ib,
            cube_index_count: indices.len() as u32,
            water_vb,
            ortho_vb,
            instance_vb,
            shadow_vb,
            landmarks_vb,
            landmarks_ib,
            landmarks_index_count: lm.indices.len() as u32,
            c172_vb,
            c172_ib,
            c172_index_count: c172.indices.len() as u32,
            scratch_instances: Vec::with_capacity(MAX_INSTANCES),
            scratch_shadow_instances: Vec::with_capacity(512),
            scratch_vat_instances: Vec::with_capacity(MAX_VAT_INSTANCES),
            scratch_boxes: Vec::with_capacity(256),
            scratch_lights: Vec::with_capacity(256),
        }
    }

    /// Uploads decoded real USGS 2K KLGA orthoimagery RGBA pixels into the GPU terrain texture.
    pub fn set_ortho_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
            return;
        }
        let view = create_rgba_texture(&self.device, &self.queue, width, height, rgba);
        self.scene_tex_bg = make_scene_tex_bg(
            &self.device,
            &self.scene_tex_bgl,
            &self.csm_array_view,
            &self.csm_sampler,
            &view,
            &self.ortho_sampler,
        );
        self.has_ortho = true;
        log::info!("USGS KLGA orthoimagery texture uploaded: {width}x{height}");
    }

    /// Hot-swaps the player hero aircraft mesh with a glTF 2.0 binary (`.glb`) asset.
    /// Returns the loaded triangle count.
    pub fn set_hero_aircraft_glb(
        &mut self,
        bytes: &[u8],
        target_length_m: f32,
        yaw_fix_rad: f32,
    ) -> Result<u32, String> {
        let mesh = gltf_loader::load_glb_into_mesh(bytes, target_length_m, yaw_fix_rad)?;
        let tri_count = (mesh.indices.len() / 3) as u32;
        self.c172_vb = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hero-aircraft-glb-vb"),
            contents: bytemuck::cast_slice(&mesh.verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.c172_ib = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hero-aircraft-glb-ib"),
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        self.c172_index_count = mesh.indices.len() as u32;
        Ok(tri_count)
    }

    /// Hot-swaps the player hero aircraft with a UV-textured glTF 2.0 `.glb` + decoded RGBA texture.
    pub fn set_hero_aircraft_glb_textured(
        &mut self,
        glb_bytes: &[u8],
        tex_w: u32,
        tex_h: u32,
        tex_rgba: &[u8],
        target_length_m: f32,
        yaw_fix_rad: f32,
    ) -> Result<u32, String> {
        let mesh = gltf_loader::load_glb_textured(glb_bytes, target_length_m, yaw_fix_rad)?;
        let tri_count = (mesh.indices.len() / 3) as u32;
        if tex_w > 0 && tex_h > 0 && tex_rgba.len() >= (tex_w * tex_h * 4) as usize {
            let view = create_rgba_texture(&self.device, &self.queue, tex_w, tex_h, tex_rgba);
            self.hero_tex_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("hero-tex-bg"),
                layout: &self.hero_tex_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.hero_tex_sampler) },
                ],
            });
        }
        self.hero_tex_vb = Some(self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hero-tex-vb"),
            contents: bytemuck::cast_slice(&mesh.verts),
            usage: wgpu::BufferUsages::VERTEX,
        }));
        self.hero_tex_ib = Some(self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hero-tex-ib"),
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        }));
        self.hero_tex_index_count = mesh.indices.len() as u32;
        self.has_hero_tex = true;
        Ok(tri_count)
    }

    /// Switches static airport landmarks & ortho bounding box between KLGA, KDTW, and KBOS.
    pub fn set_active_airport(&mut self, airport: sim_core::AirportId) {
        if self.active_airport == airport {
            return;
        }
        let lm = match airport {
            sim_core::AirportId::Kdtw => {
                self.ortho_bounds = [
                    sim_airport::KDTW_ORTHO_MIN_X,
                    sim_airport::KDTW_ORTHO_MAX_X,
                    sim_airport::KDTW_ORTHO_MIN_Z,
                    sim_airport::KDTW_ORTHO_MAX_Z,
                ];
                self.parked_spots = airliners::kdtw_parked_airliner_spots();
                kdtw_scene::build_kdtw_landmarks_mesh()
            }
            sim_core::AirportId::Kbos => {
                self.ortho_bounds = [
                    sim_airport::KBOS_ORTHO_MIN_X,
                    sim_airport::KBOS_ORTHO_MAX_X,
                    sim_airport::KBOS_ORTHO_MIN_Z,
                    sim_airport::KBOS_ORTHO_MAX_Z,
                ];
                self.parked_spots.clear();
                kbos_scene::build_kbos_landmarks_mesh()
            }
            sim_core::AirportId::Klga => {
                self.ortho_bounds = [ORTHO_MIN_X, ORTHO_MAX_X, ORTHO_MIN_Z, ORTHO_MAX_Z];
                self.parked_spots = airliners::klga_parked_airliner_spots();
                build_klga_landmarks_mesh()
            }
        };
        self.landmarks_vb = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("landmarks-vb"),
            contents: bytemuck::cast_slice(&lm.verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.landmarks_ib = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("landmarks-ib"),
            contents: bytemuck::cast_slice(&lm.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        self.landmarks_index_count = lm.indices.len() as u32;
        self.active_airport = airport;
    }

    /// Uploads the coarse NE US / Great Lakes regional satellite ortho for FL280 cruise.
    pub fn set_region_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
            return;
        }
        let view = create_rgba_texture(&self.device, &self.queue, width, height, rgba);
        self.region_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("region-bg"),
            layout: &self.hero_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.hero_tex_sampler) },
            ],
        });
        self.has_region = true;
    }

    /// Uploads the real NYC / Long Island / NJ satellite ortho matching `nyc_terrain_data.rs`.
    pub fn set_nyc_terrain_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
            return;
        }
        let view = create_rgba_texture(&self.device, &self.queue, width, height, rgba);
        self.nyc_terrain_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("nyc-terrain-bg"),
            layout: &self.hero_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.hero_tex_sampler) },
            ],
        });
        self.has_nyc_terrain = true;
    }

    /// Uploads the real Detroit Metro satellite ortho matching `detroit_terrain_data.rs`.
    pub fn set_detroit_terrain_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
            return;
        }
        let view = create_rgba_texture(&self.device, &self.queue, width, height, rgba);
        self.detroit_terrain_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("detroit-terrain-bg"),
            layout: &self.hero_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.hero_tex_sampler) },
            ],
        });
        self.has_detroit_terrain = true;
    }

    pub fn resize_depth(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.width = width;
        self.height = height;
        self.depth_view = create_depth_view(&self.device, width, height);
        let (hdr_view, bloom_a_view, bloom_b_view, bloom_w, bloom_h) = create_hdr_targets(&self.device, width, height);
        self.hdr_view = hdr_view;
        self.bloom_a_view = bloom_a_view;
        self.bloom_b_view = bloom_b_view;
        self.bloom_w = bloom_w;
        self.bloom_h = bloom_h;
        let (p0, p1, p2, p3) = make_post_bgs(
            &self.device, &self.post_bgl, &self.hdr_view, &self.bloom_a_view, &self.bloom_b_view,
            &self.post_sampler, &self.post_params_buf,
        );
        self.post_bg_prefilter = p0;
        self.post_bg_blur_h = p1;
        self.post_bg_blur_v = p2;
        self.post_bg_composite = p3;
    }

    pub fn render_to_view(
        &mut self,
        view_target: &wgpu::TextureView,
        sim: &SimState,
        scene: &KlgaScene,
        actors: &ActorWorld,
    ) -> Result<(), String> {
        let (cam_pos, view, proj) = sim.camera_matrices();
        let vp: Mat4 = proj * view;
        let inv_vp = vp.inverse();

        let sun = sim.sun_direction();
        let daylight = ((sun.y - 0.04) / 0.28).clamp(0.0, 1.0);
        let dusk = (1.0 - (sun.y / 0.22).abs()).clamp(0.0, 1.0);
        let night = (1.0 - daylight - dusk * 0.65).clamp(0.0, 1.0);

        let csm = CsmMatrices::compute(sun, cam_pos);

        let ac = &sim.aircraft;
        let ac_rel = (ac.pos - cam_pos).as_vec3();
        let yaw_rad = -(ac.heading_deg.to_radians() as f32);
        let pitch_rad = ac.pitch_deg.to_radians() as f32;
        let roll_rad = -(ac.roll_deg.to_radians() as f32);

        let uniforms = FrameUniforms {
            view_proj: vp.to_cols_array_2d(),
            inv_view_proj: inv_vp.to_cols_array_2d(),
            light_vp_0: csm.light_view_proj[0].to_cols_array_2d(),
            light_vp_1: csm.light_view_proj[1].to_cols_array_2d(),
            light_vp_2: csm.light_view_proj[2].to_cols_array_2d(),
            sun_dir: [sun.x, sun.y, sun.z, sim.elapsed_s as f32],
            cam_pos: [cam_pos.x as f32, cam_pos.y as f32, cam_pos.z as f32, sim.wetness],
            day_factor: [daylight, dusk, night, if self.has_ortho { 1.0 } else { 0.0 }],
            csm_splits: [CSM_SPLITS[0], CSM_SPLITS[1], CSM_SPLITS[2], 0.0],
            model_pos: [ac_rel.x, ac_rel.y, ac_rel.z, yaw_rad],
            model_rot: [pitch_rad, roll_rad, ac.prop_angle as f32, 0.0],
        };
        self.queue.write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&uniforms));

        // Bay water plane
        let wy = (BAY_WATER_Y - cam_pos.y) as f32;
        let r = 24_000.0_f32;
        let water_verts = [
            WaterVertex { rel_pos: [-r, wy, -r] },
            WaterVertex { rel_pos: [r, wy, -r] },
            WaterVertex { rel_pos: [r, wy, r] },
            WaterVertex { rel_pos: [-r, wy, -r] },
            WaterVertex { rel_pos: [r, wy, r] },
            WaterVertex { rel_pos: [-r, wy, r] },
        ];
        self.queue.write_buffer(&self.water_vb, 0, bytemuck::cast_slice(&water_verts));

        // Real USGS KLGA orthoimagery quad aligned to exact WGS84 coordinates
        let oy = ORTHO_Y - cam_pos.y as f32;
        let ox0 = self.ortho_bounds[0] - cam_pos.x as f32;
        let ox1 = self.ortho_bounds[1] - cam_pos.x as f32;
        let oz0 = self.ortho_bounds[2] - cam_pos.z as f32;
        let oz1 = self.ortho_bounds[3] - cam_pos.z as f32;
        let ortho_verts = [
            OrthoVertex { rel_pos: [ox0, oy, oz0], uv: [0.0, 0.0] },
            OrthoVertex { rel_pos: [ox1, oy, oz0], uv: [1.0, 0.0] },
            OrthoVertex { rel_pos: [ox1, oy, oz1], uv: [1.0, 1.0] },
            OrthoVertex { rel_pos: [ox0, oy, oz0], uv: [0.0, 0.0] },
            OrthoVertex { rel_pos: [ox1, oy, oz1], uv: [1.0, 1.0] },
            OrthoVertex { rel_pos: [ox0, oy, oz1], uv: [0.0, 1.0] },
        ];
        self.queue.write_buffer(&self.ortho_vb, 0, bytemuck::cast_slice(&ortho_verts));

        // Update coarse continental NE US / Great Lakes sheet anchored to live KLGA->KDTW route lat/lon!
        if self.has_region {
            let eff_nm = if sim.route_reversed {
                sim_core::ROUTE_TOTAL_NM - sim.route_nm
            } else {
                sim.route_nm
            };
            let (lat_deg, lon_deg) = sim_core::sample_route_geo(eff_nm);
            // Actual Esri ne_corridor.jpg extent: lon [-84.6, -72.6], lat [38.7, 44.7]
            const R_LON_MIN: f64 = -84.6;
            const R_LON_MAX: f64 = -72.6;
            const R_LAT_MIN: f64 = 38.7;
            const R_LAT_MAX: f64 = 44.7;
            let half_m = 135_000.0_f64;
            let cos_lat = lat_deg.to_radians().cos().max(0.2);
            let d_lon = half_m / (111_320.0 * cos_lat);
            let d_lat = half_m / 111_132.0;
            let u0 = ((lon_deg - d_lon - R_LON_MIN) / (R_LON_MAX - R_LON_MIN)) as f32;
            let u1 = ((lon_deg + d_lon - R_LON_MIN) / (R_LON_MAX - R_LON_MIN)) as f32;
            let v0 = ((R_LAT_MAX - (lat_deg + d_lat)) / (R_LAT_MAX - R_LAT_MIN)) as f32;
            let v1 = ((R_LAT_MAX - (lat_deg - d_lat)) / (R_LAT_MAX - R_LAT_MIN)) as f32;
            let ry = -12.0 - cam_pos.y as f32;
            let hm = half_m as f32;
            let rx0 = -hm;
            let rx1 = hm;
            let rz0 = -hm;
            let rz1 = hm;
            let region_verts: [OrthoVertex; 6] = [
                OrthoVertex { rel_pos: [rx0, ry, rz0], uv: [u0, v0] },
                OrthoVertex { rel_pos: [rx1, ry, rz0], uv: [u1, v0] },
                OrthoVertex { rel_pos: [rx1, ry, rz1], uv: [u1, v1] },
                OrthoVertex { rel_pos: [rx0, ry, rz0], uv: [u0, v0] },
                OrthoVertex { rel_pos: [rx1, ry, rz1], uv: [u1, v1] },
                OrthoVertex { rel_pos: [rx0, ry, rz1], uv: [u0, v1] },
            ];
            self.queue.write_buffer(&self.region_vb, 0, bytemuck::cast_slice(&region_verts));
        }

        // Collect static + dynamic box instances
        self.scratch_instances.clear();
        self.scratch_shadow_instances.clear();
        self.scratch_vat_instances.clear();
        self.scratch_boxes.clear();
        self.scratch_lights.clear();

        for b in &scene.boxes {
            if self.scratch_instances.len() >= MAX_INSTANCES {
                break;
            }
            self.push_instance(b, cam_pos, 0.0, 0.0);
        }

        // Swap active airport landmarks BEFORE emitting airport-specific actors!
        self.set_active_airport(sim.active_airport);
        if self.active_airport == sim_core::AirportId::Klga {
            actors.emit_frame(scene, sim.elapsed_s, &mut self.scratch_boxes, &mut self.scratch_lights);
            let dyn_boxes = std::mem::take(&mut self.scratch_boxes);
            for b in &dyn_boxes {
                self.push_instance(b, cam_pos, 0.0, 0.0);
            }
            self.scratch_boxes = dyn_boxes;
        }

        self.scratch_parked.clear();
        if self.has_hero_tex {
            for &(px, pz, pyaw) in &self.parked_spots {
                let rel = DVec3::new(px as f64, 6.25, pz as f64) - cam_pos;
                self.scratch_parked.push(ParkedAirlinerInstance {
                    rel_pos: rel.as_vec3().to_array(),
                    yaw_rad: pyaw,
                });
            }
            if !self.scratch_parked.is_empty() {
                self.queue.write_buffer(&self.parked_inst_vb, 0, bytemuck::cast_slice(&self.scratch_parked));
            }
        }

        // Exterior lights + contact shadow (propeller suppressed when A320.glb is loaded)
        self.emit_c172_extras(sim, cam_pos);

        // Animated rotating ATC Tower surface-movement radar bar (KLGA vs KDTW vs KBOS)
        let (rt_x, rt_y, rt_z) = match self.active_airport {
            sim_core::AirportId::Kdtw => (-15.0, 81.2, -180.0),
            sim_core::AirportId::Kbos => (-1110.0, 86.2, -40.0),
            sim_core::AirportId::Klga => (-9.2, 75.8, 347.2),
        };
        let radar_yaw = (sim.elapsed_s * 1.45) as f32;
        let radar_pos = DVec3::new(rt_x, rt_y, rt_z) - cam_pos;
        self.scratch_instances.push(BoxInstance {
            rel_center: radar_pos.as_vec3().to_array(),
            mat_id: MaterialId::Steel as u32,
            size: [9.5, 1.0, 1.2],
            yaw_rad: radar_yaw,
            color: [0.90, 0.92, 0.94, 1.0],
            props: [0.35, 0.65, 0.0, 0.0],
        });

        // VAT-skinned ramp crew & Terminal B skybridge pedestrians
        for p in &actors.pedestrians {
            if self.scratch_vat_instances.len() >= MAX_VAT_INSTANCES {
                break;
            }
            let (pos, yaw_deg, clip, phase) = if p.is_marshaller {
                (p.start, 212.0, 1.0_f32, (sim.elapsed_s * 1.1) as f32)
            } else {
                let t_raw = (p.phase + sim.elapsed_s * p.speed) % 2.0;
                let (t, flip) = if t_raw <= 1.0 { (t_raw, 0.0) } else { (2.0 - t_raw, 180.0) };
                let pos = p.start.lerp(p.end, t);
                let dir = p.end - p.start;
                let yaw = dir.x.atan2(-dir.z).to_degrees() + flip;
                (pos, yaw, 0.0_f32, (sim.elapsed_s * 1.35 + p.phase * 7.0) as f32)
            };
            self.scratch_vat_instances.push(VatInstance {
                rel_pos: (pos - cam_pos).as_vec3().to_array(),
                yaw_rad: -(yaw_deg.to_radians() as f32),
                vest_color: p.vest_color,
                anim_params: [clip, phase, 1.08, 0.0],
            });
        }

        // Static + dynamic emissive lights
        for l in scene.lights.iter().chain(self.scratch_lights.iter()) {
            if self.scratch_instances.len() >= MAX_INSTANCES {
                break;
            }
            let rel = (l.pos - cam_pos).as_vec3();
            self.scratch_instances.push(BoxInstance {
                rel_center: rel.to_array(),
                mat_id: MaterialId::Emissive as u32,
                size: [l.size, l.size, l.size],
                yaw_rad: 0.0,
                color: [l.color[0], l.color[1], l.color[2], 1.0],
                props: [l.emissive_strength * (0.6 + night * 1.4 + dusk * 0.6), 0.0, 0.0, 0.0],
            });
        }

        self.queue.write_buffer(&self.instance_vb, 0, bytemuck::cast_slice(&self.scratch_instances));
        if !self.scratch_shadow_instances.is_empty() {
            let count = self.scratch_shadow_instances.len().min(512);
            self.queue.write_buffer(&self.shadow_vb, 0, bytemuck::cast_slice(&self.scratch_shadow_instances[..count]));
        }
        if !self.scratch_vat_instances.is_empty() {
            self.queue.write_buffer(&self.vat_inst_vb, 0, bytemuck::cast_slice(&self.scratch_vat_instances));
        }

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("frame-encoder"),
        });

        // === PASS 1: 3-Cascade Directional Shadow Maps ===
        for cascade in 0..CSM_CASCADE_COUNT {
            let mut sp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("csm-pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.csm_views[cascade],
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            sp.set_bind_group(0, &self.frame_bind_group, &[]);
            sp.set_bind_group(1, &self.shadow_bgs[cascade], &[]);

            sp.set_pipeline(&self.csm_box_pipeline);
            sp.set_vertex_buffer(0, self.cube_vb.slice(..));
            sp.set_vertex_buffer(1, self.instance_vb.slice(..));
            sp.set_index_buffer(self.cube_ib.slice(..), wgpu::IndexFormat::Uint16);
            sp.draw_indexed(0..self.cube_index_count, 0, 0..self.scratch_instances.len() as u32);

            sp.set_pipeline(&self.csm_mesh_static_pipeline);
            sp.set_vertex_buffer(0, self.landmarks_vb.slice(..));
            sp.set_index_buffer(self.landmarks_ib.slice(..), wgpu::IndexFormat::Uint32);
            sp.draw_indexed(0..self.landmarks_index_count, 0, 0..1);

            if self.has_hero_tex
                && let (Some(vb), Some(ib)) = (&self.hero_tex_vb, &self.hero_tex_ib)
            {
                sp.set_pipeline(&self.csm_hero_tex_pipeline);
                sp.set_vertex_buffer(0, vb.slice(..));
                sp.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                sp.draw_indexed(0..self.hero_tex_index_count, 0, 0..1);
                if !self.scratch_parked.is_empty() {
                    sp.set_pipeline(&self.csm_parked_tex_pipeline);
                    sp.set_vertex_buffer(0, vb.slice(..));
                    sp.set_vertex_buffer(1, self.parked_inst_vb.slice(..));
                    sp.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                    sp.draw_indexed(0..self.hero_tex_index_count, 0, 0..self.scratch_parked.len() as u32);
                }
            } else {
                sp.set_pipeline(&self.csm_c172_pipeline);
                sp.set_vertex_buffer(0, self.c172_vb.slice(..));
                sp.set_index_buffer(self.c172_ib.slice(..), wgpu::IndexFormat::Uint32);
                sp.draw_indexed(0..self.c172_index_count, 0, 0..1);
            }

            if !self.scratch_vat_instances.is_empty() {
                sp.set_pipeline(&self.csm_vat_pipeline);
                sp.set_vertex_buffer(0, self.vat_vb.slice(..));
                sp.set_vertex_buffer(1, self.vat_inst_vb.slice(..));
                sp.set_index_buffer(self.vat_ib.slice(..), wgpu::IndexFormat::Uint32);
                sp.draw_indexed(0..self.vat_index_count, 0, 0..self.scratch_vat_instances.len() as u32);
            }
        }

        let post_params = PostParams {
            texel_size: [1.0 / self.bloom_w.max(1) as f32, 1.0 / self.bloom_h.max(1) as f32],
            bloom_threshold: 0.95 - night * 0.48 - dusk * 0.22,
            bloom_strength: 0.14 + dusk * 0.30 + night * 0.62,
            exposure: 0.86 + dusk * 0.16 + night * 0.20,
            pad: [0.0; 3],
        };
        self.queue.write_buffer(&self.post_params_buf, 0, bytemuck::bytes_of(&post_params));

        // === PASS 2: Main Camera Linear HDR PBR + Sky + Water + USGS Ortho + Meshes + VAT Crew ===
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main-pass-hdr"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.08, g: 0.16, b: 0.30, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            pass.set_bind_group(1, &self.scene_tex_bg, &[]);

            // 1. Sky dome
            pass.set_pipeline(&self.sky_pipeline);
            pass.draw(0..3, 0..1);

            // 2. Animated bay water (hidden at high cruise altitude so regional Great Lakes/ocean ortho shows!)
            if !(self.has_region && cam_pos.y > 420.0) {
                pass.set_pipeline(&self.water_pipeline);
                pass.set_vertex_buffer(0, self.water_vb.slice(..));
                pass.draw(0..6, 0..1);
            }

            // 2b. Coarse continental NE US / Great Lakes ortho & coastlines (fades in smoothly above 460 ft)
            if self.has_region && cam_pos.y > 140.0 {
                pass.set_pipeline(&self.region_pipeline);
                pass.set_bind_group(2, &self.region_bg, &[]);
                pass.set_vertex_buffer(0, self.region_vb.slice(..));
                pass.draw(0..6, 0..1);
            }

            // 2c. High-detail 3D NYC / Long Island / NJ Palisades coastline & elevation mesh
            if self.active_airport == sim_core::AirportId::Klga && self.has_nyc_terrain && cam_pos.y < 6000.0 && self.nyc_terrain_index_count > 0 {
                pass.set_pipeline(&self.nyc_terrain_pipeline);
                pass.set_bind_group(2, &self.nyc_terrain_bg, &[]);
                pass.set_vertex_buffer(0, self.nyc_terrain_vb.slice(..));
                pass.set_index_buffer(self.nyc_terrain_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.nyc_terrain_index_count, 0, 0..1);
            }
            // 2d. High-detail 3D Detroit Metro / Detroit River / Lake Erie / Lake St. Clair terrain mesh
            if self.active_airport == sim_core::AirportId::Kdtw && self.has_detroit_terrain && cam_pos.y < 6000.0 && self.detroit_terrain_index_count > 0 {
                pass.set_pipeline(&self.nyc_terrain_pipeline);
                pass.set_bind_group(2, &self.detroit_terrain_bg, &[]);
                pass.set_vertex_buffer(0, self.detroit_terrain_vb.slice(..));
                pass.set_index_buffer(self.detroit_terrain_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.detroit_terrain_index_count, 0, 0..1);
            }

            // 3. Real 2K USGS KLGA orthoimagery ground sheet (if loaded)
            if self.has_ortho {
                pass.set_pipeline(&self.ortho_pipeline);
                pass.set_vertex_buffer(0, self.ortho_vb.slice(..));
                pass.draw(0..6, 0..1);
            }

            // 4. Instanced airport geometry, vehicles, parkway traffic, Manhattan skyline & lights
            pass.set_pipeline(&self.scene_pipeline);
            pass.set_vertex_buffer(0, self.cube_vb.slice(..));
            pass.set_vertex_buffer(1, self.instance_vb.slice(..));
            pass.set_index_buffer(self.cube_ib.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..self.cube_index_count, 0, 0..self.scratch_instances.len() as u32);

            // 5. Detailed smooth-shaded KLGA landmark meshes (ATC Tower, arched skybridges, Terminal C roofs, Term A rotunda)
            pass.set_pipeline(&self.mesh_static_pipeline);
            pass.set_vertex_buffer(0, self.landmarks_vb.slice(..));
            pass.set_index_buffer(self.landmarks_ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.landmarks_index_count, 0, 0..1);

            // 6. Hero aircraft (textured glTF 2.0 A320.glb when loaded, else built-in AA A320)
            if self.has_hero_tex
                && let (Some(vb), Some(ib)) = (&self.hero_tex_vb, &self.hero_tex_ib)
            {
                pass.set_pipeline(&self.hero_tex_pipeline);
                pass.set_bind_group(2, &self.hero_tex_bg, &[]);
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.hero_tex_index_count, 0, 0..1);
                if !self.scratch_parked.is_empty() {
                    pass.set_pipeline(&self.parked_tex_pipeline);
                    pass.set_bind_group(2, &self.hero_tex_bg, &[]);
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.set_vertex_buffer(1, self.parked_inst_vb.slice(..));
                    pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.hero_tex_index_count, 0, 0..self.scratch_parked.len() as u32);
                }
            } else {
                pass.set_pipeline(&self.mesh_c172_pipeline);
                pass.set_vertex_buffer(0, self.c172_vb.slice(..));
                pass.set_index_buffer(self.c172_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.c172_index_count, 0, 0..1);
            }

            // 7. VAT-skinned ramp crew & Terminal B skybridge pedestrians
            if !self.scratch_vat_instances.is_empty() {
                pass.set_pipeline(&self.vat_pipeline);
                pass.set_vertex_buffer(0, self.vat_vb.slice(..));
                pass.set_vertex_buffer(1, self.vat_inst_vb.slice(..));
                pass.set_index_buffer(self.vat_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.vat_index_count, 0, 0..self.scratch_vat_instances.len() as u32);
            }

            // 8. Soft ground contact shadow decals
            if !self.scratch_shadow_instances.is_empty() {
                let count = self.scratch_shadow_instances.len().min(512) as u32;
                pass.set_pipeline(&self.shadow_pipeline);
                pass.set_vertex_buffer(0, self.cube_vb.slice(..));
                pass.set_vertex_buffer(1, self.shadow_vb.slice(..));
                pass.set_index_buffer(self.cube_ib.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..self.cube_index_count, 0, 0..count);
            }
        }

        // === PASS 3: Half-Res Separable Bloom + Photographic AgX Tone Mapping ===
        run_post_pass(&mut encoder, "bloom-prefilter", &self.bloom_a_view, &self.bloom_prefilter_pipeline, &self.post_bg_prefilter);
        run_post_pass(&mut encoder, "bloom-blur-h", &self.bloom_b_view, &self.bloom_blur_h_pipeline, &self.post_bg_blur_h);
        run_post_pass(&mut encoder, "bloom-blur-v", &self.bloom_a_view, &self.bloom_blur_v_pipeline, &self.post_bg_blur_v);
        run_post_pass(&mut encoder, "post-composite", view_target, &self.post_composite_pipeline, &self.post_bg_composite);

        self.queue.submit(std::iter::once(encoder.finish()));
        Ok(())
    }

    fn push_instance(&mut self, b: &BoxPart, cam_pos: DVec3, pitch_rad: f32, roll_rad: f32) {
        let rel = (b.center - cam_pos).as_vec3();
        let inst = BoxInstance {
            rel_center: rel.to_array(),
            mat_id: b.material as u32,
            size: [b.size.x as f32, b.size.y as f32, b.size.z as f32],
            yaw_rad: -(b.yaw_deg.to_radians() as f32),
            color: b.color,
            props: [b.roughness, b.metallic, pitch_rad, roll_rad],
        };
        if b.material == MaterialId::Shadow {
            self.scratch_shadow_instances.push(inst);
        } else {
            self.scratch_instances.push(inst);
        }
    }

    fn emit_c172_extras(&mut self, sim: &SimState, cam_pos: DVec3) {
        let ac = &sim.aircraft;
        let q: DQuat = ac.rotation_quat();
        let yaw_rad = -(ac.heading_deg.to_radians() as f32);

        // Only emit the C172 nose propeller if no custom A320.glb jet model is loaded
        if !self.has_hero_tex {
            let pitch_rad = ac.pitch_deg.to_radians() as f32;
            let prop_pos = ac.pos + q * DVec3::new(0.0, -0.05, -3.02);
            self.scratch_instances.push(BoxInstance {
                rel_center: (prop_pos - cam_pos).as_vec3().to_array(),
                mat_id: MaterialId::Steel as u32,
                size: [1.92, 0.12, 0.05],
                yaw_rad,
                color: [0.12, 0.12, 0.14, 1.0],
                props: [0.28, 0.65, pitch_rad, ac.prop_angle as f32],
            });
        }

        // Soft ground contact shadow scaled to A320 wingspan/length
        if ac.pos.y < 140.0 {
            let fade = (1.0 - (ac.pos.y - ac.gear_height_m) / 140.0).clamp(0.0, 1.0) as f32;
            let shadow_pos = DVec3::new(ac.pos.x, 0.05, ac.pos.z);
            let (sw, sl) = if self.has_hero_tex { (34.0, 36.0) } else { (10.8, 7.8) };
            self.scratch_shadow_instances.push(BoxInstance {
                rel_center: (shadow_pos - cam_pos).as_vec3().to_array(),
                mat_id: MaterialId::Shadow as u32,
                size: [sw, 0.02, sl],
                yaw_rad,
                color: [0.02, 0.02, 0.03, 0.34 * fade],
                props: [1.0, 0.0, 0.0, 0.0],
            });
        }

        // Exact amvlab A320.glb exterior lights (measured directly from normalized GLB bounds)
        let nav_l = ac.pos + q * DVec3::new(-17.68, 0.60, 3.74);
        let nav_r = ac.pos + q * DVec3::new(17.68, 0.60, 3.74);
        let tail_white = ac.pos + q * DVec3::new(0.0, -1.35, 18.25);
        let land_l = ac.pos + q * DVec3::new(-3.2, -3.55, -3.2);
        let land_r = ac.pos + q * DVec3::new(3.2, -3.55, -3.2);
        let beacon_top = ac.pos + q * DVec3::new(0.0, -0.35, -1.5);
        let beacon_bot = ac.pos + q * DVec3::new(0.0, -4.60, -1.5);

        self.scratch_lights.push(LightFixture { pos: nav_l, color: [1.0, 0.12, 0.08], size: 0.34, emissive_strength: 8.5 });
        self.scratch_lights.push(LightFixture { pos: nav_r, color: [0.12, 1.0, 0.28], size: 0.34, emissive_strength: 8.5 });
        self.scratch_lights.push(LightFixture { pos: tail_white, color: [1.0, 0.98, 0.94], size: 0.28, emissive_strength: 6.8 });
        self.scratch_lights.push(LightFixture { pos: land_l, color: [1.0, 0.96, 0.85], size: 0.38, emissive_strength: 7.5 });
        self.scratch_lights.push(LightFixture { pos: land_r, color: [1.0, 0.96, 0.85], size: 0.38, emissive_strength: 7.5 });

        // Airbus double-flash wingtip strobes
        let sp = (sim.elapsed_s * 1.1).fract();
        if sp < 0.05 || (sp > 0.12 && sp < 0.17) {
            let strobe_l = ac.pos + q * DVec3::new(-17.72, 0.65, 3.95);
            let strobe_r = ac.pos + q * DVec3::new(17.72, 0.65, 3.95);
            self.scratch_lights.push(LightFixture { pos: strobe_l, color: [1.0, 0.98, 1.0], size: 0.56, emissive_strength: 13.0 });
            self.scratch_lights.push(LightFixture { pos: strobe_r, color: [1.0, 0.98, 1.0], size: 0.56, emissive_strength: 13.0 });
        }
        // Rotating red anti-collision beacons (top + belly)
        if (sim.elapsed_s * 0.95).fract() < 0.10 {
            self.scratch_lights.push(LightFixture { pos: beacon_top, color: [1.0, 0.10, 0.08], size: 0.44, emissive_strength: 10.5 });
            self.scratch_lights.push(LightFixture { pos: beacon_bot, color: [1.0, 0.10, 0.08], size: 0.44, emissive_strength: 10.5 });
        }

        // Twin engine contrails above FL240 (smooth tapering vapor plumes behind both wing engines)
        let alt_ft = sim.altitude_ft();
        if alt_ft >= 24_000.0 && ac.speed_ms > 90.0 {
            let yaw_rad = sim_math::heading_to_yaw(ac.heading_deg) as f32;
            for i in 0..14 {
                let t = i as f32 / 13.0;
                let back_m = 4.5 + i as f64 * 12.5;
                let w = 0.72 + t * 2.4;
                let fade = 0.92 - t * 0.22;
                for side in [-5.75_f64, 5.75_f64] {
                    let wp = ac.pos + q * DVec3::new(side, -2.25 + (t as f64) * 1.4, back_m);
                    let rp = (wp - cam_pos).as_vec3();
                    self.scratch_instances.push(BoxInstance {
                        rel_center: rp.to_array(),
                        mat_id: MaterialId::Emissive as u32,
                        size: [w, w * 0.75, 11.5],
                        yaw_rad,
                        color: [fade, fade + 0.01, (fade + 0.03).min(1.0), 1.0],
                        props: [0.95, 0.0, 0.28, 0.0],
                    });
                }
            }
        }

        // Dual warm landing light cones extending ahead of the wing roots at dusk/night below 3,500 ft
        if alt_ft < 3_500.0 && sim.sun_direction().y < 0.26 {
            let ldg_l = ac.pos + q * DVec3::new(-3.2, -1.6, -16.0);
            let ldg_r = ac.pos + q * DVec3::new(3.2, -1.6, -16.0);
            self.scratch_lights.push(LightFixture { pos: ldg_l, color: [1.0, 0.94, 0.76], size: 1.4, emissive_strength: 7.5 });
            self.scratch_lights.push(LightFixture { pos: ldg_r, color: [1.0, 0.94, 0.76], size: 1.4, emissive_strength: 7.5 });
        }
    }
}

fn make_scene_tex_bg(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    csm_array_view: &wgpu::TextureView,
    csm_sampler: &wgpu::Sampler,
    ortho_view: &wgpu::TextureView,
    ortho_sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("scene-tex-bg"),
        layout: bgl,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(csm_array_view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(csm_sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(ortho_view) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(ortho_sampler) },
        ],
    })
}

fn create_rgba_texture(device: &wgpu::Device, queue: &wgpu::Queue, w: u32, h: u32, rgba: &[u8]) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ortho-rgba"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        rgba,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

#[allow(clippy::too_many_arguments)]
fn make_color_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vs: &str,
    fs: &str,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    format: wgpu::TextureFormat,
    cull_mode: Option<wgpu::Face>,
    depth_write: bool,
    depth_compare: wgpu::CompareFunction,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState { module: shader, entry_point: Some(vs), buffers, compilation_options: wgpu::PipelineCompilationOptions::default() },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState { cull_mode, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(depth_write),
            depth_compare: Some(depth_compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[allow(clippy::too_many_arguments)]
fn make_color_pipeline_blended(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vs: &str,
    fs: &str,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    format: wgpu::TextureFormat,
    depth_write: bool,
    depth_compare: wgpu::CompareFunction,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState { module: shader, entry_point: Some(vs), buffers, compilation_options: wgpu::PipelineCompilationOptions::default() },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(depth_write),
            depth_compare: Some(depth_compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn make_depth_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vs: &str,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState { module: shader, entry_point: Some(vs), buffers, compilation_options: wgpu::PipelineCompilationOptions::default() },
        fragment: None,
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState { constant: 2, slope_scale: 1.5, clamp: 0.0 },
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth-buffer"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_hdr_targets(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::TextureView, wgpu::TextureView, wgpu::TextureView, u32, u32) {
    let bw = (width / 2).max(1);
    let bh = (height / 2).max(1);
    let make = |label: &str, w: u32, h: u32| {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        tex.create_view(&wgpu::TextureViewDescriptor::default())
    };
    (make("hdr-color", width, height), make("bloom-a", bw, bh), make("bloom-b", bw, bh), bw, bh)
}

fn make_post_bgs(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    hdr: &wgpu::TextureView,
    bloom_a: &wgpu::TextureView,
    bloom_b: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    params: &wgpu::Buffer,
) -> (wgpu::BindGroup, wgpu::BindGroup, wgpu::BindGroup, wgpu::BindGroup) {
    let mk = |label: &str, src: &wgpu::TextureView, bloom: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(src) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(bloom) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: params.as_entire_binding() },
            ],
        })
    };
    (
        mk("post-prefilter-bg", hdr, hdr),
        mk("post-blur-h-bg", bloom_a, hdr),
        mk("post-blur-v-bg", bloom_b, hdr),
        mk("post-composite-bg", hdr, bloom_a),
    )
}

fn make_post_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fs: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_post"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn run_post_pass(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    target: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    bg: &wgpu::BindGroup,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bg, &[]);
    pass.draw(0..3, 0..1);
}

fn unit_cube_geometry() -> (Vec<CubeVertex>, Vec<u16>) {
    let h = 0.5_f32;
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0.0, 0.0, 1.0], [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]]),
        ([0.0, 0.0, -1.0], [[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]]),
        ([1.0, 0.0, 0.0], [[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]]),
        ([-1.0, 0.0, 0.0], [[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]]),
        ([0.0, 1.0, 0.0], [[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]]),
        ([0.0, -1.0, 0.0], [[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]]),
    ];
    let mut verts = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (i, (n, corners)) in faces.iter().enumerate() {
        let base = (i * 4) as u16;
        for p in corners {
            verts.push(CubeVertex { pos: *p, normal: *n });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (verts, indices)
}

#[cfg(target_arch = "wasm32")]
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    core: RendererCore,
}

#[cfg(target_arch = "wasm32")]
impl Renderer {
    pub async fn new(canvas: HtmlCanvasElement) -> Result<Self, String> {
        let width = canvas.width().max(1);
        let height = canvas.height().max(1);

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::BROWSER_WEBGPU,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(|e| format!("Failed to create WebGPU surface: {e:?}"))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|e| format!("No WebGPU adapter found: {e:?}"))?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("minisim-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::Performance,
                default_queue: wgpu::QueueDescriptor { label: Some("minisim-queue") },
                trace: wgpu::Trace::Off,
            })
            .await
            .map_err(|e| format!("Failed to request WebGPU device: {e:?}"))?;
        device.on_uncaptured_error(std::sync::Arc::new(|err| {
            log::error!("[WebGPU uncaptured error] {err}");
        }));
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| matches!(f, wgpu::TextureFormat::Rgba8UnormSrgb | wgpu::TextureFormat::Bgra8UnormSrgb))
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: caps.present_modes.first().copied().unwrap_or(wgpu::PresentMode::Fifo),
            alpha_mode: caps.alpha_modes[0],
            color_space: wgpu::SurfaceColorSpace::Srgb,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);
        let core = RendererCore::from_device(device, queue, format, width, height);
        Ok(Self { surface, config, core })
    }

    pub fn set_ortho_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.core.set_ortho_texture(width, height, rgba);
    }

    pub fn set_region_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.core.set_region_texture(width, height, rgba);
    }

    pub fn set_nyc_terrain_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.core.set_nyc_terrain_texture(width, height, rgba);
    }

    pub fn set_detroit_terrain_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.core.set_detroit_terrain_texture(width, height, rgba);
    }

    pub fn set_hero_aircraft_glb_textured(
        &mut self,
        glb_bytes: &[u8],
        tex_w: u32,
        tex_h: u32,
        tex_rgba: &[u8],
        target_length_m: f32,
        yaw_fix_rad: f32,
    ) -> Result<u32, String> {
        self.core.set_hero_aircraft_glb_textured(
            glb_bytes,
            tex_w,
            tex_h,
            tex_rgba,
            target_length_m,
            yaw_fix_rad,
        )
    }

    pub fn set_hero_aircraft_glb(
        &mut self,
        bytes: &[u8],
        target_length_m: f32,
        yaw_fix_rad: f32,
    ) -> Result<u32, String> {
        self.core
            .set_hero_aircraft_glb(bytes, target_length_m, yaw_fix_rad)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.core.device, &self.config);
        self.core.resize_depth(width, height);
    }

    pub fn render(&mut self, sim: &SimState, scene: &KlgaScene, actors: &ActorWorld) -> Result<(), String> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.core.device, &self.config);
                return Ok(());
            }
            _ => return Ok(()),
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.core.render_to_view(&view, sim, scene, actors)?;
        self.core.queue.present(frame);
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub struct OffscreenRenderer {
    pub width: u32,
    pub height: u32,
    pub error_count: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    color_tex: wgpu::Texture,
    color_view: wgpu::TextureView,
    readback_buf: wgpu::Buffer,
    padded_bytes_per_row: u32,
    pub core: RendererCore,
}

#[cfg(not(target_arch = "wasm32"))]
impl OffscreenRenderer {
    pub async fn new(width: u32, height: u32) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12 | wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|e| format!("No native GPU adapter found: {e:?}"))?;
        let info = adapter.get_info();
        println!("[sim-snapshot] Adapter: {} ({:?})", info.name, info.backend);

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("minisim-snapshot-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::Performance,
                default_queue: wgpu::QueueDescriptor { label: Some("minisim-snapshot-queue") },
                trace: wgpu::Trace::Off,
            })
            .await
            .map_err(|e| format!("Failed to request native device: {e:?}"))?;

        let error_count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let err_clone = error_count.clone();
        device.on_uncaptured_error(std::sync::Arc::new(move |err| {
            err_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            eprintln!("[wgpu validation error] {err}");
        }));

        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let color_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen-color"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let color_view = color_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let unpadded = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded.div_ceil(align) * align;
        let readback_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback-buf"),
            size: (padded_bytes_per_row * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let core = RendererCore::from_device(device, queue, format, width, height);
        Ok(Self {
            width,
            height,
            error_count,
            color_tex,
            color_view,
            readback_buf,
            padded_bytes_per_row,
            core,
        })
    }

    pub fn set_ortho_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.core.set_ortho_texture(width, height, rgba);
    }

    pub fn set_region_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.core.set_region_texture(width, height, rgba);
    }

    pub fn set_nyc_terrain_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.core.set_nyc_terrain_texture(width, height, rgba);
    }

    pub fn set_detroit_terrain_texture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.core.set_detroit_terrain_texture(width, height, rgba);
    }

    pub fn set_hero_aircraft_glb_textured(
        &mut self,
        glb_bytes: &[u8],
        tex_w: u32,
        tex_h: u32,
        tex_rgba: &[u8],
        target_length_m: f32,
        yaw_fix_rad: f32,
    ) -> Result<u32, String> {
        self.core.set_hero_aircraft_glb_textured(
            glb_bytes,
            tex_w,
            tex_h,
            tex_rgba,
            target_length_m,
            yaw_fix_rad,
        )
    }

    pub fn render_to_rgba(
        &mut self,
        sim: &SimState,
        scene: &KlgaScene,
        actors: &ActorWorld,
    ) -> Result<Vec<u8>, String> {
        self.core.render_to_view(&self.color_view, sim, scene, actors)?;

        let mut enc = self.core.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("readback-encoder"),
        });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.color_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback_buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d { width: self.width, height: self.height, depth_or_array_layers: 1 },
        );
        self.core.queue.submit(std::iter::once(enc.finish()));

        let slice = self.readback_buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = self.core.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv()
            .map_err(|e| format!("Readback channel failed: {e}"))?
            .map_err(|e| format!("Buffer map failed: {e:?}"))?;

        let data = slice
            .get_mapped_range()
            .map_err(|e| format!("Map range failed: {e:?}"))?;
        let mut out = vec![0u8; (self.width * self.height * 4) as usize];
        for y in 0..self.height as usize {
            let src_start = y * self.padded_bytes_per_row as usize;
            let dst_start = y * (self.width * 4) as usize;
            out[dst_start..dst_start + (self.width * 4) as usize]
                .copy_from_slice(&data[src_start..src_start + (self.width * 4) as usize]);
        }
        drop(data);
        self.readback_buf.unmap();
        Ok(out)
    }
}
