//! MagicaVoxel-like brushes.
//!
//! A brush is the combination of a [`BrushMode`] (*what* happens to a cell)
//! and a [`BrushShape`] (*which* cells are affected), plus color, part and
//! [`Mirror`] settings. The building blocks are usable on their own:
//!
//! * [`shapes`] — pure rasterizers (line, box, ellipsoid, circle, cylinder…);
//! * [`stroke`] / [`stroke_into`] — apply a mode to a list of positions;
//! * [`face_brush`] — coplanar exposed-face region extrude / erase / paint;
//! * [`flood_fill`] — paint bucket.
//!
//! [`Brush`] ties them together behind a single [`Brush::apply`] call
//! (Strategy pattern: the shape selects the rasterizer, the mode the writer).

mod face;
mod fill;
mod mirror;
pub mod shapes;

pub use face::{face_brush, face_region, FaceAction, FaceOptions};
pub use fill::{fill_region, flood_fill, FillOptions};
pub use mirror::Mirror;

use crate::flood::Connectivity;
use glam::IVec3;
use serde::{Deserialize, Serialize};
use vxid_core::diff::VoxelDiff;
use vxid_core::math::Face;
use vxid_core::voxel::{ColorIndex, PartId, Voxel, VoxelModel};

/// What a brush does to the cells it touches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum BrushMode {
    /// Add voxels into empty cells (existing voxels are untouched).
    #[default]
    Attach,
    /// Remove solid voxels.
    Erase,
    /// Recolor solid voxels (their part is kept).
    Paint,
}

impl BrushMode {
    /// All modes in UI order.
    pub const ALL: [BrushMode; 3] = [BrushMode::Attach, BrushMode::Erase, BrushMode::Paint];

    /// Stable identifier (i18n / icon / settings key).
    pub const fn key(self) -> &'static str {
        match self {
            BrushMode::Attach => "brush.mode.attach",
            BrushMode::Erase => "brush.mode.erase",
            BrushMode::Paint => "brush.mode.paint",
        }
    }

    /// The cell a hit addresses in this mode: the empty cell in front of the
    /// hit face for [`BrushMode::Attach`], the hit voxel otherwise.
    #[inline]
    pub fn target(self, hit: BrushHit) -> IVec3 {
        match self {
            BrushMode::Attach => hit.adjacent(),
            BrushMode::Erase | BrushMode::Paint => hit.voxel,
        }
    }

    /// The voxel `current` becomes under this mode, or `None` if unchanged.
    #[inline]
    pub fn apply_to(self, current: Voxel, color: ColorIndex, part: PartId) -> Option<Voxel> {
        match self {
            BrushMode::Attach if current.is_empty() && color != 0 => {
                Some(Voxel::with_part(color, part))
            }
            BrushMode::Erase if !current.is_empty() => Some(Voxel::EMPTY),
            BrushMode::Paint if !current.is_empty() && color != 0 => {
                Some(Voxel::with_part(color, current.part))
            }
            _ => None,
        }
    }
}

/// Which cells a brush affects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum BrushShape {
    /// The single hovered cell.
    #[default]
    Voxel,
    /// 3D line between the press and the release cells.
    Line,
    /// Box between the press and the release cells.
    Box,
    /// Ellipsoid fitted in the box between the press and release cells.
    Sphere,
    /// Disc / ring on the plane of the pressed face.
    Circle,
    /// Connected coplanar exposed faces (extrude / erase / paint).
    Face,
    /// Flood fill of the connected region.
    Fill,
}

impl BrushShape {
    /// All shapes in UI order.
    pub const ALL: [BrushShape; 7] = [
        BrushShape::Voxel,
        BrushShape::Line,
        BrushShape::Box,
        BrushShape::Sphere,
        BrushShape::Circle,
        BrushShape::Face,
        BrushShape::Fill,
    ];

    /// Stable identifier (i18n / icon / settings key).
    pub const fn key(self) -> &'static str {
        match self {
            BrushShape::Voxel => "brush.voxel",
            BrushShape::Line => "brush.line",
            BrushShape::Box => "brush.box",
            BrushShape::Sphere => "brush.sphere",
            BrushShape::Circle => "brush.circle",
            BrushShape::Face => "brush.face",
            BrushShape::Fill => "brush.fill",
        }
    }

    /// `true` for shapes defined purely by the two drag endpoints
    /// (rasterized by [`shapes`]); `false` for model-dependent region shapes.
    pub const fn is_geometric(self) -> bool {
        !matches!(self, BrushShape::Face | BrushShape::Fill)
    }

    /// `true` if the shape is defined by a press → release drag.
    pub const fn is_drag(self) -> bool {
        matches!(
            self,
            BrushShape::Line | BrushShape::Box | BrushShape::Sphere | BrushShape::Circle
        )
    }
}

/// A picking result: the solid (or ground) voxel under the cursor and the
/// face that was hit.
///
/// When picking the ground plane of an empty model, use the voxel *below* the
/// ground with [`Face::PosZ`] so that [`BrushHit::adjacent`] lies at `z = 0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BrushHit {
    /// The hit voxel.
    pub voxel: IVec3,
    /// The hit face of that voxel.
    pub face: Face,
}

impl BrushHit {
    /// Creates a hit.
    #[inline]
    pub const fn new(voxel: IVec3, face: Face) -> Self {
        Self { voxel, face }
    }

