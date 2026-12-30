mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::ops::{erode, hollow, outline};

fn cube5() -> VoxelModel {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, ivec3(1, 1, 1), ivec3(5, 5, 5), 1);
    m
}

#[test]
fn hollow_cube() {
    let mut m = cube5();
    let r = hollow(&m, &VoxelMask::new());
    assert_eq!(r.diff.len(), 27);
    op_checked(&mut m, &r);
    assert_eq!(m.len(), 125 - 27);
    assert!(!m.is_solid(ivec3(3, 3, 3)));
    assert!(m.is_solid(ivec3(1, 3, 3)));
}

#[test]
fn hollow_cube_filling_the_bounds() {
    let mut m = model(4, 4, 4);
    fill_box(&mut m, IVec3::ZERO, ivec3(3, 3, 3), 2);
    {
        let res = hollow(&m, &VoxelMask::new());
        op_checked(&mut m, &res);
    }
    assert_eq!(m.len(), 56);
}

#[test]
fn hollow_selection_only() {
    let m = cube5();
    let r = hollow(&m, &mask(&[ivec3(3, 3, 3), ivec3(1, 1, 1)]));
    assert_eq!(diff_positions(&r.diff), vec![ivec3(3, 3, 3)]);
    assert_eq!(
        mask_positions(&r.new_selection.unwrap()),
        vec![ivec3(1, 1, 1)]
    );
}

#[test]
fn outline_adds_shell() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(3, 3, 3), Voxel::new(1));
    let r = outline(&m, &VoxelMask::new(), 4);
    assert_eq!(r.diff.len(), 6);
    op_checked(&mut m, &r);
    assert_eq!(m.color(ivec3(3, 3, 4)), 4);

    let mut c = model(8, 8, 8);
    c.set(ivec3(0, 0, 0), Voxel::new(1));
    assert_eq!(
        outline(&c, &VoxelMask::new(), 4).diff.len(),
        3,
        "clipped to bounds"
    );
}

#[test]
fn outline_cube_and_selection() {
    let m = cube5();
    // 7³ - 5³ minus the 8 corners and 12 edges (6-neighbourhood shell).
    assert_eq!(outline(&m, &VoxelMask::new(), 2).diff.len(), 6 * 25);

    let mut m = model(8, 8, 8);
    m.set(ivec3(1, 1, 1), Voxel::new(1));
    m.set(ivec3(5, 5, 5), Voxel::new(1));
    let r = outline(&m, &mask(&[ivec3(1, 1, 1)]), 3);
    assert_eq!(r.diff.len(), 6);
    assert!(r
        .diff
        .iter()
        .all(|(p, _, _)| (p - ivec3(1, 1, 1)).abs().max_element() == 1));
    assert_eq!(r.new_selection.unwrap().len(), 7);
}

#[test]
fn erode_cube() {
    let mut m = cube5();
    let r = erode(&m, &VoxelMask::new());
    op_checked(&mut m, &r);
    assert_eq!(
        solid_positions(&m),
        sorted(IAabb::new(ivec3(2, 2, 2), ivec3(5, 5, 5)).iter().collect())
    );
    assert!(outline(&m, &VoxelMask::new(), 0).is_noop());
}
