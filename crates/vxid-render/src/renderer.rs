//! WGPU viewport renderer and offscreen image capture.
//!
//! [`ViewportRenderer`] owns all GPU pipelines, the 256×1 palette texture, the
//! dynamic [`DrawUniform`] buffer, the [`MeshCache`], and the offscreen color +
//! reverse-Z depth targets.

use std::borrow::Cow;
use std::num::NonZeroU64;

use glam::{IVec3, Mat4, UVec3, Vec3};
use rustc_hash::{FxHashMap, FxHashSet};
use vxid_core::diff::VoxelDiff;
use vxid_core::math::Face;
use vxid_core::palette::{MaterialKind, Palette};
use vxid_core::selection::Selection;
use vxid_core::voxel::{ColorIndex, PartId, VoxelMask, VoxelModel};
use vxid_mesh::MeshOptions;

use crate::camera::OrbitCamera;
use crate::mesh_cache::{
    build_preview_vertices, build_selection_vertices, GpuMesh, MeshCache, ModelChange, PreviewKind,
};
use crate::overlays::{build_overlay_lines_for_eye, BoneLink};
use crate::uniforms::{srgb_to_linear4, DrawUniform, FrameUniform, UNIFORM_ALIGN};
use crate::vertex::{LineVertex, VoxelVertex, VERTICES_PER_QUAD};

const OFFSCREEN_COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const OFFSCREEN_DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const DEFAULT_BLIT_DEPTH_FORMAT: Option<wgpu::TextureFormat> =
    Some(wgpu::TextureFormat::Depth24Plus);
const INITIAL_DRAW_CAPACITY: usize = 64;

/// Statistics collected during a single viewport frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderStats {
    /// Number of non-empty `(chunk_key, PartId)` meshes resident on the GPU.
    pub cached_chunks: usize,
    /// Number of chunks that were re-meshed during this frame.
    pub remeshed_chunks: usize,
    /// Number of GPU draw calls issued during the viewport pass.
    pub draw_calls: u32,
    /// Number of voxel quads drawn during this frame.
    pub quads: u64,
    /// Number of voxel triangles drawn during this frame (`quads * 2`).
    pub triangles: u64,
    /// Number of vertices drawn during this frame (`quads * 4` + overlay line vertices).
    pub vertices: u64,
}

/// Per-frame parameters describing what to render in the viewport.
#[derive(Debug, Clone)]
pub struct FrameParams<'a> {
    /// The voxel model to render.
    pub model: &'a VoxelModel,
    /// Which chunks of `model` changed since the previous frame.
    pub model_change: ModelChange<'a>,
    /// The 256-color palette.
    pub palette: &'a Palette,
    /// Force re-upload of the palette texture (changes are also auto-detected).
    pub palette_dirty: bool,
    /// Orbit camera state.
    pub camera: OrbitCamera,
    /// Optional voxel selection mask to highlight.
    pub selection: Option<&'a VoxelMask>,
    /// Whether the selection mask changed since the last frame.
    pub selection_dirty: bool,
    /// Hovered `(voxel, face)` under the cursor for the face outline highlight.
    pub hovered_face: Option<(IVec3, Face)>,
    /// Visual style of `preview_voxels`.
    pub preview_kind: PreviewKind,
    /// Ghost brush preview voxels `(position, palette_index)`.
    pub preview_voxels: Vec<(IVec3, ColorIndex)>,
    /// World/model matrices per animated [`PartId`] (`0` defaults to identity).
    pub part_transforms: FxHashMap<PartId, Mat4>,
    /// Parts whose voxels should be hidden in the viewport.
    pub hidden_parts: FxHashSet<PartId>,
    /// Optional `[r, g, b, amount]` linear color tint per part.
    pub part_tints: FxHashMap<PartId, [f32; 4]>,
    /// Bone hierarchy links and pivot crosses.
    pub bone_links: Vec<BoneLink>,
    /// Additional custom line-list vertices.
    pub extra_lines: Vec<LineVertex>,
    /// Draw the infinite `Z = 0` ground grid.
    pub show_grid: bool,
    /// Draw the `[0, size)` model bounds wireframe box.
    pub show_bounds: bool,
    /// Draw per-voxel cell wireframe edges on opaque voxels.
    pub wireframe: bool,
    /// Enable per-vertex ambient occlusion in meshing and shading.
    pub ambient_occlusion: bool,
    /// Ambient occlusion strength in `[0, 1]`.
    pub ao_strength: f32,
    /// Merge coplanar faces when meshing chunks.
    pub greedy_meshing: bool,
    /// Elapsed time in seconds (drives overlay pulse animation).
    pub time: f32,
    /// Normalized direction towards the directional sun light.
    pub light_dir: Vec3,
    /// Linear RGBA accent color (used for selection and attach preview).
    pub accent: [f32; 4],
    /// Linear RGBA top background color.
    pub bg_top: [f32; 4],
    /// Linear RGBA bottom background color.
    pub bg_bottom: [f32; 4],
    /// Linear RGBA color of the model bounds wireframe box.
    pub bounds_color: [f32; 4],
    /// Enable full Studio PBR Render shading (micro-bevels, reflections, emission, glass).
    pub render_mode: bool,
}

