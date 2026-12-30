//! Morphological operations: hollow, outline (dilate), erode.

use super::{OpResult, Scope};
use crate::geom::NEIGHBORS_6;
use glam::IVec3;
use vxid_core::diff::VoxelDiff;
use vxid_core::voxel::{ColorIndex, Voxel, VoxelMask, VoxelModel};

fn solid_in_bounds(model: &VoxelModel, p: IVec3) -> bool {
    model.in_bounds(p) && model.is_solid(p)
}

/// Selection minus `removed` (when the scope is a selection).
fn pruned(scope: &Scope<'_>, removed: &[IVec3]) -> Option<VoxelMask> {
    scope.selection().map(|sel| {
        let mut s = sel.clone();
        for p in removed {
            s.remove(*p);
        }
        s
    })
}

/// Removes in-scope voxels whose six neighbours are all solid (and inside
/// the bounds), leaving a one-voxel thick shell. Neighbours are read from the
/// original model, so the result does not depend on visiting order.
pub fn hollow(model: &VoxelModel, selection: &VoxelMask) -> OpResult {
    let scope = Scope::new(model, selection);
    let removed: Vec<IVec3> = scope
        .solids()
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| NEIGHBORS_6.iter().all(|d| solid_in_bounds(model, *p + *d)))
        .collect();
    let mut diff = VoxelDiff::new();
    for p in &removed {
        diff.record(model, *p, Voxel::EMPTY);
    }
    OpResult {
        diff,
        new_size: None,
        new_selection: pruned(&scope, &removed),
    }
}

/// Dilate: adds a one-voxel shell of `color` in the empty in-bounds cells
/// 6-adjacent to an in-scope voxel. With a selection, the shell is added to it.
pub fn outline(model: &VoxelModel, selection: &VoxelMask, color: ColorIndex) -> OpResult {
    if color == 0 {
        return OpResult::default();
    }
    let scope = Scope::new(model, selection);
    let mut diff = VoxelDiff::new();
    let mut added = Vec::new();
    for (p, _) in scope.solids() {
        for d in NEIGHBORS_6 {
            let q = p + d;
            if model.in_bounds(q) && !model.is_solid(q) && diff.after(q).is_none() {
                diff.record(model, q, Voxel::new(color));
                added.push(q);
            }
        }
    }
    let new_selection = scope.selection().map(|sel| {
        let mut s = sel.clone();
        for p in added {
            s.insert(p);
        }
        s
    });
    OpResult {
        diff,
        new_size: None,
        new_selection,
    }
}

/// Erode: removes in-scope voxels having at least one empty (or
/// out-of-bounds) 6-neighbour.
pub fn erode(model: &VoxelModel, selection: &VoxelMask) -> OpResult {
    let scope = Scope::new(model, selection);
    let removed: Vec<IVec3> = scope
        .solids()
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| NEIGHBORS_6.iter().any(|d| !solid_in_bounds(model, *p + *d)))
        .collect();
    let mut diff = VoxelDiff::new();
    for p in &removed {
        diff.record(model, *p, Voxel::EMPTY);
    }
    OpResult {
        diff,
        new_size: None,
        new_selection: pruned(&scope, &removed),
    }
}
