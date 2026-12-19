// minisim WGSL shader suite — Sky, Water, USGS Orthoimagery, CSM 3-Cascade Shadows,
// Detailed Multi-Part Meshes (Terminal B/C, Tower, C172), and VAT-Skinned Crew/Pedestrians.

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_vp_0: mat4x4<f32>,
    light_vp_1: mat4x4<f32>,
    light_vp_2: mat4x4<f32>,
    sun_dir: vec4<f32>,      // xyz normalized toward sun, w = time_s
    cam_pos: vec4<f32>,      // xyz local ENU meters, w = wetness
    day_factor: vec4<f32>,   // x = daylight, y = dusk, z = night, w = has_ortho (0 or 1)
    csm_splits: vec4<f32>,   // xyz cascade split distances, w = unused
    model_pos: vec4<f32>,    // xyz camera-relative C172 pos, w = yaw_rad
    model_rot: vec4<f32>,    // x = pitch_rad, y = roll_rad, z = prop_angle, w = active_cascade (shadow pass)
};

@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var vat_tex: texture_2d<f32>;

// Bound ONLY in main color pass (never during CSM shadow rendering!)
@group(1) @binding(0) var csm_tex: texture_depth_2d_array;
@group(1) @binding(1) var csm_sampler: sampler_comparison;
@group(1) @binding(2) var ortho_tex: texture_2d<f32>;
@group(1) @binding(3) var ortho_sampler: sampler;

struct CascadeUniform {
    cascade_idx: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
};
// Bound ONLY in CSM shadow pass (separate pipeline layout from main pass!)
@group(1) @binding(0) var<uniform> shadow_cfg: CascadeUniform;

