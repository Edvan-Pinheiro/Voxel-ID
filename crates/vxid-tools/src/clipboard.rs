//! Voxel clipboard: copy / cut / paste with flip and rotate.

use crate::geom::{flip_in_box, rotate_in_box, rotated_size, Rotation};
use crate::ops::{aabb_of, Scope};
use glam::IVec3;
use serde::{Deserialize, Serialize};
use vxid_core::diff::VoxelDiff;
use vxid_core::math::Axis;
use vxid_core::voxel::{Voxel, VoxelMask, VoxelModel};

/// How pasted voxels interact with existing ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PasteMode {
    /// Only fill empty cells.
    Attach,
    /// Replace existing voxels (empty clipboard cells never erase).
    #[default]
    Overwrite,
}

/// Copied voxels, stored relative to the min corner of their bounding box.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clipboard {
    /// Solid voxels with positions relative to the box min corner, each in `[0, size)`.
    pub voxels: Vec<(IVec3, Voxel)>,
    /// Size of the bounding box (zero when empty).
    pub size: IVec3,
    /// World position the content was copied from (paste-in-place offset).
    pub origin: IVec3,
}

impl Clipboard {
    /// Builds a clipboard from world-space voxels (empty ones are skipped),
    /// normalizing positions to their bounding box.
    pub fn from_voxels(voxels: impl IntoIterator<Item = (IVec3, Voxel)>) -> Self {
        let mut list: Vec<(IVec3, Voxel)> =
            voxels.into_iter().filter(|(_, v)| !v.is_empty()).collect();
        let Some(b) = aabb_of(list.iter().map(|(p, _)| *p)) else {
            return Self::default();
        };
        for (p, _) in &mut list {
            *p -= b.min;
        }
        list.sort_by_key(|(p, _)| (p.z, p.y, p.x));
        Self {
            voxels: list,
            size: b.size(),
            origin: b.min,
        }
    }

    /// Copies the solid in-bounds voxels of the selection (the whole model if
    /// the selection is empty).
    pub fn copy(model: &VoxelModel, selection: &VoxelMask) -> Self {
        Self::from_voxels(Scope::new(model, selection).solids())
    }

    /// Copies, and returns the diff erasing the copied voxels.
    pub fn cut(model: &VoxelModel, selection: &VoxelMask) -> (Self, VoxelDiff) {
        let clip = Self::copy(model, selection);
        let mut diff = VoxelDiff::new();
        for (p, _) in &clip.voxels {
            diff.record(model, *p + clip.origin, Voxel::EMPTY);
        }
        (clip, diff)
    }

    /// Number of voxels.
    #[inline]
    pub fn len(&self) -> usize {
        self.voxels.len()
    }

    /// `true` if nothing was copied.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.voxels.is_empty()
    }

    /// Diff pasting the content with its min corner at `offset`, clipped to
    /// the model bounds.
    pub fn paste(&self, model: &VoxelModel, offset: IVec3, mode: PasteMode) -> VoxelDiff {
        let mut diff = VoxelDiff::new();
        for (p, v) in &self.voxels {
            let q = *p + offset;
            if !model.in_bounds(q) || (mode == PasteMode::Attach && model.is_solid(q)) {
                continue;
            }
            diff.record(model, q, *v);
        }
        diff
    }

    /// Diff pasting at the original location.
    pub fn paste_in_place(&self, model: &VoxelModel, mode: PasteMode) -> VoxelDiff {
        self.paste(model, self.origin, mode)
    }

    /// In-bounds positions the content would occupy when pasted at `offset`
    /// (typically the new selection after a paste).
    pub fn pasted_mask(&self, model: &VoxelModel, offset: IVec3) -> VoxelMask {
        self.voxels
            .iter()
            .map(|(p, _)| *p + offset)
            .filter(|q| model.in_bounds(*q))
            .collect()
    }

    /// Flips the content along `axis` (in place).
    pub fn flip(&mut self, axis: Axis) {
        for (p, _) in &mut self.voxels {
            *p = flip_in_box(*p, self.size, axis);
        }
    }

    /// Rotates the content by a quarter turn around `axis` (in place); the
    /// two perpendicular dimensions of `size` are swapped.
    pub fn rotate(&mut self, axis: Axis, rot: Rotation) {
        for (p, _) in &mut self.voxels {
            *p = rotate_in_box(*p, self.size, axis, rot);
        }
        self.size = rotated_size(self.size, axis);
    }

    /// Flipped copy.
    pub fn flipped(&self, axis: Axis) -> Self {
        let mut c = self.clone();
        c.flip(axis);
        c
    }

    /// Rotated copy.
    pub fn rotated(&self, axis: Axis, rot: Rotation) -> Self {
        let mut c = self.clone();
        c.rotate(axis, rot);
        c
    }
}
