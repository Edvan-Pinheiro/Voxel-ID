//! Stanford PLY export verification (binary little-endian and ASCII).

mod common;
use common::*;
use glam::IVec3;
use vxid_core::palette::Rgba;
use vxid_io::{export, ExportOptions, FormatId};

#[test]
fn ply_ascii_and_binary_exports_match_vertex_and_quad_counts() {
    let mut doc = single_voxel_doc(IVec3::new(0, 0, 0), 7);
    doc.palette.set_color(7, Rgba::rgba(12, 34, 56, 255));

    // ASCII PLY: 1 voxel = 6 quads = 24 vertices.
    let ascii_files = export(
        FormatId::Ply,
        &doc,
        &ExportOptions::default()
            .with_base_name("box")
            .with_ply_ascii(true),
    )
    .unwrap();
    assert_eq!(ascii_files.len(), 1);
    assert_eq!(ascii_files[0].name, "box.ply");
    let text = String::from_utf8(ascii_files[0].bytes.clone()).unwrap();
    assert!(text.starts_with("ply\nformat ascii 1.0\n"));
    assert!(text.contains("element vertex 24\n"));
    assert!(text.contains("element face 6\n"));

    let (_, body) = text.split_once("end_header\n").unwrap();
    let lines: Vec<&str> = body.lines().collect();
    assert_eq!(lines.len(), 24 + 6);
    assert!(lines[0].ends_with(" 12 34 56 255"));
    assert_eq!(lines[24], "4 0 1 2 3");
    assert_eq!(lines[29], "4 20 21 22 23");

    // Binary little-endian PLY: each vertex is 6 floats (24 B) + 4 uchars (4 B) = 28 B;
    // each quad face is 1 uchar count (1 B) + 4 uint32 indices (16 B) = 17 B.
    let bin_files = export(
        FormatId::Ply,
        &doc,
        &ExportOptions::default()
            .with_base_name("box")
            .with_ply_ascii(false),
    )
    .unwrap();
    let bytes = &bin_files[0].bytes;
    let marker = b"end_header\n";
    let header_end = bytes
        .windows(marker.len())
        .position(|w| w == marker)
        .unwrap()
        + marker.len();
    let header = std::str::from_utf8(&bytes[..header_end]).unwrap();
    assert!(header.starts_with("ply\nformat binary_little_endian 1.0\n"));
    let payload = &bytes[header_end..];
    assert_eq!(payload.len(), 24 * 28 + 6 * 17);
    // First vertex color bytes at offset 24..28:
    assert_eq!(&payload[24..28], &[12, 34, 56, 255]);
    // First face starts at offset 24 * 28 with count = 4:
    assert_eq!(payload[24 * 28], 4);
}
