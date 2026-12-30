//! VoxelMask & Selection tests.

use vxid_core::prelude::*;
use vxid_core::selection::SelectMode;

#[test]
fn insert_remove_contains() {
    let mut m = VoxelMask::new();
    assert!(m.insert(ivec3(1, 2, 3)));
    assert!(!m.insert(ivec3(1, 2, 3)));
    assert!(m.contains(ivec3(1, 2, 3)));
    assert_eq!(m.len(), 1);
    assert!(m.remove(ivec3(1, 2, 3)));
    assert!(m.is_empty());
}

#[test]
fn set_operations() {
    let a: VoxelMask = (0..10).map(|x| ivec3(x, 0, 0)).collect();
    let b: VoxelMask = (5..15).map(|x| ivec3(x, 0, 0)).collect();
    let mut u = a.clone();
    u.union_with(&b);
    assert_eq!(u.len(), 15);
    let mut d = a.clone();
    d.subtract(&b);
    assert_eq!(d.len(), 5);
    let mut i = a.clone();
    i.intersect_with(&b);
    assert_eq!(i.len(), 5);
    assert!(i.contains(ivec3(7, 0, 0)));
}

#[test]
fn iter_matches_inserted() {
    let pts = [ivec3(-5, 3, 2), ivec3(100, -1, 0), ivec3(0, 0, 0)];
    let m: VoxelMask = pts.iter().copied().collect();
    let mut got: Vec<_> = m.iter().collect();
    got.sort_by_key(|p| (p.x, p.y, p.z));
    let mut exp = pts.to_vec();
    exp.sort_by_key(|p| (p.x, p.y, p.z));
    assert_eq!(got, exp);
    let b = m.bounds().unwrap();
    assert_eq!(b.min, ivec3(-5, -1, 0));
}

#[test]
fn selection_modes() {
    let mut model = VoxelModel::default();
    for x in 0..4 {
        model.set(ivec3(x, 0, 0), Voxel::new(1));
    }
    let mut s = Selection::new();
    let first: VoxelMask = [ivec3(0, 0, 0), ivec3(1, 0, 0)].into_iter().collect();
    let second: VoxelMask = [ivec3(1, 0, 0), ivec3(2, 0, 0)].into_iter().collect();
    s.apply(&first, SelectMode::Replace);
    s.apply(&second, SelectMode::Add);
    assert_eq!(s.len(), 3);
    s.apply(&first, SelectMode::Subtract);
    assert_eq!(s.len(), 1);
    s.invert(&model);
    assert_eq!(s.len(), 3);
    s.select_all(&model);
    assert_eq!(s.len(), 4);
    model.set(ivec3(0, 0, 0), Voxel::EMPTY);
    s.prune(&model);
    assert_eq!(s.len(), 3);
}
