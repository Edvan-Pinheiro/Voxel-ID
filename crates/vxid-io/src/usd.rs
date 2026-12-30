//! OpenUSD ASCII (`.usda`) export.
//!
//! * stage metadata: `upAxis = "Z"`, `metersPerUnit` (= voxel size),
//!   `timeCodesPerSecond` / `framesPerSecond` (= clip fps), `startTimeCode` /
//!   `endTimeCode` (clip range);
//! * one `Xform` per bone, nested like the rig, pivot-based (rest
//!   `xformOp:translate` = pivot − parent pivot), each holding a `Mesh` prim
//!   whose points are relative to the pivot;
//! * quad faces, uniform normals, `primvars:displayColor` with `uniform`
//!   interpolation (or `vertex` when AO is baked);
//! * the chosen clip as `timeSamples` on `xformOp:translate`,
//!   `xformOp:orient` (`quatf`, real part first) and `xformOp:scale`.
//!
//! Points stay in voxel units; the stage's `metersPerUnit` carries the scale.

use crate::anim_util::{clip_fps, select_single_clip};
use crate::error::IoResult;
use crate::options::ExportOptions;
use crate::registry::{ExportFile, Exporter};
use crate::scene::{sample_clip, SampledClip, Scene};
use glam::{IVec3, Quat, Vec3};
use rustc_hash::{FxHashMap, FxHashSet};
use std::fmt::Write;
use vxid_core::palette::Rgba;
use vxid_doc::Document;
use vxid_mesh::TriMesh;

/// Makes a valid, sibling-unique USD prim identifier.
fn prim_name(raw: &str, used: &mut FxHashSet<String>) -> String {
    let mut s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert(0, '_');
    }
    let mut name = s.clone();
    let mut i = 1;
    while used.contains(&name) {
        name = format!("{s}_{i}");
        i += 1;
    }
    used.insert(name.clone());
    name
}

fn f(v: f32) -> String {
    if v == 0.0 {
        "0".into() // avoids "-0"
    } else {
        format!("{v}")
    }
}

fn v3(v: Vec3) -> String {
    format!("({}, {}, {})", f(v.x), f(v.y), f(v.z))
}

fn quat(q: Quat) -> String {
    format!("({}, {}, {}, {})", f(q.w), f(q.x), f(q.y), f(q.z))
}

fn join<T>(items: impl IntoIterator<Item = T>, fmt: impl Fn(T) -> String) -> String {
    let v: Vec<String> = items.into_iter().map(fmt).collect();
    v.join(", ")
}

struct Writer<'a> {
    out: String,
    doc: &'a Document,
    opts: &'a ExportOptions,
    scene: &'a Scene,
    clip: Option<&'a SampledClip>,
    tracks: FxHashMap<usize, usize>,
}