impl<'a> FrameParams<'a> {
    /// Creates default frame parameters for `model`, `palette`, and `camera`.
    pub fn new(model: &'a VoxelModel, palette: &'a Palette, camera: OrbitCamera) -> Self {
        Self {
            model,
            model_change: ModelChange::None,
            palette,
            palette_dirty: false,
            camera,
            selection: None,
            selection_dirty: true,
            hovered_face: None,
            preview_kind: PreviewKind::Attach,
            preview_voxels: Vec::new(),
            part_transforms: FxHashMap::default(),
            hidden_parts: FxHashSet::default(),
            part_tints: FxHashMap::default(),
            bone_links: Vec::new(),
            extra_lines: Vec::new(),
            show_grid: true,
            show_bounds: true,
            wireframe: false,
            ambient_occlusion: true,
            ao_strength: 1.0,
            greedy_meshing: true,
            time: 0.0,
            light_dir: Vec3::new(0.45, -0.65, 0.85).normalize(),
            accent: srgb_to_linear4([
                0x38 as f32 / 255.0,
                0xD9 as f32 / 255.0,
                0xF5 as f32 / 255.0,
                1.0,
            ]),
            bg_top: srgb_to_linear4([0.14, 0.15, 0.18, 1.0]),
            bg_bottom: srgb_to_linear4([0.09, 0.10, 0.12, 1.0]),
            bounds_color: srgb_to_linear4([0.46, 0.50, 0.58, 0.42]),
            render_mode: false,
        }
    }

    /// Enables or disables Studio PBR Render shading mode.
    #[inline]
    pub fn with_render_mode(mut self, render_mode: bool) -> Self {
        self.render_mode = render_mode;
        self
    }

    /// Sets the model change notification for this frame.
    #[inline]
    pub fn with_change(mut self, change: ModelChange<'a>) -> Self {
        self.model_change = change;
        self
    }

    /// Sets the active voxel [`Selection`].
    #[inline]
    pub fn with_selection(mut self, selection: &'a Selection) -> Self {
        self.selection = Some(selection.mask());
        self
    }

    /// Sets the active voxel selection [`VoxelMask`].
    #[inline]
    pub fn with_selection_mask(mut self, mask: &'a VoxelMask) -> Self {
        self.selection = Some(mask);
        self
    }

    /// Sets the hovered `(voxel, face)` under the cursor.
    #[inline]
    pub fn with_hovered_face(mut self, hovered: Option<(IVec3, Face)>) -> Self {
        self.hovered_face = hovered;
        self
    }

    /// Sets the ghost brush preview from explicit `(position, color)` pairs.
    pub fn with_preview(
        mut self,
        kind: PreviewKind,
        voxels: impl IntoIterator<Item = (IVec3, ColorIndex)>,
    ) -> Self {
        self.preview_kind = kind;
        self.preview_voxels = voxels.into_iter().collect();
        self
    }

    /// Populates the ghost brush preview automatically from a [`VoxelDiff`].
    pub fn with_preview_diff(mut self, diff: &VoxelDiff) -> Self {
        self.preview_voxels.clear();
        if !diff.is_empty() {
            let mut kind = PreviewKind::Attach;
            for (p, before, after) in diff.iter() {
                if after.is_empty() {
                    kind = PreviewKind::Erase;
                    self.preview_voxels.push((p, before.color.max(1)));
                } else if !before.is_empty() {
                    kind = PreviewKind::Paint;
                    self.preview_voxels.push((p, after.color.max(1)));
                } else {
                    self.preview_voxels.push((p, after.color.max(1)));
                }
            }
            self.preview_voxels.sort_by_key(|(p, _)| (p.z, p.y, p.x));
            self.preview_kind = kind;
        }
        self
    }

    /// Sets the world matrices for animated parts.
    #[inline]
    pub fn with_part_transforms(mut self, transforms: FxHashMap<PartId, Mat4>) -> Self {
        self.part_transforms = transforms;
        self
    }

    /// Sets per-part linear color tints (`[r, g, b, amount]`) for bone zone-of-influence highlights.
    #[inline]
    pub fn with_part_tints(mut self, tints: FxHashMap<PartId, [f32; 4]>) -> Self {
        self.part_tints = tints;
        self
    }

    /// Sets the set of hidden [`PartId`]s.
    #[inline]
    pub fn with_hidden_parts(mut self, hidden: FxHashSet<PartId>) -> Self {
        self.hidden_parts = hidden;
        self
    }

    /// Sets the bone link overlays.
    #[inline]
    pub fn with_bone_links(mut self, links: Vec<BoneLink>) -> Self {
        self.bone_links = links;
        self
    }

    /// Sets additional custom line-list vertices (e.g. bone zone-of-influence wireframes).
    #[inline]
    pub fn with_extra_lines(mut self, lines: Vec<LineVertex>) -> Self {
        self.extra_lines = lines;
        self
    }

