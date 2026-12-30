//! MagicaVoxel `.vox` support.
//!
//! Implemented from the public specification published by the author of
//! MagicaVoxel (`MagicaVoxel-file-format-vox.txt` and
//! `MagicaVoxel-file-format-vox-extension.txt`, github.com/ephtracy/voxel-model).
//!
//! The module is split in three layers:
//!
//! * a **raw layer** — [`VoxFile`] mirrors the chunk structure 1:1 and can be
//!   read with [`parse`] and written with [`write`]; handy for tools and tests;
//! * the **importer** — flattens the scene graph (`nTRN` / `nGRP` / `nSHP`)
//!   into one [`vxid_core::voxel::VoxelModel`], optionally turning every
//!   shape into an animated part (see [`crate::ImportOptions::vox_objects_as_parts`]);
//! * the **exporter** — splits large models into ≤ 256³ tiles, writes a valid
//!   scene graph, layers, palette and materials, and can bake an animation clip
//!   into MagicaVoxel keyframes (`nSHP` models with `_f` attributes).
//!
//! ## Conventions
//!
//! * Translation `_t` places the **center** of a model: a voxel `v` of a model
//!   of size `s` lands at `R · (v − ⌊s/2⌋) + t` in world space.
//! * Rotation `_r` is the packed byte of the spec. Following the widely used
//!   `ogt_vox` interpretation, row `i` of the decoded matrix is the world
//!   direction of the local axis `i` (i.e. `world = Σᵢ vᵢ · rowᵢ`).
//! * `RGBA` entry `i` maps to palette index `i + 1`.

mod export;
mod import;
mod material;

use crate::bin::{Reader, WriteLe};
use crate::error::{IoError, IoResult};
use crate::options::{ExportOptions, ImportOptions};
use crate::registry::{ExportFile, Exporter, Importer};
use glam::{IVec3, UVec3};
use std::collections::BTreeMap;
use vxid_core::palette::Rgba;
use vxid_doc::Document;

pub(crate) const FMT: &str = "vox";

/// Largest model edge MagicaVoxel can store in one `SIZE` chunk.
pub const VOX_MAX_MODEL_SIZE: u32 = 256;

/// Key / value attributes (`DICT` in the spec), in file order.
pub type VoxDict = Vec<(String, String)>;

/// Looks up a key of a [`VoxDict`].
pub fn dict_get<'a>(dict: &'a VoxDict, key: &str) -> Option<&'a str> {
    dict.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// Packed rotation byte (`_r`) of a transform frame.
///
/// Bits 0‥1: column of the non-zero entry of row 0; bits 2‥3: column of row 1;
/// bits 4, 5, 6: sign of rows 0, 1, 2 (1 = negative). Row 2's column is the
/// remaining one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VoxRotation(pub u8);

impl Default for VoxRotation {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl VoxRotation {
    /// The identity rotation (`_r = 4`).
    pub const IDENTITY: VoxRotation = VoxRotation(1 << 2);

    /// Decodes the row-major signed permutation matrix, `None` if the byte is invalid.
    pub fn rows(self) -> Option<[[i32; 3]; 3]> {
        let i0 = (self.0 & 3) as usize;
        let i1 = ((self.0 >> 2) & 3) as usize;
        if i0 > 2 || i1 > 2 || i0 == i1 {
            return None;
        }
        let i2 = 3 - i0 - i1;
        let sign = |bit: u8| if self.0 & (1 << bit) != 0 { -1 } else { 1 };
        let mut m = [[0i32; 3]; 3];
        m[0][i0] = sign(4);
        m[1][i1] = sign(5);
        m[2][i2] = sign(6);
        Some(m)
    }