// Precision-safe arithmetic hash (zero sin() banding/artifacts across Vulkan & mobile WebGPU)
fn hash21(p_in: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p_in.x, p_in.y, p_in.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// C2-continuous quintic value noise (eliminates grid creases in soft cumulus clouds)
fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(
        mix(hash21(i + vec2<f32>(0.0, 0.0)), hash21(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y
    );
}

fn fbm5(p_in: vec2<f32>) -> f32 {
    let rot = mat2x2<f32>(0.80, -0.60, 0.60, 0.80);
    var p = p_in;
    var val = 0.0;
    var amp = 0.50;
    for (var i: i32 = 0; i < 5; i = i + 1) {
        val += amp * noise2(p);
        p = rot * p * 2.04 + vec2<f32>(17.3, -11.9);
        amp *= 0.50;
    }
    return val;
}

fn sky_color(dir: vec3<f32>) -> vec3<f32> {
    let sun = normalize(frame.sun_dir.xyz);
    let daylight = frame.day_factor.x;
    let dusk = frame.day_factor.y;
    let night = frame.day_factor.z;

    let up = max(dir.y, 0.0);
    let horizon = pow(1.0 - up, 3.2);

    let day_zenith = vec3<f32>(0.038, 0.155, 0.56);
    let day_horizon = vec3<f32>(0.40, 0.57, 0.78);
    let dusk_zenith = vec3<f32>(0.075, 0.10, 0.28);
    let dusk_horizon = vec3<f32>(0.94, 0.39, 0.14);
    let night_zenith = vec3<f32>(0.008, 0.015, 0.042);
    let night_horizon = vec3<f32>(0.032, 0.048, 0.095);

    let zenith = day_zenith * daylight + dusk_zenith * dusk + night_zenith * night;
    let hor = day_horizon * daylight + dusk_horizon * dusk + night_horizon * night;

    var col = mix(zenith, hor, horizon);

    let mu = max(dot(normalize(dir), sun), 0.0);
    let mie = pow(mu, 10.0) * (0.35 + 0.75 * dusk) * (daylight + dusk);
    let sun_col = mix(vec3<f32>(1.0, 0.95, 0.85), vec3<f32>(1.0, 0.56, 0.24), dusk);
    col += sun_col * mie;

    let disc = smoothstep(0.99935, 0.9998, mu) * (daylight + dusk);
    col += sun_col * disc * 18.0;

    if (night > 0.05 && dir.y > 0.03) {
        let sp = floor(dir.xz / (dir.y + 0.15) * 180.0);
        let st = hash21(sp);
        if (st > 0.9965) {
            col += vec3<f32>(0.85, 0.90, 1.0) * (night * 0.9 * smoothstep(0.03, 0.25, dir.y));
        }
    }

    return max(col, vec3<f32>(0.004));
}

fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let e_in = max(x * 0.58, vec3<f32>(0.0));
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((e_in * (a * e_in + b)) / (e_in * (c * e_in + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn rot_euler(v: vec3<f32>, yaw: f32, pitch: f32, roll: f32) -> vec3<f32> {
    let cr = cos(roll);
    let sr = sin(roll);
    let r = vec3<f32>(v.x * cr - v.y * sr, v.x * sr + v.y * cr, v.z);
    let cp = cos(pitch);
    let sp = sin(pitch);
    let p = vec3<f32>(r.x, r.y * cp - r.z * sp, r.y * sp + r.z * cp);
    let cy = cos(yaw);
    let sy = sin(yaw);
    return vec3<f32>(p.x * cy + p.z * sy, p.y, -p.x * sy + p.z * cy);
}

fn light_vp_for(idx: u32) -> mat4x4<f32> {
    if (idx == 0u) { return frame.light_vp_0; }
    if (idx == 1u) { return frame.light_vp_1; }
    return frame.light_vp_2;
}

// 3-Cascade PCF 3x3 soft directional shadow sampling
fn sample_csm(rel_pos: vec3<f32>, normal: vec3<f32>) -> f32 {
    let dist = length(rel_pos);
    var layer: i32 = 2;
    if (dist < frame.csm_splits.x) {
        layer = 0;
    } else if (dist < frame.csm_splits.y) {
        layer = 1;
    }

    let lv = light_vp_for(u32(layer));
    let sun = normalize(frame.sun_dir.xyz);
    let ndl = max(dot(normal, sun), 0.0);
    let bias = max(0.0022 * (1.0 - ndl), 0.00055);
    let lclip = lv * vec4<f32>(rel_pos + normal * (0.15 + f32(layer) * 0.45), 1.0);
    let ndc = lclip.xyz / max(lclip.w, 1e-4);
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);

    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || ndc.z < 0.0 || ndc.z > 1.0) {
        return 1.0;
    }

    let texel = 1.0 / 1024.0;
    var sum = 0.0;
    for (var y: i32 = -1; y <= 1; y = y + 1) {
        for (var x: i32 = -1; x <= 1; x = x + 1) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel;
            sum += textureSampleCompareLevel(csm_tex, csm_sampler, uv + offset, layer, ndc.z - bias);
        }
    }
    return sum / 9.0;
}

// ============================================================================
// SKY DOME PASS
// ============================================================================

struct SkyOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ray_dir: vec3<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) idx: u32) -> SkyOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = pos[idx];
    let far_clip = frame.inv_view_proj * vec4<f32>(p.x, p.y, 1.0, 1.0);
    let safe_w = select(far_clip.w, 1e-6, abs(far_clip.w) < 1e-6);
    var out: SkyOut;
    out.pos = vec4<f32>(p.x, p.y, 0.999999, 1.0);
    out.ray_dir = far_clip.xyz / safe_w;
    return out;
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    let d = normalize(in.ray_dir);
    let sun = normalize(frame.sun_dir.xyz);
    let daylight = frame.day_factor.x;
    let dusk = frame.day_factor.y;
    let night = frame.day_factor.z;
    var col = sky_color(d);

    if (d.y > 0.02) {
        let t_wind = frame.sun_dir.w;
        let mu = max(dot(d, sun), 0.0);
        let horizon_fade = smoothstep(0.02, 0.24, d.y);

        // Layer 1: High-altitude soft wispy cirrus streaks
        let cirrus_uv = d.xz / (d.y + 0.16) * vec2<f32>(0.65, 1.35) + vec2<f32>(t_wind * 0.0018, t_wind * 0.0006);
        let cirrus_n = fbm5(cirrus_uv * 1.65);
        let cirrus = smoothstep(0.56, 0.88, cirrus_n) * horizon_fade * 0.34;
        let cirrus_col = mix(vec3<f32>(0.96, 0.98, 1.0), vec3<f32>(1.0, 0.68, 0.44), dusk);
        col = mix(col, cirrus_col * (daylight * 1.12 + dusk * 0.95 + night * 0.03), cirrus);

        // Layer 2: Soft volumetric-feeling FBM cumulus deck with directional sun lighting & silver lining
        let base_uv = d.xz / (d.y + 0.14) * 1.05 + vec2<f32>(t_wind * 0.0032, t_wind * 0.0014);
        let warp = vec2<f32>(fbm5(base_uv * 0.85 + vec2<f32>(3.1, 1.7)), fbm5(base_uv * 0.85 + vec2<f32>(-2.4, 5.2)));
        let warped_uv = base_uv + (warp - vec2<f32>(0.5)) * 0.55;
        let density_raw = fbm5(warped_uv * 1.55);
        let density = smoothstep(0.49, 0.78, density_raw);

        // Sample slightly toward the sun for cheap realistic cloud self-shadowing
        let sun_step = sun.xz * 0.11;
        let density_lit = smoothstep(0.49, 0.78, fbm5((warped_uv + sun_step) * 1.55));
        let shade = clamp(1.0 - (density_lit - density) * 1.35 - density * 0.28, 0.28, 1.0);

        let shadow_col = mix(vec3<f32>(0.44, 0.52, 0.66), vec3<f32>(0.36, 0.24, 0.34), dusk);
        let bright_col = mix(vec3<f32>(1.02, 1.01, 0.99), vec3<f32>(1.08, 0.66, 0.38), dusk);
        let silver_lining = pow(mu, 8.0) * (1.0 - density * 0.55) * 0.55 * (daylight + dusk);
        let cloud_light = (mix(shadow_col, bright_col, shade) + vec3<f32>(1.0, 0.88, 0.72) * silver_lining)
            * (daylight * 1.18 + dusk * 0.96 + night * 0.035);

        col = mix(col, cloud_light, density * horizon_fade * 0.72);
    }
    return vec4<f32>(col, 1.0);
}

// ============================================================================
// WATER PASS
// ============================================================================

struct WaterIn {
    @location(0) rel_pos: vec3<f32>,
};

struct WaterOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel_pos: vec3<f32>,
    @location(1) world_xz: vec2<f32>,
};

@vertex
fn vs_water(in: WaterIn) -> WaterOut {
    var out: WaterOut;
    out.pos = frame.view_proj * vec4<f32>(in.rel_pos, 1.0);
    out.rel_pos = in.rel_pos;
    out.world_xz = in.rel_pos.xz + frame.cam_pos.xz;
    return out;
}

