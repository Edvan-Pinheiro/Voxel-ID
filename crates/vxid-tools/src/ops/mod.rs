//! MagicaVoxel "Edit" panel operations.
//!
//! Every operation applies to the **selection if it is non-empty, otherwise
//! the whole model** (see [`Scope`]) and returns an [`OpResult`]:
//!
//! * `diff` — the voxel changes (apply / revert through the document);
//! * `new_size` — set when the model bounds change (rotate, scale, crop);
//! * `new_selection` — set when the selection must follow the edit (moved,
//!   rotated or pruned voxels). `None` means "leave the selection as is".
//!
//! Moving operations keep each voxel's `part`. All writes are clipped to the
//! (new) model bounds; voxels stored outside the bounds are ignored.
//!
//! [`EditOp`] wraps every operation as data (Strategy / Command-friendly).

mod color;
mod morph;
mod transform;

pub use color::{clear, fill, invert, noise, replace_color, NoiseParams};
pub use morph::{erode, hollow, outline};
pub use transform::{center, crop, flip, mirror, rotate, scale, translate, ScaleFactor};

use crate::geom::Rotation;
use glam::{IVec3, UVec3};
use serde::{Deserialize, Serialize};
use vxid_core::diff::VoxelDiff;
use vxid_core::math::{Axis, IAabb};
use vxid_core::voxel::{ColorIndex, Voxel, VoxelMask, VoxelModel};

/// Outcome of an edit operation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpResult {
    /// Voxel changes.
    pub diff: VoxelDiff,
    /// New model bounds, if they change.
    pub new_size: Option<UVec3>,
    /// New selection, if it must follow the edit.
    pub new_selection: Option<VoxelMask>,
}

impl OpResult {
    /// Result consisting of a diff only.
    pub fn from_diff(diff: VoxelDiff) -> Self {
        Self {
            diff,
            ..Self::default()
        }
    }

    /// Sets [`OpResult::new_size`].
    pub fn with_size(mut self, size: UVec3) -> Self {
        self.new_size = Some(size);
        self
    }

    /// Sets [`OpResult::new_selection`].
    pub fn with_selection(mut self, mask: VoxelMask) -> Self {
        self.new_selection = Some(mask);
        self
    }

    /// Sets [`OpResult::new_selection`] only when `scope` is a selection.
    pub fn with_selection_if(self, scope: &Scope<'_>, mask: VoxelMask) -> Self {
        if scope.is_selection() {
            self.with_selection(mask)
        } else {
            self
        }
    }

    /// `true` if the operation changes neither voxels, size nor selection.
    pub fn is_noop(&self) -> bool {
        self.diff.is_empty() && self.new_size.is_none() && self.new_selection.is_none()
    }

    /// Convenience for tests and simple hosts: applies the diff and the new
    /// size to `model`, returning the previous size (needed by [`Self::revert`]).
    pub fn apply(&self, model: &mut VoxelModel) -> UVec3 {
        let old = model.size();
        self.diff.apply(model);
        if let Some(s) = self.new_size {
            // Sizes produced by this crate are always clamped to valid values.
            let _ = model.set_size(s);
        }
        old
    }

    /// Undoes [`Self::apply`].
    pub fn revert(&self, model: &mut VoxelModel, old_size: UVec3) {
        self.diff.revert(model);
        let _ = model.set_size(old_size);
    }
}

/// The set of cells an operation works on: the selection when non-empty,
/// otherwise the whole model. Always restricted to the model bounds.
#[derive(Debug, Clone, Copy)]
pub struct Scope<'a> {
    model: &'a VoxelModel,
    selection: Option<&'a VoxelMask>,
}

impl<'a> Scope<'a> {
    /// Selection scope if `selection` is non-empty, whole model otherwise.
    pub fn new(model: &'a VoxelModel, selection: &'a VoxelMask) -> Self {
        Self {
            model,
            selection: (!selection.is_empty()).then_some(selection),
        }
    }

    /// Whole-model scope.
    pub fn whole(model: &'a VoxelModel) -> Self {
        Self {
            model,
            selection: None,
        }
    }

    /// The model.
    #[inline]
    pub fn model(&self) -> &'a VoxelModel {
        self.model
    }

    /// The selection, if the scope is selection-restricted.
    #[inline]
    pub fn selection(&self) -> Option<&'a VoxelMask> {
        self.selection
    }

    /// `true` if the scope is a (non-empty) selection.
    #[inline]
    pub fn is_selection(&self) -> bool {
        self.selection.is_some()
    }

    /// `true` if `p` is in bounds and in the scope.
    pub fn contains(&self, p: IVec3) -> bool {
        self.model.in_bounds(p) && self.selection.is_none_or(|s| s.contains(p))
    }

    /// Solid in-bounds voxels in scope.
    pub fn solids(&self) -> Vec<(IVec3, Voxel)> {
        match self.selection {
            None => self
                .model
                .iter()
                .filter(|(p, _)| self.model.in_bounds(*p))
                .collect(),
            Some(sel) => sel
                .iter()
                .filter(|p| self.model.in_bounds(*p))
                .map(|p| (p, self.model.get(p)))
                .filter(|(_, v)| !v.is_empty())
                .collect(),
        }
    }

    /// All in-bounds cells in scope, empty ones included (whole model: every
    /// cell of the bounds; selection: every selected cell).
    pub fn cells(&self) -> Vec<IVec3> {
        match self.selection {
            None => self.model.bounds().iter().collect(),
            Some(sel) => sel.iter().filter(|p| self.model.in_bounds(*p)).collect(),
        }
    }

    /// Box the operation works in: the model bounds, or the selection's
    /// bounding box clipped to the model bounds. `None` if empty.
    pub fn region(&self) -> Option<IAabb> {
        let bounds = self.model.bounds();
        match self.selection {
            None => Some(bounds),
            Some(sel) => sel
                .bounds()
                .map(|b| b.intersect(&bounds))
                .filter(|b| !b.is_empty()),
        }
    }

    /// Tight bounds of the solid voxels in scope.
    pub fn content_bounds(&self) -> Option<IAabb> {
        aabb_of(self.solids().iter().map(|(p, _)| *p))
    }
}

