//! Scene graph flattening: translations (model centers), rotations, nesting, frames.

mod common;
use common::*;
use glam::{IVec3, UVec3};
use vxid_io::vox::VoxRotation;
use vxid_io::{import, FormatId, ImportOptions};

fn rot_byte(rows: [[i32; 3]; 3]) -> String {
    VoxRotation::from_rows(rows).unwrap().0.to_string()
}

#[test]
fn spec_rotation_example() {
    // From the extension spec: row-major R = [0 1 0; 0 0 -1; -1 0 0].
    let r = [[0, 1, 0], [0, 0, -1], [-1, 0, 0]];
    let byte = 1 | (2 << 2) | (1 << 5) | (1 << 6);
    assert_eq!(VoxRotation(byte).rows(), Some(r));
    assert_eq!(VoxRotation::from_rows(r), Some(VoxRotation(byte)));
    // Local axis i maps to row i.
    assert_eq!(VoxRotation(byte).apply(IVec3::X), IVec3::new(0, 1, 0));
    assert_eq!(VoxRotation(byte).apply(IVec3::Y), IVec3::new(0, 0, -1));
    assert_eq!(VoxRotation(byte).apply(IVec3::Z), IVec3::new(-1, 0, 0));
    assert!(VoxRotation(0b11).rows().is_none());
    assert!(VoxRotation(0).rows().is_none()); // row0 and row1 on the same column
}

#[test]
fn translations_place_model_centers() {
    let bytes = vox_file(
        200,
        &[
            size_chunk(4, 4, 4),
            xyzi_chunk(&[[0, 0, 0, 1], [3, 3, 3, 2]]),
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 3]]),
            ntrn(0, &[], 1, -1, &[&[]]),
            ngrp(1, &[2, 4]),
            ntrn(2, &[], 3, 0, &[&[("_t", "10 10 10")]]),
            nshp(3, &[(0, None)]),
            ntrn(4, &[], 5, 0, &[&[("_t", "0 0 0")]]),
            nshp(5, &[(1, None)]),
        ],
    );
    let doc = import(FormatId::Vox, &bytes, &ImportOptions::default()).unwrap();
    // Model 0 spans world [-2, 1] + 10 = [8, 11]; model 1 sits at 0 → bounds [0, 11].
    assert_eq!(doc.model.size(), UVec3::splat(12));
    assert_eq!(
        voxels(&doc),
        vec![
            (IVec3::ZERO, 3),
            (IVec3::splat(8), 1),
            (IVec3::splat(11), 2)
        ]
    );
}

#[test]
fn rotation_turns_a_row_into_a_column() {
    // 90° about Z: local +X → world +Y, local +Y → world −X.
    let r = rot_byte([[0, 1, 0], [-1, 0, 0], [0, 0, 1]]);
    let bytes = vox_file(
        200,
        &[
            size_chunk(3, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 1], [1, 0, 0, 2], [2, 0, 0, 3]]),
            ntrn(0, &[], 1, -1, &[&[]]),
            ngrp(1, &[2]),
            ntrn(2, &[], 3, 0, &[&[("_r", &r)]]),
            nshp(3, &[(0, None)]),
        ],
    );
    let doc = import(FormatId::Vox, &bytes, &ImportOptions::default()).unwrap();
    assert_eq!(doc.model.size(), UVec3::new(1, 3, 1));
    assert_eq!(
        voxels(&doc),
        vec![
            (IVec3::new(0, 0, 0), 1),
            (IVec3::new(0, 1, 0), 2),
            (IVec3::new(0, 2, 0), 3)
        ]
    );
}

#[test]
fn mirror_rotation_flips_order() {
    let r = rot_byte([[-1, 0, 0], [0, 1, 0], [0, 0, 1]]);
    let bytes = vox_file(
        200,
        &[
            size_chunk(3, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 1], [1, 0, 0, 2], [2, 0, 0, 3]]),
            ntrn(0, &[], 1, -1, &[&[]]),
            ngrp(1, &[2]),
            ntrn(2, &[], 3, 0, &[&[("_r", &r)]]),
            nshp(3, &[(0, None)]),
        ],
    );
    let doc = import(FormatId::Vox, &bytes, &ImportOptions::default()).unwrap();
    assert_eq!(
        voxels(&doc),
        vec![
            (IVec3::new(0, 0, 0), 3),
            (IVec3::new(1, 0, 0), 2),
            (IVec3::new(2, 0, 0), 1)
        ]
    );
}

#[test]
fn nested_transforms_compose() {
    // root → group → T1(t = 4,0,0) → group → T2(rot 90° about Z, t = 0,3,0) → shape(line 3x1x1)
    let r = rot_byte([[0, 1, 0], [-1, 0, 0], [0, 0, 1]]);
    let bytes = vox_file(
        200,
        &[
            size_chunk(3, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 1], [1, 0, 0, 2], [2, 0, 0, 3]]),
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 9]]),
            ntrn(0, &[], 1, -1, &[&[]]),
            ngrp(1, &[2, 10]),
            ntrn(2, &[], 3, 0, &[&[("_t", "4 0 0")]]),
            ngrp(3, &[4]),
            ntrn(4, &[], 5, 0, &[&[("_t", "0 3 0"), ("_r", &r)]]),
            nshp(5, &[(0, None)]),
            // An anchor voxel at the world origin.
            ntrn(10, &[], 11, 0, &[&[]]),
            nshp(11, &[(1, None)]),
        ],
    );
    let doc = import(FormatId::Vox, &bytes, &ImportOptions::default()).unwrap();
    // Line voxels: local x-1 ∈ {-1,0,1} → world (4, 3 + (x-1), 0) = (4,2..4,0).
    assert_eq!(
        voxels(&doc),
        vec![
            (IVec3::new(0, 0, 0), 9),
            (IVec3::new(4, 2, 0), 1),
            (IVec3::new(4, 3, 0), 2),
            (IVec3::new(4, 4, 0), 3)
        ]
    );
}

#[test]
fn transform_and_shape_keyframes_follow_the_requested_frame() {
    let bytes = vox_file(
        200,
        &[
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 1]]),
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 2]]),
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 7]]),
            ntrn(0, &[], 1, -1, &[&[]]),
            ngrp(1, &[2, 4]),
            ntrn(
                2,
                &[],
                3,
                0,
                &[
                    &[("_f", "0"), ("_t", "1 0 0")],
                    &[("_f", "5"), ("_t", "3 0 0")],
                ],
            ),
            nshp(3, &[(0, Some(0)), (1, Some(4))]),
            ntrn(4, &[], 5, 0, &[&[]]),
            nshp(5, &[(2, None)]),
        ],
    );
    let at = |f: u32| {
        import(
            FormatId::Vox,
            &bytes,
            &ImportOptions::default().with_vox_frame(f),
        )
        .unwrap()
    };
    assert_eq!(
        voxels(&at(0)),
        vec![(IVec3::new(0, 0, 0), 7), (IVec3::new(1, 0, 0), 1)]
    );
    // Frame 4: shape switched to model 1, transform still on keyframe 0.
    assert_eq!(
        voxels(&at(4)),
        vec![(IVec3::new(0, 0, 0), 7), (IVec3::new(1, 0, 0), 2)]
    );
    // Frame 9: both on their last keyframe.
    assert_eq!(
        voxels(&at(9)),
        vec![(IVec3::new(0, 0, 0), 7), (IVec3::new(3, 0, 0), 2)]
    );
}