@fragment
fn fs_water(in: WaterOut) -> @location(0) vec4<f32> {
    let t = frame.sun_dir.w;
    let p = in.world_xz;
    let dist = length(in.rel_pos);
    let w1 = noise2(p * 0.022 + vec2<f32>(t * 0.16, t * 0.09));
    let w2 = noise2(p * 0.055 + vec2<f32>(-t * 0.22, t * 0.14));
    let w3 = noise2(p * 0.14 + vec2<f32>(t * 0.30, -t * 0.18));
    let nx = (w1 - 0.5) * 0.07 + (w2 - 0.5) * 0.045 + (w3 - 0.5) * 0.028;
    let nz = (w2 - 0.5) * 0.07 - (w1 - 0.5) * 0.045 + (w3 - 0.5) * 0.028;
    let n = normalize(vec3<f32>(nx, 1.0, nz));

    let v = normalize(-in.rel_pos);
    let refl_dir = reflect(-v, n);
    let refl = sky_color(vec3<f32>(refl_dir.x, max(refl_dir.y, 0.01), refl_dir.z));
    let fresnel = 0.03 + 0.97 * pow(1.0 - max(dot(n, v), 0.0), 4.2);
    let deep = vec3<f32>(0.018, 0.048, 0.072) * (frame.day_factor.x * 1.1 + frame.day_factor.y * 0.65 + frame.day_factor.z * 0.25);

    let sun = normalize(frame.sun_dir.xyz);
    let h = normalize(sun + v);
    let spec = pow(max(dot(n, h), 0.0), 220.0) * (frame.day_factor.x + frame.day_factor.y * 1.2) * 3.8;
    let sun_col = mix(vec3<f32>(1.0, 0.96, 0.88), vec3<f32>(1.0, 0.58, 0.26), frame.day_factor.y);

    var col = mix(deep, refl, fresnel * 0.88) + sun_col * spec;
    let fog_amt = 1.0 - exp(-dist * 0.00011);
    let fog_col = sky_color(normalize(vec3<f32>(in.rel_pos.x, max(in.rel_pos.y, 0.02), in.rel_pos.z)));
    col = mix(col, fog_col, fog_amt);
    return vec4<f32>(col, 1.0);
}

// ============================================================================
// REAL USGS 2K ORTHOIMAGERY TERRAIN PASS
// ============================================================================

struct OrthoIn {
    @location(0) rel_pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

struct OrthoOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel_pos: vec3<f32>,
    @location(1) world_pos: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_ortho(in: OrthoIn) -> OrthoOut {
    var out: OrthoOut;
    out.pos = frame.view_proj * vec4<f32>(in.rel_pos, 1.0);
    out.rel_pos = in.rel_pos;
    out.world_pos = in.rel_pos + frame.cam_pos.xyz;
    out.uv = in.uv;
    return out;
}

@fragment
fn fs_ortho(in: OrthoOut) -> @location(0) vec4<f32> {
    let tex_sample = textureSample(ortho_tex, ortho_sampler, in.uv);
    let land_mask = tex_sample.a;
    if (land_mask < 0.03) {
        discard;
    }
    let n = vec3<f32>(0.0, 1.0, 0.0);
    let v = normalize(-in.rel_pos);
    let sun = normalize(frame.sun_dir.xyz);
    let daylight = frame.day_factor.x;
    let dusk = frame.day_factor.y;
    let wetness = frame.cam_pos.w;

    var albedo = tex_sample.rgb;
    // Two-scale micro-detail overlay so close-up satellite imagery & shorelines stay crisp
    let g_coarse = noise2(in.world_pos.xz * 0.42);
    let g_fine = noise2(in.world_pos.xz * 1.75);
    albedo *= 0.87 + g_coarse * 0.12 + g_fine * 0.07;
    if (wetness > 0.01) {
        albedo *= 1.0 - wetness * 0.25;
    }

    // Crisp shoreline riprap darkening + animated white foam surf line right along water edges
    let riprap = smoothstep(0.06, 0.26, land_mask) * (1.0 - smoothstep(0.26, 0.72, land_mask));
    let foam_band = smoothstep(0.04, 0.18, land_mask) * (1.0 - smoothstep(0.18, 0.44, land_mask));
    let foam_wave = 0.62 + 0.38 * sin(in.world_pos.x * 0.20 + in.world_pos.z * 0.16 + frame.sun_dir.w * 2.4);
    albedo = mix(albedo, albedo * 0.72, riprap * 0.35);
    albedo = mix(albedo, vec3<f32>(0.88, 0.92, 0.95), foam_band * foam_wave * 0.62);

    let ndl = max(dot(n, sun), 0.0);
    let sun_vis = smoothstep(-0.08, 0.14, sun.y);
    let shadow = sample_csm(in.rel_pos, n);
    let sun_col = mix(vec3<f32>(1.0, 0.95, 0.88), vec3<f32>(1.0, 0.52, 0.24), dusk) * (daylight * 1.15 + dusk * 0.95) * sun_vis;
    let sky_amb = mix(vec3<f32>(0.03, 0.045, 0.085), vec3<f32>(0.24, 0.32, 0.44), daylight + dusk * 0.45);

    var lit = albedo * (sky_amb + sun_col * ndl * mix(0.28, 1.0, shadow));

    // Smooth outer vignette fade into distant bay/terrain + sharper water mask shoreline alpha
    let edge = min(min(in.uv.x, 1.0 - in.uv.x), min(in.uv.y, 1.0 - in.uv.y));
    let alpha = smoothstep(0.06, 0.58, land_mask) * smoothstep(0.0, 0.13, edge) * frame.day_factor.w;

    let dist = length(in.rel_pos);
    let fog_amt = 1.0 - exp(-dist * 0.000095);
    let fog_col = sky_color(normalize(vec3<f32>(in.rel_pos.x, max(in.rel_pos.y, 0.02), in.rel_pos.z)));
    lit = mix(lit, fog_col, fog_amt);

    // Subtle puddle reflection on wet ground
    let fresnel = pow(1.0 - max(dot(n, v), 0.0), 4.0) * wetness * 0.28;
    lit += sky_color(reflect(-v, n)) * fresnel;

    return vec4<f32>(lit, alpha);
}

// ============================================================================
// INSTANCED PBR SCENE PASS (Airports, Runways, Piers, Buildings, Vehicles, Lights)
// ============================================================================

struct CubeVertex {
    @location(0) local_pos: vec3<f32>,
    @location(1) local_normal: vec3<f32>,
};

struct BoxInstance {
    @location(2) rel_center: vec3<f32>,
    @location(3) mat_id: u32,
    @location(4) size: vec3<f32>,
    @location(5) yaw_rad: f32,
    @location(6) color: vec4<f32>,
    @location(7) props: vec4<f32>,
};

struct SceneOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel_pos: vec3<f32>,
    @location(1) world_pos: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) color: vec4<f32>,
    @location(4) props: vec4<f32>,
    @location(5) @interpolate(flat) mat_id: u32,
    @location(6) local_pos: vec3<f32>,
    @location(7) size: vec3<f32>,
};

