//! glTF 2.0 export (`.glb` binary and `.gltf` with an embedded base64 buffer).
//!
//! * one mesh per part (static body + every part bone, empty ones skipped);
//! * node hierarchy following the rig with pivot-based transforms (helpers
//!   become empty nodes);
//! * one animation per clip, named after it, sampled per frame with `LINEAR`
//!   interpolation (translation / rotation / scale of each animated bone),
//!   `extras.group` holding the clip's group name;
//! * colors as linear `COLOR_0` (optionally AO-darkened) or an embedded 256×1
//!   palette texture with `TEXCOORD_0` and a `NEAREST` sampler.
//!
//! Written by hand with `serde_json` — no glTF crate needed.

use crate::anim_util::select_clips;
use crate::bin::pad4;
use crate::error::IoResult;
use crate::options::{ExportOptions, MaterialMode};
use crate::png::palette_to_png;
use crate::registry::{ExportFile, Exporter};
use crate::scene::{sample_clip, Scene, Space};
use base64::Engine;
use glam::{Vec2, Vec3};
use serde_json::{json, Map, Value};
use vxid_core::palette::Rgba;
use vxid_doc::Document;
use vxid_mesh::TriMesh;

const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;
const FLOAT: u32 = 5126;
const UNSIGNED_INT: u32 = 5125;
const NEAREST: u32 = 9728;
const CLAMP_TO_EDGE: u32 = 33071;

/// GLB magic `glTF`.
pub const GLB_MAGIC: u32 = 0x4654_6C67;
/// GLB JSON chunk type.
pub const GLB_CHUNK_JSON: u32 = 0x4E4F_534A;
/// GLB BIN chunk type.
pub const GLB_CHUNK_BIN: u32 = 0x004E_4942;

/// Accumulates the binary buffer, buffer views and accessors.
#[derive(Default)]
struct Builder {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Builder {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        pad4(&mut self.bin, 0);
        let mut v = Map::new();
        v.insert("buffer".into(), json!(0));
        v.insert("byteOffset".into(), json!(self.bin.len()));
        v.insert("byteLength".into(), json!(bytes.len()));
        if let Some(t) = target {
            v.insert("target".into(), json!(t));
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(Value::Object(v));
        self.views.len() - 1
    }

    fn accessor(
        &mut self,
        view: usize,
        component: u32,
        count: usize,
        ty: &str,
        minmax: Option<(Vec<f32>, Vec<f32>)>,
    ) -> usize {
        let mut a = Map::new();
        a.insert("bufferView".into(), json!(view));
        a.insert("componentType".into(), json!(component));
        a.insert("count".into(), json!(count));
        a.insert("type".into(), json!(ty));
        if let Some((min, max)) = minmax {
            a.insert("min".into(), json!(min));
            a.insert("max".into(), json!(max));
        }
        self.accessors.push(Value::Object(a));
        self.accessors.len() - 1
    }

    fn floats(
        &mut self,
        data: &[f32],
        comps: usize,
        ty: &str,
        target: Option<u32>,
        minmax: bool,
    ) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|f| f.to_le_bytes()).collect();
        let mm = minmax.then(|| {
            let mut min = vec![f32::INFINITY; comps];
            let mut max = vec![f32::NEG_INFINITY; comps];
            for chunk in data.chunks_exact(comps) {
                for (k, v) in chunk.iter().enumerate() {
                    min[k] = min[k].min(*v);
                    max[k] = max[k].max(*v);
                }
            }
            (min, max)
        });
        let view = self.view(&bytes, target);
        self.accessor(view, FLOAT, data.len() / comps, ty, mm)
    }

    fn vec3s(&mut self, data: &[Vec3], target: Option<u32>, minmax: bool) -> usize {
        let flat: Vec<f32> = data.iter().flat_map(|v| v.to_array()).collect();
        self.floats(&flat, 3, "VEC3", target, minmax)
    }

    fn indices(&mut self, data: &[u32]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(ELEMENT_ARRAY_BUFFER));
        self.accessor(view, UNSIGNED_INT, data.len(), "SCALAR", None)
    }
}

