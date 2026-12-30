//! Float triangle meshes for exporters.

use crate::greedy::Quad;
use glam::{Vec2, Vec3};
use vxid_core::palette::Palette;

/// An indexed triangle mesh with per-vertex attributes.
///
/// Vertices are **not** shared between quads so that normals stay flat and
/// palette UVs stay exact (standard for voxel exports).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TriMesh {
    /// Vertex positions (voxel units, Z-up).
    pub positions: Vec<Vec3>,
    /// Flat normals.
    pub normals: Vec<Vec3>,
    /// Palette index of each vertex.
    pub color_indices: Vec<u8>,
    /// Ambient occlusion factor in `[0,1]` per vertex (1 = open).
    pub ao: Vec<f32>,
    /// Triangle list (counter-clockwise front faces).
    pub indices: Vec<u32>,
}

impl TriMesh {
    /// Builds a mesh from greedy quads.
    pub fn from_quads(quads: &[Quad]) -> Self {
        let mut m = TriMesh::default();
        m.positions.reserve(quads.len() * 4);
        m.indices.reserve(quads.len() * 6);
        for q in quads {
            let base = m.positions.len() as u32;
            let n = q.face.normal().as_vec3();
            for (i, c) in q.corners.iter().enumerate() {
                m.positions.push(c.as_vec3());
                m.normals.push(n);
                m.color_indices.push(q.color);
                m.ao.push(q.ao[i] as f32 / 3.0);
            }
            m.indices
                .extend(q.triangle_indices().iter().map(|i| base + i));
        }
        m
    }

    /// Number of vertices.
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// Number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// `true` if the mesh has no triangle.
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Translates every vertex.
    pub fn translate(&mut self, offset: Vec3) {
        for p in &mut self.positions {
            *p += offset;
        }
    }

    /// Uniformly scales every vertex.
    pub fn scale(&mut self, s: f32) {
        for p in &mut self.positions {
            *p *= s;
        }
    }

    /// Converts Z-up (Voxel-ID / MagicaVoxel / Blender) to Y-up (glTF / USD default)
    /// using `(x, y, z) → (x, z, -y)`.
    pub fn to_y_up(&mut self) {
        let f = |v: Vec3| Vec3::new(v.x, v.z, -v.y);
        for p in &mut self.positions {
            *p = f(*p);
        }
        for n in &mut self.normals {
            *n = f(*n);
        }
    }

    /// UV of each vertex pointing at the center of its palette texel in a
    /// 256×1 palette texture.
    pub fn palette_uvs(&self) -> Vec<Vec2> {
        self.color_indices
            .iter()
            .map(|&c| Vec2::new((c as f32 + 0.5) / 256.0, 0.5))
            .collect()
    }

    /// sRGB vertex colors from the palette, optionally darkened by AO.
    pub fn vertex_colors(&self, palette: &Palette, bake_ao: f32) -> Vec<[u8; 4]> {
        self.color_indices
            .iter()
            .zip(&self.ao)
            .map(|(&c, &ao)| {
                let col = palette.color(c);
                let k = 1.0 - bake_ao * (1.0 - ao) * 0.5;
                let s = |x: u8| ((x as f32) * k).round().clamp(0.0, 255.0) as u8;
                [s(col.r), s(col.g), s(col.b), col.a]
            })
            .collect()
    }

    /// Axis aligned bounds `(min, max)`.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let first = *self.positions.first()?;
        Some(
            self.positions
                .iter()
                .fold((first, first), |(a, b), p| (a.min(*p), b.max(*p))),
        )
    }
}
