mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::prelude::*;

/// 8³ model with a 5×5 slab at z = 0 (color 1) whose x = 0 stripe is color 2.
fn slab() -> VoxelModel {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, IVec3::ZERO, ivec3(4, 4, 0), 1);
    fill_box(&mut m, IVec3::ZERO, ivec3(0, 4, 0), 2);
    m
}

#[test]
fn coplanar_region() {
    let m = slab();
    let any = FaceOptions::default();
    assert_eq!(face_region(&m, ivec3(2, 2, 0), Face::PosZ, &any).len(), 25);
    let same = FaceOptions {
        same_color: true,
        ..FaceOptions::default()
    };
    assert_eq!(face_region(&m, ivec3(2, 2, 0), Face::PosZ, &same).len(), 20);
    assert_eq!(face_region(&m, ivec3(0, 2, 0), Face::PosZ, &same).len(), 5);
}

#[test]
fn covered_faces_are_excluded() {
    let mut m = slab();
    m.set(ivec3(0, 0, 1), Voxel::new(3));
    let r = face_region(&m, ivec3(2, 2, 0), Face::PosZ, &FaceOptions::default());
    assert_eq!(r.len(), 24);
    assert!(!r.cells.contains(&ivec3(0, 0, 0)));
    // Hit on a covered face → empty region.
    assert!(face_region(&m, ivec3(0, 0, 0), Face::PosZ, &FaceOptions::default()).is_empty());
}

#[test]
fn extrude_layers() {
    let mut m = slab();
    let action = FaceAction::Extrude {
        depth: 2,
        voxel: Some(Voxel::new(3)),
    };
    let d = face_brush(
        &m,
        ivec3(2, 2, 0),
        Face::PosZ,
        action,
        &FaceOptions::default(),
    );
    assert_eq!(d.len(), 50);
    apply_checked(&mut m, &d);
    assert_eq!(m.len(), 75);
    assert!(m
        .iter()
        .filter(|(p, _)| p.z > 0)
        .all(|(p, v)| p.z <= 2 && v.color == 3));
}

#[test]
fn extrude_copies_source_and_clips_to_bounds() {
    let m = slab();
    // Side face +X of the slab: column x = 4, 5 voxels.
    let action = FaceAction::Extrude {
        depth: 5,
        voxel: None,
    };
    let d = face_brush(
        &m,
        ivec3(4, 2, 0),
        Face::PosX,
        action,
        &FaceOptions::default(),
    );
    assert_eq!(d.len(), 15, "x = 5, 6, 7 only (bounds are 8)");
    assert!(d
        .iter()
        .all(|(p, _, a)| (5..8).contains(&p.x) && a.color == 1));
}

#[test]
fn erase_and_paint_region() {
    let mut m = slab();
    fill_box(&mut m, ivec3(0, 0, 1), ivec3(4, 4, 1), 1);
    let d = face_brush(
        &m,
        ivec3(2, 2, 1),
        Face::PosZ,
        FaceAction::Erase { depth: 1 },
        &FaceOptions::default(),
    );
    assert_eq!(d.len(), 25);
    let d = face_brush(
        &m,
        ivec3(2, 2, 1),
        Face::PosZ,
        FaceAction::Erase { depth: 2 },
        &FaceOptions::default(),
    );
    assert_eq!(d.len(), 50);
    apply_checked(&mut m, &d);
    assert!(m.is_empty());

    let mut m = slab();
    m.set(ivec3(3, 3, 0), Voxel::with_part(1, 9));
    let d = face_brush(
        &m,
        ivec3(2, 2, 0),
        Face::PosZ,
        FaceAction::Paint { color: 7 },
        &FaceOptions::default(),
    );
    assert_eq!(d.len(), 25);
    apply_checked(&mut m, &d);
    assert_eq!(m.get(ivec3(3, 3, 0)), Voxel::with_part(7, 9));
}

#[test]
fn face_brush_through_brush() {
    let mut m = slab();
    let mut brush = Brush::new(BrushMode::Attach, BrushShape::Face, 4);
    brush.face_depth = 3;
    brush.part = 2;
    let hit = BrushHit::new(ivec3(1, 1, 0), Face::PosZ);
    let d = brush.apply(&m, hit, hit);
    assert_eq!(d.len(), 75);
    apply_checked(&mut m, &d);
    assert_eq!(m.get(ivec3(4, 4, 3)), Voxel::with_part(4, 2));
}