/// Tight bounds of a set of positions.
pub(crate) fn aabb_of(mut it: impl Iterator<Item = IVec3>) -> Option<IAabb> {
    let first = it.next()?;
    let mut b = IAabb::single(first);
    for p in it {
        b.min = b.min.min(p);
        b.max = b.max.max(p + IVec3::ONE);
    }
    Some(b)
}

/// Moves `sources` through `map`: erases every source, then writes each voxel
/// at its mapped position when it lies inside `target_bounds`. Returns the
/// diff and the mask of written positions.
pub(crate) fn relocate(
    model: &VoxelModel,
    sources: &[(IVec3, Voxel)],
    target_bounds: &IAabb,
    map: impl Fn(IVec3) -> IVec3,
) -> (VoxelDiff, VoxelMask) {
    let mut diff = VoxelDiff::new();
    let mut mask = VoxelMask::new();
    for (p, _) in sources {
        diff.record(model, *p, Voxel::EMPTY);
    }
    for (p, v) in sources {
        let q = map(*p);
        if target_bounds.contains(q) {
            diff.record(model, q, *v);
            mask.insert(q);
        }
    }
    (diff, mask)
}

/// Every edit operation as data.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum EditOp {
    /// Fill every cell in scope with a color.
    Fill {
        /// Palette index.
        color: ColorIndex,
    },
    /// Erase every voxel in scope.
    Clear,
    /// Swap empty and solid cells in the scope region.
    Invert {
        /// Color of the new voxels.
        color: ColorIndex,
    },
    /// Flip along an axis.
    Flip(Axis),
    /// Symmetrize: copy one half onto the other.
    Mirror {
        /// Mirror axis.
        axis: Axis,
        /// Copy the positive half onto the negative one (default: negative → positive).
        from_positive: bool,
    },
    /// Quarter turn.
    Rotate {
        /// Rotation axis.
        axis: Axis,
        /// Direction.
        rotation: Rotation,
    },
    /// Shift by an offset.
    Translate {
        /// Offset in voxels.
        offset: IVec3,
        /// Wrap around the bounds ("loop").
        wrap: bool,
    },
    /// Scale ×2 or ×0.5.
    Scale(ScaleFactor),
    /// Remove interior voxels.
    Hollow,
    /// Add a one-voxel shell.
    Outline {
        /// Color of the shell.
        color: ColorIndex,
    },
    /// Remove the outer layer.
    Erode,
    /// Replace a color by another.
    ReplaceColor {
        /// Color to replace.
        from: ColorIndex,
        /// Replacement (`0` erases).
        to: ColorIndex,
    },
    /// Crop the bounds to the content (or the selection box).
    Crop,
    /// Center the content in the bounds.
    Center,
    /// Random color jitter.
    Noise(NoiseParams),
}

impl EditOp {
    /// Stable identifier (i18n / icon / menu key).
    pub const fn key(&self) -> &'static str {
        match self {
            EditOp::Fill { .. } => "op.fill",
            EditOp::Clear => "op.clear",
            EditOp::Invert { .. } => "op.invert",
            EditOp::Flip(_) => "op.flip",
            EditOp::Mirror { .. } => "op.mirror",
            EditOp::Rotate { .. } => "op.rotate",
            EditOp::Translate { .. } => "op.translate",
            EditOp::Scale(_) => "op.scale",
            EditOp::Hollow => "op.hollow",
            EditOp::Outline { .. } => "op.outline",
            EditOp::Erode => "op.erode",
            EditOp::ReplaceColor { .. } => "op.replace_color",
            EditOp::Crop => "op.crop",
            EditOp::Center => "op.center",
            EditOp::Noise(_) => "op.noise",
        }
    }

    /// Runs the operation on `model`, restricted to `selection` if non-empty.
    pub fn run(&self, model: &VoxelModel, selection: &VoxelMask) -> OpResult {
        match *self {
            EditOp::Fill { color } => fill(model, selection, color),
            EditOp::Clear => clear(model, selection),
            EditOp::Invert { color } => invert(model, selection, color),
            EditOp::Flip(axis) => flip(model, selection, axis),
            EditOp::Mirror {
                axis,
                from_positive,
            } => mirror(model, selection, axis, from_positive),
            EditOp::Rotate { axis, rotation } => rotate(model, selection, axis, rotation),
            EditOp::Translate { offset, wrap } => translate(model, selection, offset, wrap),
            EditOp::Scale(f) => scale(model, selection, f),
            EditOp::Hollow => hollow(model, selection),
            EditOp::Outline { color } => outline(model, selection, color),
            EditOp::Erode => erode(model, selection),
            EditOp::ReplaceColor { from, to } => replace_color(model, selection, from, to),
            EditOp::Crop => crop(model, selection),
            EditOp::Center => center(model, selection),
            EditOp::Noise(p) => noise(model, selection, &p),
        }
    }
}
