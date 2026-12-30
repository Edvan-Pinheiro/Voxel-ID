mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::prelude::*;
use vxid_tools::select::{grow, invert, magic_wand, select_color, select_part, shrink};

#[test]
fn wand_same_color_six_neighbourhood() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(0, 0, 0), Voxel::new(1));
    m.set(ivec3(1, 0, 0), Voxel::new(1));
    m.set(ivec3(2, 1, 0), Voxel::new(1)); // only diagonal contact
    m.set(ivec3(0, 1, 0), Voxel::new(2)); // other color
    let s = magic_wand(&m, ivec3(0, 0, 0), &WandOptions::default());
    assert_eq!(mask_positions(&s), vec![ivec3(0, 0, 0), ivec3(1, 0, 0)]);
}

#[test]
fn wand_any_color() {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, IVec3::ZERO, ivec3(2, 0, 0), 1);
    fill_box(&mut m, ivec3(3, 0, 0), ivec3(5, 0, 0), 2);
    m.set(ivec3(7, 7, 7), Voxel::new(1));
    let opts = WandOptions {
        any_color: true,
        ..WandOptions::default()
    };
    assert_eq!(magic_wand(&m, ivec3(0, 0, 0), &opts).len(), 6);
    assert_eq!(
        magic_wand(&m, ivec3(0, 0, 0), &WandOptions::default()).len(),
        3
    );
}

#[test]
fn wand_empty_or_out_of_bounds_seed() {
    let mut m = model(4, 4, 4);
    m.set(ivec3(-1, 0, 0), Voxel::new(1)); // stored outside the bounds
    assert!(magic_wand(&m, ivec3(0, 0, 0), &WandOptions::default()).is_empty());
    assert!(magic_wand(&m, ivec3(-1, 0, 0), &WandOptions::default()).is_empty());
}

#[test]
fn wand_planar_and_limit() {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, IVec3::ZERO, ivec3(2, 2, 2), 1);
    let plane = WandOptions {
        connectivity: Connectivity::Plane(Axis::Z),
        ..WandOptions::default()
    };
    assert_eq!(magic_wand(&m, ivec3(1, 1, 1), &plane).len(), 9);
    let limited = WandOptions {
        max_voxels: 5,
        ..WandOptions::default()
    };
    assert_eq!(magic_wand(&m, ivec3(1, 1, 1), &limited).len(), 5);
}

#[test]
fn select_by_color_and_part() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(0, 0, 0), Voxel::with_part(3, 1));
    m.set(ivec3(5, 5, 5), Voxel::with_part(3, 2));
    m.set(ivec3(2, 2, 2), Voxel::with_part(4, 2));
    assert_eq!(
        mask_positions(&select_color(&m, 3)),
        vec![ivec3(0, 0, 0), ivec3(5, 5, 5)]
    );
    assert!(select_color(&m, 0).is_empty());
    assert_eq!(
        mask_positions(&select_part(&m, 2)),
        vec![ivec3(2, 2, 2), ivec3(5, 5, 5)]
    );
    let inv = invert(&m, &select_part(&m, 2));
    assert_eq!(mask_positions(&inv), vec![ivec3(0, 0, 0)]);
}

#[test]
fn grow_and_shrink() {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, IVec3::ZERO, ivec3(2, 2, 2), 1);
    let center = mask(&[ivec3(1, 1, 1)]);
    let g = grow(&m, &center);
    assert_eq!(g.len(), 7);
    assert_eq!(grow(&m, &g).len(), 7 + 12);
    let full = SelectTool::All.run(&m);
    assert_eq!(full.len(), 27);
    assert_eq!(mask_positions(&shrink(&full)), vec![ivec3(1, 1, 1)]);
    assert!(shrink(&center).is_empty());
    // Growing never adds empty or out-of-bounds cells.
    let corner = mask(&[ivec3(0, 0, 0)]);
    assert_eq!(grow(&m, &corner).len(), 4);
}

#[test]
fn select_tool_strategy() {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, IVec3::ZERO, ivec3(1, 1, 1), 2);
    let wand = SelectTool::Wand {
        seed: IVec3::ZERO,
        opts: WandOptions::default(),
    };
    assert_eq!(wand.key(), "select.wand");
    assert_eq!(wand.run(&m).len(), 8);
    assert_eq!(SelectTool::Color(2).run(&m).len(), 8);
    assert_eq!(SelectTool::Part(0).run(&m).len(), 8);
}
