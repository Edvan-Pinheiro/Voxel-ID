// Gradient background (fullscreen triangle, drawn first, no depth).

struct BgOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) t: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> BgOut {
    let p = fullscreen_pos(vi);
    var out: BgOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    // 0 at the top of the viewport, 1 at the bottom.
    out.t = 0.5 - p.y * 0.5;
    return out;
}

@fragment
fn fs_main(in: BgOut) -> @location(0) vec4<f32> {
    let t = clamp(in.t, 0.0, 1.0);
    return mix(frame.bg_top, frame.bg_bottom, t * t * (3.0 - 2.0 * t));
}
