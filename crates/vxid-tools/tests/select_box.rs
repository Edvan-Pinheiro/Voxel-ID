mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_core::selection::SelectMode;
use vxid_tools::select::{box_select, box_select_aabb, select_all};

#[test]
fn box_select_only_solid_voxels() {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, IVec3::ZERO, ivec3(3, 3, 0), 1);
    let s = box_select(&m, ivec3(1, 1, 0), ivec3(2, 2, 5));
    assert_eq!(
        mask_positions(&s),
        vec![
            ivec3(1, 1, 0),
            ivec3(2, 1, 0),
            ivec3(1, 2, 0),
            ivec3(2, 2, 0)
        ]
    );
    assert_eq!(
        s,
        box_select(&m, ivec3(2, 2, 5), ivec3(1, 1, 0)),
        "corner order irrelevant"
    );
}

#[test]
fn box_select_is_clipped_to_bounds() {
    let mut m = model(4, 4, 4);
    fill_box(&mut m, IVec3::ZERO, ivec3(3, 3, 3), 1);
    m.set(ivec3(-1, 0, 0), Voxel::new(1)); // stored outside the bounds
    m.set(ivec3(4, 0, 0), Voxel::new(1));
    let s = box_select(&m, ivec3(-5, -5, -5), ivec3(10, 0, 0));
    assert_eq!(s.len(), 4);
    assert!(s.iter().all(|p| m.in_bounds(p)));
    assert_eq!(select_all(&m).len(), 64);
}

#[test]
fn large_and_small_boxes_agree() {
    let mut m = model(32, 32, 32);
    m.set(ivec3(3, 3, 3), Voxel::new(1));
    m.set(ivec3(20, 3, 3), Voxel::new(1));
    // Huge box → iterates the model; tiny box → iterates the box.
    assert_eq!(
        box_select_aabb(&m, &IAabb::from_size(uvec3(32, 32, 32))).len(),
        2
    );
    assert_eq!(box_select_aabb(&m, &IAabb::single(ivec3(3, 3, 3))).len(), 1);
    assert!(box_select_aabb(&m, &IAabb::new(ivec3(5, 5, 5), ivec3(5, 9, 9))).is_empty());
}

#[test]
fn combines_with_selection_modes() {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, IVec3::ZERO, ivec3(7, 0, 0), 1);
    let mut sel = Selection::new();
    sel.apply(
        &box_select(&m, ivec3(0, 0, 0), ivec3(3, 0, 0)),
        SelectMode::Replace,
    );
    sel.apply(
        &box_select(&m, ivec3(6, 0, 0), ivec3(7, 0, 0)),
        SelectMode::Add,
    );
    assert_eq!(sel.len(), 6);
    sel.apply(
        &box_select(&m, ivec3(0, 0, 0), ivec3(1, 0, 0)),
        SelectMode::Subtract,
    );
    assert_eq!(sel.len(), 4);
}
