mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::ops::{flip, mirror};

#[test]
fn flip_whole_model() {
    let mut m = model(8, 4, 4);
    m.set(ivec3(1, 2, 3), Voxel::with_part(5, 2));
    m.set(ivec3(7, 0, 0), Voxel::new(1));
    let r = flip(&m, &VoxelMask::new(), Axis::X);
    assert!(r.new_size.is_none() && r.new_selection.is_none());
    op_checked(&mut m, &r);
    assert_eq!(solid_positions(&m), vec![ivec3(0, 0, 0), ivec3(6, 2, 3)]);
    assert_eq!(m.get(ivec3(6, 2, 3)), Voxel::with_part(5, 2));
}

#[test]
fn flip_twice_is_identity() {
    let mut m = model(5, 6, 7);
    fill_box(&mut m, ivec3(0, 1, 2), ivec3(2, 3, 6), 3);
    m.set(ivec3(4, 5, 0), Voxel::new(9));
    let orig = m.clone();
    for axis in Axis::ALL {
        flip(&m, &VoxelMask::new(), axis).apply(&mut m);
        flip(&m, &VoxelMask::new(), axis).apply(&mut m);
        assert_eq!(m, orig);
    }
}

#[test]
fn flip_z() {
    let mut m = model(2, 2, 10);
    m.set(ivec3(0, 0, 0), Voxel::new(1));
    {
        let res = flip(&m, &VoxelMask::new(), Axis::Z);
        op_checked(&mut m, &res);
    }
    assert_eq!(solid_positions(&m), vec![ivec3(0, 0, 9)]);
}

#[test]
fn flip_selection_only() {
    let mut m = model(8, 1, 1);
    m.set(ivec3(1, 0, 0), Voxel::new(1));
    m.set(ivec3(2, 0, 0), Voxel::new(2));
    m.set(ivec3(6, 0, 0), Voxel::new(3));
    let sel = mask(&[ivec3(1, 0, 0), ivec3(2, 0, 0)]);
    let r = flip(&m, &sel, Axis::X);
    op_checked(&mut m, &r);
    assert_eq!(m.color(ivec3(1, 0, 0)), 2);
    assert_eq!(m.color(ivec3(2, 0, 0)), 1);
    assert_eq!(m.color(ivec3(6, 0, 0)), 3);
    assert_eq!(r.new_selection.unwrap(), sel);
}

#[test]
fn mirror_negative_to_positive() {
    let mut m = model(8, 1, 1);
    m.set(ivec3(0, 0, 0), Voxel::new(1));
    m.set(ivec3(1, 0, 0), Voxel::with_part(2, 5));
    m.set(ivec3(6, 0, 0), Voxel::new(9));
    {
        let res = mirror(&m, &VoxelMask::new(), Axis::X, false);
        op_checked(&mut m, &res);
    }
    assert_eq!(
        solid_positions(&m),
        vec![
            ivec3(0, 0, 0),
            ivec3(1, 0, 0),
            ivec3(6, 0, 0),
            ivec3(7, 0, 0)
        ]
    );
    assert_eq!(m.get(ivec3(6, 0, 0)), Voxel::with_part(2, 5));
    assert_eq!(m.color(ivec3(7, 0, 0)), 1);
}

#[test]
fn mirror_positive_to_negative() {
    let mut m = model(8, 1, 1);
    m.set(ivec3(0, 0, 0), Voxel::new(1));
    m.set(ivec3(1, 0, 0), Voxel::new(2));
    m.set(ivec3(6, 0, 0), Voxel::new(9));
    {
        let res = mirror(&m, &VoxelMask::new(), Axis::X, true);
        op_checked(&mut m, &res);
    }
    assert_eq!(solid_positions(&m), vec![ivec3(1, 0, 0), ivec3(6, 0, 0)]);
    assert_eq!(m.color(ivec3(1, 0, 0)), 9);
}

#[test]
fn mirror_keeps_middle_slice() {
    let mut m = model(7, 1, 1);
    m.set(ivec3(3, 0, 0), Voxel::new(4));
    m.set(ivec3(0, 0, 0), Voxel::new(1));
    {
        let res = mirror(&m, &VoxelMask::new(), Axis::X, false);
        op_checked(&mut m, &res);
    }
    assert_eq!(
        solid_positions(&m),
        vec![ivec3(0, 0, 0), ivec3(3, 0, 0), ivec3(6, 0, 0)]
    );
}
