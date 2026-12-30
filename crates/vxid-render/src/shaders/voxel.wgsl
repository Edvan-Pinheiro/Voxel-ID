// Voxel meshes (opaque) and voxel-shaped overlays (selection, previews, hover).
//
// Lighting is evaluated per vertex: faces are flat and the light is
// directional, so Gouraud shading is exact and the fragment stage stays trivial.

struct Draw {
    model: mat4x4<f32>,
    // voxels: rgb tint + amount in a; overlays: overlay color
    color: vec4<f32>,
    // x inflate, y fill alpha, z edge alpha, w palette mix
    params: vec4<f32>,
    // x edge width px, y pulse amount
    params2: vec4<f32>,
};

@group(0) @binding(1) var palette: texture_2d<f32>;
@group(1) @binding(0) var<uniform> draw: Draw;

struct VsIn {
    @location(0) pos: vec4<i32>,
    @location(1) data: vec4<u32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    // palette color (with tint), linear
    @location(0) albedo: vec3<f32>,
    // base lighting * face tint * ambient occlusion
    @location(1) light: vec3<f32>,
    // face-tangent voxel coordinates (cell edges at integers)
    @location(2) cell: vec2<f32>,
    // world-space position
    @location(3) world_pos: vec3<f32>,
    // world-space face normal
    @location(4) world_n: vec3<f32>,
    // x: roughness, y: metalness, z: emission/transparency, w: material kind (0=diff,0.33=metal,0.66=glass,1=emit)
    @location(5) mat: vec4<f32>,
};

fn face_normal(face: u32) -> vec3<f32> {
    let axis = face >> 1u;
    let s = select(1.0, -1.0, (face & 1u) == 1u);
    return vec3<f32>(f32(axis == 0u), f32(axis == 1u), f32(axis == 2u)) * s;
}

fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let face = in.data.x;
    let local = vec3<f32>(in.pos.xyz);
    let n_local = face_normal(face);

    let world = draw.model * vec4<f32>(local + n_local * draw.params.x, 1.0);
    let n = normalize((draw.model * vec4<f32>(n_local, 0.0)).xyz);

    let idx = i32(in.data.y);
    var albedo = textureLoad(palette, vec2<i32>(idx, 0), 0).rgb;
    albedo = mix(albedo, draw.color.rgb, draw.color.a);
    let mat = textureLoad(palette, vec2<i32>(idx, 1), 0);

    // Directional sun + hemispheric ambient.
    let l = normalize(frame.light_dir.xyz);
    let ndl = max(dot(n, l), 0.0);
    let sky = vec3<f32>(0.50, 0.52, 0.57);
    let ground = vec3<f32>(0.20, 0.19, 0.21);
    let hemi = mix(ground, sky, n.z * 0.5 + 0.5);
    let sun = vec3<f32>(1.0, 0.97, 0.92) * (ndl * 0.62);

    // Subtle face dependent tint so cubes read well.
    let an = abs(n);
    let face_tint = an.x * 0.92 + an.y * 0.84 + an.z * select(0.72, 1.0, n.z > 0.0);

    // Per-vertex AO: 0 (occluded) .. 3 (open).
    let t = f32(in.data.z) / 3.0;
    let occl = mix(1.0, 0.38 + 0.62 * t, frame.params.z);

    let axis = face >> 1u;
    let cell = select(select(local.xy, local.xz, axis == 1u), local.yz, axis == 0u);

    var out: VsOut;
    out.clip = frame.view_proj * world;
    out.albedo = albedo;
    out.light = (hemi + sun) * (face_tint * occl);
    out.cell = cell;
    out.world_pos = world.xyz;
    out.world_n = n;
    out.mat = mat;
    return out;
}