@vertex
fn vs_scene(vert: CubeVertex, inst: BoxInstance) -> SceneOut {
    let scaled = vert.local_pos * inst.size;
    let rotated = rot_euler(scaled, inst.yaw_rad, inst.props.z, inst.props.w);
    let rel_pos = inst.rel_center + rotated;
    let n = normalize(rot_euler(vert.local_normal, inst.yaw_rad, inst.props.z, inst.props.w));

    var out: SceneOut;
    out.pos = frame.view_proj * vec4<f32>(rel_pos, 1.0);
    out.rel_pos = rel_pos;
    out.world_pos = rel_pos + frame.cam_pos.xyz;
    out.normal = n;
    out.color = inst.color;
    out.props = inst.props;
    out.mat_id = inst.mat_id;
    out.local_pos = vert.local_pos;
    out.size = inst.size;
    return out;
}

@vertex
fn vs_shadow_box(vert: CubeVertex, inst: BoxInstance) -> @builtin(position) vec4<f32> {
    if (inst.mat_id == 11u || inst.mat_id == 13u) {
        return vec4<f32>(0.0, 0.0, -2.0, 1.0);
    }
    let scaled = vert.local_pos * inst.size;
    let rotated = rot_euler(scaled, inst.yaw_rad, inst.props.z, inst.props.w);
    let rel_pos = inst.rel_center + rotated;
    let lv = light_vp_for(shadow_cfg.cascade_idx);
    return lv * vec4<f32>(rel_pos, 1.0);
}