    /// Encodes a row-major signed permutation matrix, `None` if it is not one.
    pub fn from_rows(rows: [[i32; 3]; 3]) -> Option<VoxRotation> {
        let mut cols = [0usize; 3];
        let mut signs = [false; 3];
        let mut used = [false; 3];
        for (r, row) in rows.iter().enumerate() {
            let nz: Vec<usize> = (0..3).filter(|&c| row[c] != 0).collect();
            if nz.len() != 1 || row[nz[0]].abs() != 1 || used[nz[0]] {
                return None;
            }
            used[nz[0]] = true;
            cols[r] = nz[0];
            signs[r] = row[nz[0]] < 0;
        }
        let mut b = cols[0] as u8 | ((cols[1] as u8) << 2);
        for (i, s) in signs.iter().enumerate() {
            if *s {
                b |= 1 << (4 + i);
            }
        }
        Some(VoxRotation(b))
    }

    /// Rotates an integer vector: `Σᵢ vᵢ · rowᵢ` (identity for invalid bytes).
    pub fn apply(self, v: IVec3) -> IVec3 {
        let Some(m) = self.rows() else { return v };
        let mut out = IVec3::ZERO;
        for (i, row) in m.iter().enumerate() {
            out += IVec3::from_array(*row) * v[i];
        }
        out
    }

    /// Rotation mapping each local axis `i` to `axes[i]` (signed unit vectors).
    pub fn from_axes(axes: [IVec3; 3]) -> Option<VoxRotation> {
        Self::from_rows([axes[0].to_array(), axes[1].to_array(), axes[2].to_array()])
    }
}

/// One `SIZE` + `XYZI` pair.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoxModelData {
    /// Model size (Z is up).
    pub size: UVec3,
    /// Voxels as `[x, y, z, color_index]`.
    pub voxels: Vec<[u8; 4]>,
}

/// One keyframe of a transform node.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoxTransformFrame {
    /// Frame index (`_f`, 0 when absent).
    pub frame: u32,
    /// Rotation (`_r`).
    pub rotation: VoxRotation,
    /// Translation of the model center (`_t`).
    pub translation: IVec3,
}

/// `nTRN` node.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoxTransform {
    /// Node attributes (`_name`, `_hidden` …).
    pub attributes: VoxDict,
    /// Child node id.
    pub child: i32,
    /// Layer id (`-1` = none).
    pub layer: i32,
    /// Keyframes (at least one in valid files).
    pub frames: Vec<VoxTransformFrame>,
}

/// `nGRP` node.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoxGroup {
    /// Node attributes.
    pub attributes: VoxDict,
    /// Child node ids.
    pub children: Vec<i32>,
}

/// A model reference of a shape node.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VoxShapeModel {
    /// Index into [`VoxFile::models`].
    pub model: i32,
    /// Keyframe (`_f`) from which this model is shown.
    pub frame: u32,
}

/// `nSHP` node.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoxShape {
    /// Node attributes.
    pub attributes: VoxDict,
    /// Models (several = animation keyframes).
    pub models: Vec<VoxShapeModel>,
}

/// A scene graph node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoxNode {
    /// `nTRN`.
    Transform(VoxTransform),
    /// `nGRP`.
    Group(VoxGroup),
    /// `nSHP`.
    Shape(VoxShape),
}

/// `LAYR` chunk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoxLayer {
    /// Layer id.
    pub id: i32,
    /// Attributes (`_name`, `_hidden`, `_color` …).
    pub attributes: VoxDict,
}

impl VoxLayer {
    /// `_hidden == "1"`.
    pub fn hidden(&self) -> bool {
        is_hidden(&self.attributes)
    }
}

/// `MATL` chunk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoxMaterial {
    /// Material id (= palette index).
    pub id: i32,
    /// Properties (`_type`, `_rough`, `_metal`, `_ior` …).
    pub properties: VoxDict,
}

/// `rCAM` chunk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoxCamera {
    /// Camera id.
    pub id: i32,
    /// Attributes (`_mode`, `_focus`, `_angle`, `_radius`, `_frustum`, `_fov`).
    pub attributes: VoxDict,
}

