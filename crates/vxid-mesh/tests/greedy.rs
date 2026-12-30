//! Greedy mesher tests.

use glam::IVec3;
use vxid_core::voxel::{Voxel, VoxelModel};
use vxid_mesh::{mesh_model, MeshOptions, PartFilter, TriMesh};

fn model_with(points: &[(IVec3, Voxel)]) -> VoxelModel {
    let mut m = VoxelModel::default();
    for (p, v) in points {
        m.set(*p, *v);
    }
    m
}

#[test]
fn single_voxel_has_six_quads() {
    let m = model_with(&[(IVec3::new(1, 1, 1), Voxel::new(5))]);
    let quads = mesh_model(&m, PartFilter::All, MeshOptions::default());
    assert_eq!(quads.len(), 6);
    assert!(quads.iter().all(|q| q.ao == [3; 4]));
}

#[test]
fn greedy_merges_flat_box() {
    let mut m = VoxelModel::default();
    for x in 0..8 {
        for y in 0..8 {
            m.set(IVec3::new(x, y, 0), Voxel::new(1));
        }
    }
    let greedy = mesh_model(
        &m,
        PartFilter::All,
        MeshOptions {
            ambient_occlusion: false,
            greedy: true,
        },
    );
    let naive = mesh_model(
        &m,
        PartFilter::All,
        MeshOptions {
            ambient_occlusion: false,
            greedy: false,
        },
    );
    assert_eq!(greedy.len(), 6, "an 8x8x1 slab is exactly 6 quads");
    assert_eq!(naive.len(), 8 * 8 * 2 + 8 * 4);
}

#[test]
fn different_colors_do_not_merge() {
    let m = model_with(&[
        (IVec3::new(0, 0, 0), Voxel::new(1)),
        (IVec3::new(1, 0, 0), Voxel::new(2)),
    ]);
    let quads = mesh_model(
        &m,
        PartFilter::All,
        MeshOptions {
            ambient_occlusion: false,
            greedy: true,
        },
    );
    // 2 voxels side by side: 10 visible faces, top/bottom/front/back can't merge → 10 quads.
    assert_eq!(quads.len(), 10);
}

#[test]
fn part_filter_keeps_internal_faces_between_parts() {
    let m = model_with(&[
        (IVec3::new(0, 0, 0), Voxel::with_part(1, 0)),
        (IVec3::new(1, 0, 0), Voxel::with_part(1, 7)),
    ]);
    let body = mesh_model(&m, PartFilter::Only(0), MeshOptions::default());
    let arm = mesh_model(&m, PartFilter::Only(7), MeshOptions::default());
    assert_eq!(body.len(), 6);
    assert_eq!(arm.len(), 6);
    let all = mesh_model(
        &m,
        PartFilter::All,
        MeshOptions {
            ambient_occlusion: false,
            greedy: true,
        },
    );
    assert_eq!(all.len(), 6);
}

#[test]
fn ambient_occlusion_darkens_inner_corner() {
    // An L shape: the floor face next to the wall must have occluded corners.
    let m = model_with(&[
        (IVec3::new(0, 0, 0), Voxel::new(1)),
        (IVec3::new(1, 0, 0), Voxel::new(1)),
        (IVec3::new(1, 0, 1), Voxel::new(1)),
    ]);
    let quads = mesh_model(
        &m,
        PartFilter::All,
        MeshOptions {
            ambient_occlusion: true,
            greedy: false,
        },
    );
    let top_of_first = quads
        .iter()
        .find(|q| {
            q.face == vxid_core::math::Face::PosZ && q.corners.iter().all(|c| c.x <= 1 && c.z == 1)
        })
        .expect("top face of voxel (0,0,0)");
    assert!(top_of_first.ao.iter().any(|&a| a < 3));
}

#[test]
fn faces_across_chunk_borders_are_culled() {
    let m = model_with(&[
        (IVec3::new(15, 0, 0), Voxel::new(1)),
        (IVec3::new(16, 0, 0), Voxel::new(1)),
    ]);
    let quads = mesh_model(
        &m,
        PartFilter::All,
        MeshOptions {
            ambient_occlusion: false,
            greedy: false,
        },
    );
    assert_eq!(quads.len(), 10);
}

#[test]
fn trimesh_conversion_counts() {
    let m = model_with(&[(IVec3::ZERO, Voxel::new(3))]);
    let t = TriMesh::from_quads(&mesh_model(&m, PartFilter::All, MeshOptions::default()));
    assert_eq!(t.vertex_count(), 24);
    assert_eq!(t.triangle_count(), 12);
    let (min, max) = t.bounds().unwrap();
    assert_eq!(min, glam::Vec3::ZERO);
    assert_eq!(max, glam::Vec3::ONE);
}

#[test]
fn quads_face_outward() {
    let m = model_with(&[(IVec3::new(2, 2, 2), Voxel::new(3))]);
    for q in mesh_model(&m, PartFilter::All, MeshOptions::default()) {
        let a = q.corners[0].as_vec3();
        let b = q.corners[1].as_vec3();
        let c = q.corners[2].as_vec3();
        let n = (b - a).cross(c - a).normalize();
        assert_eq!(n, q.face.normal().as_vec3(), "winding of {:?}", q.face);
    }
}
