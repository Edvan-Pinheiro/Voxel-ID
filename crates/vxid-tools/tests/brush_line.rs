mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::prelude::*;

#[test]
fn single_point_line() {
    assert_eq!(
        shapes::line(ivec3(2, 3, 4), ivec3(2, 3, 4)),
        vec![ivec3(2, 3, 4)]
    );
}

#[test]
fn axis_aligned_line_is_inclusive() {
    let l = shapes::line(ivec3(0, 0, 0), ivec3(5, 0, 0));
    assert_eq!(l, (0..=5).map(|x| ivec3(x, 0, 0)).collect::<Vec<_>>());
    let l = shapes::line(ivec3(0, 4, 0), ivec3(0, 0, 0));
    assert_eq!(l, (0..=4).rev().map(|y| ivec3(0, y, 0)).collect::<Vec<_>>());
}

#[test]
fn diagonal_line() {
    let l = shapes::line(ivec3(0, 0, 0), ivec3(3, 3, 3));
    assert_eq!(l, (0..=3).map(|i| ivec3(i, i, i)).collect::<Vec<_>>());
}

#[test]
fn general_line_is_26_connected() {
    let a = ivec3(0, 0, 0);
    let b = ivec3(10, 4, -3);
    let l = shapes::line(a, b);
    assert_eq!(l.len(), 11);
    assert_eq!(l[0], a);
    assert_eq!(*l.last().unwrap(), b);
    for w in l.windows(2) {
        let d = w[1] - w[0];
        assert_eq!(d.x, 1, "dominant axis advances by exactly one");
        assert!(d.abs().max_element() <= 1);
    }
    let r = shapes::line(b, a);
    assert_eq!(r.len(), 11);
    assert_eq!(r[0], b);
    assert_eq!(*r.last().unwrap(), a);
}

#[test]
fn line_brush_attaches_on_ground() {
    let mut m = model(8, 8, 8);
    let brush = Brush::new(BrushMode::Attach, BrushShape::Line, 3);
    let d = brush.apply(
        &m,
        BrushHit::new(ivec3(0, 0, -1), Face::PosZ),
        BrushHit::new(ivec3(7, 0, -1), Face::PosZ),
    );
    assert_eq!(d.len(), 8);
    apply_checked(&mut m, &d);
    assert_eq!(
        solid_positions(&m),
        (0..8).map(|x| ivec3(x, 0, 0)).collect::<Vec<_>>()
    );
    assert!(m.iter().all(|(_, v)| v.color == 3));
}

#[test]
fn line_stroke_is_clipped_to_bounds() {
    let m = model(4, 4, 4);
    let d = stroke(
        &m,
        shapes::line(ivec3(-3, 0, 0), ivec3(9, 0, 0)),
        BrushMode::Attach,
        1,
        0,
        Mirror::NONE,
    );
    assert_eq!(
        diff_positions(&d),
        (0..4).map(|x| ivec3(x, 0, 0)).collect::<Vec<_>>()
    );
}