/// Builds the glTF JSON document and its binary buffer.
fn build(doc: &Document, opts: &ExportOptions) -> IoResult<(Value, Vec<u8>)> {
    let scene = Scene::build(doc, opts);
    let space = Space::new(opts.safe_voxel_size(), opts.y_up);
    let mut b = Builder::default();

    // Material.
    let mut root = Map::new();
    let texture = opts.materials == MaterialMode::PaletteTexture;
    if texture {
        let png = palette_to_png(&doc.palette)?;
        let view = b.view(&png, None);
        root.insert(
            "images".into(),
            json!([{ "bufferView": view, "mimeType": "image/png", "name": "palette" }]),
        );
        root.insert(
            "samplers".into(),
            json!([{ "magFilter": NEAREST, "minFilter": NEAREST, "wrapS": CLAMP_TO_EDGE, "wrapT": CLAMP_TO_EDGE }]),
        );
        root.insert("textures".into(), json!([{ "sampler": 0, "source": 0 }]));
        root.insert(
            "materials".into(),
            json!([{
                "name": "palette",
                "pbrMetallicRoughness": {
                    "baseColorTexture": { "index": 0 },
                    "metallicFactor": 0.0,
                    "roughnessFactor": 1.0
                }
            }]),
        );
    } else {
        root.insert(
            "materials".into(),
            json!([{
                "name": "vertex_colors",
                "pbrMetallicRoughness": {
                    "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                    "metallicFactor": 0.0,
                    "roughnessFactor": 1.0
                }
            }]),
        );
    }

    // Meshes & nodes.
    let mut meshes = Vec::new();
    let mut nodes = Vec::new();
    for node in &scene.nodes {
        let mut n = Map::new();
        n.insert("name".into(), json!(node.name));
        if node.parent.is_some() {
            n.insert(
                "translation".into(),
                json!(space.point(node.rest_translation).to_array()),
            );
        }
        if !node.children.is_empty() {
            n.insert("children".into(), json!(node.children));
        }
        if let Some(mesh) = &node.mesh {
            let prim = primitive(&mut b, mesh, doc, opts, space, texture);
            meshes.push(json!({ "name": node.name, "primitives": [prim] }));
            n.insert("mesh".into(), json!(meshes.len() - 1));
        }
        if let Some(bone) = node.bone {
            n.insert("extras".into(), json!({ "bone": bone.0 }));
        }
        nodes.push(Value::Object(n));
    }

    // Animations.
    let mut animations = Vec::new();
    for clip in select_clips(doc, opts.animation)? {
        let sampled = sample_clip(&scene, clip)?;
        if sampled.tracks.is_empty() {
            continue;
        }
        let max_t = sampled.times.last().copied().unwrap_or(0.0);
        let bytes: Vec<f32> = sampled.times.clone();
        let input = {
            let raw: Vec<u8> = bytes.iter().flat_map(|f| f.to_le_bytes()).collect();
            let view = b.view(&raw, None);
            b.accessor(
                view,
                FLOAT,
                bytes.len(),
                "SCALAR",
                Some((vec![0.0], vec![max_t])),
            )
        };
        let mut channels = Vec::new();
        let mut samplers = Vec::new();
        for track in &sampled.tracks {
            let t: Vec<Vec3> = track.translations.iter().map(|v| space.point(*v)).collect();
            let r: Vec<f32> = track
                .rotations
                .iter()
                .flat_map(|q| space.quat(*q).to_array())
                .collect();
            let s: Vec<Vec3> = track.scales.iter().map(|v| space.scale3(*v)).collect();
            let outputs = [
                ("translation", b.vec3s(&t, None, false)),
                ("rotation", b.floats(&r, 4, "VEC4", None, false)),
                ("scale", b.vec3s(&s, None, false)),
            ];
            for (path, output) in outputs {
                samplers
                    .push(json!({ "input": input, "output": output, "interpolation": "LINEAR" }));
                channels.push(json!({ "sampler": samplers.len() - 1, "target": { "node": track.node, "path": path } }));
            }
        }
        let mut extras = Map::new();
        if let Some(g) = clip.group.and_then(|g| doc.library.group(g)) {
            extras.insert("group".into(), json!(g.name));
        }
        extras.insert("fps".into(), json!(crate::anim_util::clip_fps(clip)));
        extras.insert("start".into(), json!(clip.start));
        extras.insert("end".into(), json!(clip.end));
        extras.insert("looping".into(), json!(clip.looping));
        animations.push(json!({
            "name": clip.name,
            "channels": channels,
            "samplers": samplers,
            "extras": Value::Object(extras),
        }));
    }

    root.insert(
        "asset".into(),
        json!({ "version": "2.0", "generator": concat!("Voxel-ID vxid-io ", env!("CARGO_PKG_VERSION")) }),
    );
    root.insert("scene".into(), json!(0));
    root.insert(
        "scenes".into(),
        json!([{ "name": doc.meta.name, "nodes": [0] }]),
    );
    root.insert("nodes".into(), Value::Array(nodes));
    if !meshes.is_empty() {
        root.insert("meshes".into(), Value::Array(meshes));
    }
    if !animations.is_empty() {
        root.insert("animations".into(), Value::Array(animations));
    }
    pad4(&mut b.bin, 0);
    if !b.views.is_empty() {
        root.insert("bufferViews".into(), Value::Array(b.views));
        root.insert("accessors".into(), Value::Array(b.accessors));
        root.insert("buffers".into(), json!([{ "byteLength": b.bin.len() }]));
    }
    Ok((Value::Object(root), b.bin))
}

