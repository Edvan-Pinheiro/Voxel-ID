//! Import / export options (Builder pattern).
//!
//! Both option structs implement [`Default`] with sensible values and offer
//! chainable `with_*` builders:
//!
//! ```
//! use vxid_io::{ExportOptions, ImportOptions, MaterialMode, PngMode, PngPlane};
//! let import = ImportOptions::default()
//!     .with_vox_objects_as_parts(true)
//!     .with_png_mode(PngMode::Flat { plane: PngPlane::Floor, thickness: 2 });
//! let export = ExportOptions::default()
//!     .with_base_name("hero")
//!     .with_voxel_size(0.05)
//!     .with_materials(MaterialMode::PaletteTexture);
//! assert!(import.vox_objects_as_parts);
//! assert_eq!(export.base_name, "hero");
//! ```

use vxid_anim::ClipId;
use vxid_core::palette::Palette;

/// Plane used by [`PngMode::Flat`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PngPlane {
    /// Upright on the XZ plane: image X → +X, image top → +Z; thickness grows along +Y.
    #[default]
    Front,
    /// Lying on the XY plane (seen from above): image X → +X, image top → +Y;
    /// thickness grows along +Z.
    Floor,
}

/// How a PNG image becomes voxels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PngMode {
    /// One voxel per opaque pixel, extruded `thickness` voxels.
    Flat {
        /// Orientation of the image.
        plane: PngPlane,
        /// Extrusion depth in voxels (≥ 1).
        thickness: u32,
    },
    /// Luminance → column height on the XY plane; columns use the pixel color.
    Heightmap {
        /// Height (voxels) of a white pixel. Every opaque pixel yields at least one voxel.
        max_height: u32,
    },
    /// The image is a palette: the result is an empty model with the image's palette.
    ///
    /// A 256-pixel image is read entry by entry (see [`crate::palette_from_png`]);
    /// any other image is reduced to its colors (quantized to 255 if needed).
    Palette,
}

impl Default for PngMode {
    fn default() -> Self {
        PngMode::Flat {
            plane: PngPlane::Front,
            thickness: 1,
        }
    }
}

/// How pixel colors are mapped to palette indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ColorMapping {
    /// Only pixels whose RGB exactly matches a palette entry become voxels.
    Exact,
    /// Each pixel uses the nearest palette entry.
    Nearest,
    /// Build a new palette from the image: exact if it has ≤ 255 distinct colors,
    /// otherwise median-cut quantization to 255 colors.
    #[default]
    BuildPalette,
}

/// Options for [`crate::import`].
#[derive(Debug, Clone, PartialEq)]
pub struct ImportOptions {
    /// `.vox`: every shape node becomes an animated part (a [`vxid_anim::rig::Bone`]
    /// named after the node, pivot at the model center); nested groups become helper bones.
    pub vox_objects_as_parts: bool,
    /// `.vox`: also import hidden nodes / layers.
    pub vox_include_hidden: bool,
    /// `.vox`: animation frame used to place transforms and choose shape models.
    pub vox_frame: u32,
    /// `.vox`: with [`ImportOptions::vox_objects_as_parts`], convert animated
    /// transform frames (`nTRN` keyframes) into an animation clip.
    pub vox_import_animation: bool,
    /// `.png`: conversion mode.
    pub png_mode: PngMode,
    /// `.png`: color mapping.
    pub png_color_mapping: ColorMapping,
    /// `.png`: pixels with alpha strictly below this value are empty.
    pub png_alpha_threshold: u8,
    /// `.png`: palette used by [`ColorMapping::Exact`] / [`ColorMapping::Nearest`]
    /// (`None` = Voxel-ID default palette).
    pub png_palette: Option<Palette>,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            vox_objects_as_parts: false,
            vox_include_hidden: false,
            vox_frame: 0,
            vox_import_animation: true,
            png_mode: PngMode::default(),
            png_color_mapping: ColorMapping::default(),
            png_alpha_threshold: 128,
            png_palette: None,
        }
    }
}

impl ImportOptions {
    /// Builder for [`ImportOptions::vox_objects_as_parts`].
    pub fn with_vox_objects_as_parts(mut self, v: bool) -> Self {
        self.vox_objects_as_parts = v;
        self
    }
    /// Builder for [`ImportOptions::vox_include_hidden`].
    pub fn with_vox_include_hidden(mut self, v: bool) -> Self {
        self.vox_include_hidden = v;
        self
    }
    /// Builder for [`ImportOptions::vox_frame`].
    pub fn with_vox_frame(mut self, frame: u32) -> Self {
        self.vox_frame = frame;
        self
    }
    /// Builder for [`ImportOptions::vox_import_animation`].
    pub fn with_vox_import_animation(mut self, v: bool) -> Self {
        self.vox_import_animation = v;
        self
    }
    /// Builder for [`ImportOptions::png_mode`].
    pub fn with_png_mode(mut self, mode: PngMode) -> Self {
        self.png_mode = mode;
        self
    }
    /// Builder for [`ImportOptions::png_color_mapping`].
    pub fn with_png_color_mapping(mut self, m: ColorMapping) -> Self {
        self.png_color_mapping = m;
        self
    }
    /// Builder for [`ImportOptions::png_alpha_threshold`].
    pub fn with_png_alpha_threshold(mut self, t: u8) -> Self {
        self.png_alpha_threshold = t;
        self
    }
    /// Builder for [`ImportOptions::png_palette`].
    pub fn with_png_palette(mut self, p: Palette) -> Self {
        self.png_palette = Some(p);
        self
    }
}

