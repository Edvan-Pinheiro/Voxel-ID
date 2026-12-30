//! Wavefront OBJ + MTL + palette PNG export verification.

mod common;
use common::*;
use glam::IVec3;
use vxid_io::{export, palette_from_png, ExportOptions, FormatId, PivotMode};

#[test]
fn obj_export_produces_obj_mtl_and_palette_png_with_valid_indices() {
    let doc = single_voxel_doc(IVec3::new(0, 0, 0), 42);
    let opts = ExportOptions::default()
        .with_base_name("cube")
        .with_voxel_size(1.0)
        .with_pivot(PivotMode::Origin);
    let files = export(FormatId::Obj, &doc, &opts).unwrap();
    assert_eq!(files.len(), 3);
    assert_eq!(files[0].name, "cube.obj");
    assert_eq!(files[0].mime, "model/obj");
    assert_eq!(files[1].name, "cube.mtl");
    assert_eq!(files[1].mime, "model/mtl");
    assert_eq!(files[2].name, "cube_palette.png");
    assert_eq!(files[2].mime, "image/png");

    let obj = String::from_utf8(files[0].bytes.clone()).unwrap();
    let mtl = String::from_utf8(files[1].bytes.clone()).unwrap();

    assert!(obj.contains("mtllib cube.mtl"));
    assert!(obj.contains("usemtl palette"));
    assert!(mtl.contains("newmtl palette"));
    assert!(mtl.contains("map_Kd cube_palette.png"));

    // A single voxel has 8 shared vertices, 6 face normals, 1 palette UV, and 12 triangles.
    let v_count = obj.lines().filter(|l| l.starts_with("v ")).count();
    let vt_count = obj.lines().filter(|l| l.starts_with("vt ")).count();
    let vn_count = obj.lines().filter(|l| l.starts_with("vn ")).count();
    let f_lines: Vec<&str> = obj.lines().filter(|l| l.starts_with("f ")).collect();
    assert_eq!(v_count, 8);
    assert_eq!(vt_count, 1);
    assert_eq!(vn_count, 6);
    assert_eq!(f_lines.len(), 12);

    // Every 1-based index in `f v/vt/vn` is in bounds.
    for line in f_lines {
        for corner in line.split_whitespace().skip(1) {
            let parts: Vec<usize> = corner.split('/').map(|s| s.parse().unwrap()).collect();
            assert_eq!(parts.len(), 3);
            assert!((1..=v_count).contains(&parts[0]));
            assert!((1..=vt_count).contains(&parts[1]));
            assert!((1..=vn_count).contains(&parts[2]));
        }
    }

    // Palette PNG decodes back to the document palette.
    let pal = palette_from_png(&files[2].bytes).unwrap();
    assert_eq!(pal.colors(), doc.palette.colors());
}
