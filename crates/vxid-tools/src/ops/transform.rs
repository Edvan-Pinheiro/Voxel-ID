//! Geometric operations: flip, mirror, rotate, translate, scale, crop, center.

use super::{aabb_of, relocate, OpResult, Scope};
use crate::geom::{
    floor_half, mirror_in_aabb, rotate_in_box, rotated_size, wrap_in_aabb, Rotation,
};
use glam::{IVec3, UVec3};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use vxid_core::diff::VoxelDiff;
use vxid_core::math::{Axis, IAabb};
use vxid_core::voxel::{Voxel, VoxelMask, VoxelModel, MAX_DIMENSION};

/// Clamps a size to the valid model range `[1, MAX_DIMENSION]`.
fn clamp_size(s: IVec3) -> UVec3 {
    s.clamp(IVec3::ONE, IVec3::splat(MAX_DIMENSION as i32))
        .as_uvec3()
}

/// Flips the scope along `axis`, across the center of the model bounds (whole
/// model) or of the selection's bounding box.
pub fn flip(model: &VoxelModel, selection: &VoxelMask, axis: Axis) -> OpResult {
    let scope = Scope::new(model, selection);
    let Some(region) = scope.region() else {
        return OpResult::default();
    };
    let (diff, mask) = relocate(model, &scope.solids(), &model.bounds(), |p| {
        mirror_in_aabb(p, &region, axis)
    });
    OpResult::from_diff(diff).with_selection_if(&scope, mask)
}

/// Symmetrize (MagicaVoxel "mirror"): the negative half of the scope region
/// along `axis` is copied onto the positive half (or the reverse with
/// `from_positive`). In-scope voxels of the destination half are replaced; the
/// middle slice of odd-sized regions is kept.
pub fn mirror(
    model: &VoxelModel,
    selection: &VoxelMask,
    axis: Axis,
    from_positive: bool,
) -> OpResult {
    let scope = Scope::new(model, selection);
    let Some(region) = scope.region() else {
        return OpResult::default();
    };
    let a = axis.index();
    let side = |p: IVec3| {
        let rel = p[a] - region.min[a];
        rel.cmp(&(region.size()[a] - 1 - rel))
    };
    let (source, target) = if from_positive {
        (Ordering::Greater, Ordering::Less)
    } else {
        (Ordering::Less, Ordering::Greater)
    };
    let solids = scope.solids();
    let mut diff = VoxelDiff::new();
    let mut mask = VoxelMask::new();
    for (p, _) in &solids {
        if side(*p) == target {
            diff.record(model, *p, Voxel::EMPTY);
        } else {
            mask.insert(*p);
        }
    }
    for (p, v) in &solids {
        if side(*p) == source {
            let q = mirror_in_aabb(*p, &region, axis);
            diff.record(model, q, *v);
            mask.insert(q);
        }
    }
    OpResult::from_diff(diff).with_selection_if(&scope, mask)
}

/// Quarter turn around `axis`.
///
/// * Whole model: rotates inside the bounds and swaps the two dimensions
///   perpendicular to `axis` (`new_size` is always set).
/// * Selection: rotates the selected voxels around the center of their
///   bounding box (clipped to the model bounds); the selection follows.
pub fn rotate(model: &VoxelModel, selection: &VoxelMask, axis: Axis, rot: Rotation) -> OpResult {
    let scope = Scope::new(model, selection);
    let solids = scope.solids();
    if !scope.is_selection() {
        let size = model.size().as_ivec3();
        let new_size = rotated_size(size, axis);
        let (diff, _) = relocate(model, &solids, &IAabb::new(IVec3::ZERO, new_size), |p| {
            rotate_in_box(p, size, axis, rot)
        });
        return OpResult::from_diff(diff).with_size(new_size.as_uvec3());
    }
    let Some(r) = aabb_of(solids.iter().map(|(p, _)| *p)) else {
        return OpResult::default();
    };
    let rs = r.size();
    let ns = rotated_size(rs, axis);
    let origin = r.min + floor_half(rs - ns);
    let (diff, mask) = relocate(model, &solids, &model.bounds(), |p| {
        origin + rotate_in_box(p - r.min, rs, axis, rot)
    });
    OpResult::from_diff(diff).with_selection(mask)
}

/// Shifts the scope by `offset`. With `wrap` ("loop"), voxels leaving the
/// model bounds re-enter on the opposite side; otherwise they are dropped.
pub fn translate(model: &VoxelModel, selection: &VoxelMask, offset: IVec3, wrap: bool) -> OpResult {
    let scope = Scope::new(model, selection);
    let bounds = model.bounds();
    let (diff, mask) = relocate(model, &scope.solids(), &bounds, |p| {
        let q = p + offset;
        if wrap {
            wrap_in_aabb(q, &bounds)
        } else {
            q
        }
    });
    OpResult::from_diff(diff).with_selection_if(&scope, mask)
}

