//! Selection tools. Each returns a [`VoxelMask`] of **solid, in-bounds**
//! voxels; combining it with the current selection (replace / add /
//! subtract / intersect) is done by [`vxid_core::selection::Selection::apply`].

use crate::flood::{flood, Connectivity, DEFAULT_MAX_VOXELS};
use crate::geom::NEIGHBORS_6;
use glam::IVec3;
use serde::{Deserialize, Serialize};
use vxid_core::math::IAabb;
use vxid_core::voxel::{ColorIndex, PartId, VoxelMask, VoxelModel};

/// Every solid voxel inside the model bounds.
pub fn select_all(model: &VoxelModel) -> VoxelMask {
    model
        .iter()
        .filter(|(p, _)| model.in_bounds(*p))
        .map(|(p, _)| p)
        .collect()
}

/// Solid voxels inside the box spanned by two inclusive corners.
pub fn box_select(model: &VoxelModel, a: IVec3, b: IVec3) -> VoxelMask {
    box_select_aabb(model, &IAabb::from_corners(a, b))
}

/// Solid voxels inside `aabb` (clipped to the model bounds).
pub fn box_select_aabb(model: &VoxelModel, aabb: &IAabb) -> VoxelMask {
    let bx = aabb.intersect(&model.bounds());
    if bx.is_empty() {
        return VoxelMask::new();
    }
    if bx.volume() <= model.len() as u64 {
        bx.iter().filter(|p| model.is_solid(*p)).collect()
    } else {
        model
            .iter()
            .filter(|(p, _)| bx.contains(*p))
            .map(|(p, _)| p)
            .collect()
    }
}

/// Magic wand options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WandOptions {
    /// Grow through any solid voxel (selects the whole connected object)
    /// instead of only voxels of the seed color.
    pub any_color: bool,
    /// 3D (default) or planar connectivity.
    pub connectivity: Connectivity,
    /// Safety limit.
    pub max_voxels: usize,
}

impl Default for WandOptions {
    fn default() -> Self {
        Self {
            any_color: false,
            connectivity: Connectivity::Volume,
            max_voxels: DEFAULT_MAX_VOXELS,
        }
    }
}

/// Magic wand: voxels connected to `seed` (6-neighbourhood by default) having
/// the seed color (or any color with [`WandOptions::any_color`]). Empty if
/// the seed is empty or out of bounds.
pub fn magic_wand(model: &VoxelModel, seed: IVec3, opts: &WandOptions) -> VoxelMask {
    if !model.in_bounds(seed) {
        return VoxelMask::new();
    }
    let seed_color = model.color(seed);
    if seed_color == 0 {
        return VoxelMask::new();
    }
    flood(seed, opts.connectivity, opts.max_voxels, |q| {
        if !model.in_bounds(q) {
            return false;
        }
        let c = model.color(q);
        c != 0 && (opts.any_color || c == seed_color)
    })
    .cells
    .into_iter()
    .collect()
}

/// Every in-bounds voxel of palette index `color` (global, not connected).
pub fn select_color(model: &VoxelModel, color: ColorIndex) -> VoxelMask {
    if color == 0 {
        return VoxelMask::new();
    }
    model
        .iter()
        .filter(|(p, v)| v.color == color && model.in_bounds(*p))
        .map(|(p, _)| p)
        .collect()
}

/// Every in-bounds voxel owned by `part`.
pub fn select_part(model: &VoxelModel, part: PartId) -> VoxelMask {
    model
        .iter_part(part)
        .filter(|(p, _)| model.in_bounds(*p))
        .map(|(p, _)| p)
        .collect()
}

/// Grows the selection by one voxel: adds the solid in-bounds 6-neighbours.
pub fn grow(model: &VoxelModel, mask: &VoxelMask) -> VoxelMask {
    let mut out = mask.clone();
    for p in mask.iter() {
        for d in NEIGHBORS_6 {
            let q = p + d;
            if model.in_bounds(q) && model.is_solid(q) {
                out.insert(q);
            }
        }
    }
    out
}

/// Shrinks the selection by one voxel: removes members having at least one
/// 6-neighbour outside the selection.
pub fn shrink(mask: &VoxelMask) -> VoxelMask {
    mask.iter()
        .filter(|p| NEIGHBORS_6.iter().all(|d| mask.contains(*p + *d)))
        .collect()
}

/// Solid in-bounds voxels **not** in `mask`.
pub fn invert(model: &VoxelModel, mask: &VoxelMask) -> VoxelMask {
    model
        .iter()
        .filter(|(p, _)| model.in_bounds(*p) && !mask.contains(*p))
        .map(|(p, _)| p)
        .collect()
}

/// Selection tools as data (Strategy pattern), handy for tool registries and
/// scripted / replayable actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectTool {
    /// Every solid voxel.
    All,
    /// Box between two inclusive corners.
    Box {
        /// First corner.
        a: IVec3,
        /// Second corner.
        b: IVec3,
    },
    /// Connected region from a seed.
    Wand {
        /// Seed voxel.
        seed: IVec3,
        /// Options.
        opts: WandOptions,
    },
    /// Global color match.
    Color(ColorIndex),
    /// Every voxel of a part.
    Part(PartId),
}

impl SelectTool {
    /// Stable identifier.
    pub const fn key(&self) -> &'static str {
        match self {
            SelectTool::All => "select.all",
            SelectTool::Box { .. } => "select.box",
            SelectTool::Wand { .. } => "select.wand",
            SelectTool::Color(_) => "select.color",
            SelectTool::Part(_) => "select.part",
        }
    }

    /// Runs the tool.
    pub fn run(&self, model: &VoxelModel) -> VoxelMask {
        match *self {
            SelectTool::All => select_all(model),
            SelectTool::Box { a, b } => box_select(model, a, b),
            SelectTool::Wand { seed, opts } => magic_wand(model, seed, &opts),
            SelectTool::Color(c) => select_color(model, c),
            SelectTool::Part(p) => select_part(model, p),
        }
    }
}
