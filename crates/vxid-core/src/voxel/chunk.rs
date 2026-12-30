//! A single `16³` chunk of voxels.

use super::{ColorIndex, PartId, Voxel};
use glam::IVec3;
use serde::{Deserialize, Serialize};

/// log2 of the chunk edge length.
pub const CHUNK_BITS: i32 = 4;
/// Chunk edge length in voxels.
pub const CHUNK_SIZE: i32 = 1 << CHUNK_BITS;
/// Bit mask to obtain local coordinates.
pub const CHUNK_MASK: i32 = CHUNK_SIZE - 1;
/// Number of voxels in a chunk.
pub const CHUNK_VOLUME: usize = (CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE) as usize;

/// Linear index of a local coordinate (x fastest, then y, then z).
#[inline]
pub(crate) fn local_index(l: IVec3) -> usize {
    (l.x | (l.y << CHUNK_BITS) | (l.z << (2 * CHUNK_BITS))) as usize
}

/// Local coordinate of a linear index.
#[inline]
pub(crate) fn local_coord(i: usize) -> IVec3 {
    let i = i as i32;
    IVec3::new(
        i & CHUNK_MASK,
        (i >> CHUNK_BITS) & CHUNK_MASK,
        i >> (2 * CHUNK_BITS),
    )
}

/// Dense storage of one chunk.
///
/// Colors are always allocated (4 KiB). Part ids are allocated lazily because
/// most chunks of a model belong entirely to the root part.
#[derive(Clone, Serialize, Deserialize)]
pub struct Chunk {
    colors: Box<[ColorIndex]>,
    parts: Option<Box<[PartId]>>,
    count: u16,
}

impl std::fmt::Debug for Chunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Chunk")
            .field("count", &self.count)
            .field("has_parts", &self.parts.is_some())
            .finish()
    }
}

impl Default for Chunk {
    fn default() -> Self {
        Self::new()
    }
}

impl Chunk {
    /// Allocates an empty chunk.
    pub fn new() -> Self {
        Self {
            colors: vec![0; CHUNK_VOLUME].into_boxed_slice(),
            parts: None,
            count: 0,
        }
    }

    /// Number of solid voxels.
    #[inline]
    pub fn count(&self) -> usize {
        self.count as usize
    }

    /// `true` when no voxel is solid.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Reads the voxel at a linear index.
    #[inline]
    pub fn get(&self, i: usize) -> Voxel {
        Voxel {
            color: self.colors[i],
            part: self.parts.as_ref().map_or(0, |p| p[i]),
        }
    }

    /// Raw color slice (length [`CHUNK_VOLUME`]). Handy for fast meshing.
    #[inline]
    pub fn colors(&self) -> &[ColorIndex] {
        &self.colors
    }

    /// Raw part-id slice (length [`CHUNK_VOLUME`]), or `None` when all voxels belong to part `0`.
    #[inline]
    pub fn parts(&self) -> Option<&[PartId]> {
        self.parts.as_deref()
    }

    /// Writes a voxel and returns the previous value.
    pub fn set(&mut self, i: usize, v: Voxel) -> Voxel {
        let old = self.get(i);
        if old == v {
            return old;
        }
        match (old.color == 0, v.color == 0) {
            (true, false) => self.count += 1,
            (false, true) => self.count -= 1,
            _ => {}
        }
        self.colors[i] = v.color;
        // Empty voxels always store part 0 so equality stays canonical.
        let part = if v.color == 0 { 0 } else { v.part };
        if part != 0 || self.parts.is_some() {
            let parts = self
                .parts
                .get_or_insert_with(|| vec![0; CHUNK_VOLUME].into_boxed_slice());
            parts[i] = part;
        }
        old
    }

    /// Iterates `(linear index, voxel)` over solid voxels.
    pub fn iter_solid(&self) -> impl Iterator<Item = (usize, Voxel)> + '_ {
        self.colors
            .iter()
            .enumerate()
            .filter(|(_, c)| **c != 0)
            .map(move |(i, _)| (i, self.get(i)))
    }

    /// Drops the lazily allocated part array if every part id is zero.
    pub fn compact(&mut self) {
        if self
            .parts
            .as_ref()
            .is_some_and(|p| p.iter().all(|&x| x == 0))
        {
            self.parts = None;
        }
    }
}
