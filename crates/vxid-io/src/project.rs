//! Native `.vxid` project files.
//!
//! Layout:
//!
//! | Offset | Size | Content                                              |
//! |--------|------|------------------------------------------------------|
//! | 0      | 4    | magic `b"VXID"`                                      |
//! | 4      | 4    | format version, `u32` little endian ([`PROJECT_VERSION`]) |
//! | 8      | …    | zlib stream of the bincode-serialized [`Document`]   |
//!
//! Loading validates the magic, the version and the decoded palette; it
//! never touches UI state (pending document events are not persisted).

use crate::error::{IoError, IoResult};
use crate::options::{ExportOptions, ImportOptions};
use crate::registry::{ExportFile, Exporter, Importer};
use bincode::Options;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::io::{Read, Write};
use vxid_core::palette::Palette;
use vxid_core::voxel::CHUNK_VOLUME;
use vxid_doc::Document;

const FMT: &str = "vxid";

/// File magic.
pub const PROJECT_MAGIC: [u8; 4] = *b"VXID";
/// Current project format version.
pub const PROJECT_VERSION: u32 = 1;
/// Maximum decoded size accepted when loading (decompression bomb guard).
pub const MAX_PROJECT_BYTES: u64 = 2 << 30;

fn bincode_opts() -> impl Options {
    bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .with_little_endian()
        .with_limit(MAX_PROJECT_BYTES)
}

/// Serializes a document into `.vxid` bytes.
pub fn save_project(doc: &Document) -> IoResult<Vec<u8>> {
    let payload = bincode_opts()
        .serialize(doc)
        .map_err(|e| IoError::Serialization(e.to_string()))?;
    let mut out = Vec::with_capacity(payload.len() / 4 + 16);
    out.extend_from_slice(&PROJECT_MAGIC);
    out.extend_from_slice(&PROJECT_VERSION.to_le_bytes());
    let mut enc = ZlibEncoder::new(out, Compression::default());
    enc.write_all(&payload)
        .map_err(|e| IoError::Compression(e.to_string()))?;
    enc.finish()
        .map_err(|e| IoError::Compression(e.to_string()))
}

/// Loads a document from `.vxid` bytes.
///
/// # Errors
/// Bad magic, unknown version, corrupted compression stream or payload.
pub fn load_project(bytes: &[u8]) -> IoResult<Document> {
    if bytes.len() < 8 {
        return Err(IoError::Truncated { format: FMT });
    }
    if bytes[..4] != PROJECT_MAGIC {
        return Err(IoError::invalid(FMT, "missing 'VXID' magic"));
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version == 0 || version > PROJECT_VERSION {
        return Err(IoError::UnsupportedVersion {
            format: FMT,
            version,
        });
    }
    let mut payload = Vec::new();
    ZlibDecoder::new(&bytes[8..])
        .take(MAX_PROJECT_BYTES + 1)
        .read_to_end(&mut payload)
        .map_err(|e| IoError::Compression(e.to_string()))?;
    if payload.len() as u64 > MAX_PROJECT_BYTES {
        return Err(IoError::limit(FMT, "decoded project too large"));
    }
    let doc: Document = bincode_opts()
        .deserialize(&payload)
        .map_err(|e| IoError::Serialization(e.to_string()))?;
    validate(&doc)?;
    Ok(doc)
}

/// Structural checks the type system cannot express.
fn validate(doc: &Document) -> IoResult<()> {
    let p: &Palette = &doc.palette;
    if p.colors().len() != Palette::LEN || p.materials().len() != Palette::LEN {
        return Err(IoError::invalid(FMT, "palette must have 256 entries"));
    }
    for key in doc.model.chunk_keys() {
        if doc
            .model
            .chunk(key)
            .is_some_and(|c| c.colors().len() != CHUNK_VOLUME)
        {
            return Err(IoError::invalid(FMT, "corrupted voxel chunk"));
        }
    }
    let size = doc.model.size();
    if size.min_element() == 0 || size.max_element() > vxid_core::voxel::MAX_DIMENSION {
        return Err(IoError::invalid(FMT, "invalid model size"));
    }
    Ok(())
}

/// Strategy object registered for [`crate::FormatId::Vxid`].
pub(crate) struct ProjectFormat;

impl Importer for ProjectFormat {
    fn import(&self, bytes: &[u8], _opts: &ImportOptions) -> IoResult<Document> {
        load_project(bytes)
    }
}

impl Exporter for ProjectFormat {
    fn export(&self, doc: &Document, opts: &ExportOptions) -> IoResult<Vec<ExportFile>> {
        Ok(vec![ExportFile::new(
            format!("{}.vxid", opts.file_stem()),
            save_project(doc)?,
            "application/x-voxel-id",
        )])
    }
}