fn primitive(
    b: &mut Builder,
    mesh: &TriMesh,
    doc: &Document,
    opts: &ExportOptions,
    space: Space,
    texture: bool,
) -> Value {
    let pos: Vec<Vec3> = mesh.positions.iter().map(|p| space.point(*p)).collect();
    let nrm: Vec<Vec3> = mesh.normals.iter().map(|n| space.dir(*n)).collect();
    let mut attrs = Map::new();
    attrs.insert(
        "POSITION".into(),
        json!(b.vec3s(&pos, Some(ARRAY_BUFFER), true)),
    );
    attrs.insert(
        "NORMAL".into(),
        json!(b.vec3s(&nrm, Some(ARRAY_BUFFER), false)),
    );
    if texture {
        let uv: Vec<f32> = mesh
            .palette_uvs()
            .iter()
            .flat_map(|v: &Vec2| v.to_array())
            .collect();
        attrs.insert(
            "TEXCOORD_0".into(),
            json!(b.floats(&uv, 2, "VEC2", Some(ARRAY_BUFFER), false)),
        );
    } else {
        let bake = if opts.bake_ao { 1.0 } else { 0.0 };
        let colors: Vec<f32> = mesh
            .vertex_colors(&doc.palette, bake)
            .into_iter()
            .flat_map(|c| Rgba::rgba(c[0], c[1], c[2], c[3]).to_linear())
            .collect();
        attrs.insert(
            "COLOR_0".into(),
            json!(b.floats(&colors, 4, "VEC4", Some(ARRAY_BUFFER), false)),
        );
    }
    let indices = b.indices(&mesh.indices);
    json!({ "attributes": Value::Object(attrs), "indices": indices, "material": 0, "mode": 4 })
}

/// Serializes the document as a binary glTF (`.glb`).
pub fn export_glb(doc: &Document, opts: &ExportOptions) -> IoResult<Vec<u8>> {
    let (json, bin) = build(doc, opts)?;
    let mut js =
        serde_json::to_vec(&json).map_err(|e| crate::IoError::Serialization(e.to_string()))?;
    pad4(&mut js, b' ');
    let mut out = Vec::with_capacity(12 + 8 + js.len() + 8 + bin.len());
    let total = 12 + 8 + js.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
    out.extend_from_slice(&GLB_MAGIC.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes());
    out.extend_from_slice(&GLB_CHUNK_JSON.to_le_bytes());
    out.extend_from_slice(&js);
    if !bin.is_empty() {
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(&GLB_CHUNK_BIN.to_le_bytes());
        out.extend_from_slice(&bin);
    }
    Ok(out)
}

/// Serializes the document as a JSON glTF (`.gltf`) with the buffer embedded
/// as a base64 data URI.
pub fn export_gltf(doc: &Document, opts: &ExportOptions) -> IoResult<Vec<u8>> {
    let (mut json, bin) = build(doc, opts)?;
    if !bin.is_empty() {
        let uri = format!(
            "data:application/octet-stream;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&bin)
        );
        json["buffers"] = json!([{ "byteLength": bin.len(), "uri": uri }]);
    }
    serde_json::to_vec_pretty(&json).map_err(|e| crate::IoError::Serialization(e.to_string()))
}

/// Strategy object registered for [`crate::FormatId::Glb`].
pub(crate) struct GlbFormat;
/// Strategy object registered for [`crate::FormatId::Gltf`].
pub(crate) struct GltfFormat;

impl Exporter for GlbFormat {
    fn export(&self, doc: &Document, opts: &ExportOptions) -> IoResult<Vec<ExportFile>> {
        Ok(vec![ExportFile::new(
            format!("{}.glb", opts.file_stem()),
            export_glb(doc, opts)?,
            "model/gltf-binary",
        )])
    }
}

impl Exporter for GltfFormat {
    fn export(&self, doc: &Document, opts: &ExportOptions) -> IoResult<Vec<ExportFile>> {
        Ok(vec![ExportFile::new(
            format!("{}.gltf", opts.file_stem()),
            export_gltf(doc, opts)?,
            "model/gltf+json",
        )])
    }
}
