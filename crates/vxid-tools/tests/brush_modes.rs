mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::prelude::*;

fn row() -> Vec<IVec3> {
    vec![ivec3(0, 0, 0), ivec3(1, 0, 0), ivec3(2, 0, 0)]
}

#[test]
fn attach_only_writes_empty_cells() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(1, 0, 0), Voxel::with_part(5, 2));
    let d = stroke(&m, row(), BrushMode::Attach, 3, 7, Mirror::NONE);
    assert_eq!(d.len(), 2);
    apply_checked(&mut m, &d);
    assert_eq!(m.get(ivec3(1, 0, 0)), Voxel::with_part(5, 2));
    assert_eq!(m.get(ivec3(0, 0, 0)), Voxel::with_part(3, 7));
    assert_eq!(m.get(ivec3(2, 0, 0)), Voxel::with_part(3, 7));
}

#[test]
fn erase_only_clears_solid_cells() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(1, 0, 0), Voxel::new(5));
    let d = stroke(&m, row(), BrushMode::Erase, 0, 0, Mirror::NONE);
    assert_eq!(diff_positions(&d), vec![ivec3(1, 0, 0)]);
    apply_checked(&mut m, &d);
    assert!(m.is_empty());
}

#[test]
fn paint_recolors_and_keeps_part() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(1, 0, 0), Voxel::with_part(5, 4));
    let d = stroke(&m, row(), BrushMode::Paint, 9, 1, Mirror::NONE);
    assert_eq!(d.len(), 1);
    apply_checked(&mut m, &d);
    assert_eq!(m.get(ivec3(1, 0, 0)), Voxel::with_part(9, 4));
    assert_eq!(m.len(), 1);
}

#[test]
fn out_of_bounds_and_color_zero_are_noops() {
    let m = model(8, 8, 8);
    let d = stroke(
        &m,
        [ivec3(-1, 0, 0), ivec3(8, 0, 0), ivec3(0, 0, 8)],
        BrushMode::Attach,
        1,
        0,
        Mirror::NONE,
    );
    assert!(d.is_empty());
    let d = stroke(&m, row(), BrushMode::Attach, 0, 0, Mirror::NONE);
    assert!(d.is_empty());
}

#[test]
fn stroke_into_reads_through_the_diff() {
    let m = model(8, 8, 8);
    let mut d = VoxelDiff::new();
    stroke_into(&mut d, &m, row(), BrushMode::Attach, 3, 0, Mirror::NONE);
    stroke_into(&mut d, &m, row(), BrushMode::Attach, 4, 0, Mirror::NONE);
    assert_eq!(d.len(), 3);
    assert!(
        d.iter().all(|(_, _, a)| a.color == 3),
        "second attach must not overwrite"
    );
    stroke_into(
        &mut d,
        &m,
        [ivec3(0, 0, 0)],
        BrushMode::Paint,
        6,
        0,
        Mirror::NONE,
    );
    assert_eq!(d.after(ivec3(0, 0, 0)), Some(Voxel::new(6)));
    stroke_into(
        &mut d,
        &m,
        [ivec3(1, 0, 0)],
        BrushMode::Erase,
        0,
        0,
        Mirror::NONE,
    );
    assert_eq!(
        d.len(),
        2,
        "erasing a voxel attached in the same stroke cancels it"
    );
}

#[test]
fn voxel_brush_targets() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(2, 2, 0), Voxel::new(1));
    let hit = BrushHit::new(ivec3(2, 2, 0), Face::PosX);
    let attach = Brush::new(BrushMode::Attach, BrushShape::Voxel, 7).apply(&m, hit, hit);
    assert_eq!(diff_positions(&attach), vec![ivec3(3, 2, 0)]);
    let erase = Brush::new(BrushMode::Erase, BrushShape::Voxel, 7).apply(&m, hit, hit);
    assert_eq!(diff_positions(&erase), vec![ivec3(2, 2, 0)]);
    let paint = Brush::new(BrushMode::Paint, BrushShape::Voxel, 7).apply(&m, hit, hit);
    assert_eq!(paint.after(ivec3(2, 2, 0)), Some(Voxel::new(7)));
}

#[test]
fn stable_unique_keys() {
    assert_eq!(BrushShape::Box.key(), "brush.box");
    assert_eq!(BrushShape::Voxel.key(), "brush.voxel");
    assert_eq!(BrushMode::Paint.key(), "brush.mode.paint");
    let mut keys: Vec<&str> = BrushShape::ALL.iter().map(|s| s.key()).collect();
    keys.extend(BrushMode::ALL.iter().map(|m| m.key()));
    let n = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), n);
    assert!(BrushShape::Box.is_geometric() && !BrushShape::Face.is_geometric());
}
