//! Ray casting & math tests.

use vxid_core::math::{IAabb, Ray};
use vxid_core::prelude::*;
use vxid_core::voxel::raycast::{raycast, HitKind};

#[test]
fn ray_hits_voxel_face() {
    let mut m = VoxelModel::default();
    m.set(ivec3(5, 5, 5), Voxel::new(1));
    let ray = Ray::new(vec3(5.5, 5.5, 50.0), vec3(0.0, 0.0, -1.0));
    let hit = raycast(&m, &ray, 1000.0).unwrap();
    assert_eq!(hit.kind, HitKind::Voxel);
    assert_eq!(hit.pos, ivec3(5, 5, 5));
    assert_eq!(hit.face, Face::PosZ);
    assert_eq!(hit.adjacent(), ivec3(5, 5, 6));
}

#[test]
fn ray_from_side() {
    let mut m = VoxelModel::default();
    m.set(ivec3(3, 4, 2), Voxel::new(1));
    let ray = Ray::new(vec3(-10.0, 4.5, 2.5), vec3(1.0, 0.0, 0.0));
    let hit = raycast(&m, &ray, 1000.0).unwrap();
    assert_eq!(hit.pos, ivec3(3, 4, 2));
    assert_eq!(hit.face, Face::NegX);
}

#[test]
fn ray_hits_floor_when_empty() {
    let m = VoxelModel::new(uvec3(10, 10, 10)).unwrap();
    let ray = Ray::new(vec3(2.5, 3.5, 20.0), vec3(0.0, 0.0, -1.0));
    let hit = raycast(&m, &ray, 1000.0).unwrap();
    assert_eq!(hit.kind, HitKind::Floor);
    assert_eq!(hit.adjacent(), ivec3(2, 3, 0));
}

#[test]
fn ray_misses_outside() {
    let m = VoxelModel::new(uvec3(10, 10, 10)).unwrap();
    let ray = Ray::new(vec3(50.0, 50.0, 20.0), vec3(0.0, 0.0, -1.0));
    assert!(raycast(&m, &ray, 1000.0).is_none());
}

#[test]
fn diagonal_ray() {
    let mut m = VoxelModel::default();
    m.set(ivec3(8, 8, 0), Voxel::new(1));
    let ray = Ray::new(vec3(0.5, 0.5, 8.0), vec3(1.0, 1.0, -1.0));
    let hit = raycast(&m, &ray, 1000.0).unwrap();
    assert_eq!(hit.kind, HitKind::Voxel);
    assert_eq!(hit.pos, ivec3(8, 8, 0));
}

#[test]
fn aabb_helpers() {
    let b = IAabb::from_corners(ivec3(3, 0, 0), ivec3(0, 2, 1));
    assert_eq!(b.size(), ivec3(4, 3, 2));
    assert_eq!(b.volume(), 24);
    assert_eq!(b.iter().count(), 24);
    assert!(b.contains(ivec3(3, 2, 1)));
    assert!(!b.contains(ivec3(4, 0, 0)));
}

#[test]
fn euler_quat_roundtrip() {
    let e = vec3(30.0, -45.0, 60.0);
    let q = vxid_core::math::euler_deg_to_quat(e);
    let e2 = vxid_core::math::quat_to_euler_deg(q);
    assert!((e - e2).abs().max_element() < 1e-3, "{e:?} vs {e2:?}");
}

#[test]
fn transform_matrix_roundtrip() {
    let t = vxid_core::math::Transform::from_euler_deg(
        vec3(1.0, 2.0, 3.0),
        vec3(0.0, 90.0, 0.0),
        vec3(2.0, 2.0, 2.0),
    );
    let back = vxid_core::math::Transform::from_mat4(&t.to_mat4());
    assert!((back.translation - t.translation).length() < 1e-4);
    assert!((back.scale - t.scale).length() < 1e-4);
}
