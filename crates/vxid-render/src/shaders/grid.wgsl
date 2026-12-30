// Infinite Blender-style grid on the Z = 0 plane.
//
// Fullscreen triangle; every fragment reconstructs its view ray, intersects
// the ground plane and writes the real depth of the hit so voxels occlude the
// grid correctly. Lines are anti-aliased with screen-space derivatives and
// faded by level of detail and distance.

struct GridOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> GridOut {
    let p = fullscreen_pos(vi);
    var out: GridOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.ndc = p;
    return out;
}

struct GridFrag {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// 1 on a line of spacing `scale`, 0 elsewhere (≈1px wide, AA).
fn line_mask(coord: vec2<f32>, fw: vec2<f32>, scale: f32) -> f32 {
    let c = coord / scale;
    let w = max(fw / scale, vec2<f32>(1e-6));
    let g = abs(fract(c - 0.5) - 0.5) / w;
    return 1.0 - min(min(g.x, g.y), 1.0);
}

// Fades lines out when cells become too dense on screen.
fn lod_fade(fw: vec2<f32>, scale: f32) -> f32 {
    let m = max(fw.x, fw.y) / scale;
    return 1.0 - smoothstep(0.06, 0.3, m);
}

@fragment
fn fs_main(in: GridOut) -> GridFrag {
    // Reverse-Z: depth 1 = near plane, 0.5 = somewhere in front.
    let a4 = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let b4 = frame.inv_view_proj * vec4<f32>(in.ndc, 0.5, 1.0);
    let a = a4.xyz / a4.w;
    let b = b4.xyz / b4.w;
    let d = b - a;
    let dz = select(d.z, 1e-12, abs(d.z) < 1e-12);
    let t = -a.z / dz;
    let hit = a + d * t;

    let coord = hit.xy;
    let fw = fwidth(coord);

    let minor = line_mask(coord, fw, 1.0) * lod_fade(fw, 1.0);
    let major = line_mask(coord, fw, 8.0) * lod_fade(fw, 8.0);
    let huge = line_mask(coord, fw, 64.0) * lod_fade(fw, 64.0);

    var rgb = srgb_to_linear(vec3<f32>(0.25, 0.27, 0.31));
    var alpha = max(minor * 0.10, max(major * 0.18, huge * 0.24));

    // Subtle axis lines (~1.25px): X axis (y = 0) warm coral, Y axis (x = 0) soft sage green.
    let ax = 1.0 - min(abs(coord.y) / max(fw.y, 1e-6) / 1.25, 1.0);
    let ay = 1.0 - min(abs(coord.x) / max(fw.x, 1e-6) / 1.25, 1.0);
    let red = srgb_to_linear(vec3<f32>(0.76, 0.28, 0.35));
    let green = srgb_to_linear(vec3<f32>(0.34, 0.66, 0.36));
    rgb = mix(rgb, red, ax);
    alpha = max(alpha, ax * 0.42);
    rgb = mix(rgb, green, ay * (1.0 - ax * 0.5));
    alpha = max(alpha, ay * 0.42);

    // Distance fade + grazing angle fade.
    let dist = length(hit - frame.eye.xyz);
    let fade_far = max(frame.params.w, 1.0);
    alpha *= 1.0 - smoothstep(fade_far * 0.18, fade_far * 0.78, dist);
    let dir = normalize(d);
    alpha *= smoothstep(0.02, 0.14, abs(dir.z));

    let clip = frame.view_proj * vec4<f32>(hit, 1.0);
    var depth = clip.z / clip.w;

    if t <= 0.0 || alpha <= 0.002 || depth <= 0.0 || depth > 1.0 {
        discard;
    }
    // Tiny bias so faces lying exactly on z = 0 win against the grid.
    depth = depth * 0.99999;

    var out: GridFrag;
    out.color = vec4<f32>(rgb, alpha);
    out.depth = depth;
    return out;
}