fn shade_pbr(
    rel_pos: vec3<f32>,
    world_pos: vec3<f32>,
    normal: vec3<f32>,
    base_color: vec3<f32>,
    rough_in: f32,
    metal_in: f32,
    mat_id: u32,
) -> vec3<f32> {
    let n = normalize(normal);
    let v = normalize(-rel_pos);
    let sun = normalize(frame.sun_dir.xyz);
    let daylight = frame.day_factor.x;
    let dusk = frame.day_factor.y;
    let night = frame.day_factor.z;
    let wetness = frame.cam_pos.w;

    var albedo = base_color;
    var rough = clamp(rough_in, 0.06, 1.0);
    var metallic = clamp(metal_in, 0.0, 1.0);
    var emissive = vec3<f32>(0.0);

    if (mat_id == 0u || mat_id == 8u) {
        let grain = noise2(world_pos.xz * 0.9);
        let asphalt_patch = noise2(world_pos.xz * 0.045);
        albedo *= 0.84 + grain * 0.16 + asphalt_patch * 0.12;
        if (n.y > 0.7 && wetness > 0.01) {
            let puddle = smoothstep(0.45, 0.78, noise2(world_pos.xz * 0.032)) * wetness;
            albedo *= 1.0 - wetness * 0.34;
            rough = mix(rough, 0.09, puddle * 0.9);
        }
    } else if (mat_id == 1u) {
        let gx = abs(fract(world_pos.x / 6.0) - 0.5);
        let gz = abs(fract(world_pos.z / 6.0) - 0.5);
        let seam = smoothstep(0.47, 0.495, max(gx, gz));
        let tint = 0.93 + hash21(floor(world_pos.xz / 6.0)) * 0.12;
        // Subtle gravel/tar membrane texture for flat building roofs & concrete decks
        let roof_noise = noise2(world_pos.xz * 0.35);
        albedo *= tint * (1.0 - seam * 0.28) * (0.90 + roof_noise * 0.16);
        if (n.y > 0.7 && wetness > 0.01) {
            albedo *= 1.0 - wetness * 0.26;
            rough = mix(rough, 0.18, wetness * 0.65);
        }
    } else if (mat_id == 4u) {
        let g1 = noise2(world_pos.xz * 0.018);
        let g2 = noise2(world_pos.xz * 0.22);
        albedo *= 0.80 + g1 * 0.28 + g2 * 0.12;
    } else if (mat_id == 5u || mat_id == 9u) {
        let vertical = abs(n.y) < 0.45;
        if (vertical) {
            let tang = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n));
            let u = dot(world_pos, tang);
            let wy = world_pos.y;
            let cell_u = select(4.2, 6.2, mat_id == 9u);
            let cell_v = select(4.6, 4.2, mat_id == 9u);
            let fu = fract(u / cell_u);
            let fv = fract(wy / cell_v);
            let mullion = smoothstep(0.42, 0.47, max(abs(fu - 0.5), abs(fv - 0.5)));
            let room_seed = hash21(floor(vec2<f32>(u / cell_u, wy / cell_v)));
            let floor_seed = hash21(vec2<f32>(floor(wy / cell_v), 17.3));
            let is_lit = smoothstep(select(0.32, 0.58, mat_id == 9u), 0.88, room_seed) * smoothstep(0.20, 0.75, floor_seed);

            // Interior parallax mapping for Terminal B/C glass & skybridges (depth rooms at zero geo cost!)
            var room_col = vec3<f32>(0.08, 0.11, 0.16);
            if (mat_id == 5u) {
                let v_tan = dot(-v, tang);
                let v_up = -v.y;
                let depth_u = clamp(fu + v_tan * 0.45, 0.0, 1.0);
                let depth_v = clamp(fv + v_up * 0.35, 0.0, 1.0);
                // Ceiling light strip (top), dark floor slab (bottom), recessed structural wall (mid)
                let ceil_glow = smoothstep(0.72, 0.92, depth_v) * (0.45 + 0.55 * is_lit);
                let col_pillar = 1.0 - smoothstep(0.06, 0.12, abs(depth_u - 0.5));
                let floor_shade = smoothstep(0.0, 0.25, depth_v);
                room_col = mix(vec3<f32>(0.10, 0.12, 0.15), vec3<f32>(0.30, 0.32, 0.36), floor_shade);
                room_col *= 1.0 - col_pillar * 0.45;
                room_col += vec3<f32>(1.0, 0.86, 0.62) * ceil_glow * 0.65;
            }

            let night_glow = (night * 1.15 + dusk * 0.55 + select(0.14, 0.03, mat_id == 9u)) * is_lit * (1.0 - mullion);
            let warm = mix(vec3<f32>(1.0, 0.78, 0.46), vec3<f32>(0.76, 0.88, 1.0), room_seed * 0.25);
            emissive = warm * night_glow * select(0.95, 1.25, mat_id == 9u);
            albedo = mix(mix(albedo * 0.42, room_col, 0.55), albedo * 0.22, mullion);
            rough = mix(0.08, 0.60, mullion);
            metallic = mix(0.45, 0.20, mullion);
        }
    } else if (mat_id == 6u) {
        // Architectural procedural facade for Queens/Astoria/Flushing/Rikers & Terminal A limestone
        let vertical = abs(n.y) < 0.45;
        if (vertical) {
            let tang = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n));
            let u = dot(world_pos, tang);
            let wy = world_pos.y;

            // Brick / masonry horizontal course grain + subtle weathering
            let brick_row = sin(wy * 9.5) * 0.03;
            let weather = noise2(vec2<f32>(u * 0.14, wy * 0.18));
            var wall_col = albedo * (0.86 + weather * 0.20 + brick_row);

            // Darker ground-floor storefront / plinth band
            let plinth = 1.0 - smoothstep(2.8, 3.6, wy);
            wall_col = mix(wall_col, wall_col * 0.62, plinth);

            // Clean apartment/office window grid with recessed dark glass & light sill
            let cell_u = 3.8;
            let cell_v = 3.4;
            let fu = fract(u / cell_u);
            let fv = fract(wy / cell_v);
            let in_x = smoothstep(0.22, 0.26, fu) * (1.0 - smoothstep(0.74, 0.78, fu));
            let in_y = smoothstep(0.28, 0.33, fv) * (1.0 - smoothstep(0.78, 0.83, fv));
            let win_mask = in_x * in_y * smoothstep(1.2, 1.8, wy);

            // Subtle floor spandrel line & thin stone sill highlight under each window
            let sill = in_x * smoothstep(0.21, 0.25, fv) * (1.0 - smoothstep(0.27, 0.30, fv)) * smoothstep(1.2, 1.8, wy);
            let spandrel = smoothstep(0.92, 0.98, fv);
            wall_col = mix(wall_col, wall_col * 1.18, sill * 0.75);
            wall_col = mix(wall_col, wall_col * 0.78, spandrel * 0.45);

            // Deterministic lit windows at dusk & night
            let win_id = floor(vec2<f32>(u / cell_u, wy / cell_v));
            let wseed = hash21(win_id + vec2<f32>(floor(world_pos.x * 0.05), floor(world_pos.z * 0.05)));
            let is_lit = smoothstep(0.56, 0.92, wseed);
            let warm = mix(vec3<f32>(1.0, 0.76, 0.44), vec3<f32>(0.84, 0.90, 1.0), wseed * 0.32);
            let glow = (night * 1.15 + dusk * 0.55) * is_lit * win_mask;
            emissive = warm * glow * 0.92;

            let glass_col = vec3<f32>(0.09, 0.13, 0.19) * (0.85 + wseed * 0.3);
            albedo = mix(wall_col, glass_col, win_mask * 0.86);
            rough = mix(rough, 0.14, win_mask);
            metallic = mix(metallic, 0.28, win_mask);
        }
    } else if (mat_id == 3u) {
        let skid = noise2(vec2<f32>(world_pos.x * 0.35, world_pos.z * 0.04));
        albedo *= 0.65 + skid * 0.55;
    }

    let ndl = max(dot(n, sun), 0.0);
    let sun_vis = smoothstep(-0.08, 0.14, sun.y);
    let shadow = sample_csm(rel_pos, n);
    let sun_col = mix(vec3<f32>(1.0, 0.95, 0.88), vec3<f32>(1.0, 0.52, 0.24), dusk) * (daylight * 1.35 + dusk * 1.05) * sun_vis;

    let sky_amb = mix(vec3<f32>(0.025, 0.04, 0.075), vec3<f32>(0.22, 0.30, 0.42), daylight + dusk * 0.45);
    let gnd_amb = mix(vec3<f32>(0.015, 0.018, 0.025), vec3<f32>(0.12, 0.11, 0.10), daylight + dusk * 0.4);
    let base_ao = select(1.0, mix(0.58, 1.0, smoothstep(0.0, 2.8, world_pos.y)), abs(n.y) < 0.55 && world_pos.y >= -0.5);
    let hemi = mix(gnd_amb, sky_amb, n.y * 0.5 + 0.5) * base_ao;

    let h = normalize(sun + v);
    let shininess = mix(180.0, 6.0, rough * rough);
    let spec_strength = mix(0.04, 0.9, metallic) + (1.0 - rough) * 0.35;
    let spec = pow(max(dot(n, h), 0.0), shininess) * ndl * spec_strength * shadow;

    let fresnel = pow(1.0 - max(dot(n, v), 0.0), 4.0) * (1.0 - rough * 0.85);
    let refl_sky = sky_color(reflect(-v, n)) * fresnel * (0.28 + metallic * 0.6);

    var lit = albedo * (hemi + sun_col * ndl * (1.0 - metallic * 0.65) * mix(0.28, 1.0, shadow))
        + sun_col * spec
        + refl_sky
        + emissive;

    let dist = length(rel_pos);
    // Keep Manhattan skyscrapers reading crisply through golden sunset atmospheric haze
    let fog_density = select(0.000072, 0.000046, mat_id == 9u);
    let fog_amt = 1.0 - exp(-dist * fog_density);
    let fog_col = sky_color(normalize(vec3<f32>(rel_pos.x, max(rel_pos.y, 0.02), rel_pos.z)));
    return mix(lit, fog_col, fog_amt);
}