/// A whole `.vox` file, chunk by chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoxFile {
    /// File version (150 or 200).
    pub version: u32,
    /// Models in file order.
    pub models: Vec<VoxModelData>,
    /// Palette in **palette index order** (entry 0 = empty), already shifted
    /// from the `RGBA` chunk. `None` = MagicaVoxel default palette.
    pub palette: Option<Vec<Rgba>>,
    /// Materials.
    pub materials: Vec<VoxMaterial>,
    /// Scene graph nodes by id (root = 0).
    pub nodes: BTreeMap<i32, VoxNode>,
    /// Layers.
    pub layers: Vec<VoxLayer>,
    /// Render settings (`rOBJ`).
    pub render_objects: Vec<VoxDict>,
    /// Cameras (`rCAM`).
    pub cameras: Vec<VoxCamera>,
    /// Palette color names (`NOTE`).
    pub color_names: Vec<String>,
    /// Palette display order (`IMAP`), 256 entries.
    pub index_map: Option<Vec<u8>>,
}

impl Default for VoxFile {
    fn default() -> Self {
        Self {
            version: 200,
            models: Vec::new(),
            palette: None,
            materials: Vec::new(),
            nodes: BTreeMap::new(),
            layers: Vec::new(),
            render_objects: Vec::new(),
            cameras: Vec::new(),
            color_names: Vec::new(),
            index_map: None,
        }
    }
}

pub(crate) fn is_hidden(d: &VoxDict) -> bool {
    matches!(
        dict_get(d, "_hidden").map(str::trim),
        Some("1") | Some("true")
    )
}

// --------------------------------------------------------------------- parse

fn read_dict(r: &mut Reader<'_>) -> IoResult<VoxDict> {
    let n = r.len_i32()?;
    let mut d = Vec::new();
    for _ in 0..n {
        let k = r.string()?;
        let v = r.string()?;
        d.push((k, v));
    }
    Ok(d)
}

fn parse_translation(s: &str) -> IoResult<IVec3> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 3 {
        return Err(IoError::invalid(FMT, format!("bad translation {s:?}")));
    }
    let mut v = [0i32; 3];
    for (i, p) in parts.iter().enumerate() {
        v[i] = p
            .parse::<i32>()
            .map_err(|_| IoError::invalid(FMT, format!("bad translation {s:?}")))?;
    }
    Ok(IVec3::from_array(v))
}

