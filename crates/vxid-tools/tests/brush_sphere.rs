mod common;
use common::*;
use rustc_hash::FxHashSet;
use vxid_core::prelude::*;
use vxid_tools::geom::NEIGHBORS_6;
use vxid_tools::prelude::*;

#[test]
fn sphere_radius_counts() {
    assert_eq!(shapes::sphere(IVec3::ZERO, 0, false), vec![IVec3::ZERO]);
    assert_eq!(shapes::sphere(IVec3::ZERO, 1, false).len(), 19);
    assert_eq!(shapes::sphere(IVec3::ZERO, 2, false).len(), 81);
    assert_eq!(
        shapes::ellipsoid(IVec3::ZERO, ivec3(2, 2, 2), false).len(),
        19
    );
}

#[test]
fn sphere_is_symmetric() {
    let c = ivec3(10, 10, 10);
    let s: FxHashSet<IVec3> = shapes::sphere(c, 4, false).into_iter().collect();
    for p in &s {
        let d = *p - c;
        for m in [
            ivec3(-d.x, d.y, d.z),
            ivec3(d.x, -d.y, d.z),
            ivec3(d.x, d.y, -d.z),
            ivec3(d.y, d.x, d.z),
        ] {
            assert!(s.contains(&(c + m)));
        }
    }
}

#[test]
fn hollow_sphere_is_the_shell() {
    let filled: FxHashSet<IVec3> = shapes::sphere(IVec3::ZERO, 3, false).into_iter().collect();
    let hollow: FxHashSet<IVec3> = shapes::sphere(IVec3::ZERO, 3, true).into_iter().collect();
    assert!(hollow.len() < filled.len());
    assert!(hollow.is_subset(&filled));
    for p in &filled {
        let on_surface = NEIGHBORS_6.iter().any(|d| !filled.contains(&(*p + *d)));
        assert_eq!(on_surface, hollow.contains(p));
    }
}

#[test]
fn flat_ellipsoid_and_circles() {
    assert_eq!(
        shapes::ellipsoid(IVec3::ZERO, ivec3(4, 4, 0), false).len(),
        21
    );
    assert_eq!(shapes::circle(IVec3::ZERO, 2, Axis::Z, true).len(), 21);
    let ring = shapes::circle(IVec3::ZERO, 2, Axis::Z, false);
    assert_eq!(ring.len(), 12);
    assert!(!ring.contains(&IVec3::ZERO));
    // Circle on the X plane lies at x = center.x.
    assert!(shapes::circle(ivec3(5, 0, 0), 2, Axis::X, true)
        .iter()
        .all(|p| p.x == 5));
    // Ellipse uses the plane of the first corner.
    let e = shapes::ellipse(ivec3(0, 0, 3), ivec3(4, 4, 9), Axis::Z, false);
    assert_eq!(e.len(), 21);
    assert!(e.iter().all(|p| p.z == 3));
}

#[test]
fn cylinders() {
    assert_eq!(
        shapes::cylinder(IVec3::ZERO, ivec3(4, 4, 2), Axis::Z, false).len(),
        63
    );
    assert_eq!(
        shapes::cylinder(IVec3::ZERO, ivec3(3, 4, 4), Axis::X, false).len(),
        84
    );
    let h = shapes::cylinder(IVec3::ZERO, ivec3(6, 6, 6), Axis::Z, true);
    assert!(h.len() < shapes::cylinder(IVec3::ZERO, ivec3(6, 6, 6), Axis::Z, false).len());
}

#[test]
fn sphere_brush_drag() {
    let mut m = model(8, 8, 8);
    let brush = Brush::new(BrushMode::Attach, BrushShape::Sphere, 4);
    let d = brush.apply(
        &m,
        BrushHit::new(ivec3(0, 0, -1), Face::PosZ),
        BrushHit::new(ivec3(4, 4, 3), Face::PosZ),
    );
    assert_eq!(d.len(), 81);
    apply_checked(&mut m, &d);
    assert!(m.is_solid(ivec3(2, 2, 2)));
    assert!(!m.is_solid(ivec3(0, 0, 0)));
}

#[test]
fn circle_brush_uses_hit_face_plane() {
    let m = model(8, 8, 8);
    let brush = Brush::new(BrushMode::Attach, BrushShape::Circle, 4);
    let d = brush.apply(
        &m,
        BrushHit::new(ivec3(0, 0, -1), Face::PosZ),
        BrushHit::new(ivec3(4, 4, -1), Face::PosZ),
    );
    assert_eq!(d.len(), 21);
    assert!(d.iter().all(|(p, _, _)| p.z == 0));
}