@fragment
fn fs_scene(in: SceneOut) -> @location(0) vec4<f32> {
    if (in.mat_id == 11u) {
        let glow = in.color.rgb * in.props.x;
        let dist = length(in.rel_pos);
        let fog_amt = 1.0 - exp(-dist * 0.00004);
        let fog_col = sky_color(normalize(in.rel_pos));
        return vec4<f32>(mix(glow, fog_col, fog_amt), 1.0);
    }

    if (in.mat_id == 13u) {
        let d = length(in.local_pos.xz * 2.0);
        let alpha = smoothstep(1.0, 0.15, d) * in.color.a * (0.35 + frame.day_factor.x * 0.35);
        return vec4<f32>(0.01, 0.015, 0.025, alpha);
    }

    let lit = shade_pbr(in.rel_pos, in.world_pos, in.normal, in.color.rgb, in.props.x, in.props.y, in.mat_id);
    return vec4<f32>(lit, in.color.a);
}

// ============================================================================
// DETAILED MULTI-PART MESH PASS (C172 Skyhawk & KLGA Landmarks)
// ============================================================================

struct MeshIn {
    @location(0) local_pos: vec3<f32>,
    @location(1) local_normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) props: vec4<f32>, // x = rough, y = metal, z = mat_id
};

@vertex
fn vs_mesh_static(in: MeshIn) -> SceneOut {
    let rel_pos = in.local_pos - frame.cam_pos.xyz;
    var out: SceneOut;
    out.pos = frame.view_proj * vec4<f32>(rel_pos, 1.0);
    out.rel_pos = rel_pos;
    out.world_pos = in.local_pos;
    out.normal = in.local_normal;
    out.color = in.color;
    out.props = in.props;
    out.mat_id = u32(in.props.z + 0.5);
    out.local_pos = in.local_pos;
    out.size = vec3<f32>(1.0);
    return out;
}

@vertex
fn vs_shadow_mesh_static(in: MeshIn) -> @builtin(position) vec4<f32> {
    let rel_pos = in.local_pos - frame.cam_pos.xyz;
    let lv = light_vp_for(shadow_cfg.cascade_idx);
    return lv * vec4<f32>(rel_pos, 1.0);
}

@vertex
fn vs_mesh_c172(in: MeshIn) -> SceneOut {
    let yaw = frame.model_pos.w;
    let pitch = frame.model_rot.x;
    let roll = frame.model_rot.y;
    let rotated = rot_euler(in.local_pos, yaw, pitch, roll);
    let rel_pos = frame.model_pos.xyz + rotated;
    let n = normalize(rot_euler(in.local_normal, yaw, pitch, roll));

    var out: SceneOut;
    out.pos = frame.view_proj * vec4<f32>(rel_pos, 1.0);
    out.rel_pos = rel_pos;
    out.world_pos = rel_pos + frame.cam_pos.xyz;
    out.normal = n;
    out.color = in.color;
    out.props = in.props;
    out.mat_id = u32(in.props.z + 0.5);
    out.local_pos = in.local_pos;
    out.size = vec3<f32>(1.0);
    return out;
}

@vertex
fn vs_shadow_c172(in: MeshIn) -> @builtin(position) vec4<f32> {
    let yaw = frame.model_pos.w;
    let pitch = frame.model_rot.x;
    let roll = frame.model_rot.y;
    let rotated = rot_euler(in.local_pos, yaw, pitch, roll);
    let rel_pos = frame.model_pos.xyz + rotated;
    let lv = light_vp_for(shadow_cfg.cascade_idx);
    return lv * vec4<f32>(rel_pos, 1.0);
}

// ============================================================================
// VAT-SKINNED HUMANOID PASS (Ramp Crew & Skybridge Pedestrians)
// ============================================================================

struct VatIn {
    @location(0) uv_index: u32,
    @location(1) color: vec4<f32>,
    @location(2) part_kind: u32,
    @location(3) inst_rel_pos: vec3<f32>,
    @location(4) inst_yaw: f32,
    @location(5) inst_vest_color: vec4<f32>,
    @location(6) inst_anim: vec4<f32>, // x = clip_idx, y = phase [0..1], z = scale
};

struct VatOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel_pos: vec3<f32>,
    @location(1) world_pos: vec3<f32>,
    @location(2) color: vec4<f32>,
};

fn vat_sample_pos(uv_index: u32, clip_f: f32, phase: f32) -> vec3<f32> {
    let clip = i32(clip_f);
    let frame_f = fract(phase) * 24.0;
    let f0 = i32(floor(frame_f)) % 24;
    let f1 = (f0 + 1) % 24;
    let blend = fract(frame_f);

    let r0 = clip * 24 + f0;
    let r1 = clip * 24 + f1;
    let p0 = textureLoad(vat_tex, vec2<i32>(i32(uv_index), r0), 0).xyz;
    let p1 = textureLoad(vat_tex, vec2<i32>(i32(uv_index), r1), 0).xyz;
    return mix(p0, p1, blend);
}

