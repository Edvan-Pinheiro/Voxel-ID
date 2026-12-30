//! # vxid-mesh
//!
//! Converts voxels into quads / triangles.
//!
//! * [`greedy`]  — per-chunk greedy meshing with 4-level ambient occlusion
//!   (the classic "0fps" algorithm). Faces are merged only when color **and**
//!   AO match, so the result is visually identical to naive meshing while
//!   producing far fewer triangles.
//! * [`trimesh`] — float triangle meshes for exporters (glTF, OBJ, PLY, USD).
//!
//! Meshing can be restricted to a single animation part ([`PartFilter`]).
//! Faces between two different parts are kept (they become visible when the
//! parts move apart during animation).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod greedy;
pub mod trimesh;

pub use greedy::{mesh_chunk, mesh_model, ChunkMesher, MeshOptions, PartFilter, Quad};
pub use trimesh::TriMesh;
