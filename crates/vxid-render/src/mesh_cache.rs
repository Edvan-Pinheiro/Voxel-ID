//! GPU mesh cache for chunked voxel models, selections, and brush previews.
//!
//! Voxels are meshed per `(chunk_key, PartId)` pair using
//! [`vxid_mesh::mesh_chunk`] with [`PartFilter::Only`]. Because each animated
//! part owns its own GPU buffers, keyframe animation playback never re-meshes:
//! the renderer simply updates the per-part [`crate::uniforms::DrawUniform`]
//! transform matrix.

use glam::IVec3;
use rustc_hash::{FxHashMap, FxHashSet};
use vxid_core::diff::VoxelDiff;
use vxid_core::math::Face;
use vxid_core::voxel::{ColorIndex, PartId, VoxelMask, VoxelModel};
use vxid_mesh::{ChunkMesher, MeshOptions, PartFilter, Quad};

use crate::vertex::{
    flags, push_face, push_quad, VoxelVertex, INDICES_PER_QUAD, VERTICES_PER_QUAD,
};

/// Describes which chunks of a [`VoxelModel`] changed since the previous frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModelChange<'a> {
    /// No voxels or part assignments changed (e.g. camera orbit or animation playback).
    #[default]
    None,
    /// Rebuild all chunks in the model (new document, resize, global operation).
    All,
    /// Rebuild only the specified dirty chunks (and any allocated neighbours for boundary AO/culling).
    Chunks(&'a FxHashSet<IVec3>),
}

/// Visual mode of the translucent ghost brush preview mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PreviewKind {
    /// Previewing voxels to be added (lit palette color with soft fill and crisp cell outline).
    #[default]
    Attach,
    /// Previewing voxels to be erased (coral-red highlight inflated over existing voxels).
    Erase,
    /// Previewing voxels to be recolored (new palette color inflated over existing voxels).
    Paint,
}

/// A GPU vertex and index buffer pair containing packed [`VoxelVertex`] quads.
#[derive(Debug)]
pub struct GpuMesh {
    /// Vertex buffer (`VoxelVertex`, 4 vertices per quad).
    pub vertex_buffer: wgpu::Buffer,
    /// Index buffer (`u32`, 6 indices per quad `[0, 1, 2, 0, 2, 3]`).
    pub index_buffer: wgpu::Buffer,
    /// Number of indices to draw (`quad_count * 6`).
    pub index_count: u32,
    /// Number of quads in the mesh.
    pub quad_count: u32,
}

impl GpuMesh {
    /// Uploads a slice of quad vertices (`len` must be a multiple of 4) to the GPU.
    /// Returns `None` if `vertices` is empty.
    pub fn from_vertices(
        device: &wgpu::Device,
        vertices: &[VoxelVertex],
        label: &str,
    ) -> Option<Self> {
        let quad_count = vertices.len() / VERTICES_PER_QUAD;
        if quad_count == 0 {
            return None;
        }
        let indices = quad_indices(quad_count);
        let vertex_buffer = create_buffer_init(
            device,
            label,
            bytemuck::cast_slice(&vertices[..quad_count * VERTICES_PER_QUAD]),
            wgpu::BufferUsages::VERTEX,
        );
        let index_buffer = create_buffer_init(
            device,
            label,
            bytemuck::cast_slice(&indices),
            wgpu::BufferUsages::INDEX,
        );
        Some(Self {
            vertex_buffer,
            index_buffer,
            index_count: (quad_count * INDICES_PER_QUAD) as u32,
            quad_count: quad_count as u32,
        })
    }
}

/// Creates a GPU buffer initialized with `contents` (padded to `COPY_BUFFER_ALIGNMENT`).
pub(crate) fn create_buffer_init(
    device: &wgpu::Device,
    label: &str,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let align = wgpu::COPY_BUFFER_ALIGNMENT as usize;
    let unpadded = contents.len().max(align);
    let padded_size = (unpadded + align - 1) & !(align - 1);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: padded_size as u64,
        usage,
        mapped_at_creation: true,
    });
    if !contents.is_empty() {
        buffer.slice(..).get_mapped_range_mut()[..contents.len()].copy_from_slice(contents);
    }
    buffer.unmap();
    buffer
}