@vertex
fn vs_vat(in: VatIn) -> VatOut {
    let local_p = vat_sample_pos(in.uv_index, in.inst_anim.x, in.inst_anim.y) * in.inst_anim.z;
    let rotated = rot_euler(local_p, in.inst_yaw, 0.0, 0.0);
    let rel_pos = in.inst_rel_pos + rotated;
    let col = select(in.color, in.inst_vest_color, in.part_kind == 1u);

    var out: VatOut;
    out.pos = frame.view_proj * vec4<f32>(rel_pos, 1.0);
    out.rel_pos = rel_pos;
    out.world_pos = rel_pos + frame.cam_pos.xyz;
    out.color = col;
    return out;
}

@vertex
fn vs_shadow_vat(in: VatIn) -> @builtin(position) vec4<f32> {
    let local_p = vat_sample_pos(in.uv_index, in.inst_anim.x, in.inst_anim.y) * in.inst_anim.z;
    let rotated = rot_euler(local_p, in.inst_yaw, 0.0, 0.0);
    let rel_pos = in.inst_rel_pos + rotated;
    let lv = light_vp_for(shadow_cfg.cascade_idx);
    return lv * vec4<f32>(rel_pos, 1.0);
}

@fragment
fn fs_vat(in: VatOut) -> @location(0) vec4<f32> {
    // Reconstruct crisp facet normal from screen-space derivatives
    let dx = dpdx(in.world_pos);
    let dy = dpdy(in.world_pos);
    let n = normalize(cross(dx, dy));
    let lit = shade_pbr(in.rel_pos, in.world_pos, n, in.color.rgb, 0.72, 0.05, 12u);
    return vec4<f32>(lit, 1.0);
}

// ============================================================================
// TEXTURED GLTF/GLB HERO AIRCRAFT PASS (e.g. amvlab A320.glb CC BY 4.0)
// ============================================================================

@group(2) @binding(0) var hero_tex: texture_2d<f32>;
@group(2) @binding(1) var hero_sampler: sampler;

struct HeroTexIn {
    @location(0) local_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct HeroTexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel_pos: vec3<f32>,
    @location(1) world_pos: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) uv: vec2<f32>,
};

@vertex
fn vs_hero_tex(in: HeroTexIn) -> HeroTexOut {
    let yaw = frame.model_pos.w;
    let pitch = frame.model_rot.x;
    let roll = frame.model_rot.y;
    let rotated = rot_euler(in.local_pos, yaw, pitch, roll);
    let rel_pos = frame.model_pos.xyz + rotated;
    let n_rot = normalize(rot_euler(in.normal, yaw, pitch, roll));

    var out: HeroTexOut;
    out.pos = frame.view_proj * vec4<f32>(rel_pos, 1.0);
    out.rel_pos = rel_pos;
    out.world_pos = rel_pos + frame.cam_pos.xyz;
    out.normal = n_rot;
    out.uv = in.uv;
    return out;
}

@vertex
fn vs_shadow_hero_tex(in: HeroTexIn) -> @builtin(position) vec4<f32> {
    let yaw = frame.model_pos.w;
    let pitch = frame.model_rot.x;
    let roll = frame.model_rot.y;
    let rotated = rot_euler(in.local_pos, yaw, pitch, roll);
    let rel_pos = frame.model_pos.xyz + rotated;
    let lv = light_vp_for(shadow_cfg.cascade_idx);
    return lv * vec4<f32>(rel_pos, 1.0);
}

@fragment
fn fs_hero_tex(in: HeroTexOut) -> @location(0) vec4<f32> {
    let albedo = textureSample(hero_tex, hero_sampler, in.uv).rgb;
    let lit = shade_pbr(in.rel_pos, in.world_pos, in.normal, albedo, 0.24, 0.30, 10u);
    return vec4<f32>(lit, 1.0);
}

struct ParkedInstIn {
    @location(3) inst_rel_pos: vec3<f32>,
    @location(4) inst_yaw: f32,
};

@vertex
fn vs_parked_tex(in: HeroTexIn, inst: ParkedInstIn) -> HeroTexOut {
    let rotated = rot_euler(in.local_pos, inst.inst_yaw, 0.0, 0.0);
    let rel_pos = inst.inst_rel_pos + rotated;
    let n_rot = normalize(rot_euler(in.normal, inst.inst_yaw, 0.0, 0.0));

    var out: HeroTexOut;
    out.pos = frame.view_proj * vec4<f32>(rel_pos, 1.0);
    out.rel_pos = rel_pos;
    out.world_pos = rel_pos + frame.cam_pos.xyz;
    out.normal = n_rot;
    out.uv = in.uv;
    return out;
}

@vertex
fn vs_shadow_parked_tex(in: HeroTexIn, inst: ParkedInstIn) -> @builtin(position) vec4<f32> {
    let rotated = rot_euler(in.local_pos, inst.inst_yaw, 0.0, 0.0);
    let rel_pos = inst.inst_rel_pos + rotated;
    let lv = light_vp_for(shadow_cfg.cascade_idx);
    return lv * vec4<f32>(rel_pos, 1.0);
}

// ============================================================================
// COARSE CONTINENTAL ORTHO & COASTLINES (NE US / Great Lakes cruise corridor)
// ============================================================================

