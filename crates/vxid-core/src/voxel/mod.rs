//! Sparse, chunked voxel storage.
//!
//! * [`VoxelModel`] — the editable volume (colors + animation part ownership).
//! * [`VoxelMask`]  — a chunked bit-set of voxel coordinates (selections, bindings).
//! * [`raycast`]    — Amanatides & Woo DDA traversal for picking.
//!
//! Space is split into `16³` chunks addressed by `IVec3` keys. Empty chunks are
//! never allocated, so memory scales with the *content*, not the bounding volume.

mod chunk;
mod mask;
mod model;
pub mod raycast;

pub use chunk::{Chunk, CHUNK_BITS, CHUNK_MASK, CHUNK_SIZE, CHUNK_VOLUME};
pub use mask::VoxelMask;
pub use model::{VoxelModel, DEFAULT_DIMENSION, MAX_DIMENSION};

use glam::IVec3;
use serde::{Deserialize, Serialize};

/// Index into the 256-entry [`crate::palette::Palette`]. `0` means *empty*.
pub type ColorIndex = u8;

/// Identifier of the animation part (bone) owning a voxel. `0` is the root
/// (static body); the mapping to bones lives in `vxid-anim`.
pub type PartId = u16;

/// The value stored per voxel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Voxel {
    /// Palette index (`0` = empty).
    pub color: ColorIndex,
    /// Owning animation part.
    pub part: PartId,
}

impl Voxel {
    /// The empty voxel.
    pub const EMPTY: Voxel = Voxel { color: 0, part: 0 };

    /// Solid voxel of the root part.
    #[inline]
    pub const fn new(color: ColorIndex) -> Self {
        Self { color, part: 0 }
    }

    /// Solid voxel owned by `part`.
    #[inline]
    pub const fn with_part(color: ColorIndex, part: PartId) -> Self {
        Self { color, part }
    }

    /// `true` if the voxel is empty.
    #[inline]
    pub const fn is_empty(self) -> bool {
        self.color == 0
    }
}

/// Splits a world voxel coordinate into `(chunk key, local linear index)`.
#[inline]
pub fn split_coord(p: IVec3) -> (IVec3, usize) {
    let key = IVec3::new(p.x >> CHUNK_BITS, p.y >> CHUNK_BITS, p.z >> CHUNK_BITS);
    let l = p & IVec3::splat(CHUNK_MASK);
    (key, chunk::local_index(l))
}

/// Inverse of [`split_coord`].
#[inline]
pub fn join_coord(key: IVec3, index: usize) -> IVec3 {
    (key << CHUNK_BITS) + chunk::local_coord(index)
}