fn parse_frame_index(d: &VoxDict) -> u32 {
    dict_get(d, "_f")
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

fn parse_frame(d: &VoxDict) -> IoResult<VoxTransformFrame> {
    let rotation = match dict_get(d, "_r") {
        Some(s) => {
            let b: u8 = s
                .trim()
                .parse()
                .map_err(|_| IoError::invalid(FMT, format!("bad rotation {s:?}")))?;
            let r = VoxRotation(b);
            if r.rows().is_none() {
                return Err(IoError::invalid(FMT, format!("invalid rotation byte {b}")));
            }
            r
        }
        None => VoxRotation::IDENTITY,
    };
    let translation = match dict_get(d, "_t") {
        Some(s) => parse_translation(s)?,
        None => IVec3::ZERO,
    };
    Ok(VoxTransformFrame {
        frame: parse_frame_index(d),
        rotation,
        translation,
    })
}

/// Parses a `.vox` file into its raw chunk structure.
///
/// Unknown chunks are skipped. Malformed input yields an error, never a panic.
pub fn parse(bytes: &[u8]) -> IoResult<VoxFile> {
    let mut r = Reader::new(bytes, FMT);
    if r.array::<4>()? != *b"VOX " {
        return Err(IoError::invalid(FMT, "missing 'VOX ' magic"));
    }
    let version = r.u32()?;
    if r.array::<4>()? != *b"MAIN" {
        return Err(IoError::invalid(FMT, "missing MAIN chunk"));
    }
    let n = r.len_i32()?;
    let m = r.len_i32()?;
    r.bytes(n)?;
    let children = r.bytes(m)?;

    let mut file = VoxFile {
        version,
        ..VoxFile::default()
    };
    let mut pending_size: Option<UVec3> = None;
    let mut c = Reader::new(children, FMT);
    while !c.is_empty() {
        let id = c.array::<4>()?;
        let n = c.len_i32()?;
        let m = c.len_i32()?;
        let content = c.bytes(n)?;
        c.bytes(m)?; // nested children are not used by any known chunk
        let mut r = Reader::new(content, FMT);
        match &id {
            b"PACK" => {
                r.i32()?;
            }
            b"SIZE" => {
                let x = r.i32()?;
                let y = r.i32()?;
                let z = r.i32()?;
                let ok = |v: i32| (1..=65536).contains(&v);
                if !(ok(x) && ok(y) && ok(z)) {
                    return Err(IoError::invalid(
                        FMT,
                        format!("invalid model size {x}x{y}x{z}"),
                    ));
                }
                pending_size = Some(UVec3::new(x as u32, y as u32, z as u32));
            }
            b"XYZI" => {
                let size = pending_size
                    .take()
                    .ok_or_else(|| IoError::invalid(FMT, "XYZI chunk without SIZE"))?;
                let count = r.len_i32()?;
                let need = count
                    .checked_mul(4)
                    .ok_or_else(|| IoError::invalid(FMT, "voxel count overflow"))?;
                let raw = r.bytes(need)?;
                let voxels = (0..count)
                    .map(|i| [raw[i * 4], raw[i * 4 + 1], raw[i * 4 + 2], raw[i * 4 + 3]])
                    .collect();
                file.models.push(VoxModelData { size, voxels });
            }
            b"RGBA" => {
                let raw = r.bytes(256 * 4)?;
                let mut pal = vec![Rgba::rgba(0, 0, 0, 0); 256];
                for i in 0..255 {
                    let c = &raw[i * 4..i * 4 + 4];
                    pal[i + 1] = Rgba::rgba(c[0], c[1], c[2], c[3]);
                }
                file.palette = Some(pal);
            }
            b"MATL" => {
                let id = r.i32()?;
                let properties = read_dict(&mut r)?;
                file.materials.push(VoxMaterial { id, properties });
            }
            b"MATT" => {
                // Legacy (0.98) material chunk: superseded by MATL, skipped.
                log::debug!("vox: skipping legacy MATT chunk");
            }
            b"nTRN" => {
                let id = r.i32()?;
                let attributes = read_dict(&mut r)?;
                let child = r.i32()?;
                let _reserved = r.i32()?;
                let layer = r.i32()?;
                let nframes = r.len_i32()?;
                let mut frames = Vec::new();
                for _ in 0..nframes {
                    let d = read_dict(&mut r)?;
                    frames.push(parse_frame(&d)?);
                }
                file.nodes.insert(
                    id,
                    VoxNode::Transform(VoxTransform {
                        attributes,
                        child,
                        layer,
                        frames,
                    }),
                );
            }
            b"nGRP" => {
                let id = r.i32()?;
                let attributes = read_dict(&mut r)?;
                let n = r.len_i32()?;
                let mut children = Vec::new();
                for _ in 0..n {
                    children.push(r.i32()?);
                }
                file.nodes.insert(
                    id,
                    VoxNode::Group(VoxGroup {
                        attributes,
                        children,
                    }),
                );
            }
            b"nSHP" => {
                let id = r.i32()?;
                let attributes = read_dict(&mut r)?;
                let n = r.len_i32()?;
                let mut models = Vec::new();
                for _ in 0..n {
                    let model = r.i32()?;
                    let d = read_dict(&mut r)?;
                    models.push(VoxShapeModel {
                        model,
                        frame: parse_frame_index(&d),
                    });
                }
                file.nodes
                    .insert(id, VoxNode::Shape(VoxShape { attributes, models }));
            }
            b"LAYR" => {
                let id = r.i32()?;
                let attributes = read_dict(&mut r)?;
                // Trailing reserved id is optional in some writers.
                if r.remaining() >= 4 {
                    r.i32()?;
                }
                file.layers.push(VoxLayer { id, attributes });
            }
            b"rOBJ" => file.render_objects.push(read_dict(&mut r)?),
            b"rCAM" => {
                let id = r.i32()?;
                let attributes = read_dict(&mut r)?;
                file.cameras.push(VoxCamera { id, attributes });
            }
            b"NOTE" => {
                let n = r.len_i32()?;
                for _ in 0..n {
                    file.color_names.push(r.string()?);
                }
            }
            b"IMAP" => {
                let raw = r.bytes(256)?;
                file.index_map = Some(raw.to_vec());
            }
            other => {
                log::debug!(
                    "vox: skipping unknown chunk {:?}",
                    String::from_utf8_lossy(other)
                );
            }
        }
    }
    Ok(file)
}

// --------------------------------------------------------------------- write

fn put_dict(buf: &mut Vec<u8>, d: &VoxDict) {
    buf.put_i32(d.len() as i32);
    for (k, v) in d {
        buf.put_str(k);
        buf.put_str(v);
    }
}

fn put_chunk(out: &mut Vec<u8>, id: &[u8; 4], content: &[u8]) {
    out.extend_from_slice(id);
    out.put_i32(content.len() as i32);
    out.put_i32(0);
    out.extend_from_slice(content);
}

fn frame_dict(f: &VoxTransformFrame, write_index: bool) -> VoxDict {
    let mut d = VoxDict::new();
    if f.rotation != VoxRotation::IDENTITY {
        d.push(("_r".into(), f.rotation.0.to_string()));
    }
    if f.translation != IVec3::ZERO {
        let t = f.translation;
        d.push(("_t".into(), format!("{} {} {}", t.x, t.y, t.z)));
    }
    if write_index {
        d.push(("_f".into(), f.frame.to_string()));
    }
    d
}

/// Serializes a [`VoxFile`] (inverse of [`parse`]).
///
/// # Errors
/// [`IoError::Invalid`] if a model exceeds [`VOX_MAX_MODEL_SIZE`] on any axis.
pub fn write(file: &VoxFile) -> IoResult<Vec<u8>> {
    let mut body = Vec::new();
    for m in &file.models {
        if m.size.min_element() == 0 || m.size.max_element() > VOX_MAX_MODEL_SIZE {
            return Err(IoError::invalid(
                FMT,
                format!("model size {} exceeds the 1..=256 range", m.size),
            ));
        }
        let mut c = Vec::with_capacity(12);
        c.put_i32(m.size.x as i32);
        c.put_i32(m.size.y as i32);
        c.put_i32(m.size.z as i32);
        put_chunk(&mut body, b"SIZE", &c);
        let mut c = Vec::with_capacity(4 + m.voxels.len() * 4);
        c.put_i32(m.voxels.len() as i32);
        for v in &m.voxels {
            c.extend_from_slice(v);
        }
        put_chunk(&mut body, b"XYZI", &c);
    }
    for (id, node) in &file.nodes {
        let mut c = Vec::new();
        c.put_i32(*id);
        match node {
            VoxNode::Transform(t) => {
                put_dict(&mut c, &t.attributes);
                c.put_i32(t.child);
                c.put_i32(-1);
                c.put_i32(t.layer);
                c.put_i32(t.frames.len() as i32);
                let idx = t.frames.len() > 1;
                for f in &t.frames {
                    put_dict(&mut c, &frame_dict(f, idx || f.frame != 0));
                }
                put_chunk(&mut body, b"nTRN", &c);
            }
            VoxNode::Group(g) => {
                put_dict(&mut c, &g.attributes);
                c.put_i32(g.children.len() as i32);
                for ch in &g.children {
                    c.put_i32(*ch);
                }
                put_chunk(&mut body, b"nGRP", &c);
            }
            VoxNode::Shape(s) => {
                put_dict(&mut c, &s.attributes);
                c.put_i32(s.models.len() as i32);
                let idx = s.models.len() > 1;
                for m in &s.models {
                    c.put_i32(m.model);
                    let mut d = VoxDict::new();
                    if idx || m.frame != 0 {
                        d.push(("_f".into(), m.frame.to_string()));
                    }
                    put_dict(&mut c, &d);
                }
                put_chunk(&mut body, b"nSHP", &c);
            }
        }
    }
    for l in &file.layers {
        let mut c = Vec::new();
        c.put_i32(l.id);
        put_dict(&mut c, &l.attributes);
        c.put_i32(-1);
        put_chunk(&mut body, b"LAYR", &c);
    }
    if let Some(pal) = &file.palette {
        let mut c = Vec::with_capacity(1024);
        for i in 0..256 {
            // rgba[i] holds palette index i + 1; the last slot is unused.
            let col = pal.get((i + 1) % 256).copied().unwrap_or_default();
            c.extend_from_slice(&col.to_array());
        }
        put_chunk(&mut body, b"RGBA", &c);
    }
    for m in &file.materials {
        let mut c = Vec::new();
        c.put_i32(m.id);
        put_dict(&mut c, &m.properties);
        put_chunk(&mut body, b"MATL", &c);
    }
    for d in &file.render_objects {
        let mut c = Vec::new();
        put_dict(&mut c, d);
        put_chunk(&mut body, b"rOBJ", &c);
    }
    for cam in &file.cameras {
        let mut c = Vec::new();
        c.put_i32(cam.id);
        put_dict(&mut c, &cam.attributes);
        put_chunk(&mut body, b"rCAM", &c);
    }
    if !file.color_names.is_empty() {
        let mut c = Vec::new();
        c.put_i32(file.color_names.len() as i32);
        for n in &file.color_names {
            c.put_str(n);
        }
        put_chunk(&mut body, b"NOTE", &c);
    }
    if let Some(map) = &file.index_map {
        let mut c = map.clone();
        c.resize(256, 0);
        put_chunk(&mut body, b"IMAP", &c);
    }

    let mut out = Vec::with_capacity(body.len() + 20);
    out.extend_from_slice(b"VOX ");
    out.put_u32(file.version);
    out.extend_from_slice(b"MAIN");
    out.put_i32(0);
    out.put_i32(body.len() as i32);
    out.extend_from_slice(&body);
    Ok(out)
}

// ----------------------------------------------------------------- strategy

/// Builds a [`Document`] from `.vox` bytes (same as [`crate::import`] with [`crate::FormatId::Vox`]).
pub fn import_vox(bytes: &[u8], opts: &ImportOptions) -> IoResult<Document> {
    let file = parse(bytes)?;
    import::to_document(&file, opts)
}

/// Converts a document into the raw `.vox` structure (tiles, scene graph,
/// palette, materials, optional baked animation).
pub fn document_to_vox(doc: &Document, opts: &ExportOptions) -> IoResult<VoxFile> {
    export::from_document(doc, opts)
}

/// Strategy object registered for [`crate::FormatId::Vox`].
pub(crate) struct VoxFormat;

impl Importer for VoxFormat {
    fn import(&self, bytes: &[u8], opts: &ImportOptions) -> IoResult<Document> {
        import_vox(bytes, opts)
    }
}

impl Exporter for VoxFormat {
    fn export(&self, doc: &Document, opts: &ExportOptions) -> IoResult<Vec<ExportFile>> {
        let file = export::from_document(doc, opts)?;
        let bytes = write(&file)?;
        Ok(vec![ExportFile::new(
            format!("{}.vox", opts.file_stem()),
            bytes,
            "application/x-magicavoxel",
        )])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_roundtrip_all_valid_bytes() {
        let mut valid = 0;
        for b in 0..128u8 {
            let r = VoxRotation(b);
            if let Some(rows) = r.rows() {
                valid += 1;
                assert_eq!(VoxRotation::from_rows(rows), Some(r));
            }
        }
        // 6 permutations × 8 sign combinations.
        assert_eq!(valid, 48);
        assert_eq!(
            VoxRotation::IDENTITY.apply(IVec3::new(1, 2, 3)),
            IVec3::new(1, 2, 3)
        );
    }
}