    /// The cell in front of the hit face.
    #[inline]
    pub fn adjacent(&self) -> IVec3 {
        self.voxel + self.face.normal()
    }
}

/// Applies `mode` to `positions` (expanded with `mirror` images around the
/// model bounds center), clipped to the model bounds.
///
/// * Attach writes `Voxel { color, part }` into empty cells only;
/// * Erase clears solid cells;
/// * Paint recolors solid cells, keeping their part.
///
/// `color == 0` makes Attach and Paint no-ops.
pub fn stroke(
    model: &VoxelModel,
    positions: impl IntoIterator<Item = IVec3>,
    mode: BrushMode,
    color: ColorIndex,
    part: PartId,
    mirror: Mirror,
) -> VoxelDiff {
    let mut diff = VoxelDiff::new();
    stroke_into(&mut diff, model, positions, mode, color, part, mirror);
    diff
}

/// Like [`stroke`] but accumulates into an existing diff, reading the current
/// state *through* the diff (useful for interactive drags: e.g. Attach will
/// not stack on cells it already filled earlier in the same stroke).
pub fn stroke_into(
    diff: &mut VoxelDiff,
    model: &VoxelModel,
    positions: impl IntoIterator<Item = IVec3>,
    mode: BrushMode,
    color: ColorIndex,
    part: PartId,
    mirror: Mirror,
) {
    let bounds = model.bounds();
    for p in mirror.expand(positions, &bounds) {
        if !model.in_bounds(p) {
            continue;
        }
        let current = diff.after(p).unwrap_or_else(|| model.get(p));
        if let Some(v) = mode.apply_to(current, color, part) {
            diff.record(model, p, v);
        }
    }
}

/// A fully configured brush (the state of MagicaVoxel's brush panel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brush {
    /// Attach / Erase / Paint.
    pub mode: BrushMode,
    /// Voxel / Line / Box / Sphere / Circle / Face / Fill.
    pub shape: BrushShape,
    /// Palette index used by Attach and Paint.
    pub color: ColorIndex,
    /// Part assigned to attached voxels.
    pub part: PartId,
    /// Mirror mode.
    pub mirror: Mirror,
    /// Hollow variant of Box / Sphere / Circle.
    pub hollow: bool,
    /// Layers extruded / erased by the Face shape.
    pub face_depth: u32,
    /// Face shape region options.
    pub face: FaceOptions,
    /// Fill shape options.
    pub fill: FillOptions,
    /// Fill shape: restrict to the plane of the hit face (2D bucket fill).
    /// Attach-mode fills are always planar.
    pub fill_on_face_plane: bool,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            mode: BrushMode::Attach,
            shape: BrushShape::Voxel,
            color: 1,
            part: 0,
            mirror: Mirror::NONE,
            hollow: false,
            face_depth: 1,
            face: FaceOptions::default(),
            fill: FillOptions::default(),
            fill_on_face_plane: false,
        }
    }
}

impl Brush {
    /// Creates a brush with default options.
    pub fn new(mode: BrushMode, shape: BrushShape, color: ColorIndex) -> Self {
        Self {
            mode,
            shape,
            color,
            ..Self::default()
        }
    }

    /// Cells covered by a geometric shape for a drag from `start` to `end`
    /// (before mirroring and clipping). Empty for Face / Fill.
    pub fn shape_positions(&self, start: BrushHit, end: BrushHit) -> Vec<IVec3> {
        let a = self.mode.target(start);
        let b = self.mode.target(end);
        match self.shape {
            BrushShape::Voxel => vec![b],
            BrushShape::Line => shapes::line(a, b),
            BrushShape::Box => shapes::cuboid(a, b, self.hollow),
            BrushShape::Sphere => shapes::ellipsoid(a, b, self.hollow),
            BrushShape::Circle => shapes::ellipse(a, b, start.face.axis(), self.hollow),
            BrushShape::Face | BrushShape::Fill => Vec::new(),
        }
    }

    /// Applies the brush for a drag from `start` to `end` (use the same hit
    /// twice for click shapes) and returns the resulting diff.
    pub fn apply(&self, model: &VoxelModel, start: BrushHit, end: BrushHit) -> VoxelDiff {
        let bounds = model.bounds();
        match self.shape {
            BrushShape::Face => {
                let action = match self.mode {
                    BrushMode::Attach => FaceAction::Extrude {
                        depth: self.face_depth,
                        voxel: Some(Voxel::with_part(self.color, self.part)),
                    },
                    BrushMode::Erase => FaceAction::Erase {
                        depth: self.face_depth,
                    },
                    BrushMode::Paint => FaceAction::Paint { color: self.color },
                };
                let mut diff = VoxelDiff::new();
                for h in self.mirror.hit_images(end, &bounds) {
                    diff.merge(&face_brush(model, h.voxel, h.face, action, &self.face));
                }
                diff
            }
            BrushShape::Fill => {
                let mut cells = Vec::new();
                for h in self.mirror.hit_images(end, &bounds) {
                    let mut opts = self.fill;
                    if self.fill_on_face_plane || self.mode == BrushMode::Attach {
                        opts.connectivity = Connectivity::Plane(h.face.axis());
                    }
                    cells.extend(fill_region(model, self.mode.target(h), &opts).cells);
                }
                stroke(model, cells, self.mode, self.color, self.part, Mirror::NONE)
            }
            _ => stroke(
                model,
                self.shape_positions(start, end),
                self.mode,
                self.color,
                self.part,
                self.mirror,
            ),
        }
    }
}
