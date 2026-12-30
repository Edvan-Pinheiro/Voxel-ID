//! Wavefront OBJ + MTL export (static).
//!
//! Produces three files: `<base>.obj`, `<base>.mtl` and `<base>_palette.png`
//! (the 256×1 palette texture referenced by `map_Kd`). Every vertex carries
//! a `vt` pointing at the center of its palette texel, so colors are exact.

use crate::error::IoResult;
use crate::options::ExportOptions;
use crate::png::palette_to_png;
use crate::registry::{ExportFile, Exporter};
use crate::scene::{mesh_options, pivot_offset, Space};
use glam::{IVec3, Vec3};
use rustc_hash::FxHashMap;
use std::fmt::Write;
use vxid_doc::Document;
use vxid_mesh::{mesh_model, PartFilter, TriMesh};

/// Static mesh of the whole model in output space (scaled, offset, axis converted).
pub(crate) fn static_mesh(doc: &Document, opts: &ExportOptions) -> (TriMesh, Space) {
    let mut mesh =
        TriMesh::from_quads(&mesh_model(&doc.model, PartFilter::All, mesh_options(opts)));
    mesh.translate(pivot_offset(&doc.model, opts.pivot));
    (mesh, Space::new(opts.safe_voxel_size(), opts.y_up))
}

fn fmt(v: f32) -> String {
    if v == 0.0 {
        "0".into()
    } else {
        format!("{v}")
    }
}

/// Builds the OBJ and MTL texts. `mtl_name` / `png_name` are the file names
/// referenced by `mtllib` / `map_Kd`.
pub fn export_obj_text(
    doc: &Document,
    opts: &ExportOptions,
    mtl_name: &str,
    png_name: &str,
) -> (String, String) {
    let (mesh, space) = static_mesh(doc, opts);
    let mut obj = String::new();
    let _ = writeln!(obj, "# Voxel-ID OBJ export");
    let _ = writeln!(obj, "# {} triangles", mesh.triangle_count());
    let _ = writeln!(obj, "mtllib {mtl_name}");
    let name: String = doc
        .meta
        .name
        .chars()
        .map(|c| if c.is_whitespace() { '_' } else { c })
        .collect();
    let _ = writeln!(obj, "o {}", if name.is_empty() { "model" } else { &name });

    // Shared positions (voxel grid keys), normals and palette UVs.
    let mut pos_index: FxHashMap<IVec3, usize> = FxHashMap::default();
    let mut vpos: Vec<usize> = Vec::with_capacity(mesh.positions.len());
    let mut positions: Vec<Vec3> = Vec::new();
    for p in &mesh.positions {
        let key = (*p * 1024.0).round().as_ivec3();
        let i = *pos_index.entry(key).or_insert_with(|| {
            positions.push(*p);
            positions.len()
        });
        vpos.push(i);
    }
    for p in &positions {
        let q = space.point(*p);
        let _ = writeln!(obj, "v {} {} {}", fmt(q.x), fmt(q.y), fmt(q.z));
    }
    let mut uv_index: FxHashMap<u8, usize> = FxHashMap::default();
    let mut vuv: Vec<usize> = Vec::with_capacity(mesh.positions.len());
    for &c in &mesh.color_indices {
        let next = uv_index.len() + 1;
        let i = *uv_index.entry(c).or_insert_with(|| {
            let _ = writeln!(obj, "vt {} 0.5", fmt((c as f32 + 0.5) / 256.0));
            next
        });
        vuv.push(i);
    }
    let mut n_index: FxHashMap<IVec3, usize> = FxHashMap::default();
    let mut vn: Vec<usize> = Vec::with_capacity(mesh.positions.len());
    for n in &mesh.normals {
        let next = n_index.len() + 1;
        let i = *n_index.entry(n.round().as_ivec3()).or_insert_with(|| {
            let d = space.dir(*n);
            let _ = writeln!(obj, "vn {} {} {}", fmt(d.x), fmt(d.y), fmt(d.z));
            next
        });
        vn.push(i);
    }
    let _ = writeln!(obj, "usemtl palette");
    let _ = writeln!(obj, "s off");
    for t in 0..mesh.indices.len() / 3 {
        let tri = &mesh.indices[t * 3..t * 3 + 3];
        let c = |k: usize| {
            let i = tri[k] as usize;
            format!("{}/{}/{}", vpos[i], vuv[i], vn[i])
        };
        let _ = writeln!(obj, "f {} {} {}", c(0), c(1), c(2));
    }

    let mtl = format!(
        "# Voxel-ID MTL export\nnewmtl palette\nKa 0 0 0\nKd 1 1 1\nKs 0 0 0\nNs 0\nd 1\nillum 1\nmap_Kd {png_name}\n"
    );
    (obj, mtl)
}

/// Strategy object registered for [`crate::FormatId::Obj`].
pub(crate) struct ObjFormat;

impl Exporter for ObjFormat {
    fn export(&self, doc: &Document, opts: &ExportOptions) -> IoResult<Vec<ExportFile>> {
        let stem = opts.file_stem();
        let mtl_name = format!("{stem}.mtl");
        let png_name = format!("{stem}_palette.png");
        let (obj, mtl) = export_obj_text(doc, opts, &mtl_name, &png_name);
        Ok(vec![
            ExportFile::new(format!("{stem}.obj"), obj.into_bytes(), "model/obj"),
            ExportFile::new(mtl_name, mtl.into_bytes(), "model/mtl"),
            ExportFile::new(png_name, palette_to_png(&doc.palette)?, "image/png"),
        ])
    }
}
