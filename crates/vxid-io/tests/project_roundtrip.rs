//! Lossless `.vxid` native project save/load roundtrip.

mod common;
use common::*;
use glam::IVec3;
use vxid_io::{
    export, import, load_project, save_project, ExportOptions, FormatId, ImportOptions, IoError,
    PROJECT_MAGIC, PROJECT_VERSION,
};

#[test]
fn vxid_roundtrip_preserves_voxels_palette_selection_rig_clips_and_groups() {
    let mut r = rigged_doc();
    r.doc.selection.select_all(&r.doc.model);
    assert!(!r.doc.selection.is_empty());

    let bytes = save_project(&r.doc).unwrap();
    assert_eq!(&bytes[0..4], &PROJECT_MAGIC);
    assert_eq!(
        u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        PROJECT_VERSION
    );

    let loaded = load_project(&bytes).unwrap();
    assert_eq!(loaded, r.doc);
    assert_eq!(loaded.model, r.doc.model);
    assert_eq!(loaded.palette, r.doc.palette);
    assert_eq!(loaded.selection, r.doc.selection);
    assert!(loaded.selection.contains(IVec3::new(6, 6, 4)));
    assert!(loaded.selection.contains(IVec3::new(10, 7, 8)));
    assert_eq!(loaded.rig, r.doc.rig);
    assert_eq!(loaded.library, r.doc.library);
    assert_eq!(loaded.meta, r.doc.meta);

    // Also via the registry `export` / `import` entry points.
    let files = export(
        FormatId::Vxid,
        &r.doc,
        &ExportOptions::default().with_base_name("hero"),
    )
    .unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "hero.vxid");
    let via_registry = import(FormatId::Vxid, &files[0].bytes, &ImportOptions::default()).unwrap();
    assert_eq!(via_registry, r.doc);
}

#[test]
fn corrupted_vxid_headers_and_streams_return_errors() {
    assert!(matches!(
        load_project(b"short"),
        Err(IoError::Truncated { format: "vxid" })
    ));
    assert!(matches!(
        load_project(b"NOPE\x01\x00\x00\x00"),
        Err(IoError::Invalid { format: "vxid", .. })
    ));
    assert!(matches!(
        load_project(b"VXID\x63\x00\x00\x00"),
        Err(IoError::UnsupportedVersion {
            format: "vxid",
            version: 99
        })
    ));
    assert!(matches!(
        load_project(b"VXID\x01\x00\x00\x00not_zlib_data"),
        Err(IoError::Compression(_))
    ));
}
