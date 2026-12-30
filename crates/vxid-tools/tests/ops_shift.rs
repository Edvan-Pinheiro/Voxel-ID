mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::ops::translate;

#[test]
fn shift_drops_voxels_leaving_bounds() {
    let mut m = model(8, 1, 1);
    m.set(ivec3(0, 0, 0), Voxel::with_part(1, 4));
    m.set(ivec3(7, 0, 0), Voxel::new(2));
    {
        let res = translate(&m, &VoxelMask::new(), ivec3(2, 0, 0), false);
        op_checked(&mut m, &res);
    }
    assert_eq!(solid_positions(&m), vec![ivec3(2, 0, 0)]);
    assert_eq!(m.get(ivec3(2, 0, 0)), Voxel::with_part(1, 4));
}

#[test]
fn shift_with_wrap() {
    let mut m = model(8, 1, 1);
    m.set(ivec3(0, 0, 0), Voxel::new(1));
    m.set(ivec3(7, 0, 0), Voxel::new(2));
    {
        let res = translate(&m, &VoxelMask::new(), ivec3(2, 0, 0), true);
        op_checked(&mut m, &res);
    }
    assert_eq!(solid_positions(&m), vec![ivec3(1, 0, 0), ivec3(2, 0, 0)]);
    assert_eq!(m.color(ivec3(1, 0, 0)), 2);

    {
        let res = translate(&m, &VoxelMask::new(), ivec3(-3, 0, 0), true);
        op_checked(&mut m, &res);
    }
    assert_eq!(solid_positions(&m), vec![ivec3(6, 0, 0), ivec3(7, 0, 0)]);
}

#[test]
fn overlapping_shift() {
    let mut m = model(8, 1, 1);
    fill_box(&mut m, IVec3::ZERO, ivec3(3, 0, 0), 1);
    {
        let res = translate(&m, &VoxelMask::new(), ivec3(1, 0, 0), false);
        op_checked(&mut m, &res);
    }
    assert_eq!(
        solid_positions(&m),
        (1..5).map(|x| ivec3(x, 0, 0)).collect::<Vec<_>>()
    );
}

#[test]
fn shift_selection_only() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(1, 1, 1), Voxel::new(1));
    m.set(ivec3(5, 5, 5), Voxel::new(2));
    let r = translate(&m, &mask(&[ivec3(1, 1, 1)]), ivec3(0, 0, 3), false);
    op_checked(&mut m, &r);
    assert_eq!(solid_positions(&m), vec![ivec3(1, 1, 4), ivec3(5, 5, 5)]);
    assert_eq!(
        mask_positions(&r.new_selection.unwrap()),
        vec![ivec3(1, 1, 4)]
    );
}

#[test]
fn shift_selection_with_wrap_and_clip() {
    let mut m = model(4, 4, 4);
    m.set(ivec3(3, 0, 0), Voxel::new(1));
    let sel = mask(&[ivec3(3, 0, 0)]);
    let r = translate(&m, &sel, ivec3(1, 0, 0), true);
    assert_eq!(
        diff_positions(&r.diff),
        vec![ivec3(0, 0, 0), ivec3(3, 0, 0)]
    );
    let r = translate(&m, &sel, ivec3(1, 0, 0), false);
    op_checked(&mut m, &r);
    assert!(m.is_empty());
    assert!(r.new_selection.unwrap().is_empty());
}