    /// Enables or disables voxel-cell wireframe lines.
    #[inline]
    pub fn with_wireframe(mut self, wireframe: bool) -> Self {
        self.wireframe = wireframe;
        self
    }

    /// Shows or hides the infinite ground grid.
    #[inline]
    pub fn with_grid(mut self, show_grid: bool) -> Self {
        self.show_grid = show_grid;
        self
    }

    /// Shows or hides the model bounds wireframe box.
    #[inline]
    pub fn with_bounds(mut self, show_bounds: bool) -> Self {
        self.show_bounds = show_bounds;
        self
    }

    /// Enables or disables ambient occlusion.
    #[inline]
    pub fn with_ambient_occlusion(mut self, enabled: bool) -> Self {
        self.ambient_occlusion = enabled;
        self
    }

    /// Sets the animation/pulse clock in seconds.
    #[inline]
    pub fn with_time(mut self, time: f32) -> Self {
        self.time = time;
        self
    }
}

fn linear_to_srgb_u8(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

fn pack_palette_and_materials(palette: &Palette) -> Vec<u8> {
    let mut out = Vec::with_capacity(Palette::LEN * 2 * 4);
    for c in palette.colors() {
        out.extend_from_slice(&c.to_array());
    }
    for m in palette.materials() {
        let rough = linear_to_srgb_u8(m.roughness);
        let metal = match m.kind {
            MaterialKind::Metal => linear_to_srgb_u8(m.metalness.max(0.85)),
            _ => linear_to_srgb_u8(m.metalness),
        };
        let param = match m.kind {
            MaterialKind::Emissive => {
                linear_to_srgb_u8((m.emission.max(1.2) / 5.0).clamp(0.0, 1.0))
            }
            MaterialKind::Glass => linear_to_srgb_u8(m.transparency.max(0.55)),
            _ => linear_to_srgb_u8((m.emission / 5.0).clamp(0.0, 1.0)),
        };
        let kind_byte = match m.kind {
            MaterialKind::Diffuse => 0u8,
            MaterialKind::Metal => 85u8,
            MaterialKind::Glass => 170u8,
            MaterialKind::Emissive => 255u8,
        };
        out.extend_from_slice(&[rough, metal, param, kind_byte]);
    }
    out
}

/// Owned, `'static` representation of [`FrameParams`] used by the egui paint callback.
#[derive(Debug)]
pub(crate) struct OwnedFrameData {
    /// Only populated when `change_all` or `dirty_chunks` is set (zero clone on orbit/animation frames).
    pub model: Option<VoxelModel>,
    pub change_all: bool,
    pub dirty_chunks: Option<FxHashSet<IVec3>>,
    /// Only populated when `palette_dirty` is set (avoids per-frame sRGB packing).
    pub palette_rgba: Option<Vec<u8>>,
    pub palette_dirty: bool,
    pub camera: OrbitCamera,
    pub selection_vertices: FxHashMap<PartId, Vec<VoxelVertex>>,
    pub selection_dirty: bool,
    pub preview: Option<(PreviewKind, Vec<VoxelVertex>)>,
    pub overlay_lines: Vec<LineVertex>,
    pub part_transforms: FxHashMap<PartId, Mat4>,
    pub hidden_parts: FxHashSet<PartId>,
    pub part_tints: FxHashMap<PartId, [f32; 4]>,
    pub show_grid: bool,
    pub wireframe: bool,
    pub render_mode: bool,
    pub mesh_opts: MeshOptions,
    pub ao_strength: f32,
    pub time: f32,
    pub light_dir: Vec3,
    pub accent: [f32; 4],
    pub bg_top: [f32; 4],
    pub bg_bottom: [f32; 4],
    pub bounds_size: UVec3,
}

impl OwnedFrameData {
    pub fn from_params(params: &FrameParams<'_>) -> Self {
        let (change_all, dirty_chunks, model) = match params.model_change {
            ModelChange::None => (false, None, None),
            ModelChange::All => (true, None, Some(params.model.clone())),
            ModelChange::Chunks(set) if set.is_empty() => (false, None, None),
            ModelChange::Chunks(set) => {
                // Copy only dirty chunks + 2-ring neighbours (needed so 1-ring neighbours
                // re-mesh with accurate cross-chunk boundary AO & culling).
                let mut needed = Vec::with_capacity(set.len() * 27);
                for &k in set {
                    for dz in -2..=2 {
                        for dy in -2..=2 {
                            for dx in -2..=2 {
                                needed.push(k + IVec3::new(dx, dy, dz));
                            }
                        }
                    }
                }
                (
                    false,
                    Some(set.clone()),
                    Some(params.model.clone_subset(needed)),
                )
            }
        };

        let selection_vertices = if params.selection_dirty || change_all || dirty_chunks.is_some() {
            match params.selection {
                Some(mask) if !mask.is_empty() => {
                    build_selection_vertices(mask, Some(params.model))
                }
                _ => FxHashMap::default(),
            }
        } else {
            FxHashMap::default()
        };

        let preview = if params.preview_voxels.is_empty() {
            None
        } else {
            let verts = build_preview_vertices(&params.preview_voxels);
            (!verts.is_empty()).then_some((params.preview_kind, verts))
        };

        let bounds = params
            .show_bounds
            .then_some((params.model.size(), params.bounds_color));
        let hover_color = [params.accent[0], params.accent[1], params.accent[2], 0.95];
        let hovered = params.hovered_face.map(|h| (h, hover_color));
        let overlay_lines = build_overlay_lines_for_eye(
            bounds,
            hovered,
            &params.bone_links,
            &params.extra_lines,
            Some(params.camera.eye()),
        );

        Self {
            model,
            change_all,
            dirty_chunks,
            palette_rgba: params
                .palette_dirty
                .then(|| pack_palette_and_materials(params.palette)),
            palette_dirty: params.palette_dirty,
            camera: params.camera.clone(),
            selection_vertices,
            selection_dirty: params.selection_dirty,
            preview,
            overlay_lines,
            part_transforms: params.part_transforms.clone(),
            hidden_parts: params.hidden_parts.clone(),
            part_tints: params.part_tints.clone(),
            show_grid: params.show_grid,
            wireframe: params.wireframe,
            render_mode: params.render_mode,
            mesh_opts: MeshOptions {
                ambient_occlusion: params.ambient_occlusion,
                greedy: params.greedy_meshing,
            },
            ao_strength: if params.ambient_occlusion {
                params.ao_strength.clamp(0.0, 1.0)
            } else {
                0.0
            },
            time: params.time,
            light_dir: params.light_dir.normalize_or_zero(),
            accent: params.accent,
            bg_top: params.bg_top,
            bg_bottom: params.bg_bottom,
            bounds_size: params.model.size(),
        }
    }
}

#[derive(Debug)]
struct OffscreenTarget {
    width: u32,
    height: u32,
    color_texture: wgpu::Texture,
    color_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    blit_bind_group: wgpu::BindGroup,
}

impl OffscreenTarget {
    fn new(
        device: &wgpu::Device,
        width: u32,
        height: u32,
        blit_layout: &wgpu::BindGroupLayout,
        blit_sampler: &wgpu::Sampler,
    ) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let color_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vxid_offscreen_color"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OFFSCREEN_COLOR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let color_view = color_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vxid_offscreen_depth"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OFFSCREEN_DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let blit_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vxid_blit_bind_group"),
            layout: blit_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(blit_sampler),
                },
            ],
        });

        Self {
            width,
            height,
            color_texture,
            color_view,
            depth_view,
            blit_bind_group,
        }
    }
}