/// Generates `u32` triangle indices (`[0, 1, 2, 0, 2, 3]` per quad) for `quad_count` quads.
pub fn quad_indices(quad_count: usize) -> Vec<u32> {
    let mut indices = Vec::with_capacity(quad_count * INDICES_PER_QUAD);
    for q in 0..quad_count as u32 {
        let b = q * 4;
        indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    indices
}

/// Packs a slice of [`Quad`]s into [`VoxelVertex`] and `u32` index vectors.
pub fn pack_quads(quads: &[Quad], vertex_flags: u8) -> (Vec<VoxelVertex>, Vec<u32>) {
    let mut vertices = Vec::with_capacity(quads.len() * VERTICES_PER_QUAD);
    for q in quads {
        push_quad(&mut vertices, q, vertex_flags);
    }
    let indices = quad_indices(quads.len());
    (vertices, indices)
}

/// Builds the outer-shell vertices of a voxel selection mask, grouped by [`PartId`].
///
/// Interior faces between two adjacent selected voxels are culled so the
/// translucent selection overlay never self-overlaps.
pub fn build_selection_vertices(
    mask: &VoxelMask,
    model: Option<&VoxelModel>,
) -> FxHashMap<PartId, Vec<VoxelVertex>> {
    let mut out: FxHashMap<PartId, Vec<VoxelVertex>> = FxHashMap::default();
    if mask.is_empty() {
        return out;
    }
    let mut coords: Vec<IVec3> = mask.iter().collect();
    coords.sort_by_key(|p| (p.z, p.y, p.x));

    for p in coords {
        let (color, part) = match model {
            Some(m) => {
                let v = m.get(p);
                (v.color.max(1), v.part)
            }
            None => (1, 0),
        };
        let verts = out.entry(part).or_default();
        for face in Face::ALL {
            if !mask.contains(p + face.normal()) {
                push_face(verts, p, face, color, flags::NONE);
            }
        }
    }
    out
}

/// Builds the outer-shell vertices of a ghost brush preview from `(position, color)` pairs.
///
/// Interior faces between adjacent preview cells are culled for clean alpha blending.
pub fn build_preview_vertices(voxels: &[(IVec3, ColorIndex)]) -> Vec<VoxelVertex> {
    if voxels.is_empty() {
        return Vec::new();
    }
    let mut mask = VoxelMask::new();
    for &(p, _) in voxels {
        mask.insert(p);
    }
    let mut out = Vec::with_capacity(voxels.len() * 6 * VERTICES_PER_QUAD);
    for &(p, color) in voxels {
        let c = color.max(1);
        for face in Face::ALL {
            if !mask.contains(p + face.normal()) {
                push_face(&mut out, p, face, c, flags::NONE);
            }
        }
    }
    out
}

/// Infers the [`PreviewKind`] and builds outer-shell preview vertices from a [`VoxelDiff`].
pub fn build_preview_from_diff(diff: &VoxelDiff) -> Option<(PreviewKind, Vec<VoxelVertex>)> {
    if diff.is_empty() {
        return None;
    }
    let mut kind = PreviewKind::Attach;
    let mut cells: Vec<(IVec3, ColorIndex)> = Vec::with_capacity(diff.len());
    for (p, before, after) in diff.iter() {
        if after.is_empty() {
            kind = PreviewKind::Erase;
            cells.push((p, before.color.max(1)));
        } else if !before.is_empty() {
            kind = PreviewKind::Paint;
            cells.push((p, after.color.max(1)));
        } else {
            cells.push((p, after.color.max(1)));
        }
    }
    cells.sort_by_key(|(p, _)| (p.z, p.y, p.x));
    Some((kind, build_preview_vertices(&cells)))
}

/// Retains GPU vertex and index buffers per `(chunk_key, PartId)`, plus selection
/// and brush preview overlay meshes.
#[derive(Debug)]
pub struct MeshCache {
    chunks: FxHashMap<(IVec3, PartId), GpuMesh>,
    chunk_parts: FxHashMap<IVec3, Vec<PartId>>,
    selection: FxHashMap<PartId, GpuMesh>,
    preview: Option<(PreviewKind, GpuMesh)>,
    preview_key: Option<(PreviewKind, Vec<VoxelVertex>)>,
    opts: MeshOptions,
    initialized: bool,
    mesher: ChunkMesher,
    quads_scratch: Vec<Quad>,
    verts_scratch: Vec<VoxelVertex>,
}

impl Default for MeshCache {
    fn default() -> Self {
        Self::new()
    }
}

impl MeshCache {
    /// Creates an empty mesh cache.
    pub fn new() -> Self {
        Self {
            chunks: FxHashMap::default(),
            chunk_parts: FxHashMap::default(),
            selection: FxHashMap::default(),
            preview: None,
            preview_key: None,
            opts: MeshOptions::default(),
            initialized: false,
            mesher: ChunkMesher::new(),
            quads_scratch: Vec::new(),
            verts_scratch: Vec::new(),
        }
    }

    /// `true` once the initial model upload has taken place.
    #[inline]
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Drops all cached GPU buffers.
    pub fn clear(&mut self) {
        self.chunks.clear();
        self.chunk_parts.clear();
        self.selection.clear();
        self.preview = None;
        self.preview_key = None;
        self.initialized = false;
    }

    /// Updates cached chunk meshes according to `change` and `opts`.
    ///
    /// Returns the number of chunks that were re-meshed during this call.
    pub fn update_model(
        &mut self,
        device: &wgpu::Device,
        model: &VoxelModel,
        change: ModelChange<'_>,
        opts: MeshOptions,
    ) -> usize {
        if !self.initialized || opts != self.opts || matches!(change, ModelChange::All) {
            self.chunks.clear();
            self.chunk_parts.clear();
            self.opts = opts;
            self.initialized = true;

            let mut keys: Vec<IVec3> = model.chunk_keys().collect();
            keys.sort_by_key(|k| (k.z, k.y, k.x));
            for key in &keys {
                self.remesh_chunk(device, model, *key, opts);
            }
            return keys.len();
        }

        match change {
            ModelChange::None => 0,
            ModelChange::All => unreachable!(),
            ModelChange::Chunks(dirty) => {
                if dirty.is_empty() {
                    return 0;
                }
                // Expand dirty chunks to include any allocated/cached neighbours so boundary
                // face culling and corner AO stay consistent across chunk borders.
                let mut to_remesh: FxHashSet<IVec3> = FxHashSet::default();
                for &k in dirty {
                    to_remesh.insert(k);
                    for dz in -1..=1 {
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                let nk = k + IVec3::new(dx, dy, dz);
                                if model.chunk(nk).is_some() || self.chunk_parts.contains_key(&nk) {
                                    to_remesh.insert(nk);
                                }
                            }
                        }
                    }
                }
                let mut sorted: Vec<IVec3> = to_remesh.into_iter().collect();
                sorted.sort_by_key(|k| (k.z, k.y, k.x));
                for key in &sorted {
                    self.remesh_chunk(device, model, *key, opts);
                }
                sorted.len()
            }
        }
    }

    fn remesh_chunk(
        &mut self,
        device: &wgpu::Device,
        model: &VoxelModel,
        key: IVec3,
        opts: MeshOptions,
    ) {
        if let Some(old_parts) = self.chunk_parts.remove(&key) {
            for part in old_parts {
                self.chunks.remove(&(key, part));
            }
        }

        let Some(chunk) = model.chunk(key) else {
            return;
        };
        if chunk.is_empty() {
            return;
        }

        let mut parts: Vec<PartId> = Vec::new();
        if let Some(part_slice) = chunk.parts() {
            let colors = chunk.colors();
            for (i, &c) in colors.iter().enumerate() {
                if c != 0 {
                    let p = part_slice[i];
                    if !parts.contains(&p) {
                        parts.push(p);
                    }
                }
            }
            parts.sort_unstable();
        } else {
            parts.push(0);
        }

        if !self.mesher.load_chunk(model, key) {
            return;
        }

        let mut uploaded_parts = Vec::with_capacity(parts.len());
        for part in parts {
            self.quads_scratch.clear();
            self.mesher
                .mesh_loaded(PartFilter::Only(part), opts, &mut self.quads_scratch);
            if self.quads_scratch.is_empty() {
                continue;
            }
            self.verts_scratch.clear();
            self.verts_scratch
                .reserve(self.quads_scratch.len() * VERTICES_PER_QUAD);
            for q in &self.quads_scratch {
                push_quad(&mut self.verts_scratch, q, flags::NONE);
            }
            if let Some(gpu_mesh) =
                GpuMesh::from_vertices(device, &self.verts_scratch, "vxid_chunk_mesh")
            {
                self.chunks.insert((key, part), gpu_mesh);
                uploaded_parts.push(part);
            }
        }

        if !uploaded_parts.is_empty() {
            self.chunk_parts.insert(key, uploaded_parts);
        }
    }

    /// Rebuilds the selection overlay mesh from `mask`.
    pub fn update_selection(
        &mut self,
        device: &wgpu::Device,
        mask: &VoxelMask,
        model: Option<&VoxelModel>,
    ) {
        self.selection.clear();
        let per_part = build_selection_vertices(mask, model);
        for (part, verts) in per_part {
            if let Some(mesh) = GpuMesh::from_vertices(device, &verts, "vxid_selection_mesh") {
                self.selection.insert(part, mesh);
            }
        }
    }

    /// Clears the selection overlay mesh.
    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    /// Inserts a pre-built selection [`GpuMesh`] for `part`.
    pub(crate) fn insert_selection_mesh(&mut self, part: PartId, mesh: GpuMesh) {
        self.selection.insert(part, mesh);
    }

    /// Rebuilds the ghost brush preview mesh from explicit `(position, color)` pairs.
    pub fn update_preview(
        &mut self,
        device: &wgpu::Device,
        kind: PreviewKind,
        voxels: &[(IVec3, ColorIndex)],
    ) {
        let verts = build_preview_vertices(voxels);
        self.preview =
            GpuMesh::from_vertices(device, &verts, "vxid_preview_mesh").map(|m| (kind, m));
    }

    /// Rebuilds the ghost brush preview mesh from a [`VoxelDiff`].
    pub fn update_preview_diff(&mut self, device: &wgpu::Device, diff: &VoxelDiff) {
        self.preview = build_preview_from_diff(diff).and_then(|(kind, verts)| {
            GpuMesh::from_vertices(device, &verts, "vxid_preview_mesh").map(|m| (kind, m))
        });
    }

    /// Clears the ghost brush preview mesh.
    pub fn clear_preview(&mut self) {
        self.preview = None;
        self.preview_key = None;
    }

    /// Updates the preview mesh only if `(kind, verts)` changed since the last frame.
    pub(crate) fn sync_preview(
        &mut self,
        device: &wgpu::Device,
        preview: Option<&(PreviewKind, Vec<VoxelVertex>)>,
    ) {
        match preview {
            None => {
                self.preview = None;
                self.preview_key = None;
            }
            Some((kind, verts)) => {
                let unchanged = self
                    .preview_key
                    .as_ref()
                    .is_some_and(|(k, v)| *k == *kind && v == verts);
                if !unchanged {
                    self.preview = GpuMesh::from_vertices(device, verts, "vxid_preview_mesh")
                        .map(|m| (*kind, m));
                    self.preview_key = Some((*kind, verts.clone()));
                }
            }
        }
    }

    /// Sets a pre-built preview [`GpuMesh`].
    #[allow(dead_code)]
    pub(crate) fn set_preview_mesh(&mut self, kind: PreviewKind, mesh: GpuMesh) {
        self.preview = Some((kind, mesh));
    }

    /// Map of all resident `(chunk_key, PartId)` GPU meshes.
    #[inline]
    pub fn chunks(&self) -> &FxHashMap<(IVec3, PartId), GpuMesh> {
        &self.chunks
    }

    /// Resident selection overlay meshes indexed by [`PartId`].
    #[inline]
    pub fn selection_meshes(&self) -> &FxHashMap<PartId, GpuMesh> {
        &self.selection
    }

    /// Resident ghost brush preview mesh, if any.
    #[inline]
    pub fn preview_mesh(&self) -> Option<(PreviewKind, &GpuMesh)> {
        self.preview.as_ref().map(|(k, m)| (*k, m))
    }

    /// Sorted list of all distinct [`PartId`]s present across cached chunk or selection meshes.
    pub fn parts(&self) -> Vec<PartId> {
        let mut p: Vec<PartId> = self
            .chunks
            .keys()
            .map(|(_, part)| *part)
            .chain(self.selection.keys().copied())
            .collect();
        p.sort_unstable();
        p.dedup();
        p
    }

    /// Number of non-empty `(chunk_key, PartId)` meshes currently cached on the GPU.
    #[inline]
    pub fn chunk_mesh_count(&self) -> usize {
        self.chunks.len()
    }

    /// Total number of voxel quads across all cached chunk meshes.
    pub fn total_quads(&self) -> u64 {
        self.chunks.values().map(|m| m.quad_count as u64).sum()
    }

    /// Total number of triangles across all cached chunk meshes (`total_quads * 2`).
    #[inline]
    pub fn total_triangles(&self) -> u64 {
        self.total_quads() * 2
    }

    /// Total number of vertices across all cached chunk meshes (`total_quads * 4`).
    #[inline]
    pub fn total_vertices(&self) -> u64 {
        self.total_quads() * VERTICES_PER_QUAD as u64
    }
}
