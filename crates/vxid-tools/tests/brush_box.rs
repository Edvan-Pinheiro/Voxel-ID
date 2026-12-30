mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::prelude::*;

#[test]
fn filled_box_counts_and_corner_order() {
    let a = shapes::box_filled(ivec3(1, 2, 3), ivec3(3, 5, 7));
    assert_eq!(a.len(), 3 * 4 * 5);
    let b = shapes::box_filled(ivec3(3, 5, 7), ivec3(1, 2, 3));
    assert_eq!(sorted(a.clone()), sorted(b));
    assert!(a.contains(&ivec3(1, 2, 3)) && a.contains(&ivec3(3, 5, 7)));
}

#[test]
fn hollow_box_counts() {
    assert_eq!(shapes::box_hollow(IVec3::ZERO, ivec3(2, 2, 2)).len(), 26);
    assert_eq!(
        shapes::box_hollow(IVec3::ZERO, ivec3(3, 3, 3)).len(),
        64 - 8
    );
    // A flat box is entirely surface.
    assert_eq!(shapes::box_hollow(IVec3::ZERO, ivec3(0, 2, 2)).len(), 9);
    assert!(!shapes::box_hollow(IVec3::ZERO, ivec3(3, 3, 3)).contains(&ivec3(1, 1, 1)));
}

#[test]
fn box_brush_on_ground() {
    let mut m = model(8, 8, 8);
    let brush = Brush::new(BrushMode::Attach, BrushShape::Box, 2);
    let d = brush.apply(
        &m,
        BrushHit::new(ivec3(1, 1, -1), Face::PosZ),
        BrushHit::new(ivec3(3, 4, -1), Face::PosZ),
    );
    assert_eq!(d.len(), 12);
    apply_checked(&mut m, &d);
    assert!(m
        .iter()
        .all(|(p, _)| p.z == 0 && (1..=3).contains(&p.x) && (1..=4).contains(&p.y)));
}

#[test]
fn hollow_box_brush() {
    let m = model(8, 8, 8);
    let mut brush = Brush::new(BrushMode::Attach, BrushShape::Box, 2);
    brush.hollow = true;
    // Targets (0,0,0) .. (3,3,3) (attach above voxel (3,3,2)).
    let d = brush.apply(
        &m,
        BrushHit::new(ivec3(0, 0, -1), Face::PosZ),
        BrushHit::new(ivec3(3, 3, 2), Face::PosZ),
    );
    assert_eq!(d.len(), 56);
}

#[test]
fn box_is_clipped_to_bounds() {
    let m = model(4, 4, 4);
    let d = stroke(
        &m,
        shapes::box_filled(ivec3(-2, -2, -2), ivec3(1, 1, 1)),
        BrushMode::Attach,
        1,
        0,
        Mirror::NONE,
    );
    assert_eq!(d.len(), 8);
    assert!(d.iter().all(|(p, _, _)| m.in_bounds(p)));
}

#[test]
fn box_erase_and_undo() {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, IVec3::ZERO, ivec3(7, 7, 0), 1);
    let brush = Brush::new(BrushMode::Erase, BrushShape::Box, 0);
    let d = brush.apply(
        &m,
        BrushHit::new(ivec3(2, 2, 0), Face::PosZ),
        BrushHit::new(ivec3(5, 5, 0), Face::PosZ),
    );
    assert_eq!(d.len(), 16);
    apply_checked(&mut m, &d);
    assert_eq!(m.len(), 64 - 16);
}
