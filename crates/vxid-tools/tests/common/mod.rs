//! Shared helpers for the vxid-tools integration tests.
#![allow(dead_code)]

use vxid_core::prelude::*;
use vxid_tools::ops::OpResult;

/// Empty model of the given size.
pub fn model(x: u32, y: u32, z: u32) -> VoxelModel {
    VoxelModel::new(uvec3(x, y, z)).unwrap()
}

/// Fills the inclusive box `a..=b` with `color`.
pub fn fill_box(m: &mut VoxelModel, a: IVec3, b: IVec3, color: u8) {
    for p in IAabb::from_corners(a, b).iter() {
        m.set(p, Voxel::new(color));
    }
}

/// Applies `diff` and checks that reverting it restores the original model.
pub fn apply_checked(m: &mut VoxelModel, diff: &VoxelDiff) {
    let orig = m.clone();
    diff.apply(m);
    let mut r = m.clone();
    diff.revert(&mut r);
    assert_eq!(r, orig, "diff.revert must restore the original model");
}

/// Applies an op result and checks undo-ability (voxels + size).
pub fn op_checked(m: &mut VoxelModel, res: &OpResult) {
    let orig = m.clone();
    let old = res.apply(m);
    let mut r = m.clone();
    res.revert(&mut r, old);
    assert_eq!(r, orig, "OpResult::revert must restore the original model");
}

/// Sorted positions of a diff.
pub fn diff_positions(d: &VoxelDiff) -> Vec<IVec3> {
    sorted(d.iter().map(|(p, _, _)| p).collect())
}

/// Sorted solid positions of a model.
pub fn solid_positions(m: &VoxelModel) -> Vec<IVec3> {
    sorted(m.iter().map(|(p, _)| p).collect())
}

/// Sorted mask positions.
pub fn mask_positions(m: &VoxelMask) -> Vec<IVec3> {
    sorted(m.iter().collect())
}

/// Sorts positions (z, y, x).
pub fn sorted(mut v: Vec<IVec3>) -> Vec<IVec3> {
    v.sort_by_key(|p| (p.z, p.y, p.x));
    v.dedup();
    v
}

/// Mask from a list of positions.
pub fn mask(ps: &[IVec3]) -> VoxelMask {
    ps.iter().copied().collect()
}
