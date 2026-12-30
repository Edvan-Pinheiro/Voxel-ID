//! VoxelModel storage tests.

use vxid_core::prelude::*;

#[test]
fn set_get_and_count() {
    let mut m = VoxelModel::default();
    assert!(m.is_empty());
    assert_eq!(m.set(ivec3(1, 2, 3), Voxel::new(7)), Voxel::EMPTY);
    assert_eq!(m.get(ivec3(1, 2, 3)).color, 7);
    assert_eq!(m.len(), 1);
    // Overwrite does not change count.
    m.set(ivec3(1, 2, 3), Voxel::new(9));
    assert_eq!(m.len(), 1);
    m.set(ivec3(1, 2, 3), Voxel::EMPTY);
    assert!(m.is_empty());
    assert_eq!(m.chunk_count(), 0, "empty chunks are freed");
}

#[test]
fn negative_and_far_coordinates() {
    let mut m = VoxelModel::default();
    m.set(ivec3(-1, -17, -33), Voxel::new(1));
    m.set(ivec3(500, 0, 0), Voxel::new(2));
    assert_eq!(m.get(ivec3(-1, -17, -33)).color, 1);
    assert_eq!(m.get(ivec3(500, 0, 0)).color, 2);
    assert_eq!(m.len(), 2);
    let b = m.content_bounds().unwrap();
    assert_eq!(b.min, ivec3(-1, -17, -33));
    assert_eq!(b.max, ivec3(501, 1, 1));
}

#[test]
fn parts_are_stored_lazily() {
    let mut m = VoxelModel::default();
    m.set(ivec3(0, 0, 0), Voxel::new(1));
    m.set(ivec3(1, 0, 0), Voxel::with_part(1, 42));
    assert_eq!(m.get(ivec3(0, 0, 0)).part, 0);
    assert_eq!(m.get(ivec3(1, 0, 0)).part, 42);
    assert_eq!(m.used_parts(), vec![0, 42]);
    assert_eq!(m.iter_part(42).count(), 1);
}

#[test]
fn bounds_and_try_set() {
    let mut m = VoxelModel::new(uvec3(4, 4, 4)).unwrap();
    assert!(m.try_set(ivec3(3, 3, 3), Voxel::new(1)).is_ok());
    assert!(m.try_set(ivec3(4, 0, 0), Voxel::new(1)).is_err());
    assert!(VoxelModel::new(uvec3(0, 1, 1)).is_err());
    assert!(VoxelModel::new(uvec3(2000, 1, 1)).is_err());
}

#[test]
fn crop_removes_outside_voxels() {
    let mut m = VoxelModel::new(uvec3(8, 8, 8)).unwrap();
    m.set(ivec3(1, 1, 1), Voxel::new(1));
    m.set(ivec3(7, 7, 7), Voxel::new(1));
    m.set_size(uvec3(4, 4, 4)).unwrap();
    assert_eq!(m.crop_to_bounds(), 1);
    assert_eq!(m.len(), 1);
}

#[test]
fn histogram_counts_colors() {
    let mut m = VoxelModel::default();
    for x in 0..5 {
        m.set(ivec3(x, 0, 0), Voxel::new(3));
    }
    m.set(ivec3(0, 1, 0), Voxel::new(4));
    let h = m.color_histogram();
    assert_eq!(h[3], 5);
    assert_eq!(h[4], 1);
}

#[test]
fn equality_ignores_storage_layout() {
    let mut a = VoxelModel::default();
    let mut b = VoxelModel::default();
    a.set(ivec3(1, 1, 1), Voxel::new(1));
    b.set(ivec3(20, 20, 20), Voxel::new(1));
    b.set(ivec3(20, 20, 20), Voxel::EMPTY);
    b.set(ivec3(1, 1, 1), Voxel::new(1));
    assert_eq!(a, b);
}
