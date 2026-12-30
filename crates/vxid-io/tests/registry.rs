//! Format registry: `formats()`, `format_for_extension()`, `format_for_file_name()`, `import()`, `export()`.

mod common;
use common::*;
use glam::IVec3;
use vxid_io::{
    export, format_for_extension, format_for_file_name, formats, import, ExportOptions, FormatId,
    ImportOptions, IoError,
};

#[test]
fn formats_table_and_extension_lookup() {
    let all = formats();
    assert_eq!(all.len(), FormatId::ALL.len());
    for (info, &id) in all.iter().zip(FormatId::ALL.iter()) {
        assert_eq!(info.id, id);
        assert_eq!(id.info(), info);
        assert!(!info.name.is_empty());
        assert!(!info.extensions.is_empty());
        assert!(!info.mime.is_empty());
        for ext in info.extensions {
            assert_eq!(format_for_extension(ext), Some(id));
            assert_eq!(
                format_for_extension(&format!(".{}", ext.to_ascii_uppercase())),
                Some(id)
            );
            assert_eq!(
                format_for_file_name(&format!("folder/my_asset.{ext}")),
                Some(id)
            );
        }
    }
    assert_eq!(format_for_extension("unknown"), None);
    assert_eq!(format_for_file_name("no_extension"), None);
}

#[test]
fn export_works_for_every_format_and_import_rejects_export_only_formats() {
    let doc = single_voxel_doc(IVec3::new(1, 1, 1), 3);
    let opts = ExportOptions::default().with_base_name("item");

    for info in formats() {
        let files = export(info.id, &doc, &opts).unwrap();
        assert!(!files.is_empty(), "{} produced no files", info.name);
        assert!(
            files[0].name.starts_with("item."),
            "unexpected main file name {}",
            files[0].name
        );
        assert!(!files[0].bytes.is_empty());

        let imp = import(info.id, &files[0].bytes, &ImportOptions::default());
        if info.can_import {
            assert!(imp.is_ok(), "{} import failed: {:?}", info.name, imp.err());
        } else {
            assert!(matches!(
                imp,
                Err(IoError::Unsupported {
                    operation: "import",
                    ..
                })
            ));
        }
    }
}
