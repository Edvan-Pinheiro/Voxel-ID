//! Malformed and truncated `.vox` inputs must return `Err`, never panic.

mod common;
use common::*;
use vxid_io::vox::parse;
use vxid_io::{import, FormatId, ImportOptions, IoError};

#[test]
fn truncated_at_every_byte_offset_never_panics() {
    let valid = vox_file(
        200,
        &[
            size_chunk(2, 2, 2),
            xyzi_chunk(&[[0, 0, 0, 1], [1, 1, 1, 2]]),
            ntrn(0, &[("_name", "root")], 1, -1, &[&[("_t", "0 0 0")]]),
            ngrp(1, &[2]),
            ntrn(2, &[], 3, 0, &[&[("_t", "1 2 3")]]),
            nshp(3, &[(0, Some(0))]),
        ],
    );
    for len in 0..valid.len() {
        let res = import(FormatId::Vox, &valid[..len], &ImportOptions::default());
        assert!(
            res.is_err(),
            "truncation at {len}/{} should fail",
            valid.len()
        );
    }
}

#[test]
fn bad_magic_and_missing_main_are_rejected() {
    assert!(matches!(
        parse(b"NOPE\x96\x00\x00\x00MAIN\x00\x00\x00\x00\x00\x00\x00\x00"),
        Err(IoError::Invalid { format: "vox", .. })
    ));
    assert!(matches!(
        parse(b"VOX \x96\x00\x00\x00NOPE\x00\x00\x00\x00\x00\x00\x00\x00"),
        Err(IoError::Invalid { format: "vox", .. })
    ));
}

#[test]
fn xyzi_without_size_is_rejected() {
    let bytes = vox_file(150, &[xyzi_chunk(&[[0, 0, 0, 1]])]);
    assert!(matches!(
        parse(&bytes),
        Err(IoError::Invalid { format: "vox", .. })
    ));
}

#[test]
fn invalid_model_dimensions_are_rejected() {
    for (x, y, z) in [(0, 4, 4), (-1, 4, 4), (4, 70_000, 4)] {
        let bytes = vox_file(150, &[size_chunk(x, y, z), xyzi_chunk(&[])]);
        assert!(parse(&bytes).is_err(), "size ({x},{y},{z}) must fail");
    }
}

#[test]
fn negative_chunk_and_voxel_counts_are_rejected() {
    // Negative chunk content size in MAIN children.
    let mut bad = Vec::new();
    bad.extend_from_slice(b"SIZE");
    bad.extend_from_slice(&(-4i32).to_le_bytes());
    bad.extend_from_slice(&0i32.to_le_bytes());
    let bytes = vox_file(150, &[bad]);
    assert!(parse(&bytes).is_err());

    // Huge XYZI count with no bytes following.
    let bytes = vox_file(
        150,
        &[size_chunk(1, 1, 1), chunk(b"XYZI", &i32s(&[1_000_000]))],
    );
    assert!(parse(&bytes).is_err());
}

#[test]
fn invalid_rotation_and_translation_in_ntrn_are_rejected() {
    // Rotation byte 0 puts row 0 and row 1 in column 0 (invalid).
    let bad_rot = vox_file(
        200,
        &[
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 1]]),
            ntrn(0, &[], 1, -1, &[&[("_r", "0")]]),
            nshp(1, &[(0, None)]),
        ],
    );
    assert!(import(FormatId::Vox, &bad_rot, &ImportOptions::default()).is_err());

    // Translation with 2 numbers instead of 3.
    let bad_trn = vox_file(
        200,
        &[
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 1]]),
            ntrn(0, &[], 1, -1, &[&[("_t", "1 2")]]),
            nshp(1, &[(0, None)]),
        ],
    );
    assert!(import(FormatId::Vox, &bad_trn, &ImportOptions::default()).is_err());
}

#[test]
fn scene_graph_cycle_is_rejected() {
    // nTRN(0) -> nGRP(1) -> nTRN(0) cycle.
    let cycle = vox_file(
        200,
        &[
            size_chunk(1, 1, 1),
            xyzi_chunk(&[[0, 0, 0, 1]]),
            ntrn(0, &[], 1, -1, &[&[]]),
            ngrp(1, &[0]),
        ],
    );
    let err = import(FormatId::Vox, &cycle, &ImportOptions::default()).unwrap_err();
    assert!(matches!(err, IoError::Invalid { format: "vox", .. }));
}
