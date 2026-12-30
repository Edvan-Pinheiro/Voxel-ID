//! Format registry (Registry + Strategy patterns).
//!
//! Every format lives in its own module and implements the internal
//! [`Importer`] and/or [`Exporter`] strategy traits. The registry maps a
//! [`FormatId`] to its static [`FormatInfo`] and to its strategies, so UI menus
//! can be generated from [`formats()`] without knowing any concrete format.

use crate::error::{IoError, IoResult};
use crate::options::{ExportOptions, ImportOptions};
use vxid_doc::Document;

/// Identifier of a supported file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FormatId {
    /// Native Voxel-ID project (`.vxid`).
    Vxid,
    /// MagicaVoxel (`.vox`).
    Vox,
    /// PNG images (import: image → voxels / palette; export: 256×1 palette).
    Png,
    /// Binary glTF 2.0 (`.glb`).
    Glb,
    /// JSON glTF 2.0 with embedded buffer (`.gltf`).
    Gltf,
    /// OpenUSD ASCII (`.usda`).
    Usda,
    /// Wavefront OBJ + MTL + palette texture.
    Obj,
    /// Stanford PLY.
    Ply,
}

impl FormatId {
    /// Every format, in menu order.
    pub const ALL: [FormatId; 8] = [
        FormatId::Vxid,
        FormatId::Vox,
        FormatId::Png,
        FormatId::Glb,
        FormatId::Gltf,
        FormatId::Usda,
        FormatId::Obj,
        FormatId::Ply,
    ];

    /// Static description of the format.
    pub fn info(self) -> &'static FormatInfo {
        // `FORMATS` is ordered like the enum.
        &FORMATS[self as usize]
    }
}

/// Static description of a format (drives menus and file dialogs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatInfo {
    /// Identifier.
    pub id: FormatId,
    /// Display name.
    pub name: &'static str,
    /// File extensions (lowercase, without dot). The first one is the default.
    pub extensions: &'static [&'static str],
    /// MIME type of the main file.
    pub mime: &'static str,
    /// [`crate::import`] is available.
    pub can_import: bool,
    /// [`crate::export`] is available.
    pub can_export: bool,
    /// The exporter can write animation.
    pub animation: bool,
    /// i18n key of a one-line description.
    pub description_key: &'static str,
}

/// One produced file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportFile {
    /// Complete file name (`<base_name>.<ext>`, or a derived name for side files
    /// such as `<base_name>_palette.png`). The first file of an export is the main one.
    pub name: String,
    /// File content.
    pub bytes: Vec<u8>,
    /// MIME type (useful for browser downloads).
    pub mime: &'static str,
}

impl ExportFile {
    pub(crate) fn new(name: impl Into<String>, bytes: Vec<u8>, mime: &'static str) -> Self {
        Self {
            name: name.into(),
            bytes,
            mime,
        }
    }
}

/// Strategy: reads a document from bytes.
pub(crate) trait Importer: Sync {
    fn import(&self, bytes: &[u8], opts: &ImportOptions) -> IoResult<Document>;
}

/// Strategy: writes a document to one or more files.
pub(crate) trait Exporter: Sync {
    fn export(&self, doc: &Document, opts: &ExportOptions) -> IoResult<Vec<ExportFile>>;
}

static FORMATS: [FormatInfo; 8] = [
    FormatInfo {
        id: FormatId::Vxid,
        name: "Voxel-ID Project",
        extensions: &["vxid"],
        mime: "application/x-voxel-id",
        can_import: true,
        can_export: true,
        animation: true,
        description_key: "io.format.vxid.description",
    },
    FormatInfo {
        id: FormatId::Vox,
        name: "MagicaVoxel",
        extensions: &["vox"],
        mime: "application/x-magicavoxel",
        can_import: true,
        can_export: true,
        animation: true,
        description_key: "io.format.vox.description",
    },
    FormatInfo {
        id: FormatId::Png,
        name: "PNG Image",
        extensions: &["png"],
        mime: "image/png",
        can_import: true,
        can_export: true,
        animation: false,
        description_key: "io.format.png.description",
    },
    FormatInfo {
        id: FormatId::Glb,
        name: "glTF Binary",
        extensions: &["glb"],
        mime: "model/gltf-binary",
        can_import: false,
        can_export: true,
        animation: true,
        description_key: "io.format.glb.description",
    },
    FormatInfo {
        id: FormatId::Gltf,
        name: "glTF",
        extensions: &["gltf"],
        mime: "model/gltf+json",
        can_import: false,
        can_export: true,
        animation: true,
        description_key: "io.format.gltf.description",
    },
    FormatInfo {
        id: FormatId::Usda,
        name: "OpenUSD (ASCII)",
        extensions: &["usda"],
        mime: "model/vnd.usda",
        can_import: false,
        can_export: true,
        animation: true,
        description_key: "io.format.usda.description",
    },
    FormatInfo {
        id: FormatId::Obj,
        name: "Wavefront OBJ",
        extensions: &["obj"],
        mime: "model/obj",
        can_import: false,
        can_export: true,
        animation: false,
        description_key: "io.format.obj.description",
    },
    FormatInfo {
        id: FormatId::Ply,
        name: "Stanford PLY",
        extensions: &["ply"],
        mime: "application/x-ply",
        can_import: false,
        can_export: true,
        animation: false,
        description_key: "io.format.ply.description",
    },
];