impl Writer<'_> {
    fn line(&mut self, depth: usize, s: &str) {
        for _ in 0..depth {
            self.out.push_str("    ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn node(&mut self, index: usize, depth: usize, used: &mut FxHashSet<String>) {
        let scene = self.scene;
        let node = &scene.nodes[index];
        let name = prim_name(&node.name, used);
        if index == 0 {
            self.line(depth, &format!("def Xform \"{name}\" ("));
            self.line(depth + 1, "kind = \"component\"");
            self.line(depth, ")");
        } else {
            self.line(depth, &format!("def Xform \"{name}\""));
        }
        self.line(depth, "{");
        let d = depth + 1;
        if index != 0 {
            self.xform_ops(index, d);
        }
        let mut child_names = FxHashSet::default();
        if let Some(mesh) = &node.mesh {
            let mesh_name = prim_name(if index == 0 { "Body" } else { "Mesh" }, &mut child_names);
            self.mesh(mesh, &mesh_name, d);
        }
        for &c in &node.children {
            self.node(c, d, &mut child_names);
        }
        self.line(depth, "}");
    }

    fn xform_ops(&mut self, index: usize, d: usize) {
        let rest = self.scene.nodes[index].rest_translation;
        self.line(d, &format!("float3 xformOp:translate = {}", v3(rest)));
        self.line(d, "quatf xformOp:orient = (1, 0, 0, 0)");
        self.line(d, "float3 xformOp:scale = (1, 1, 1)");
        if let (Some(clip), Some(&ti)) = (self.clip, self.tracks.get(&index)) {
            let track = &clip.tracks[ti];
            let mut t = String::new();
            let mut r = String::new();
            let mut s = String::new();
            for (k, frame) in clip.frames.iter().enumerate() {
                let _ = write!(t, "{frame}: {}, ", v3(track.translations[k]));
                let _ = write!(r, "{frame}: {}, ", quat(track.rotations[k]));
                let _ = write!(s, "{frame}: {}, ", v3(track.scales[k]));
            }
            self.line(
                d,
                &format!("float3 xformOp:translate.timeSamples = {{ {t}}}"),
            );
            self.line(d, &format!("quatf xformOp:orient.timeSamples = {{ {r}}}"));
            self.line(d, &format!("float3 xformOp:scale.timeSamples = {{ {s}}}"));
        }
        self.line(
            d,
            "uniform token[] xformOpOrder = [\"xformOp:translate\", \"xformOp:orient\", \"xformOp:scale\"]",
        );
    }

    fn mesh(&mut self, mesh: &TriMesh, name: &str, depth: usize) {
        let quads = mesh.positions.len() / 4;
        let bake = self.opts.bake_ao;
        // Points: shared between faces unless per-vertex (AO) colors are needed.
        let mut points: Vec<Vec3> = Vec::new();
        let mut indices: Vec<u32> = Vec::with_capacity(quads * 4);
        if bake {
            points.extend_from_slice(&mesh.positions);
            indices.extend(0..mesh.positions.len() as u32);
        } else {
            let mut map: FxHashMap<IVec3, u32> = FxHashMap::default();
            for p in &mesh.positions {
                // Positions are on the voxel grid (offset by the pivot); key on a fine grid.
                let key = (*p * 1024.0).round().as_ivec3();
                let i = *map.entry(key).or_insert_with(|| {
                    points.push(*p);
                    (points.len() - 1) as u32
                });
                indices.push(i);
            }
        }
        let (lo, hi) = mesh.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
        let normals: Vec<Vec3> = (0..quads).map(|q| mesh.normals[q * 4]).collect();
        let lin = |c: [u8; 4]| {
            let l = Rgba::rgba(c[0], c[1], c[2], c[3]).to_linear();
            Vec3::new(l[0], l[1], l[2])
        };
        let colors: Vec<Vec3> = if bake {
            mesh.vertex_colors(&self.doc.palette, 1.0)
                .into_iter()
                .map(lin)
                .collect()
        } else {
            (0..quads)
                .map(|q| lin(self.doc.palette.color(mesh.color_indices[q * 4]).to_array()))
                .collect()
        };
        let d = depth + 1;
        self.line(depth, &format!("def Mesh \"{name}\""));
        self.line(depth, "{");
        self.line(d, &format!("float3[] extent = [{}, {}]", v3(lo), v3(hi)));
        self.line(
            d,
            &format!(
                "int[] faceVertexCounts = [{}]",
                join(0..quads, |_| "4".to_string())
            ),
        );
        self.line(
            d,
            &format!(
                "int[] faceVertexIndices = [{}]",
                join(&indices, |i| i.to_string())
            ),
        );
        self.line(
            d,
            &format!("point3f[] points = [{}]", join(&points, |p| v3(*p))),
        );
        self.line(
            d,
            &format!("normal3f[] normals = [{}] (", join(&normals, |n| v3(*n))),
        );
        self.line(d + 1, "interpolation = \"uniform\"");
        self.line(d, ")");
        self.line(
            d,
            &format!(
                "color3f[] primvars:displayColor = [{}] (",
                join(&colors, |c| v3(*c))
            ),
        );
        self.line(
            d + 1,
            if bake {
                "interpolation = \"vertex\""
            } else {
                "interpolation = \"uniform\""
            },
        );
        self.line(d, ")");
        self.line(d, "uniform token orientation = \"rightHanded\"");
        self.line(d, "uniform token subdivisionScheme = \"none\"");
        self.line(d, "uniform bool doubleSided = 0");
        self.line(depth, "}");
    }
}

/// Serializes the document as an OpenUSD ASCII layer.
pub fn export_usda(doc: &Document, opts: &ExportOptions) -> IoResult<String> {
    let scene = Scene::build(doc, opts);
    let clip = select_single_clip(doc, opts.animation)?;
    let sampled = match clip {
        Some(c) => Some(sample_clip(&scene, c)?),
        None => None,
    };
    let fps = clip.map_or(24.0, clip_fps);
    let mut used = FxHashSet::default();
    let root_name = prim_name(&scene.nodes[0].name, &mut used.clone());

    let mut w = Writer {
        out: String::new(),
        doc,
        opts,
        scene: &scene,
        clip: sampled.as_ref(),
        tracks: sampled
            .as_ref()
            .map(|s| {
                s.tracks
                    .iter()
                    .enumerate()
                    .map(|(i, t)| (t.node, i))
                    .collect()
            })
            .unwrap_or_default(),
    };
    w.line(0, "#usda 1.0");
    w.line(0, "(");
    w.line(1, &format!("defaultPrim = \"{root_name}\""));
    w.line(1, "doc = \"Exported by Voxel-ID\"");
    w.line(1, &format!("metersPerUnit = {}", f(opts.safe_voxel_size())));
    w.line(1, "upAxis = \"Z\"");
    w.line(1, &format!("timeCodesPerSecond = {}", f(fps)));
    w.line(1, &format!("framesPerSecond = {}", f(fps)));
    if let Some(c) = clip {
        w.line(1, &format!("startTimeCode = {}", c.start));
        w.line(1, &format!("endTimeCode = {}", c.end.max(c.start)));
    }
    w.line(0, ")");
    w.line(0, "");
    w.node(0, 0, &mut used);
    Ok(w.out)
}

/// Strategy object registered for [`crate::FormatId::Usda`].
pub(crate) struct UsdaFormat;

impl Exporter for UsdaFormat {
    fn export(&self, doc: &Document, opts: &ExportOptions) -> IoResult<Vec<ExportFile>> {
        Ok(vec![ExportFile::new(
            format!("{}.usda", opts.file_stem()),
            export_usda(doc, opts)?.into_bytes(),
            "model/vnd.usda",
        )])
    }
}
