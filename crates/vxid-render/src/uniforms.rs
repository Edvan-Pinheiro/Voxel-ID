//! Uniform buffer layouts shared with the WGSL shaders (`shaders/common.wgsl`).
//!
//! All members are `vec4` / `mat4` so the Rust `repr(C)` layout matches WGSL
//! uniform layout rules without manual padding surprises. Per-draw data lives
//! in one buffer addressed with **dynamic offsets**, each slot padded to
//! [`UNIFORM_ALIGN`] (256 bytes, the WebGPU / WebGL2 guaranteed alignment).

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

/// Dynamic uniform offset alignment used for every per-draw slot.
pub const UNIFORM_ALIGN: u64 = 256;

/// Per-frame data (one per viewport). 256 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct FrameUniform {
    /// `proj * view`.
    pub view_proj: [[f32; 4]; 4],
    /// Inverse of `view_proj` (grid ray reconstruction).
    pub inv_view_proj: [[f32; 4]; 4],
    /// Eye position (`w` = 1 for orthographic projections, else 0).
    pub eye: [f32; 4],
    /// Normalized direction **towards** the light (`w` unused).
    pub light_dir: [f32; 4],
    /// Accent color (linear RGBA).
    pub accent: [f32; 4],
    /// Background gradient top color (linear RGBA).
    pub bg_top: [f32; 4],
    /// Background gradient bottom color (linear RGBA).
    pub bg_bottom: [f32; 4],
    /// `x` time (s), `y` wireframe (0/1), `z` AO strength, `w` grid fade distance.
    pub params: [f32; 4],
    /// `x` viewport width px, `y` viewport height px, `z` 1/width, `w` 1/height.
    pub viewport: [f32; 4],
    /// Model bounds (`xyz`), `w` unused.
    pub bounds: [f32; 4],
}

/// Per-draw data (one slot per visible part / overlay). Exactly 256 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct DrawUniform {
    /// Model matrix (part transform).
    pub model: [[f32; 4]; 4],
    /// Voxels: `rgb` tint, `a` tint amount. Overlays: `rgb` overlay color.
    pub color: [f32; 4],
    /// `x` inflate (along normal, voxels), `y` fill alpha, `z` edge alpha,
    /// `w` palette mix (`0` = overlay color, `1` = lit palette color).
    pub params: [f32; 4],
    /// `x` edge width in pixels, `y` pulse amount, `zw` unused.
    pub params2: [f32; 4],
    /// Padding up to [`UNIFORM_ALIGN`].
    pub _pad: [[f32; 4]; 9],
}

impl Default for DrawUniform {
    fn default() -> Self {
        Self::voxels(Mat4::IDENTITY, [0.0; 4])
    }
}

impl DrawUniform {
    /// Opaque voxel draw with an optional tint (`tint[3]` = amount).
    pub fn voxels(model: Mat4, tint: [f32; 4]) -> Self {
        Self {
            model: model.to_cols_array_2d(),
            color: tint,
            params: [0.0; 4],
            params2: [0.0; 4],
            _pad: [[0.0; 4]; 9],
        }
    }

    /// Translucent overlay draw.
    #[allow(clippy::too_many_arguments)]
    pub fn overlay(
        model: Mat4,
        color: Vec3,
        inflate: f32,
        fill_alpha: f32,
        edge_alpha: f32,
        palette_mix: f32,
        edge_width_px: f32,
        pulse: f32,
    ) -> Self {
        Self {
            model: model.to_cols_array_2d(),
            color: [color.x, color.y, color.z, 0.0],
            params: [inflate, fill_alpha, edge_alpha, palette_mix],
            params2: [edge_width_px, pulse, 0.0, 0.0],
            _pad: [[0.0; 4]; 9],
        }
    }
}

/// Alias for [`FrameUniform`].
pub type GlobalsUniform = FrameUniform;

/// Alias for [`DrawUniform`].
pub type ModelUniform = DrawUniform;

/// sRGB-encoded channel (`0..=1`) to linear.
#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// sRGB-encoded RGBA (`0..=1`, alpha untouched) to linear.
#[inline]
pub fn srgb_to_linear4(c: [f32; 4]) -> [f32; 4] {
    [
        srgb_to_linear(c[0]),
        srgb_to_linear(c[1]),
        srgb_to_linear(c[2]),
        c[3],
    ]
}
