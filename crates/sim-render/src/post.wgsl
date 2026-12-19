// HDR Separable Bloom + Photographic AgX Tone Mapping post-processing shader.

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var bloom_tex: texture_2d<f32>;
@group(0) @binding(2) var post_sampler: sampler;

struct PostParams {
    texel_size: vec2<f32>,   // 1.0 / (bloom_w, bloom_h)
    bloom_threshold: f32,
    bloom_strength: f32,
    exposure: f32,
    pad0: f32,
    pad1: f32,
    pad2: f32,
};
@group(0) @binding(3) var<uniform> params: PostParams;

struct PostOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_post(@builtin(vertex_index) idx: u32) -> PostOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = pos[idx];
    var out: PostOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

@fragment
fn fs_bloom_prefilter(in: PostOut) -> @location(0) vec4<f32> {
    let col = max(textureSample(src_tex, post_sampler, in.uv).rgb, vec3<f32>(0.0));
    let luma = max(col.r, max(col.g, col.b));
    let knee = 0.55;
    let soft = clamp(luma - params.bloom_threshold + knee, 0.0, 2.0 * knee);
    let contrib = max(luma - params.bloom_threshold, (soft * soft) / (4.0 * knee + 1e-4));
    let weight = contrib / max(luma, 1e-4);
    return vec4<f32>(col * weight, 1.0);
}

fn blur_1d(uv: vec2<f32>, dir: vec2<f32>) -> vec3<f32> {
    let w0 = 0.22702703;
    let w1 = 0.19459459;
    let w2 = 0.12162162;
    let w3 = 0.05405405;
    let w4 = 0.01621622;
    var acc = textureSample(src_tex, post_sampler, uv).rgb * w0;
    acc += (textureSample(src_tex, post_sampler, uv + dir * 1.0).rgb
          + textureSample(src_tex, post_sampler, uv - dir * 1.0).rgb) * w1;
    acc += (textureSample(src_tex, post_sampler, uv + dir * 2.0).rgb
          + textureSample(src_tex, post_sampler, uv - dir * 2.0).rgb) * w2;
    acc += (textureSample(src_tex, post_sampler, uv + dir * 3.0).rgb
          + textureSample(src_tex, post_sampler, uv - dir * 3.0).rgb) * w3;
    acc += (textureSample(src_tex, post_sampler, uv + dir * 4.0).rgb
          + textureSample(src_tex, post_sampler, uv - dir * 4.0).rgb) * w4;
    return acc;
}

@fragment
fn fs_bloom_blur_h(in: PostOut) -> @location(0) vec4<f32> {
    return vec4<f32>(blur_1d(in.uv, vec2<f32>(params.texel_size.x, 0.0)), 1.0);
}

@fragment
fn fs_bloom_blur_v(in: PostOut) -> @location(0) vec4<f32> {
    return vec4<f32>(blur_1d(in.uv, vec2<f32>(0.0, params.texel_size.y)), 1.0);
}

// Photographic AgX tone mapping (Troy Sobotka's AgX default contrast approximation)
fn agx_default_contrast_approx(x: vec3<f32>) -> vec3<f32> {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2
        - 40.14 * x4 * x
        + 31.96 * x4
        - 6.868 * x2 * x
        + 0.4298 * x2
        + 0.1191 * x
        - 0.00232;
}

fn agx_tonemap(color_in: vec3<f32>) -> vec3<f32> {
    let agx_in = mat3x3<f32>(
        vec3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051),
        vec3<f32>(0.0784335999999992, 0.878468636469772, 0.0784336),
        vec3<f32>(0.0792237451477643, 0.0791661274605434, 0.879142973793104),
    );
    let agx_out = mat3x3<f32>(
        vec3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438),
        vec3<f32>(-0.0980208811401368, 1.15190312990417, -0.0980434501171241),
        vec3<f32>(-0.0990297440797205, -0.0989611768448433, 1.15107367264116),
    );

    let min_ev = -12.47393;
    let max_ev = 4.026069;

    var c = max(agx_in * max(color_in, vec3<f32>(0.0)), vec3<f32>(1e-10));
    c = clamp(log2(c), vec3<f32>(min_ev), vec3<f32>(max_ev));
    c = (c - min_ev) / (max_ev - min_ev);
    c = agx_default_contrast_approx(c);
    c = agx_out * c;
    c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
    // AgX Punchy look: crisp daylight contrast & richer sky/pavement/foliage saturation
    c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.16));
    let luma = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c = mix(vec3<f32>(luma), c, 1.24);
    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_post_composite(in: PostOut) -> @location(0) vec4<f32> {
    let hdr = textureSample(src_tex, post_sampler, in.uv).rgb;
    let bloom = textureSample(bloom_tex, post_sampler, in.uv).rgb;
    let combined = (hdr + bloom * params.bloom_strength) * params.exposure;
    return vec4<f32>(agx_tonemap(combined), 1.0);
}
