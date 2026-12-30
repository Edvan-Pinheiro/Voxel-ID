mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::ops::{center, crop};

#[test]
fn crop_to_content() {
    let mut m = model(16, 16, 16);
    m.set(ivec3(3, 4, 5), Voxel::with_part(1, 2));
    m.set(ivec3(6, 4, 7), Voxel::new(2));
    let r = crop(&m, &VoxelMask::new());
    assert_eq!(r.new_size, Some(uvec3(4, 1, 3)));
    let orig = m.clone();
    let old = r.apply(&mut m);
    assert_eq!(m.size(), uvec3(4, 1, 3));
    assert_eq!(solid_positions(&m), vec![ivec3(0, 0, 0), ivec3(3, 0, 2)]);
    assert_eq!(m.get(ivec3(0, 0, 0)), Voxel::with_part(1, 2));
    r.revert(&mut m, old);
    assert_eq!(m, orig);
    assert_eq!(m.size(), uvec3(16, 16, 16));
}

#[test]
fn crop_empty_is_noop() {
    let m = model(8, 8, 8);
    assert!(crop(&m, &VoxelMask::new()).is_noop());
}

#[test]
fn crop_to_selection_box() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(3, 3, 3), Voxel::new(1));
    m.set(ivec3(0, 0, 0), Voxel::new(2));
    let mut sel = VoxelMask::new();
    sel.insert_box(&IAabb::new(ivec3(2, 2, 2), ivec3(5, 5, 5)));
    let r = crop(&m, &sel);
    assert_eq!(r.new_size, Some(uvec3(3, 3, 3)));
    assert_eq!(r.new_selection.as_ref().unwrap().len(), 27);
    op_checked(&mut m, &r);
    assert_eq!(solid_positions(&m), vec![ivec3(1, 1, 1)]);
}

#[test]
fn center_content() {
    let mut m = model(10, 10, 9);
    fill_box(&mut m, IVec3::ZERO, ivec3(1, 1, 1), 1);
    let r = center(&m, &VoxelMask::new());
    op_checked(&mut m, &r);
    assert_eq!(m.len(), 8);
    assert_eq!(
        m.content_bounds().unwrap(),
        IAabb::new(ivec3(4, 4, 3), ivec3(6, 6, 5))
    );
    assert!(center(&m, &VoxelMask::new()).is_noop(), "already centered");
}

#[test]
fn center_selection() {
    let mut m = model(9, 9, 9);
    m.set(ivec3(0, 0, 0), Voxel::new(1));
    m.set(ivec3(8, 8, 8), Voxel::new(2));
    let r = center(&m, &mask(&[ivec3(0, 0, 0)]));
    op_checked(&mut m, &r);
    assert_eq!(solid_positions(&m), vec![ivec3(4, 4, 4), ivec3(8, 8, 8)]);
    assert_eq!(
        mask_positions(&r.new_selection.unwrap()),
        vec![ivec3(4, 4, 4)]
    );
}