/// Where the exported origin is placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PivotMode {
    /// Keep model voxel coordinates (origin = corner of the volume).
    Origin,
    /// Origin at the bottom-center of the content bounds (game-engine friendly).
    #[default]
    BottomCenter,
}

/// How colors are exported by mesh formats (glTF, USD, PLY).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MaterialMode {
    /// Per-vertex colors (`COLOR_0` in glTF, `displayColor` in USD).
    #[default]
    VertexColors,
    /// A 256×1 palette texture sampled with exact per-vertex UVs (glTF / OBJ).
    PaletteTexture,
}

/// Which animation clips are exported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AnimationSelection {
    /// Static export (rest pose).
    None,
    /// The active clip (falls back to the first clip).
    Active,
    /// A specific clip.
    Clip(ClipId),
    /// Every clip (glTF: one animation per clip). Single-clip formats
    /// (`.vox`, `.usda`) treat this like [`AnimationSelection::Active`].
    #[default]
    All,
}

/// Options for [`crate::export`].
#[derive(Debug, Clone, PartialEq)]
pub struct ExportOptions {
    /// Base file name (without extension) used to name the produced files
    /// and the cross references between them (OBJ → MTL → PNG).
    pub base_name: String,
    /// Size of one voxel in meters (glTF / OBJ / PLY scale; USD `metersPerUnit`).
    pub voxel_size: f32,
    /// Convert Z-up to Y-up (glTF, OBJ, PLY). glTF requires Y-up; USD always stays Z-up.
    pub y_up: bool,
    /// Origin placement.
    pub pivot: PivotMode,
    /// Color export strategy.
    pub materials: MaterialMode,
    /// Darken vertex colors with ambient occlusion.
    pub bake_ao: bool,
    /// Merge coplanar faces (greedy meshing).
    pub greedy: bool,
    /// Exported animation(s).
    pub animation: AnimationSelection,
    /// `.vox` (static): write every animated part as its own named object.
    pub vox_parts_as_objects: bool,
    /// `.ply`: ASCII instead of binary little-endian.
    pub ply_ascii: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            base_name: "model".into(),
            voxel_size: 0.1,
            y_up: true,
            pivot: PivotMode::default(),
            materials: MaterialMode::default(),
            bake_ao: false,
            greedy: true,
            animation: AnimationSelection::default(),
            vox_parts_as_objects: false,
            ply_ascii: false,
        }
    }
}

impl ExportOptions {
    /// Builder for [`ExportOptions::base_name`].
    pub fn with_base_name(mut self, name: impl Into<String>) -> Self {
        self.base_name = name.into();
        self
    }
    /// Builder for [`ExportOptions::voxel_size`].
    pub fn with_voxel_size(mut self, s: f32) -> Self {
        self.voxel_size = s;
        self
    }
    /// Builder for [`ExportOptions::y_up`].
    pub fn with_y_up(mut self, v: bool) -> Self {
        self.y_up = v;
        self
    }
    /// Builder for [`ExportOptions::pivot`].
    pub fn with_pivot(mut self, p: PivotMode) -> Self {
        self.pivot = p;
        self
    }
    /// Builder for [`ExportOptions::materials`].
    pub fn with_materials(mut self, m: MaterialMode) -> Self {
        self.materials = m;
        self
    }
    /// Builder for [`ExportOptions::bake_ao`].
    pub fn with_bake_ao(mut self, v: bool) -> Self {
        self.bake_ao = v;
        self
    }
    /// Builder for [`ExportOptions::greedy`].
    pub fn with_greedy(mut self, v: bool) -> Self {
        self.greedy = v;
        self
    }
    /// Builder for [`ExportOptions::animation`].
    pub fn with_animation(mut self, a: AnimationSelection) -> Self {
        self.animation = a;
        self
    }
    /// Builder for [`ExportOptions::vox_parts_as_objects`].
    pub fn with_vox_parts_as_objects(mut self, v: bool) -> Self {
        self.vox_parts_as_objects = v;
        self
    }
    /// Builder for [`ExportOptions::ply_ascii`].
    pub fn with_ply_ascii(mut self, v: bool) -> Self {
        self.ply_ascii = v;
        self
    }

    /// Sanitized base name (never empty, no path separators).
    pub(crate) fn file_stem(&self) -> String {
        let s: String = self
            .base_name
            .chars()
            .map(|c| {
                if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let s = s.trim();
        if s.is_empty() {
            "model".into()
        } else {
            s.to_owned()
        }
    }

    /// Voxel size guarded against zero / non-finite values.
    pub(crate) fn safe_voxel_size(&self) -> f32 {
        if self.voxel_size.is_finite() && self.voxel_size > 0.0 {
            self.voxel_size
        } else {
            0.1
        }
    }
}
