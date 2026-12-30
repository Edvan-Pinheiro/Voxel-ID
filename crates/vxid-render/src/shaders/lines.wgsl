// Colored line lists (bounds box). `fs_hidden` draws the occluded part faintly.

struct LineIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(in: LineIn) -> LineOut {
    var out: LineOut;
    out.clip = frame.view_proj * vec4<f32>(in.pos, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn fs_visible(in: LineOut) -> @location(0) vec4<f32> {
    return in.color;
}

@fragment
fn fs_hidden(in: LineOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color.rgb, in.color.a * 0.22);
}
