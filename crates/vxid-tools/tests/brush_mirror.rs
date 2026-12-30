mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::prelude::*;

#[test]
fn mirror_images() {
    let b = IAabb::from_size(uvec3(8, 8, 8));
    assert_eq!(
        Mirror::NONE.images(ivec3(1, 2, 3), &b),
        vec![ivec3(1, 2, 3)]
    );
    assert_eq!(
        Mirror::new(true, false, false).images(ivec3(1, 2, 3), &b),
        vec![ivec3(1, 2, 3), ivec3(6, 2, 3)]
    );
    let all = Mirror::new(true, true, true).images(ivec3(1, 2, 3), &b);
    assert_eq!(all.len(), 8);
    assert!(all.contains(&ivec3(6, 5, 4)));
}

#[test]
fn center_slice_maps_to_itself() {
    let b = IAabb::from_size(uvec3(7, 7, 7));
    assert_eq!(
        Mirror::new(true, false, false).images(ivec3(3, 0, 0), &b),
        vec![ivec3(3, 0, 0)]
    );
}

#[test]
fn mirrored_stroke() {
    let mut m = model(8, 8, 8);
    let d = stroke(
        &m,
        [ivec3(1, 2, 3)],
        BrushMode::Attach,
        1,
        0,
        Mirror::new(true, false, false),
    );
    assert_eq!(diff_positions(&d), vec![ivec3(1, 2, 3), ivec3(6, 2, 3)]);
    apply_checked(&mut m, &d);
    let d = stroke(
        &m,
        [ivec3(6, 2, 3)],
        BrushMode::Erase,
        0,
        0,
        Mirror::new(true, false, false),
    );
    assert_eq!(d.len(), 2);
}

#[test]
fn mirrored_box_brush() {
    let m = model(8, 8, 8);
    let mut brush = Brush::new(BrushMode::Attach, BrushShape::Box, 1);
    brush.mirror = Mirror::new(true, true, false);
    let d = brush.apply(
        &m,
        BrushHit::new(ivec3(0, 0, -1), Face::PosZ),
        BrushHit::new(ivec3(1, 1, -1), Face::PosZ),
    );
    assert_eq!(d.len(), 16);
    for p in [
        ivec3(0, 0, 0),
        ivec3(7, 0, 0),
        ivec3(0, 7, 0),
        ivec3(7, 7, 0),
        ivec3(6, 6, 0),
    ] {
        assert!(d.after(p).is_some(), "{p:?}");
    }
}

#[test]
fn hit_images_flip_faces() {
    let b = IAabb::from_size(uvec3(8, 8, 8));
    let hits =
        Mirror::new(true, false, false).hit_images(BrushHit::new(ivec3(1, 0, 0), Face::PosX), &b);
    assert_eq!(
        hits,
        vec![
            BrushHit::new(ivec3(1, 0, 0), Face::PosX),
            BrushHit::new(ivec3(6, 0, 0), Face::NegX)
        ]
    );
    let hits =
        Mirror::new(true, false, false).hit_images(BrushHit::new(ivec3(1, 0, 0), Face::PosZ), &b);
    assert_eq!(hits[1], BrushHit::new(ivec3(6, 0, 0), Face::PosZ));
}

#[test]
fn mirrored_face_brush() {
    let mut m = model(8, 8, 8);
    m.set(ivec3(1, 3, 0), Voxel::new(1));
    m.set(ivec3(6, 3, 0), Voxel::new(1));
    let mut brush = Brush::new(BrushMode::Attach, BrushShape::Face, 2);
    brush.mirror = Mirror::new(true, false, false);
    let hit = BrushHit::new(ivec3(1, 3, 0), Face::NegX);
    let d = brush.apply(&m, hit, hit);
    assert_eq!(diff_positions(&d), vec![ivec3(0, 3, 0), ivec3(7, 3, 0)]);
}