/// GPU renderer for a Voxel-ID 3D viewport.
///
/// Stored inside [`egui_wgpu::Renderer::callback_resources`] so it persists across frames.
#[derive(Debug)]
pub struct ViewportRenderer {
    bg_pipeline: wgpu::RenderPipeline,
    voxel_pipeline: wgpu::RenderPipeline,
    overlay_pipeline: wgpu::RenderPipeline,
    grid_pipeline: wgpu::RenderPipeline,
    lines_visible_pipeline: wgpu::RenderPipeline,
    lines_hidden_pipeline: wgpu::RenderPipeline,
    blit_pipeline: wgpu::RenderPipeline,

    frame_buffer: wgpu::Buffer,
    palette_texture: wgpu::Texture,
    frame_bind_group: wgpu::BindGroup,

    draw_bind_group_layout: wgpu::BindGroupLayout,
    draw_buffer: wgpu::Buffer,
    draw_capacity: usize,
    draw_bind_group: wgpu::BindGroup,

    blit_bind_group_layout: wgpu::BindGroupLayout,
    blit_sampler: wgpu::Sampler,

    offscreen: Option<OffscreenTarget>,
    line_buffer: Option<(wgpu::Buffer, usize, u32)>,
    last_palette_rgba: Vec<u8>,

    /// Retained chunk, selection, and preview GPU meshes.
    pub mesh_cache: MeshCache,
    stats: RenderStats,
}

