mod common;
use common::*;
use vxid_core::prelude::*;
use vxid_tools::prelude::*;

/// Two touching 4×4 tiles at z = 0: color 1 (x 0..4) and color 2 (x 4..8),
/// plus a disconnected color-1 voxel at (0,0,5).
fn tiles() -> VoxelModel {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, IVec3::ZERO, ivec3(3, 3, 0), 1);
    fill_box(&mut m, ivec3(4, 0, 0), ivec3(7, 3, 0), 2);
    m.set(ivec3(0, 0, 5), Voxel::new(1));
    m
}

#[test]
fn fills_connected_same_color() {
    let mut m = tiles();
    m.set(ivec3(1, 1, 0), Voxel::with_part(1, 3));
    let d = flood_fill(&m, ivec3(0, 0, 0), 5, &FillOptions::default());
    assert_eq!(d.len(), 16);
    apply_checked(&mut m, &d);
    assert_eq!(m.color(ivec3(5, 0, 0)), 2);
    assert_eq!(m.color(ivec3(0, 0, 5)), 1, "disconnected voxel untouched");
    assert_eq!(m.get(ivec3(1, 1, 0)), Voxel::with_part(5, 3), "part kept");
}

#[test]
fn any_color_fill() {
    let m = tiles();
    let opts = FillOptions {
        same_color: false,
        ..FillOptions::default()
    };
    assert_eq!(flood_fill(&m, ivec3(0, 0, 0), 5, &opts).len(), 32);
}

#[test]
fn planar_vs_volume() {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, IVec3::ZERO, ivec3(2, 2, 2), 1);
    assert_eq!(
        fill_region(&m, ivec3(1, 1, 1), &FillOptions::default()).len(),
        27
    );
    let plane = FillOptions {
        connectivity: Connectivity::Plane(Axis::Z),
        ..FillOptions::default()
    };
    let r = fill_region(&m, ivec3(1, 1, 1), &plane);
    assert_eq!(r.len(), 9);
    assert!(r.cells.iter().all(|p| p.z == 1));
}

#[test]
fn safety_limit() {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, IVec3::ZERO, ivec3(7, 7, 0), 1);
    let opts = FillOptions {
        max_voxels: 10,
        ..FillOptions::default()
    };
    let r = fill_region(&m, ivec3(0, 0, 0), &opts);
    assert_eq!(r.len(), 10);
    assert!(r.truncated);
    assert_eq!(flood_fill(&m, ivec3(0, 0, 0), 3, &opts).len(), 10);
    assert!(!fill_region(&m, ivec3(0, 0, 0), &FillOptions::default()).truncated);
}

#[test]
fn empty_seed() {
    let m = model(4, 4, 4);
    assert!(flood_fill(&m, ivec3(0, 0, 0), 3, &FillOptions::default()).is_empty());
    let plane = FillOptions {
        connectivity: Connectivity::Plane(Axis::Z),
        ..FillOptions::default()
    };
    assert_eq!(fill_region(&m, ivec3(1, 1, 0), &plane).len(), 16);
    assert!(fill_region(&m, ivec3(9, 9, 9), &plane).is_empty());
}

#[test]
fn fill_brush_attach_bucket_on_plane() {
    let mut m = model(8, 8, 8);
    fill_box(&mut m, ivec3(4, 0, 0), ivec3(4, 7, 0), 1); // wall
    let brush = Brush::new(BrushMode::Attach, BrushShape::Fill, 6);
    let hit = BrushHit::new(ivec3(1, 1, -1), Face::PosZ);
    let d = brush.apply(&m, hit, hit);
    assert_eq!(d.len(), 32);
    apply_checked(&mut m, &d);
    assert!(m
        .iter()
        .filter(|(_, v)| v.color == 6)
        .all(|(p, _)| p.x < 4 && p.z == 0));
}

#[test]
fn fill_brush_paint_and_erase() {
    let m = tiles();
    let hit = BrushHit::new(ivec3(5, 1, 0), Face::PosZ);
    let paint = Brush::new(BrushMode::Paint, BrushShape::Fill, 9).apply(&m, hit, hit);
    assert_eq!(paint.len(), 16);
    let erase = Brush::new(BrushMode::Erase, BrushShape::Fill, 0).apply(&m, hit, hit);
    assert_eq!(erase.len(), 16);
    assert!(erase.iter().all(|(p, _, a)| a.is_empty() && p.x >= 4));
}
