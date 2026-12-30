//! Generic bounded flood fill (breadth-first search).
//!
//! Used by the magic wand, face brush and fill brush. The caller supplies the
//! acceptance predicate (which must include any bounds check) and the
//! neighbourhood; the search stops after `max_voxels` cells and reports it.

use crate::geom::{plane_neighbors_4, NEIGHBORS_6};
use glam::IVec3;
use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use vxid_core::math::Axis;

/// Default safety limit on the number of cells a flood fill may visit
/// (enough for a full 160³ volume).
pub const DEFAULT_MAX_VOXELS: usize = 1 << 22;

/// Which cells are considered connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Connectivity {
    /// 3D: the six face neighbours.
    #[default]
    Volume,
    /// 2D: the four in-plane neighbours of the plane perpendicular to the axis.
    Plane(Axis),
}

impl Connectivity {
    /// Neighbour offsets of this connectivity.
    pub fn offsets(self) -> Vec<IVec3> {
        match self {
            Connectivity::Volume => NEIGHBORS_6.to_vec(),
            Connectivity::Plane(axis) => plane_neighbors_4(axis).to_vec(),
        }
    }
}

/// Result of a flood fill.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FloodRegion {
    /// Accepted cells in BFS order (the seed first).
    pub cells: Vec<IVec3>,
    /// `true` if the search stopped because the safety limit was reached.
    pub truncated: bool,
}

impl FloodRegion {
    /// Number of cells.
    #[inline]
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// `true` if no cell was accepted.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }
}

/// Breadth-first flood fill from `seed`.
///
/// A cell is part of the region when `accept(cell)` returns `true` and it is
/// connected to the seed through accepted cells. At most `max_voxels` cells
/// are returned; if more would be reachable, `truncated` is set.
pub fn flood(
    seed: IVec3,
    connectivity: Connectivity,
    max_voxels: usize,
    mut accept: impl FnMut(IVec3) -> bool,
) -> FloodRegion {
    let mut out = FloodRegion::default();
    if max_voxels == 0 || !accept(seed) {
        return out;
    }
    let offsets = connectivity.offsets();
    let mut visited = FxHashSet::default();
    let mut queue = VecDeque::new();
    visited.insert(seed);
    queue.push_back(seed);
    while let Some(p) = queue.pop_front() {
        out.cells.push(p);
        for d in &offsets {
            let q = p + *d;
            if !visited.insert(q) || !accept(q) {
                continue;
            }
            if out.cells.len() + queue.len() >= max_voxels {
                out.truncated = true;
                continue;
            }
            queue.push_back(q);
        }
    }
    out
}
