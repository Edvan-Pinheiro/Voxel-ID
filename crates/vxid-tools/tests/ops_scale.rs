mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::ops::{scale, ScaleFactor};

#[test]
fn double_whole_model() {
    let mut m = model(4, 4, 4);
    m.set(ivec3(1, 0, 2), Voxel::with_part(3, 6));
    let r = scale(&m, &VoxelMask::new(), ScaleFactor::Double);
    assert_eq!(r.new_size, Some(uvec3(8, 8, 8)));
    op_checked(&mut m, &r);
    assert_eq!(m.size(), uvec3(8, 8, 8));
    assert_eq!(
        solid_positions(&m),
        sorted(IAabb::new(ivec3(2, 0, 4), ivec3(4, 2, 6)).iter().collect())
    );
    assert!(m.iter().all(|(_, v)| v == Voxel::with_part(3, 6)));
}

#[test]
fn double_size_is_clamped() {
    let m = model(600, 2, 2);
    let r = scale(&m, &VoxelMask::new(), ScaleFactor::Double);
    assert_eq!(r.new_size, Some(uvec3(1024, 4, 4)));
}

#[test]
fn half_whole_model_majority() {
    let mut m = model(8, 8, 8);
    let block: Vec<IVec3> = IAabb::new(ivec3(2, 0, 4), ivec3(4, 2, 6)).iter().collect();
    for (i, p) in block.iter().enumerate() {
        m.set(*p, Voxel::new(if i < 5 { 3 } else { 4 }));
    }
    let r = scale(&m, &VoxelMask::new(), ScaleFactor::Half);
    assert_eq!(r.new_size, Some(uvec3(4, 4, 4)));
    op_checked(&mut m, &r);
    assert_eq!(solid_positions(&m), vec![ivec3(1, 0, 2)]);
    assert_eq!(m.color(ivec3(1, 0, 2)), 3);
}

#[test]
fn half_tie_and_single_voxel() {
    let mut m = model(5, 5, 5);
    m.set(ivec3(0, 0, 0), Voxel::new(9));
    m.set(ivec3(1, 0, 0), Voxel::new(4));
    m.set(ivec3(4, 4, 4), Voxel::with_part(2, 7));
    let r = scale(&m, &VoxelMask::new(), ScaleFactor::Half);
    assert_eq!(r.new_size, Some(uvec3(3, 3, 3)));
    op_checked(&mut m, &r);
    assert_eq!(m.len(), 2);
    assert_eq!(m.color(ivec3(0, 0, 0)), 4, "tie → lowest index");
    assert_eq!(m.get(ivec3(2, 2, 2)), Voxel::with_part(2, 7));
}

#[test]
fn double_selection_around_its_min_corner() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(2, 2, 2), Voxel::new(1));
    m.set(ivec3(7, 7, 7), Voxel::new(2));
    let r = scale(&m, &mask(&[ivec3(2, 2, 2)]), ScaleFactor::Double);
    assert!(r.new_size.is_none());
    op_checked(&mut m, &r);
    assert_eq!(m.len(), 9);
    assert_eq!(r.new_selection.unwrap().len(), 8);
    assert!(m.is_solid(ivec3(3, 3, 3)) && m.is_solid(ivec3(7, 7, 7)));
}

#[test]
fn half_selection() {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, ivec3(2, 2, 2), ivec3(5, 5, 5), 1);
    let sel = vxid_tools::select::select_all(&m);
    let r = scale(&m, &sel, ScaleFactor::Half);
    op_checked(&mut m, &r);
    assert_eq!(
        solid_positions(&m),
        sorted(IAabb::new(ivec3(2, 2, 2), ivec3(4, 4, 4)).iter().collect())
    );
}

#[test]
fn double_then_half_roundtrip() {
    let mut m = model(6, 6, 6);
    m.set(ivec3(1, 2, 3), Voxel::new(5));
    m.set(ivec3(5, 0, 0), Voxel::new(6));
    let orig = m.clone();
    scale(&m, &VoxelMask::new(), ScaleFactor::Double).apply(&mut m);
    assert_eq!(m.len(), 16);
    scale(&m, &VoxelMask::new(), ScaleFactor::Half).apply(&mut m);
    assert_eq!(m, orig);
}
