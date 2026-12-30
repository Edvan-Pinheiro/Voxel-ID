//! Voxel selection.

use crate::math::IAabb;
use crate::voxel::{VoxelMask, VoxelModel};
use glam::IVec3;
use serde::{Deserialize, Serialize};

/// How a new selection combines with the existing one
/// (Blender: `Shift` = add, `Ctrl` = subtract).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SelectMode {
    /// Replace the selection.
    #[default]
    Replace,
    /// Union.
    Add,
    /// Difference.
    Subtract,
    /// Intersection.
    Intersect,
}

/// The set of selected voxels.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    mask: VoxelMask,
}

impl Selection {
    /// Empty selection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Underlying mask.
    #[inline]
    pub fn mask(&self) -> &VoxelMask {
        &self.mask
    }

    /// Number of selected voxels.
    #[inline]
    pub fn len(&self) -> usize {
        self.mask.len()
    }

    /// `true` if nothing is selected.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.mask.is_empty()
    }

    /// `true` if `p` is selected.
    #[inline]
    pub fn contains(&self, p: IVec3) -> bool {
        self.mask.contains(p)
    }

    /// Clears the selection.
    pub fn clear(&mut self) {
        self.mask.clear();
    }

    /// Combines `other` into the selection using `mode`.
    pub fn apply(&mut self, other: &VoxelMask, mode: SelectMode) {
        match mode {
            SelectMode::Replace => self.mask = other.clone(),
            SelectMode::Add => self.mask.union_with(other),
            SelectMode::Subtract => self.mask.subtract(other),
            SelectMode::Intersect => self.mask.intersect_with(other),
        }
    }

    /// Selects every solid voxel.
    pub fn select_all(&mut self, model: &VoxelModel) {
        self.mask = model.iter().map(|(p, _)| p).collect();
    }

    /// Inverts the selection relative to the model's solid voxels.
    pub fn invert(&mut self, model: &VoxelModel) {
        let all: VoxelMask = model.iter().map(|(p, _)| p).collect();
        let mut inv = all;
        inv.subtract(&self.mask);
        self.mask = inv;
    }

    /// Removes selected coordinates that are no longer solid.
    pub fn prune(&mut self, model: &VoxelModel) {
        let dead: Vec<IVec3> = self.mask.iter().filter(|p| !model.is_solid(*p)).collect();
        for p in dead {
            self.mask.remove(p);
        }
    }

    /// Bounds of the selection.
    pub fn bounds(&self) -> Option<IAabb> {
        self.mask.bounds()
    }

    /// Replaces the selection with `mask`.
    pub fn set_mask(&mut self, mask: VoxelMask) {
        self.mask = mask;
    }

    /// Iterates selected coordinates.
    pub fn iter(&self) -> impl Iterator<Item = IVec3> + '_ {
        self.mask.iter()
    }
}
