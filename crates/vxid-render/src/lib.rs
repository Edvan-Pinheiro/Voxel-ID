//! # vxid-render
//!
//! WGPU viewport renderer for **Voxel-ID** (WebGPU / WebGL2 / DX12 / Metal / Vulkan):
//!
//! * [`camera`]     — Z-up turntable [`OrbitCamera`], view presets, smooth transitions, and picking rays.
//! * [`vertex`]     — 12-byte packed [`VoxelVertex`], [`LineVertex`], and quad packing helpers.
//! * [`uniforms`]   — 256-byte aligned [`FrameUniform`] and [`DrawUniform`] buffers.
//! * [`mesh_cache`] — Per-`(chunk_key, PartId)` GPU vertex/index cache, selection shell, and ghost brush previews.
//! * [`overlays`]   — Line-list builders for the model bounds box, hovered voxel face, and bone links.
//! * [`renderer`]   — [`ViewportRenderer`], [`FrameParams`], [`RenderStats`], and headless [`render_to_image`].
//! * [`callback`]   — `egui_wgpu` integration ([`init_renderer`], [`viewport_callback`]).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod callback;
pub mod camera;
pub mod mesh_cache;
pub mod overlays;
pub mod renderer;
pub mod uniforms;
pub mod vertex;

pub use callback::{init_renderer, init_renderer_with_depth, last_render_stats, viewport_callback};
pub use camera::{wrap_angle, OrbitCamera, ViewPreset};
pub use mesh_cache::{GpuMesh, MeshCache, ModelChange, PreviewKind};
pub use overlays::{
    aabb_lines, append_bone_links, append_box_lines, append_face_outline, append_line,
    append_pivot_cross, bone_link_lines, bounds_box_lines, build_overlay_lines, face_outline_lines,
    hovered_face_lines, hovered_voxel_box_lines, pivot_cross_lines, wireframe_quad_lines, BoneLink,
    DEFAULT_HOVER_INFLATE,
};
pub use renderer::{render_to_image, FrameParams, RenderStats, ViewportRenderer};
pub use uniforms::{
    srgb_to_linear, srgb_to_linear4, DrawUniform, FrameUniform, GlobalsUniform, ModelUniform,
    UNIFORM_ALIGN,
};
pub use vertex::{
    face_corners, flags, push_face, push_quad, LineVertex, VoxelVertex, INDICES_PER_QUAD,
    LINE_VERTEX_ATTRIBUTES, VERTICES_PER_QUAD, VOXEL_VERTEX_ATTRIBUTES,
};

/// Convenient glob import for downstream crates.
pub mod prelude {
    pub use crate::callback::{init_renderer, last_render_stats, viewport_callback};
    pub use crate::camera::{OrbitCamera, ViewPreset};
    pub use crate::mesh_cache::{MeshCache, ModelChange, PreviewKind};
    pub use crate::overlays::BoneLink;
    pub use crate::renderer::{render_to_image, FrameParams, RenderStats, ViewportRenderer};
}
