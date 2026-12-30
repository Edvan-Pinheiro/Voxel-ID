//! Chunked bit-set of voxel coordinates.

use super::{join_coord, split_coord, CHUNK_VOLUME};
use crate::math::IAabb;
use glam::IVec3;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

const WORDS: usize = CHUNK_VOLUME / 64;

/// A sparse set of voxel coordinates stored as one 512-byte bitmap per chunk.
///
/// Used for selections and for any "group of voxels" concept. Set operations
/// (union, subtract, intersect) work word-by-word and are therefore very fast.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoxelMask {
    chunks: FxHashMap<IVec3, Box<[u64]>>,
    count: usize,
}

impl VoxelMask {
    /// Empty mask.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of voxels in the set.
    #[inline]
    pub fn len(&self) -> usize {
        self.count
    }

    /// `true` if the set is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Membership test.
    #[inline]
    pub fn contains(&self, p: IVec3) -> bool {
        let (key, i) = split_coord(p);
        self.chunks
            .get(&key)
            .is_some_and(|w| w[i >> 6] & (1u64 << (i & 63)) != 0)
    }

    /// Adds `p`; returns `true` if it was not present.
    pub fn insert(&mut self, p: IVec3) -> bool {
        let (key, i) = split_coord(p);
        let words = self
            .chunks
            .entry(key)
            .or_insert_with(|| vec![0u64; WORDS].into_boxed_slice());
        let bit = 1u64 << (i & 63);
        let added = words[i >> 6] & bit == 0;
        words[i >> 6] |= bit;
        if added {
            self.count += 1;
        }
        added
    }

    /// Removes `p`; returns `true` if it was present.
    pub fn remove(&mut self, p: IVec3) -> bool {
        let (key, i) = split_coord(p);
        let Some(words) = self.chunks.get_mut(&key) else {
            return false;
        };
        let bit = 1u64 << (i & 63);
        let present = words[i >> 6] & bit != 0;
        words[i >> 6] &= !bit;
        if present {
            self.count -= 1;
            if words.iter().all(|w| *w == 0) {
                self.chunks.remove(&key);
            }
        }
        present
    }

    /// Toggles membership of `p`.
    pub fn toggle(&mut self, p: IVec3) {
        if !self.remove(p) {
            self.insert(p);
        }
    }

    /// Removes everything.
    pub fn clear(&mut self) {
        self.chunks.clear();
        self.count = 0;
    }

    /// Iterates all coordinates in the set (unspecified order).
    pub fn iter(&self) -> impl Iterator<Item = IVec3> + '_ {
        self.chunks.iter().flat_map(|(key, words)| {
            words
                .iter()
                .enumerate()
                .flat_map(move |(wi, &w)| BitIter(w).map(move |b| join_coord(*key, wi * 64 + b)))
        })
    }

    /// In-place union.
    pub fn union_with(&mut self, other: &VoxelMask) {
        for (key, ow) in &other.chunks {
            let words = self
                .chunks
                .entry(*key)
                .or_insert_with(|| vec![0u64; WORDS].into_boxed_slice());
            for (a, b) in words.iter_mut().zip(ow.iter()) {
                *a |= *b;
            }
        }
        self.recount();
    }

    /// In-place difference (`self \ other`).
    pub fn subtract(&mut self, other: &VoxelMask) {
        for (key, ow) in &other.chunks {
            if let Some(words) = self.chunks.get_mut(key) {
                for (a, b) in words.iter_mut().zip(ow.iter()) {
                    *a &= !*b;
                }
            }
        }
        self.chunks.retain(|_, w| w.iter().any(|x| *x != 0));
        self.recount();
    }

    /// In-place intersection.
    pub fn intersect_with(&mut self, other: &VoxelMask) {
        self.chunks
            .retain(|key, words| match other.chunks.get(key) {
                Some(ow) => {
                    for (a, b) in words.iter_mut().zip(ow.iter()) {
                        *a &= *b;
                    }
                    words.iter().any(|x| *x != 0)
                }
                None => false,
            });
        self.recount();
    }

    /// Tight bounds of the set.
    pub fn bounds(&self) -> Option<IAabb> {
        let mut it = self.iter();
        let first = it.next()?;
        let mut b = IAabb::single(first);
        for p in it {
            b.min = b.min.min(p);
            b.max = b.max.max(p + IVec3::ONE);
        }
        Some(b)
    }

    /// Inserts every voxel of a box.
    pub fn insert_box(&mut self, b: &IAabb) {
        for p in b.iter() {
            self.insert(p);
        }
    }

    fn recount(&mut self) {
        self.count = self
            .chunks
            .values()
            .map(|w| w.iter().map(|x| x.count_ones() as usize).sum::<usize>())
            .sum();
    }
}

impl FromIterator<IVec3> for VoxelMask {
    fn from_iter<T: IntoIterator<Item = IVec3>>(iter: T) -> Self {
        let mut m = VoxelMask::new();
        for p in iter {
            m.insert(p);
        }
        m
    }
}

/// Iterates the indices of set bits of a word.
struct BitIter(u64);

impl Iterator for BitIter {
    type Item = usize;
    #[inline]
    fn next(&mut self) -> Option<usize> {
        if self.0 == 0 {
            return None;
        }
        let tz = self.0.trailing_zeros() as usize;
        self.0 &= self.0 - 1;
        Some(tz)
    }
}
