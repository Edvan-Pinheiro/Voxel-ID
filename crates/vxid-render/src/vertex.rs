//! GPU vertex formats and packing helpers.
//!
//! [`VoxelVertex`] is **12 bytes**: `Sint16x4` absolute voxel-grid position
//! (`w` unused) followed by `Uint8x4` = (face / normal index, palette index,
//! ambient occlusion `0..=3`, flags). Normals are reconstructed in the shader
//! from the face index and colors are fetched from the 256×1 palette texture,
//! so recoloring never needs a re-mesh.

use bytemuck::{Pod, Zeroable};
use glam::IVec3;
use vxid_core::math::Face;
use vxid_mesh::Quad;

/// Per-vertex flag bits (4th byte of [`VoxelVertex::data`]).
pub mod flags {
    /// No flag.
    pub const NONE: u8 = 0;
    /// Reserved for future per-voxel effects (e.g. emissive).
    pub const RESERVED: u8 = 1;
}

/// Compact voxel vertex (12 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct VoxelVertex {
    /// Absolute voxel-grid corner position; `w` is padding (0).
    pub pos: [i16; 4],
    /// `[face index, palette index, ao 0..=3, flags]`.
    pub data: [u8; 4],
}

/// Vertex attributes of [`VoxelVertex`].
pub const VOXEL_VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Sint16x4, 1 => Uint8x4];

impl VoxelVertex {
    /// Size in bytes.
    pub const SIZE: usize = 12;

    /// Packs a vertex. Coordinates must fit in `i16` (models are ≤ 1024³).
    #[inline]
    pub fn new(pos: IVec3, face: Face, color: u8, ao: u8, flags: u8) -> Self {
        debug_assert!(pos.abs().max_element() <= i16::MAX as i32);
        Self {
            pos: [pos.x as i16, pos.y as i16, pos.z as i16, 0],
            data: [face as u8, color, ao.min(3), flags],
        }
    }

    /// Vertex buffer layout for pipelines.
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: Self::SIZE as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VOXEL_VERTEX_ATTRIBUTES,
        }
    }

    /// Unpacked position.
    #[inline]
    pub fn position(&self) -> IVec3 {
        IVec3::new(self.pos[0] as i32, self.pos[1] as i32, self.pos[2] as i32)
    }

    /// Face (normal) of the vertex.
    #[inline]
    pub fn face(&self) -> Face {
        Face::ALL[(self.data[0] as usize).min(5)]
    }

    /// Palette index.
    #[inline]
    pub fn color(&self) -> u8 {
        self.data[1]
    }

    /// Ambient occlusion level (`0` = occluded … `3` = open).
    #[inline]
    pub fn ao(&self) -> u8 {
        self.data[2]
    }

    /// Flag bits (see [`flags`]).
    #[inline]
    pub fn flags(&self) -> u8 {
        self.data[3]
    }
}

/// Number of vertices emitted per quad.
pub const VERTICES_PER_QUAD: usize = 4;
/// Number of indices drawn per quad.
pub const INDICES_PER_QUAD: usize = 6;

/// Appends the 4 vertices of a meshed quad.
///
/// All quads are drawn with the shared index pattern `[0,1,2, 0,2,3]`; when
/// [`Quad::flip_diagonal`] is set the corners are rotated by one so the
/// resulting triangles are exactly [`Quad::triangle_indices`] (`[1,2,3, 1,3,0]`),
/// which avoids anisotropic AO interpolation artifacts.
#[inline]
pub fn push_quad(out: &mut Vec<VoxelVertex>, q: &Quad, flags: u8) {
    let start = usize::from(q.flip_diagonal());
    for k in 0..4 {
        let i = (start + k) & 3;
        out.push(VoxelVertex::new(
            q.corners[i],
            q.face,
            q.color,
            q.ao[i],
            flags,
        ));
    }
}

/// Corners of one unit face of voxel `p`, counter-clockwise seen from outside
/// (same convention as `vxid_mesh::greedy`).
pub fn face_corners(p: IVec3, face: Face) -> [IVec3; 4] {
    let d = face.axis();
    let (ua, va) = d.others();
    let plane = if face.is_positive() { 1 } else { 0 };
    let c = |u: i32, v: i32| {
        let mut o = IVec3::ZERO;
        o[d.index()] = plane;
        o[ua.index()] = u;
        o[va.index()] = v;
        p + o
    };
    let mut corners = [c(0, 0), c(1, 0), c(1, 1), c(0, 1)];
    if !face.is_positive() {
        corners.swap(1, 3);
    }
    corners
}

/// Appends a unit face of voxel `p` (no AO).
#[inline]
pub fn push_face(out: &mut Vec<VoxelVertex>, p: IVec3, face: Face, color: u8, flags: u8) {
    for c in face_corners(p, face) {
        out.push(VoxelVertex::new(c, face, color, 3, flags));
    }
}

/// Line vertex used for the bounds box (28 bytes, linear RGBA color).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub struct LineVertex {
    /// World position.
    pub pos: [f32; 3],
    /// Linear RGBA color.
    pub color: [f32; 4],
}

/// Vertex attributes of [`LineVertex`].
pub const LINE_VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];

impl LineVertex {
    /// Creates a line vertex from a 3D position and linear RGBA color.
    #[inline]
    pub const fn new(pos: glam::Vec3, color: [f32; 4]) -> Self {
        Self {
            pos: [pos.x, pos.y, pos.z],
            color,
        }
    }

    /// Vertex buffer layout for pipelines.
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &LINE_VERTEX_ATTRIBUTES,
        }
    }
}
