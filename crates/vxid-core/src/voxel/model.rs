//! The editable voxel volume.

use super::{join_coord, split_coord, Chunk, ColorIndex, PartId, Voxel, CHUNK_BITS};
use crate::error::{CoreError, CoreResult};
use crate::math::IAabb;
use glam::{IVec3, UVec3};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

/// Default edge length of a new model (MagicaVoxel starts at 40³; we use 32³).
pub const DEFAULT_DIMENSION: u32 = 32;
/// Largest supported edge length (MagicaVoxel's per-model limit is 256).
pub const MAX_DIMENSION: u32 = 1024;

/// A bounded, sparse voxel volume.
///
/// `size` defines the *editing* bounds `[0, size)` (shown as the wireframe box
/// in the viewport). Storage itself is unbounded and sparse.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoxelModel {
    size: UVec3,
    chunks: FxHashMap<IVec3, Chunk>,
    count: usize,
}

impl Default for VoxelModel {
    fn default() -> Self {
        Self::new(UVec3::splat(DEFAULT_DIMENSION)).expect("default size is valid")
    }
}

impl VoxelModel {
    /// Creates an empty model with the given editing bounds.
    pub fn new(size: UVec3) -> CoreResult<Self> {
        Self::validate_size(size)?;
        Ok(Self {
            size,
            chunks: FxHashMap::default(),
            count: 0,
        })
    }

    fn validate_size(size: UVec3) -> CoreResult<()> {
        if size.min_element() == 0 || size.max_element() > MAX_DIMENSION {
            return Err(CoreError::InvalidSize(size.x, size.y, size.z));
        }
        Ok(())
    }

    /// Editing bounds.
    #[inline]
    pub fn size(&self) -> UVec3 {
        self.size
    }

    /// Editing bounds as an [`IAabb`].
    #[inline]
    pub fn bounds(&self) -> IAabb {
        IAabb::from_size(self.size)
    }

    /// Changes the editing bounds. Voxels outside the new bounds are kept in
    /// storage but callers usually crop them (see [`VoxelModel::crop_to_bounds`]).
    pub fn set_size(&mut self, size: UVec3) -> CoreResult<()> {
        Self::validate_size(size)?;
        self.size = size;
        Ok(())
    }

    /// `true` if `p` lies inside the editing bounds.
    #[inline]
    pub fn in_bounds(&self, p: IVec3) -> bool {
        p.cmpge(IVec3::ZERO).all() && p.cmplt(self.size.as_ivec3()).all()
    }

    /// Total number of solid voxels.
    #[inline]
    pub fn len(&self) -> usize {
        self.count
    }

    /// `true` if the model contains no solid voxel.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Reads a voxel (empty outside of storage).
    #[inline]
    pub fn get(&self, p: IVec3) -> Voxel {
        let (key, i) = split_coord(p);
        self.chunks.get(&key).map_or(Voxel::EMPTY, |c| c.get(i))
    }

    /// Reads only the color index of a voxel.
    #[inline]
    pub fn color(&self, p: IVec3) -> ColorIndex {
        let (key, i) = split_coord(p);
        self.chunks.get(&key).map_or(0, |c| c.colors()[i])
    }

    /// `true` if the voxel at `p` is solid.
    #[inline]
    pub fn is_solid(&self, p: IVec3) -> bool {
        self.color(p) != 0
    }

    /// Writes a voxel without bounds checking and returns the previous value.
    /// Chunks that become empty are freed.
    pub fn set(&mut self, p: IVec3, v: Voxel) -> Voxel {
        let (key, i) = split_coord(p);
        if v.is_empty() {
            let Some(chunk) = self.chunks.get_mut(&key) else {
                return Voxel::EMPTY;
            };
            let old = chunk.set(i, v);
            if !old.is_empty() {
                self.count -= 1;
            }
            if chunk.is_empty() {
                self.chunks.remove(&key);
            }
            old
        } else {
            let chunk = self.chunks.entry(key).or_default();
            let old = chunk.set(i, v);
            if old.is_empty() {
                self.count += 1;
            }
            old
        }
    }

    /// Bounds-checked write.
    pub fn try_set(&mut self, p: IVec3, v: Voxel) -> CoreResult<Voxel> {
        if !self.in_bounds(p) {
            return Err(CoreError::OutOfBounds(p.x, p.y, p.z));
        }
        Ok(self.set(p, v))
    }

    /// Convenience: writes a root-part voxel of `color` (0 erases).
    #[inline]
    pub fn set_color(&mut self, p: IVec3, color: ColorIndex) -> Voxel {
        let part = self.get(p).part;
        self.set(p, Voxel::with_part(color, part))
    }

