//! Color-level operations: fill, clear, invert, replace, noise.

use super::{OpResult, Scope};
use crate::rng::{hash3, unit_f32};
use serde::{Deserialize, Serialize};
use vxid_core::diff::VoxelDiff;
use vxid_core::voxel::{ColorIndex, Voxel, VoxelMask, VoxelModel};

/// Fills every in-scope cell (empty ones included) with `color`, keeping the
/// part of existing voxels. Whole model: every cell of the bounds; selection:
/// every selected cell. `color == 0` behaves like [`clear`].
pub fn fill(model: &VoxelModel, selection: &VoxelMask, color: ColorIndex) -> OpResult {
    if color == 0 {
        return clear(model, selection);
    }
    let scope = Scope::new(model, selection);
    let mut diff = VoxelDiff::new();
    for p in scope.cells() {
        diff.record(model, p, Voxel::with_part(color, model.get(p).part));
    }
    OpResult::from_diff(diff)
}

/// Erases every solid voxel in scope (the selection becomes empty).
pub fn clear(model: &VoxelModel, selection: &VoxelMask) -> OpResult {
    let scope = Scope::new(model, selection);
    let mut diff = VoxelDiff::new();
    for (p, _) in scope.solids() {
        diff.record(model, p, Voxel::EMPTY);
    }
    OpResult::from_diff(diff).with_selection_if(&scope, VoxelMask::new())
}

/// Swaps empty and solid cells inside the scope region (model bounds, or the
/// selection's bounding box): solid → empty, empty → `color`. With a
/// selection, the new voxels become the selection.
pub fn invert(model: &VoxelModel, selection: &VoxelMask, color: ColorIndex) -> OpResult {
    let scope = Scope::new(model, selection);
    let Some(region) = scope.region() else {
        return OpResult::default();
    };
    let mut diff = VoxelDiff::new();
    let mut added = VoxelMask::new();
    for p in region.iter() {
        if model.is_solid(p) {
            diff.record(model, p, Voxel::EMPTY);
        } else if color != 0 {
            diff.record(model, p, Voxel::new(color));
            added.insert(p);
        }
    }
    OpResult::from_diff(diff).with_selection_if(&scope, added)
}

/// Replaces palette index `from` by `to` in scope (`to == 0` erases; parts are
/// kept). `from == 0` is a no-op.
pub fn replace_color(
    model: &VoxelModel,
    selection: &VoxelMask,
    from: ColorIndex,
    to: ColorIndex,
) -> OpResult {
    let scope = Scope::new(model, selection);
    let mut diff = VoxelDiff::new();
    if from == 0 || from == to {
        return OpResult::default();
    }
    let mut removed = Vec::new();
    for (p, v) in scope.solids() {
        if v.color == from {
            if to == 0 {
                diff.record(model, p, Voxel::EMPTY);
                removed.push(p);
            } else {
                diff.record(model, p, Voxel::with_part(to, v.part));
            }
        }
    }
    let res = OpResult::from_diff(diff);
    match scope.selection() {
        Some(sel) if !removed.is_empty() => {
            let mut s = sel.clone();
            for p in removed {
                s.remove(p);
            }
            res.with_selection(s)
        }
        _ => res,
    }
}

/// Parameters of the color jitter.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NoiseParams {
    /// Seed (same seed → same result).
    pub seed: u64,
    /// Probability in `[0, 1]` that a voxel is affected.
    pub probability: f32,
    /// Maximum palette index offset (±strength), clamped to `1..=255`.
    pub strength: u8,
}

impl Default for NoiseParams {
    fn default() -> Self {
        Self {
            seed: 1,
            probability: 0.5,
            strength: 2,
        }
    }
}

/// Random color jitter: each in-scope voxel is, with
/// [`NoiseParams::probability`], shifted by a random palette offset in
/// `[-strength, strength]`. Position-hashed, hence fully deterministic.
pub fn noise(model: &VoxelModel, selection: &VoxelMask, params: &NoiseParams) -> OpResult {
    let scope = Scope::new(model, selection);
    let mut diff = VoxelDiff::new();
    let s = params.strength as i32;
    if s == 0 || params.probability <= 0.0 {
        return OpResult::default();
    }
    let span = (2 * s + 1) as u64;
    for (p, v) in scope.solids() {
        let h = hash3(p.x, p.y, p.z, params.seed);
        if unit_f32(h) >= params.probability {
            continue;
        }
        let delta = ((h & 0xFFFF) % span) as i32 - s;
        let c = (v.color as i32 + delta).clamp(1, 255) as ColorIndex;
        diff.record(model, p, Voxel::with_part(c, v.part));
    }
    OpResult::from_diff(diff)
}