@fragment
fn fs_voxel(in: VsOut) -> @location(0) vec4<f32> {
    var c = in.albedo * in.light;
    let rough = clamp(in.mat.x, 0.04, 1.0);
    let metal = clamp(in.mat.y, 0.0, 1.0);
    let mat_param = in.mat.z;
    let kind = in.mat.w;
    let render_mode = frame.bounds.w > 0.5;

    if render_mode {
        // Studio PBR Render mode: micro-bevelled voxel edges, metallic reflections,
        // roughness-driven GGX specular, glass Fresnel, and neon emission glow.
        var n = normalize(in.world_n);
        let uv = fract(in.cell) - vec2<f32>(0.5, 0.5);
        let bevel_x = smoothstep(0.36, 0.50, abs(uv.x)) * sign(uv.x);
        let bevel_y = smoothstep(0.36, 0.50, abs(uv.y)) * sign(uv.y);
        let edge_bevel = max(abs(bevel_x), abs(bevel_y));

        // Perturb normal along face tangents for 3D bevelled voxel edge catch-lights.
        let up = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.z) > 0.9);
        let t1 = normalize(cross(up, n));
        let t2 = cross(n, t1);
        n = normalize(n + (t1 * bevel_x + t2 * bevel_y) * 0.28);

        let v = normalize(frame.eye.xyz - in.world_pos);
        let l = normalize(frame.light_dir.xyz);
        let h = normalize(v + l);
        let r = reflect(-v, n);

        let ndl = max(dot(n, l), 0.0);
        let ndv = max(dot(n, v), 0.001);
        let ndh = max(dot(n, h), 0.0);

        // Studio 3-point lighting + ground bounce.
        let rim_dir = normalize(vec3<f32>(-l.x, -l.y, 0.45));
        let rim_ndl = max(dot(n, rim_dir), 0.0);
        let ground_ao = 0.78 + 0.22 * smoothstep(0.0, 5.0, in.world_pos.z);
        let diffuse_light = in.light * ground_ao
            + vec3<f32>(0.18, 0.26, 0.34) * (rim_ndl * 0.32);

        // Specular & studio environment reflection.
        let shininess = exp2((1.0 - rough) * 8.5 + 1.5);
        let spec_str = (1.0 - rough * 0.78) * (0.18 + 0.82 * metal);
        let spec_col = mix(vec3<f32>(1.0, 0.98, 0.95), in.albedo, metal);
        let spec = spec_col * pow(ndh, shininess) * spec_str * (0.4 + 0.6 * ndl + 0.35 * edge_bevel);

        let env_sky = mix(
            vec3<f32>(0.07, 0.08, 0.11),
            mix(vec3<f32>(0.28, 0.36, 0.48), vec3<f32>(0.75, 0.84, 0.96), clamp(r.z * 0.5 + 0.5, 0.0, 1.0)),
            1.0 - rough * 0.65
        );
        let fresnel = pow(1.0 - ndv, 4.0);
        let env_refl = env_sky * mix(vec3<f32>(0.04 + 0.16 * fresnel), in.albedo, metal) * (0.25 + 0.75 * metal);

        c = in.albedo * diffuse_light * (1.0 - metal * 0.68) + spec + env_refl;

        // Glass material (kind ~ 0.66).
        if kind > 0.50 && kind < 0.82 {
            let glass_tr = clamp(mat_param, 0.2, 0.9);
            let glass_rim = pow(1.0 - ndv, 2.5);
            c = mix(in.albedo * 0.55 + env_sky * 0.65, vec3<f32>(0.9, 0.97, 1.0), glass_rim * 0.55)
                + spec * (1.2 + glass_tr);
        }

        // Emissive material (kind > 0.85 or emission > 0).
        if kind > 0.85 || (kind < 0.2 && mat_param > 0.01) {
            let emit_strength = mat_param * 5.0;
            let core = pow(ndv, 1.2) * 0.45 + (1.0 - edge_bevel) * 0.25;
            c = c * 0.35 + in.albedo * (1.2 + emit_strength * 1.8) + vec3<f32>(core * clamp(emit_strength * 0.35, 0.0, 0.65));
        }

        c = aces_tonemap(c * 1.12);
    } else {
        // Fast modeling/animation viewport material cues.
        if kind > 0.85 || (kind < 0.2 && mat_param > 0.01) {
            let emit_strength = mat_param * 4.0;
            c = mix(c, in.albedo * (1.15 + emit_strength * 0.6), 0.75);
        } else if metal > 0.05 {
            let v = normalize(frame.eye.xyz - in.world_pos);
            let l = normalize(frame.light_dir.xyz);
            let h = normalize(v + l);
            let shininess = exp2((1.0 - rough) * 6.0 + 2.0);
            let spec = pow(max(dot(normalize(in.world_n), h), 0.0), shininess) * metal * (1.0 - rough * 0.7);
            c = c * (1.0 - metal * 0.25) + mix(vec3<f32>(1.0), in.albedo, 0.6) * spec * 0.55;
        }
    }

    if frame.params.y > 0.5 {
        // Voxel-cell wireframe overlay (uniform branch => derivatives allowed).
        let d = grid_distance_px(in.cell);
        let line = 1.0 - clamp(d - 0.35, 0.0, 1.0);
        c = mix(c, c * 0.3, line * 0.85);
    }
    return vec4<f32>(c, 1.0);
}

@fragment
fn fs_overlay(in: VsOut) -> @location(0) vec4<f32> {
    let d = grid_distance_px(in.cell);
    let w = draw.params2.x;
    let edge = 1.0 - smoothstep(w - 0.6, w + 0.6, d);
    let pulse = 1.0 + draw.params2.y * sin(frame.params.x * 5.0);

    let lit = in.albedo * in.light;
    let base = mix(draw.color.rgb, lit, draw.params.w);
    let rgb = mix(base, mix(base, vec3<f32>(1.0), 0.25), edge);
    let alpha = clamp(mix(draw.params.y, draw.params.z, edge) * pulse, 0.0, 1.0);
    return vec4<f32>(rgb, alpha);
}