    /// Convenience: writes a root-part voxel at unsigned coordinates `p` with `color`.
    #[inline]
    pub fn set_index(&mut self, p: UVec3, color: ColorIndex) -> Voxel {
        self.set_color(p.as_ivec3(), color)
    }

    /// Removes every voxel.
    pub fn clear(&mut self) {
        self.chunks.clear();
        self.count = 0;
    }

    /// Iterates all solid voxels as `(position, voxel)`. Order is unspecified.
    pub fn iter(&self) -> impl Iterator<Item = (IVec3, Voxel)> + '_ {
        self.chunks
            .iter()
            .flat_map(|(key, c)| c.iter_solid().map(move |(i, v)| (join_coord(*key, i), v)))
    }

    /// Iterates solid voxels owned by `part`.
    pub fn iter_part(&self, part: PartId) -> impl Iterator<Item = (IVec3, Voxel)> + '_ {
        self.iter().filter(move |(_, v)| v.part == part)
    }

    /// Allocated chunk keys.
    pub fn chunk_keys(&self) -> impl Iterator<Item = IVec3> + '_ {
        self.chunks.keys().copied()
    }

    /// Access a chunk by key.
    #[inline]
    pub fn chunk(&self, key: IVec3) -> Option<&Chunk> {
        self.chunks.get(&key)
    }

    /// Clones only the specified chunk keys into a lightweight sparse [`VoxelModel`].
    ///
    /// Used by the incremental GPU mesh cache to pass only dirty chunks and their
    /// 1-ring neighbours without cloning the entire scene every frame.
    pub fn clone_subset(&self, keys: impl IntoIterator<Item = IVec3>) -> Self {
        let mut chunks = FxHashMap::default();
        let mut count = 0usize;
        for key in keys {
            if let Some(chunk) = self.chunks.get(&key) {
                if !chunks.contains_key(&key) {
                    count += chunk.count();
                    chunks.insert(key, chunk.clone());
                }
            }
        }
        Self {
            size: self.size,
            chunks,
            count,
        }
    }

    /// Number of allocated chunks.
    #[inline]
    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// Chunk key containing voxel `p`.
    #[inline]
    pub fn chunk_key_of(p: IVec3) -> IVec3 {
        IVec3::new(p.x >> CHUNK_BITS, p.y >> CHUNK_BITS, p.z >> CHUNK_BITS)
    }

    /// Tight bounds of the solid content, `None` if empty.
    pub fn content_bounds(&self) -> Option<IAabb> {
        let mut it = self.iter();
        let (first, _) = it.next()?;
        let mut b = IAabb::single(first);
        for (p, _) in it {
            b.min = b.min.min(p);
            b.max = b.max.max(p + IVec3::ONE);
        }
        Some(b)
    }

    /// Alias for [`VoxelModel::content_bounds`].
    #[inline]
    pub fn solid_bounds(&self) -> Option<IAabb> {
        self.content_bounds()
    }

    /// Tight bounds of solid voxels owned by `part`, `None` if empty.
    pub fn part_bounds(&self, part: PartId) -> Option<IAabb> {
        let mut it = self.iter_part(part);
        let (first, _) = it.next()?;
        let mut b = IAabb::single(first);
        for (p, _) in it {
            b.min = b.min.min(p);
            b.max = b.max.max(p + IVec3::ONE);
        }
        Some(b)
    }

    /// Map of `PartId -> IAabb` for all non-empty parts in the model.
    pub fn all_part_bounds(&self) -> FxHashMap<PartId, IAabb> {
        let mut map: FxHashMap<PartId, IAabb> = FxHashMap::default();
        for (p, v) in self.iter() {
            map.entry(v.part)
                .and_modify(|b| {
                    b.min = b.min.min(p);
                    b.max = b.max.max(p + IVec3::ONE);
                })
                .or_insert_with(|| IAabb::single(p));
        }
        map
    }

    /// Removes voxels outside of the editing bounds. Returns how many were removed.
    pub fn crop_to_bounds(&mut self) -> usize {
        let outside: Vec<IVec3> = self
            .iter()
            .filter(|(p, _)| !self.in_bounds(*p))
            .map(|(p, _)| p)
            .collect();
        for p in &outside {
            self.set(*p, Voxel::EMPTY);
        }
        outside.len()
    }

    /// Set of distinct part ids used by the model.
    pub fn used_parts(&self) -> Vec<PartId> {
        let mut v: Vec<PartId> = self.iter().map(|(_, v)| v.part).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Histogram of palette usage (index → count).
    pub fn color_histogram(&self) -> [u32; 256] {
        let mut h = [0u32; 256];
        for (_, v) in self.iter() {
            h[v.color as usize] += 1;
        }
        h
    }
}

impl PartialEq for VoxelModel {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size
            && self.count == other.count
            && self.iter().all(|(p, v)| other.get(p) == v)
    }
}
