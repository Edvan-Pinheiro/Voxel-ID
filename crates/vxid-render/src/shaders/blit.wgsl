// Composites the resolved offscreen viewport into egui's render pass.
// The offscreen texture is sRGB, so sampling returns linear values.
// `fs_linear` targets sRGB swapchains (hardware encodes); `fs_srgb` encodes
// manually for linear (non-sRGB) swapchain formats, which egui prefers.

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;

struct BlitOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> BlitOut {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    let p = uv * 2.0 - 1.0;
    var out: BlitOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(uv.x, 1.0 - uv.y);
    return out;
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

@fragment
fn fs_linear(in: BlitOut) -> @location(0) vec4<f32> {
    return textureSample(src, src_sampler, in.uv);
}

@fragment
fn fs_srgb(in: BlitOut) -> @location(0) vec4<f32> {
    let c = textureSample(src, src_sampler, in.uv);
    return vec4<f32>(linear_to_srgb(c.rgb), c.a);
}
