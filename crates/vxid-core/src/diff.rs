//! Reversible voxel change sets.

use crate::math::IAabb;
use crate::voxel::{Voxel, VoxelModel, CHUNK_MASK, CHUNK_SIZE};
use glam::IVec3;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};

/// A set of voxel changes `position → (before, after)`.
///
/// Diffs are the currency between tools and the document: tools *produce* diffs
/// without mutating anything, the document applies them through an undoable
/// command, and the renderer re-meshes [`VoxelDiff::touched_chunks`].
///
/// Recording the same position twice keeps the **first** `before` and the
/// **last** `after`, so a whole brush stroke collapses into one diff.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VoxelDiff {
    changes: FxHashMap<IVec3, (Voxel, Voxel)>,
}

impl VoxelDiff {
    /// Empty diff.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of changed positions.
    #[inline]
    pub fn len(&self) -> usize {
        self.changes.len()
    }

    /// `true` if nothing changes.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// Records that `p` should become `after`, reading `before` from `model`.
    /// No-op changes are dropped.
    pub fn record(&mut self, model: &VoxelModel, p: IVec3, after: Voxel) {
        let before = self.changes.get(&p).map_or_else(|| model.get(p), |c| c.0);
        if before == after {
            self.changes.remove(&p);
        } else {
            self.changes.insert(p, (before, after));
        }
    }

    /// Records an explicit `(before, after)` pair.
    pub fn record_raw(&mut self, p: IVec3, before: Voxel, after: Voxel) {
        let before = self.changes.get(&p).map_or(before, |c| c.0);
        if before == after {
            self.changes.remove(&p);
        } else {
            self.changes.insert(p, (before, after));
        }
    }

    /// The value `p` will have after applying, if it is part of the diff.
    #[inline]
    pub fn after(&self, p: IVec3) -> Option<Voxel> {
        self.changes.get(&p).map(|c| c.1)
    }

    /// Writes every `after` value into `model`.
    pub fn apply(&self, model: &mut VoxelModel) {
        for (p, (_, after)) in &self.changes {
            model.set(*p, *after);
        }
    }

    /// Writes every `before` value into `model`.
    pub fn revert(&self, model: &mut VoxelModel) {
        for (p, (before, _)) in &self.changes {
            model.set(*p, *before);
        }
    }

    /// Returns the inverse diff.
    pub fn inverted(&self) -> VoxelDiff {
        VoxelDiff {
            changes: self
                .changes
                .iter()
                .map(|(p, (b, a))| (*p, (*a, *b)))
                .collect(),
        }
    }

    /// Appends a later diff (`self` then `next`).
    pub fn merge(&mut self, next: &VoxelDiff) {
        for (p, (b, a)) in &next.changes {
            self.record_raw(*p, *b, *a);
        }
    }

    /// Iterates `(position, before, after)`.
    pub fn iter(&self) -> impl Iterator<Item = (IVec3, Voxel, Voxel)> + '_ {
        self.changes.iter().map(|(p, (b, a))| (*p, *b, *a))
    }

    /// Bounds of all changed positions.
    pub fn bounds(&self) -> Option<IAabb> {
        let mut it = self.changes.keys();
        let first = *it.next()?;
        let mut b = IAabb::single(first);
        for p in it {
            b.include(*p);
        }
        Some(b)
    }

    /// Chunk keys whose mesh must be rebuilt: the chunks containing a change,
    /// plus neighbours when a change lies on a chunk border (face culling and
    /// ambient occlusion read one voxel across the border).
    pub fn touched_chunks(&self) -> FxHashSet<IVec3> {
        let mut set = FxHashSet::default();
        for p in self.changes.keys() {
            let key = VoxelModel::chunk_key_of(*p);
            let local = *p & IVec3::splat(CHUNK_MASK);
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let d = IVec3::new(dx, dy, dz);
                        let border_ok = (0..3).all(|a| match d[a] {
                            -1 => local[a] == 0,
                            1 => local[a] == CHUNK_SIZE - 1,
                            _ => true,
                        });
                        if border_ok {
                            set.insert(key + d);
                        }
                    }
                }
            }
        }
        set
    }

    /// Approximate heap usage in bytes (for history memory budgeting).
    pub fn memory_bytes(&self) -> usize {
        self.changes.capacity()
            * (std::mem::size_of::<IVec3>() + 2 * std::mem::size_of::<Voxel>() + 8)
    }
}
