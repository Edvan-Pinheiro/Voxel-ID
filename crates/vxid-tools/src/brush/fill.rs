//! Flood fill (MagicaVoxel's "Fill" shape).

use crate::flood::{flood, Connectivity, FloodRegion, DEFAULT_MAX_VOXELS};
use glam::IVec3;
use serde::{Deserialize, Serialize};
use vxid_core::diff::VoxelDiff;
use vxid_core::voxel::{ColorIndex, Voxel, VoxelModel};

/// Options of the flood fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillOptions {
    /// 3D (6-neighbour) or 2D on a plane (4-neighbour).
    pub connectivity: Connectivity,
    /// For a solid seed: only grow through voxels of the seed color
    /// (`false` = any solid voxel connected to the seed).
    pub same_color: bool,
    /// Safety limit on the region size.
    pub max_voxels: usize,
}

impl Default for FillOptions {
    fn default() -> Self {
        Self {
            connectivity: Connectivity::Volume,
            same_color: true,
            max_voxels: DEFAULT_MAX_VOXELS,
        }
    }
}

/// The region a fill starting at `seed` would affect.
///
/// * solid seed → connected solid voxels (of the same color when
///   [`FillOptions::same_color`]);
/// * empty seed → connected empty cells (a "bucket fill" of empty space,
///   bounded by solids and the model bounds — mostly useful in 2D).
///
/// Always clipped to the model bounds; empty if `seed` is out of bounds.
pub fn fill_region(model: &VoxelModel, seed: IVec3, opts: &FillOptions) -> FloodRegion {
    if !model.in_bounds(seed) {
        return FloodRegion::default();
    }
    let seed_color = model.color(seed);
    flood(seed, opts.connectivity, opts.max_voxels, |q| {
        if !model.in_bounds(q) {
            return false;
        }
        let c = model.color(q);
        if seed_color == 0 {
            c == 0
        } else {
            c != 0 && (!opts.same_color || c == seed_color)
        }
    })
}

/// Paint-bucket: recolors the solid region connected to `seed` (see
/// [`fill_region`]) with `color`, keeping parts. Returns an empty diff for an
/// empty seed or `color == 0`.
pub fn flood_fill(
    model: &VoxelModel,
    seed: IVec3,
    color: ColorIndex,
    opts: &FillOptions,
) -> VoxelDiff {
    let mut diff = VoxelDiff::new();
    if color == 0 || !model.is_solid(seed) {
        return diff;
    }
    for p in fill_region(model, seed, opts).cells {
        diff.record(model, p, Voxel::with_part(color, model.get(p).part));
    }
    diff
}