/// Every supported format, in menu order.
pub fn formats() -> &'static [FormatInfo] {
    &FORMATS
}

/// Format registered for a file extension (case-insensitive, leading dot optional).
///
/// ```
/// use vxid_io::{format_for_extension, FormatId};
/// assert_eq!(format_for_extension(".VOX"), Some(FormatId::Vox));
/// assert_eq!(format_for_extension("txt"), None);
/// ```
pub fn format_for_extension(ext: &str) -> Option<FormatId> {
    let ext = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    FORMATS
        .iter()
        .find(|f| f.extensions.iter().any(|e| *e == ext))
        .map(|f| f.id)
}

/// Format of a file name or path, from its extension.
///
/// ```
/// use vxid_io::{format_for_file_name, FormatId};
/// assert_eq!(format_for_file_name("dir/Hero.GLB"), Some(FormatId::Glb));
/// ```
pub fn format_for_file_name(name: &str) -> Option<FormatId> {
    let (_, ext) = name.rsplit_once('.')?;
    format_for_extension(ext)
}

fn importer(id: FormatId) -> Option<&'static dyn Importer> {
    match id {
        FormatId::Vxid => Some(&crate::project::ProjectFormat),
        FormatId::Vox => Some(&crate::vox::VoxFormat),
        FormatId::Png => Some(&crate::png::PngFormat),
        _ => None,
    }
}

fn exporter(id: FormatId) -> Option<&'static dyn Exporter> {
    match id {
        FormatId::Vxid => Some(&crate::project::ProjectFormat),
        FormatId::Vox => Some(&crate::vox::VoxFormat),
        FormatId::Png => Some(&crate::png::PngFormat),
        FormatId::Glb => Some(&crate::gltf::GlbFormat),
        FormatId::Gltf => Some(&crate::gltf::GltfFormat),
        FormatId::Usda => Some(&crate::usd::UsdaFormat),
        FormatId::Obj => Some(&crate::obj::ObjFormat),
        FormatId::Ply => Some(&crate::ply::PlyFormat),
    }
}

/// Imports a document from bytes.
///
/// # Errors
/// [`IoError::Unsupported`] for export-only formats, otherwise any parsing error.
pub fn import(format: FormatId, bytes: &[u8], opts: &ImportOptions) -> IoResult<Document> {
    match importer(format) {
        Some(i) => i.import(bytes, opts),
        None => Err(IoError::Unsupported {
            format: format.info().name,
            operation: "import",
        }),
    }
}

/// Exports a document. Returns the produced files, main file first.
///
/// # Errors
/// [`IoError::Unsupported`] for import-only formats, [`IoError::NotFound`]
/// when [`crate::AnimationSelection::Clip`] references a missing clip.
pub fn export(format: FormatId, doc: &Document, opts: &ExportOptions) -> IoResult<Vec<ExportFile>> {
    match exporter(format) {
        Some(e) => e.export(doc, opts),
        None => Err(IoError::Unsupported {
            format: format.info().name,
            operation: "export",
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_strategies() {
        for (i, f) in FORMATS.iter().enumerate() {
            assert_eq!(f.id as usize, i, "FORMATS must follow enum order");
            assert_eq!(f.can_import, importer(f.id).is_some(), "{}", f.name);
            assert_eq!(f.can_export, exporter(f.id).is_some(), "{}", f.name);
        }
    }
}