impl ViewportRenderer {
    /// Creates a new [`ViewportRenderer`] targeting `target_format` with `eframe`'s default
    /// 24-bit (`Depth24Plus`) callback depth attachment.
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        Self::with_blit_depth(device, target_format, DEFAULT_BLIT_DEPTH_FORMAT)
    }

    /// Creates a new [`ViewportRenderer`] from an [`egui_wgpu::RenderState`].
    pub fn from_render_state(render_state: &egui_wgpu::RenderState) -> Self {
        Self::new(&render_state.device, render_state.target_format)
    }

    /// Creates a new [`ViewportRenderer`] with an explicit depth format for the egui blit pass.
    pub fn with_blit_depth(
        device: &wgpu::Device,
        target_format: wgpu::TextureFormat,
        blit_depth_format: Option<wgpu::TextureFormat>,
    ) -> Self {
        let common_wgsl = include_str!("shaders/common.wgsl");

        let bg_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vxid_bg_shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!(
                "{common_wgsl}\n{}",
                include_str!("shaders/background.wgsl")
            ))),
        });
        let voxel_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vxid_voxel_shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!(
                "{common_wgsl}\n{}",
                include_str!("shaders/voxel.wgsl")
            ))),
        });
        let grid_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vxid_grid_shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!(
                "{common_wgsl}\n{}",
                include_str!("shaders/grid.wgsl")
            ))),
        });
        let lines_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vxid_lines_shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!(
                "{common_wgsl}\n{}",
                include_str!("shaders/lines.wgsl")
            ))),
        });
        let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vxid_blit_shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("shaders/blit.wgsl"))),
        });

        let frame_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("vxid_frame_bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: NonZeroU64::new(
                                std::mem::size_of::<FrameUniform>() as u64
                            ),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });

        let draw_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("vxid_draw_bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(112),
                    },
                    count: None,
                }],
            });

        let blit_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("vxid_blit_bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let frame_only_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("vxid_frame_only_pl"),
            bind_group_layouts: &[&frame_bind_group_layout],
            push_constant_ranges: &[],
        });

        let voxel_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("vxid_voxel_pl"),
            bind_group_layouts: &[&frame_bind_group_layout, &draw_bind_group_layout],
            push_constant_ranges: &[],
        });

        let blit_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("vxid_blit_pl"),
            bind_group_layouts: &[&blit_bind_group_layout],
            push_constant_ranges: &[],
        });

        let bg_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vxid_bg_pipeline"),
            layout: Some(&frame_only_layout),
            vertex: wgpu::VertexState {
                module: &bg_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: OFFSCREEN_DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &bg_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: OFFSCREEN_COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        let voxel_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vxid_voxel_pipeline"),
            layout: Some(&voxel_layout),
            vertex: wgpu::VertexState {
                module: &voxel_shader,
                entry_point: Some("vs_main"),
                buffers: &[VoxelVertex::layout()],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: OFFSCREEN_DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &voxel_shader,
                entry_point: Some("fs_voxel"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: OFFSCREEN_COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        let overlay_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vxid_overlay_pipeline"),
            layout: Some(&voxel_layout),
            vertex: wgpu::VertexState {
                module: &voxel_shader,
                entry_point: Some("vs_main"),
                buffers: &[VoxelVertex::layout()],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: OFFSCREEN_DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &voxel_shader,
                entry_point: Some("fs_overlay"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: OFFSCREEN_COLOR_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        let grid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vxid_grid_pipeline"),
            layout: Some(&frame_only_layout),
            vertex: wgpu::VertexState {
                module: &grid_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: OFFSCREEN_DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &grid_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: OFFSCREEN_COLOR_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        let make_lines_pipeline =
            |label: &str, entry_point: &str, compare: wgpu::CompareFunction| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&frame_only_layout),
                    vertex: wgpu::VertexState {
                        module: &lines_shader,
                        entry_point: Some("vs_main"),
                        buffers: &[LineVertex::layout()],
                        compilation_options: Default::default(),
                    },
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::LineList,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: OFFSCREEN_DEPTH_FORMAT,
                        depth_write_enabled: false,
                        depth_compare: compare,
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &lines_shader,
                        entry_point: Some(entry_point),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: OFFSCREEN_COLOR_FORMAT,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    multiview: None,
                    cache: None,
                })
            };

        let lines_visible_pipeline = make_lines_pipeline(
            "vxid_lines_visible_pipeline",
            "fs_visible",
            wgpu::CompareFunction::GreaterEqual,
        );
        let lines_hidden_pipeline = make_lines_pipeline(
            "vxid_lines_hidden_pipeline",
            "fs_hidden",
            wgpu::CompareFunction::Less,
        );

        let blit_fs = if target_format.is_srgb() {
            "fs_linear"
        } else {
            "fs_srgb"
        };
        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vxid_blit_pipeline"),
            layout: Some(&blit_layout),
            vertex: wgpu::VertexState {
                module: &blit_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: blit_depth_format.map(|format| wgpu::DepthStencilState {
                format,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &blit_shader,
                entry_point: Some(blit_fs),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vxid_frame_uniform"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let palette_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vxid_palette_texture"),
            size: wgpu::Extent3d {
                width: Palette::LEN as u32,
                height: 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let palette_view = palette_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vxid_frame_bg"),
            layout: &frame_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&palette_view),
                },
            ],
        });

        let (draw_buffer, draw_bind_group) =
            Self::create_draw_buffer(device, &draw_bind_group_layout, INITIAL_DRAW_CAPACITY);

        let blit_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("vxid_blit_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        Self {
            bg_pipeline,
            voxel_pipeline,
            overlay_pipeline,
            grid_pipeline,
            lines_visible_pipeline,
            lines_hidden_pipeline,
            blit_pipeline,
            frame_buffer,
            palette_texture,
            frame_bind_group,
            draw_bind_group_layout,
            draw_buffer,
            draw_capacity: INITIAL_DRAW_CAPACITY,
            draw_bind_group,
            blit_bind_group_layout,
            blit_sampler,
            offscreen: None,
            line_buffer: None,
            last_palette_rgba: Vec::new(),
            mesh_cache: MeshCache::new(),
            stats: RenderStats::default(),
        }
    }

    fn create_draw_buffer(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        capacity: usize,
    ) -> (wgpu::Buffer, wgpu::BindGroup) {
        let capacity = capacity.max(1);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vxid_draw_uniform_buffer"),
            size: (capacity as u64) * UNIFORM_ALIGN,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vxid_draw_bg"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: NonZeroU64::new(UNIFORM_ALIGN),
                }),
            }],
        });
        (buffer, bind_group)
    }

    fn ensure_draw_capacity(&mut self, device: &wgpu::Device, needed: usize) {
        if needed <= self.draw_capacity {
            return;
        }
        let new_cap = needed.next_power_of_two().max(INITIAL_DRAW_CAPACITY);
        let (buf, bg) = Self::create_draw_buffer(device, &self.draw_bind_group_layout, new_cap);
        self.draw_buffer = buf;
        self.draw_bind_group = bg;
        self.draw_capacity = new_cap;
    }

    fn ensure_offscreen(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        let needs_recreate = self
            .offscreen
            .as_ref()
            .is_none_or(|t| t.width != width || t.height != height);
        if needs_recreate {
            self.offscreen = Some(OffscreenTarget::new(
                device,
                width,
                height,
                &self.blit_bind_group_layout,
                &self.blit_sampler,
            ));
        }
    }

    fn upload_palette(&mut self, queue: &wgpu::Queue, rgba: &[u8], force: bool) {
        if !force && self.last_palette_rgba == rgba {
            return;
        }
        self.last_palette_rgba.clear();
        self.last_palette_rgba.extend_from_slice(rgba);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.palette_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some((Palette::LEN * 4) as u32),
                rows_per_image: Some(2),
            },
            wgpu::Extent3d {
                width: Palette::LEN as u32,
                height: 2,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Statistics from the most recently rendered frame.
    #[inline]
    pub fn stats(&self) -> RenderStats {
        self.stats
    }

    /// Prepares GPU buffers and renders the scene into the internal offscreen target.
    pub fn prepare_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        width: u32,
        height: u32,
        params: &FrameParams<'_>,
    ) -> RenderStats {
        let mut adjusted = params.clone();
        if !self.mesh_cache.is_initialized() {
            adjusted.model_change = ModelChange::All;
        }
        if self.last_palette_rgba.is_empty() {
            adjusted.palette_dirty = true;
        }
        let owned = OwnedFrameData::from_params(&adjusted);
        self.prepare_owned(device, queue, encoder, width, height, &owned)
    }

    pub(crate) fn prepare_owned(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        width: u32,
        height: u32,
        data: &OwnedFrameData,
    ) -> RenderStats {
        let width = width.max(1);
        let height = height.max(1);
        self.ensure_offscreen(device, width, height);
        if let Some(ref rgba) = data.palette_rgba {
            self.upload_palette(queue, rgba, data.palette_dirty);
        }

        // 1. Update mesh cache only when chunks or the model changed.
        let remeshed_chunks = if let Some(ref model) = data.model {
            let change = if data.change_all {
                ModelChange::All
            } else if let Some(ref dirty) = data.dirty_chunks {
                ModelChange::Chunks(dirty)
            } else {
                ModelChange::None
            };
            self.mesh_cache
                .update_model(device, model, change, data.mesh_opts)
        } else {
            0
        };

        // 2. Update selection and preview meshes.
        if data.selection_dirty || data.change_all || data.dirty_chunks.is_some() {
            self.mesh_cache.clear_selection();
            for (part, verts) in &data.selection_vertices {
                if let Some(mesh) = GpuMesh::from_vertices(device, verts, "vxid_selection_mesh") {
                    self.mesh_cache.insert_selection_mesh(*part, mesh);
                }
            }
        }
        self.mesh_cache.sync_preview(device, data.preview.as_ref());

        // 3. Upload line overlay buffer (reuse existing buffer capacity to avoid per-frame allocations).
        if data.overlay_lines.is_empty() {
            if let Some((_, _, ref mut count)) = self.line_buffer {
                *count = 0;
            }
        } else {
            let bytes: &[u8] = bytemuck::cast_slice(&data.overlay_lines);
            let needed = bytes.len();
            let needs_realloc = self
                .line_buffer
                .as_ref()
                .is_none_or(|(_, cap, _)| *cap < needed);
            if needs_realloc {
                let new_cap = needed.next_power_of_two().max(4096);
                let buf = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("vxid_overlay_lines"),
                    size: new_cap as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.line_buffer = Some((buf, new_cap, 0));
            }
            if let Some((ref buf, _, ref mut count)) = self.line_buffer {
                queue.write_buffer(buf, 0, bytes);
                *count = data.overlay_lines.len() as u32;
            }
        }

        // 4. Upload FrameUniform.
        let w = width as f32;
        let h = height as f32;
        let aspect = w / h;
        let view_proj = data.camera.view_proj(aspect);
        let inv_view_proj = view_proj.inverse();
        let eye = data.camera.eye();
        let grid_fade = (data.camera.distance * 6.0).max(256.0);
        let bounds = data.bounds_size.as_vec3();

        let frame_uniform = FrameUniform {
            view_proj: view_proj.to_cols_array_2d(),
            inv_view_proj: inv_view_proj.to_cols_array_2d(),
            eye: [
                eye.x,
                eye.y,
                eye.z,
                if data.camera.ortho { 1.0 } else { 0.0 },
            ],
            light_dir: [data.light_dir.x, data.light_dir.y, data.light_dir.z, 0.0],
            accent: data.accent,
            bg_top: data.bg_top,
            bg_bottom: data.bg_bottom,
            params: [
                data.time,
                if data.wireframe { 1.0 } else { 0.0 },
                data.ao_strength,
                grid_fade,
            ],
            viewport: [w, h, 1.0 / w, 1.0 / h],
            bounds: [
                bounds.x,
                bounds.y,
                bounds.z,
                if data.render_mode { 1.0 } else { 0.0 },
            ],
        };
        queue.write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&frame_uniform));

        // 5. Build DrawUniform list (one slot per visible PartId, plus selection & preview slots).
        let parts = self.mesh_cache.parts();
        let visible_parts: Vec<PartId> = parts
            .into_iter()
            .filter(|p| !data.hidden_parts.contains(p))
            .collect();

        let mut draws: Vec<DrawUniform> = Vec::with_capacity(visible_parts.len() * 2 + 2);
        let mut part_voxel_slot: FxHashMap<PartId, u32> = FxHashMap::default();
        for &part in &visible_parts {
            let model_mat = data
                .part_transforms
                .get(&part)
                .copied()
                .unwrap_or(Mat4::IDENTITY);
            let tint = data.part_tints.get(&part).copied().unwrap_or([0.0; 4]);
            let slot = draws.len() as u32;
            draws.push(DrawUniform::voxels(model_mat, tint));
            part_voxel_slot.insert(part, slot);
        }

        let accent_rgb = Vec3::new(data.accent[0], data.accent[1], data.accent[2]);
        let mut part_sel_slot: FxHashMap<PartId, u32> = FxHashMap::default();
        for &part in &visible_parts {
            if self.mesh_cache.selection_meshes().contains_key(&part) {
                let model_mat = data
                    .part_transforms
                    .get(&part)
                    .copied()
                    .unwrap_or(Mat4::IDENTITY);
                let slot = draws.len() as u32;
                draws.push(DrawUniform::overlay(
                    model_mat, accent_rgb, 0.015, 0.20, 0.85, 0.10, 1.35, 0.14,
                ));
                part_sel_slot.insert(part, slot);
            }
        }

        let preview_slot = self.mesh_cache.preview_mesh().map(|(kind, _)| {
            let slot = draws.len() as u32;
            let draw = match kind {
                PreviewKind::Attach => DrawUniform::overlay(
                    Mat4::IDENTITY,
                    accent_rgb,
                    0.004,
                    0.55,
                    0.85,
                    0.88,
                    1.2,
                    0.08,
                ),
                PreviewKind::Erase => {
                    let red = srgb_to_linear4([0.96, 0.26, 0.30, 1.0]);
                    DrawUniform::overlay(
                        Mat4::IDENTITY,
                        Vec3::new(red[0], red[1], red[2]),
                        0.02,
                        0.38,
                        0.90,
                        0.15,
                        1.4,
                        0.15,
                    )
                }
                PreviewKind::Paint => DrawUniform::overlay(
                    Mat4::IDENTITY,
                    Vec3::ONE,
                    0.018,
                    0.68,
                    0.92,
                    0.95,
                    1.2,
                    0.08,
                ),
            };
            draws.push(draw);
            slot
        });

        if draws.is_empty() {
            draws.push(DrawUniform::default());
        }
        self.ensure_draw_capacity(device, draws.len());
        queue.write_buffer(&self.draw_buffer, 0, bytemuck::cast_slice(&draws));

        // 6. Sort chunk keys deterministically per part.
        let mut chunk_keys_by_part: FxHashMap<PartId, Vec<IVec3>> = FxHashMap::default();
        for &(key, part) in self.mesh_cache.chunks().keys() {
            if !data.hidden_parts.contains(&part) {
                chunk_keys_by_part.entry(part).or_default().push(key);
            }
        }
        for keys in chunk_keys_by_part.values_mut() {
            keys.sort_by_key(|k| (k.z, k.y, k.x));
        }

        // 7. Record offscreen render pass.
        let target = self.offscreen.as_ref().expect("offscreen initialized");
        let mut draw_calls = 0u32;
        let mut rendered_quads = 0u64;
        let mut extra_vertices = 0u64;

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("vxid_offscreen_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        // Reverse-Z: 0.0 is far plane, 1.0 is near plane.
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // Pass 1: Background gradient.
            pass.set_pipeline(&self.bg_pipeline);
            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            pass.draw(0..3, 0..1);
            draw_calls += 1;

            // Pass 2: Opaque voxel chunks per visible part.
            pass.set_pipeline(&self.voxel_pipeline);
            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            for &part in &visible_parts {
                let Some(keys) = chunk_keys_by_part.get(&part) else {
                    continue;
                };
                let slot = part_voxel_slot[&part];
                let dyn_offset = slot * (UNIFORM_ALIGN as u32);
                pass.set_bind_group(1, &self.draw_bind_group, &[dyn_offset]);
                for &key in keys {
                    if let Some(mesh) = self.mesh_cache.chunks().get(&(key, part)) {
                        pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        pass.set_index_buffer(
                            mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        pass.draw_indexed(0..mesh.index_count, 0, 0..1);
                        draw_calls += 1;
                        rendered_quads += mesh.quad_count as u64;
                    }
                }
            }

            // Pass 3: Infinite Z = 0 ground grid.
            if data.show_grid {
                pass.set_pipeline(&self.grid_pipeline);
                pass.set_bind_group(0, &self.frame_bind_group, &[]);
                pass.draw(0..3, 0..1);
                draw_calls += 1;
            }

            // Pass 4: Overlay lines (bounds box, hovered face, bone links).
            if let Some((ref line_buf, _, count)) = self.line_buffer {
                if count > 0 {
                    pass.set_bind_group(0, &self.frame_bind_group, &[]);
                    pass.set_vertex_buffer(0, line_buf.slice(..));

                    pass.set_pipeline(&self.lines_hidden_pipeline);
                    pass.draw(0..count, 0..1);

                    pass.set_pipeline(&self.lines_visible_pipeline);
                    pass.draw(0..count, 0..1);

                    draw_calls += 2;
                    extra_vertices += count as u64;
                }
            }

            // Pass 5: Translucent voxel overlays (selection + ghost brush preview).
            if !part_sel_slot.is_empty() || preview_slot.is_some() {
                pass.set_pipeline(&self.overlay_pipeline);
                pass.set_bind_group(0, &self.frame_bind_group, &[]);

                for &part in &visible_parts {
                    if let (Some(&slot), Some(mesh)) = (
                        part_sel_slot.get(&part),
                        self.mesh_cache.selection_meshes().get(&part),
                    ) {
                        let dyn_offset = slot * (UNIFORM_ALIGN as u32);
                        pass.set_bind_group(1, &self.draw_bind_group, &[dyn_offset]);
                        pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        pass.set_index_buffer(
                            mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        pass.draw_indexed(0..mesh.index_count, 0, 0..1);
                        draw_calls += 1;
                    }
                }

                if let (Some(slot), Some((_, mesh))) =
                    (preview_slot, self.mesh_cache.preview_mesh())
                {
                    let dyn_offset = slot * (UNIFORM_ALIGN as u32);
                    pass.set_bind_group(1, &self.draw_bind_group, &[dyn_offset]);
                    pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, 0..1);
                    draw_calls += 1;
                }
            }
        }

        let stats = RenderStats {
            cached_chunks: self.mesh_cache.chunk_mesh_count(),
            remeshed_chunks,
            draw_calls,
            quads: rendered_quads,
            triangles: rendered_quads * 2,
            vertices: rendered_quads * VERTICES_PER_QUAD as u64 + extra_vertices,
        };
        self.stats = stats;
        stats
    }

    /// Composites the resolved offscreen texture into `egui`'s render pass.
    pub fn blit(&self, render_pass: &mut wgpu::RenderPass<'_>) {
        if let Some(ref target) = self.offscreen {
            render_pass.set_pipeline(&self.blit_pipeline);
            render_pass.set_bind_group(0, &target.blit_bind_group, &[]);
            render_pass.draw(0..3, 0..1);
        }
    }

    /// Renders `params` at `(width, height)` and reads back a tightly packed `RGBA8` (`sRGB`)
    /// image buffer (`width * height * 4` bytes).
    pub fn render_to_image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        params: &FrameParams<'_>,
    ) -> Vec<u8> {
        let width = width.max(1);
        let height = height.max(1);

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("vxid_render_to_image_encoder"),
        });
        self.prepare_frame(device, queue, &mut encoder, width, height, params);

        let unpadded_bytes_per_row = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;

        let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vxid_image_readback_buffer"),
            size: (padded_bytes_per_row * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let target = self.offscreen.as_ref().expect("offscreen target created");
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target.color_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        queue.submit(std::iter::once(encoder.finish()));

        let slice = staging_buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::Maintain::Wait);

        let mapped = slice.get_mapped_range();
        let mut rgba = Vec::with_capacity((unpadded_bytes_per_row * height) as usize);
        for row in 0..height as usize {
            let start = row * padded_bytes_per_row as usize;
            rgba.extend_from_slice(&mapped[start..start + unpadded_bytes_per_row as usize]);
        }
        drop(mapped);
        staging_buffer.unmap();
        rgba
    }
}

/// Renders `params` into an offscreen target of size `width × height` and returns
/// the tightly packed `RGBA8` (`sRGB`) pixel bytes (`width * height * 4`).
pub fn render_to_image(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    mut params: FrameParams<'_>,
) -> Vec<u8> {
    params.model_change = ModelChange::All;
    params.palette_dirty = true;
    params.selection_dirty = true;
    let mut renderer =
        ViewportRenderer::with_blit_depth(device, wgpu::TextureFormat::Rgba8Unorm, None);
    renderer.render_to_image(device, queue, width, height, &params)
}
