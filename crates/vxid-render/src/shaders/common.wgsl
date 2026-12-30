// Shared declarations, prepended to every viewport shader (not blit).
// Must match `uniforms::FrameUniform` / `uniforms::DrawUniform`.

struct Frame {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    light_dir: vec4<f32>,
    accent: vec4<f32>,
    bg_top: vec4<f32>,
    bg_bottom: vec4<f32>,
    // x time, y wireframe, z ao strength, w grid fade distance
    params: vec4<f32>,
    // x width, y height, z 1/width, w 1/height
    viewport: vec4<f32>,
    bounds: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

// Fullscreen triangle: (-1,-1) (3,-1) (-1,3).
fn fullscreen_pos(vi: u32) -> vec2<f32> {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return uv * 2.0 - 1.0;
}

// Distance in pixels from `cell` to the closest integer grid line.
fn grid_distance_px(cell: vec2<f32>) -> f32 {
    let f = abs(fract(cell - 0.5) - 0.5);
    let w = max(fwidth(cell), vec2<f32>(1e-5));
    let d = f / w;
    return min(d.x, d.y);
}