/// Scale factor of [`scale`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScaleFactor {
    /// ×2: every voxel becomes a 2×2×2 block.
    Double,
    /// ×0.5: every 2×2×2 block becomes one voxel (solid if any cell is solid,
    /// colored with the most frequent color, ties → lowest index).
    Half,
}

/// Scales the scope by ×2 or ×0.5.
///
/// * Whole model: relative to the origin; the bounds are scaled too
///   (`new_size`, ×2 is clamped to `MAX_DIMENSION`, ×0.5 rounds up).
/// * Selection: relative to the min corner of the selected voxels, clipped to
///   the model bounds; the selection follows.
pub fn scale(model: &VoxelModel, selection: &VoxelMask, factor: ScaleFactor) -> OpResult {
    let scope = Scope::new(model, selection);
    let solids = scope.solids();
    let (origin, target, new_size) = if scope.is_selection() {
        let Some(r) = aabb_of(solids.iter().map(|(p, _)| *p)) else {
            return OpResult::default();
        };
        (r.min, model.bounds(), None)
    } else {
        let size = model.size().as_ivec3();
        let ns = match factor {
            ScaleFactor::Double => clamp_size(size * 2),
            ScaleFactor::Half => clamp_size((size + IVec3::ONE) / 2),
        };
        (IVec3::ZERO, IAabb::from_size(ns), Some(ns))
    };

    let mut diff = VoxelDiff::new();
    let mut mask = VoxelMask::new();
    for (p, _) in &solids {
        diff.record(model, *p, Voxel::EMPTY);
    }
    match factor {
        ScaleFactor::Double => {
            for (p, v) in &solids {
                let base = origin + (*p - origin) * 2;
                for o in IAabb::new(IVec3::ZERO, IVec3::splat(2)).iter() {
                    let q = base + o;
                    if target.contains(q) {
                        diff.record(model, q, *v);
                        mask.insert(q);
                    }
                }
            }
        }
        ScaleFactor::Half => {
            let mut groups: FxHashMap<IVec3, Vec<Voxel>> = FxHashMap::default();
            for (p, v) in &solids {
                groups
                    .entry(origin + floor_half(*p - origin))
                    .or_default()
                    .push(*v);
            }
            for (q, vs) in groups {
                if target.contains(q) {
                    diff.record(model, q, majority(&vs));
                    mask.insert(q);
                }
            }
        }
    }
    let mut res = OpResult::from_diff(diff).with_selection_if(&scope, mask);
    res.new_size = new_size;
    res
}

/// Most frequent color (ties → lowest index); part = lowest part among the
/// voxels of that color. Deterministic regardless of input order.
fn majority(vs: &[Voxel]) -> Voxel {
    let mut counts = [0u8; 256];
    for v in vs {
        counts[v.color as usize] = counts[v.color as usize].saturating_add(1);
    }
    let mut best = 1usize;
    for c in 1..256 {
        if counts[c] > counts[best] {
            best = c;
        }
    }
    let part = vs
        .iter()
        .filter(|v| v.color as usize == best)
        .map(|v| v.part)
        .min()
        .unwrap_or(0);
    Voxel::with_part(best as u8, part)
}

/// Crops the bounds.
///
/// * Whole model: to the tight bounds of the content.
/// * Selection: to the selection's bounding box; voxels outside are erased.
///
/// The kept box is moved to the origin and `new_size` is set to its size.
/// Empty model / selection → no-op.
pub fn crop(model: &VoxelModel, selection: &VoxelMask) -> OpResult {
    let scope = Scope::new(model, selection);
    let region = if scope.is_selection() {
        scope.region()
    } else {
        scope.content_bounds()
    };
    let Some(c) = region else {
        return OpResult::default();
    };
    let all = Scope::whole(model).solids();
    let mut diff = VoxelDiff::new();
    for (p, _) in &all {
        diff.record(model, *p, Voxel::EMPTY);
    }
    for (p, v) in &all {
        if c.contains(*p) {
            diff.record(model, *p - c.min, *v);
        }
    }
    let res = OpResult::from_diff(diff).with_size(clamp_size(c.size()));
    match scope.selection() {
        Some(sel) => {
            let moved = sel
                .iter()
                .filter(|p| c.contains(*p))
                .map(|p| p - c.min)
                .collect();
            res.with_selection(moved)
        }
        None => res,
    }
}

/// Centers the in-scope content inside the model bounds (on every axis,
/// rounding towards the origin). With a selection, the selection follows.
pub fn center(model: &VoxelModel, selection: &VoxelMask) -> OpResult {
    let scope = Scope::new(model, selection);
    let solids = scope.solids();
    let Some(c) = aabb_of(solids.iter().map(|(p, _)| *p)) else {
        return OpResult::default();
    };
    let offset = floor_half(model.size().as_ivec3() - c.size()) - c.min;
    if offset == IVec3::ZERO {
        return OpResult::default();
    }
    let (diff, mask) = relocate(model, &solids, &model.bounds(), |p| p + offset);
    OpResult::from_diff(diff).with_selection_if(&scope, mask)
}
