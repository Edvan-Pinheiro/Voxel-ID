//! Binary glTF 2.0 (`.glb`) container and mesh structure verification.

mod common;
use common::*;
use glam::IVec3;
use vxid_io::gltf::{export_glb, GLB_CHUNK_BIN, GLB_CHUNK_JSON, GLB_MAGIC};
use vxid_io::{export, ExportOptions, FormatId, MaterialMode, PivotMode};

#[test]
fn glb_header_alignment_and_position_minmax_are_spec_compliant() {
    let doc = single_voxel_doc(IVec3::new(1, 2, 3), 10);
    let opts = ExportOptions::default()
        .with_voxel_size(0.5)
        .with_pivot(PivotMode::Origin)
        .with_y_up(true);
    let files = export(FormatId::Glb, &doc, &opts).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "model.glb");
    let bytes = &files[0].bytes;

    // 12-byte header: magic "glTF", version 2, total byte length.
    assert_eq!(u32_at(bytes, 0), GLB_MAGIC);
    assert_eq!(&bytes[0..4], b"glTF");
    assert_eq!(u32_at(bytes, 4), 2);
    assert_eq!(u32_at(bytes, 8) as usize, bytes.len());
    assert_eq!(
        bytes.len() % 4,
        0,
        "GLB total length must be 4-byte aligned"
    );

    // JSON chunk & BIN chunk 4-byte alignment.
    let jlen = u32_at(bytes, 12) as usize;
    assert_eq!(jlen % 4, 0, "JSON chunk must be 4-byte aligned");
    assert_eq!(u32_at(bytes, 16), GLB_CHUNK_JSON);
    let bin_off = 20 + jlen;
    let blen = u32_at(bytes, bin_off) as usize;
    assert_eq!(blen % 4, 0, "BIN chunk must be 4-byte aligned");
    assert_eq!(u32_at(bytes, bin_off + 4), GLB_CHUNK_BIN);

    let glb = parse_glb(bytes);
    assert_eq!(glb.json["asset"]["version"], "2.0");

    // Single voxel (6 faces = 24 vertices, 12 triangles = 36 indices).
    let prim = &glb.json["meshes"][0]["primitives"][0];
    let pos_acc_idx = prim["attributes"]["POSITION"].as_u64().unwrap() as usize;
    let nrm_acc_idx = prim["attributes"]["NORMAL"].as_u64().unwrap() as usize;
    let col_acc_idx = prim["attributes"]["COLOR_0"].as_u64().unwrap() as usize;
    let idx_acc_idx = prim["indices"].as_u64().unwrap() as usize;

    assert_eq!(glb.json["accessors"][pos_acc_idx]["count"], 24);
    assert_eq!(glb.json["accessors"][nrm_acc_idx]["count"], 24);
    assert_eq!(glb.json["accessors"][col_acc_idx]["count"], 24);
    assert_eq!(glb.json["accessors"][idx_acc_idx]["count"], 36);

    // Verify POSITION min and max match the actual vertex positions.
    // Voxel at (1..2, 2..3, 3..4) scaled by 0.5 -> (0.5..1.0, 1.0..1.5, 1.5..2.0) in Z-up;
    // in Y-up (x, z, -y) -> x: [0.5, 1.0], y: [1.5, 2.0], z: [-1.5, -1.0].
    let pos = read_floats(&glb.json, &glb.bin, pos_acc_idx);
    let pos_acc = &glb.json["accessors"][pos_acc_idx];
    let min: Vec<f32> = pos_acc["min"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() as f32)
        .collect();
    let max: Vec<f32> = pos_acc["max"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() as f32)
        .collect();
    assert_eq!(min, vec![0.5, 1.5, -1.5]);
    assert_eq!(max, vec![1.0, 2.0, -1.0]);
    for i in (0..pos.len()).step_by(3) {
        for k in 0..3 {
            assert!(pos[i + k] >= min[k] - 1e-6 && pos[i + k] <= max[k] + 1e-6);
        }
    }

    let indices = read_u32s(&glb.json, &glb.bin, idx_acc_idx);
    assert_eq!(indices.len(), 36);
    assert!(indices.iter().all(|&i| i < 24));
}

#[test]
fn glb_palette_texture_mode_embeds_png_and_texcoords() {
    let r = rigged_doc();
    let opts = ExportOptions::default().with_materials(MaterialMode::PaletteTexture);
    let bytes = export_glb(&r.doc, &opts).unwrap();
    let glb = parse_glb(&bytes);

    assert_eq!(glb.json["images"][0]["mimeType"], "image/png");
    assert_eq!(glb.json["samplers"][0]["magFilter"], 9728); // NEAREST
    let prim = &glb.json["meshes"][0]["primitives"][0];
    assert!(prim["attributes"]["TEXCOORD_0"].is_number());
    assert!(prim["attributes"]["COLOR_0"].is_null());
}