@fragment
fn fs_region(in: OrthoOut) -> @location(0) vec4<f32> {
    // Clamp edges smoothly so continental sheet fades cleanly into horizon haze
    let uv = clamp(in.uv, vec2<f32>(0.002), vec2<f32>(0.998));
    var albedo = textureSample(hero_tex, hero_sampler, uv).rgb;
    let n = vec3<f32>(0.0, 1.0, 0.0);
    let v = normalize(-in.rel_pos);
    let sun = normalize(frame.sun_dir.xyz);
    let daylight = frame.day_factor.x;
    let dusk = frame.day_factor.y;

    // Detect Great Lakes & Atlantic Ocean pixels via blue/cyan dominance for sun-glint reflections
    let water_hint = clamp((albedo.b - max(albedo.r, albedo.g * 0.92)) * 5.2, 0.0, 1.0);
    let refl = sky_color(reflect(-v, n));
    let fresnel = pow(1.0 - max(dot(n, v), 0.0), 4.0) * water_hint;
    let sun_spec = pow(max(dot(reflect(-sun, n), v), 0.0), 48.0) * water_hint * (daylight + dusk * 0.9) * 0.9;

    let ndl = max(dot(n, sun), 0.0);
    let sun_col = mix(vec3<f32>(1.0, 0.95, 0.88), vec3<f32>(1.0, 0.52, 0.24), dusk) * (daylight * 1.15 + dusk * 0.95);
    let sky_amb = mix(vec3<f32>(0.03, 0.045, 0.085), vec3<f32>(0.24, 0.32, 0.44), daylight + dusk * 0.45);
    var lit = albedo * (sky_amb + sun_col * ndl);
    lit = mix(lit, refl, fresnel * 0.55) + sun_col * sun_spec;

    // Scattered high-altitude undercast cumulus wisps when cruising above ~FL140
    let cloud_alt = smoothstep(3800.0, 6800.0, frame.cam_pos.y);
    if (cloud_alt > 0.01) {
        let cu_uv = in.uv * 28.0 + vec2<f32>(frame.day_factor.z * 0.012, -frame.day_factor.z * 0.005);
        let warp = vec2<f32>(fbm5(cu_uv * 0.65), fbm5(cu_uv * 0.65 + vec2<f32>(4.2, 1.7)));
        let puff = smoothstep(0.54, 0.78, fbm5(cu_uv + warp * 0.85));
        let c_col = mix(vec3<f32>(0.22, 0.28, 0.40), vec3<f32>(0.98, 0.96, 0.94), daylight)
                  + vec3<f32>(0.28, 0.14, 0.04) * dusk;
        lit = mix(lit, c_col, puff * cloud_alt * 0.46);
    }

    // Smooth crisp aerial perspective haze matching clear FL280 flight deck visibility
    let dist = length(in.rel_pos);
    let fog_amt = 1.0 - exp(-dist * 0.0000072);
    let fog_col = sky_color(normalize(vec3<f32>(in.rel_pos.x, max(in.rel_pos.y, 0.04), in.rel_pos.z)));
    lit = mix(lit, fog_col, fog_amt);

    // Fade in smoothly above 140 m (~460 ft) so airport 2K ortho owns takeoff/landing
    let alt_fade = smoothstep(140.0, 580.0, frame.cam_pos.y);
    return vec4<f32>(lit, alt_fade);
}

// ============================================================================
// HIGH-DETAIL 3D COASTLINE & ELEVATION TERRAIN (NYC / Long Island / NJ Palisades)
// ============================================================================

@vertex
fn vs_nyc_terrain(in: HeroTexIn) -> HeroTexOut {
    let rel_pos = in.local_pos - frame.cam_pos.xyz;
    var out: HeroTexOut;
    out.pos = frame.view_proj * vec4<f32>(rel_pos, 1.0);
    out.rel_pos = rel_pos;
    out.world_pos = in.local_pos;
    out.normal = normalize(in.normal);
    out.uv = in.uv;
    return out;
}

@fragment
fn fs_nyc_terrain(in: HeroTexOut) -> @location(0) vec4<f32> {
    let uv = clamp(in.uv, vec2<f32>(0.001), vec2<f32>(0.999));
    var albedo = textureSample(hero_tex, hero_sampler, uv).rgb;
    // Slight ground micro-variation so low-altitude Queens/LI/NJ terrain doesn't look flat
    let micro = fbm5(in.world_pos.xz * 0.032) - 0.5;
    albedo = clamp(albedo * (1.0 + micro * 0.14), vec3<f32>(0.0), vec3<f32>(1.0));

    let n = normalize(in.normal);
    let sun = normalize(frame.sun_dir.xyz);
    let daylight = frame.day_factor.x;
    let dusk = frame.day_factor.y;
    let night = max(0.0, 1.0 - daylight - dusk * 0.65);

    let ndl = max(dot(n, sun), 0.0);
    let sun_col = mix(vec3<f32>(1.0, 0.96, 0.90), vec3<f32>(1.0, 0.54, 0.25), dusk) * (daylight * 1.35 + dusk * 1.10);
    let sky_amb = mix(vec3<f32>(0.025, 0.04, 0.075), vec3<f32>(0.26, 0.34, 0.46), daylight + dusk * 0.42);
    // Warm subtle city glow at night on land pixels
    let city_glow = vec3<f32>(0.95, 0.62, 0.28) * night * clamp(fbm5(in.world_pos.xz * 0.008) - 0.35, 0.0, 0.6) * 0.45;
    var lit = albedo * (sky_amb + sun_col * ndl) + city_glow;

    // Gentle aerial perspective haze matching Manhattan skyline
    let dist = length(in.rel_pos);
    let fog_amt = 1.0 - exp(-dist * 0.000038);
    let fog_col = sky_color(normalize(vec3<f32>(in.rel_pos.x, max(in.rel_pos.y, 0.03), in.rel_pos.z)));
    lit = mix(lit, fog_col, fog_amt);

    // Subtle cliff face darkening so NJ Palisades ridges pop with topographic relief
    let slope = clamp(1.0 - n.y, 0.0, 1.0);
    lit *= mix(1.0, 0.80, smoothstep(0.06, 0.28, slope));

    return vec4<f32>(lit, 1.0);
}
