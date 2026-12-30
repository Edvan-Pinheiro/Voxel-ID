//! Stanford PLY export (static): binary little-endian (default) or ASCII,
//! quad faces, per-vertex normals and sRGB colors (optionally AO-darkened).

use crate::bin::WriteLe;
use crate::error::IoResult;
use crate::obj::static_mesh;
use crate::options::ExportOptions;
use crate::registry::{ExportFile, Exporter};
use std::fmt::Write;
use vxid_doc::Document;

/// Serializes the document as PLY (format chosen by [`ExportOptions::ply_ascii`]).
pub fn export_ply(doc: &Document, opts: &ExportOptions) -> IoResult<Vec<u8>> {
    let (mesh, space) = static_mesh(doc, opts);
    let colors = mesh.vertex_colors(&doc.palette, if opts.bake_ao { 1.0 } else { 0.0 });
    let quads = mesh.positions.len() / 4;
    let mut header = String::new();
    let _ = writeln!(header, "ply");
    let _ = writeln!(
        header,
        "format {} 1.0",
        if opts.ply_ascii {
            "ascii"
        } else {
            "binary_little_endian"
        }
    );
    let _ = writeln!(
        header,
        "comment Voxel-ID export (Z-up source, voxel size {} m)",
        opts.safe_voxel_size()
    );
    let _ = writeln!(header, "element vertex {}", mesh.positions.len());
    for p in ["x", "y", "z", "nx", "ny", "nz"] {
        let _ = writeln!(header, "property float {p}");
    }
    for p in ["red", "green", "blue", "alpha"] {
        let _ = writeln!(header, "property uchar {p}");
    }
    let _ = writeln!(header, "element face {quads}");
    let _ = writeln!(header, "property list uchar uint vertex_indices");
    let _ = writeln!(header, "end_header");

    let mut out = header.into_bytes();
    if opts.ply_ascii {
        let mut body = String::new();
        for (i, p) in mesh.positions.iter().enumerate() {
            let q = space.point(*p);
            let n = space.dir(mesh.normals[i]);
            let c = colors[i];
            let _ = writeln!(
                body,
                "{} {} {} {} {} {} {} {} {} {}",
                q.x, q.y, q.z, n.x, n.y, n.z, c[0], c[1], c[2], c[3]
            );
        }
        for q in 0..quads {
            let b = q * 4;
            let _ = writeln!(body, "4 {} {} {} {}", b, b + 1, b + 2, b + 3);
        }
        out.extend_from_slice(body.as_bytes());
    } else {
        out.reserve(mesh.positions.len() * 28 + quads * 17);
        for (i, p) in mesh.positions.iter().enumerate() {
            let q = space.point(*p);
            let n = space.dir(mesh.normals[i]);
            for v in [q.x, q.y, q.z, n.x, n.y, n.z] {
                out.put_f32(v);
            }
            out.extend_from_slice(&colors[i]);
        }
        for q in 0..quads {
            out.push(4);
            let b = (q * 4) as u32;
            for k in 0..4 {
                out.put_u32(b + k);
            }
        }
    }
    Ok(out)
}

/// Strategy object registered for [`crate::FormatId::Ply`].
pub(crate) struct PlyFormat;

impl Exporter for PlyFormat {
    fn export(&self, doc: &Document, opts: &ExportOptions) -> IoResult<Vec<ExportFile>> {
        Ok(vec![ExportFile::new(
            format!("{}.ply", opts.file_stem()),
            export_ply(doc, opts)?,
            "application/x-ply",
        )])
    }
}
