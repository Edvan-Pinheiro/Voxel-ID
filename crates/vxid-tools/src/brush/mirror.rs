//! MagicaVoxel-style mirror mode.

use super::BrushHit;
use crate::geom::mirror_in_aabb;
use glam::IVec3;
use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};
use vxid_core::math::{Axis, IAabb};

/// Mirror mode: every edit is replicated across the center plane(s) of the
/// model bounds for each enabled axis (all combinations, up to 8 copies).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Mirror {
    /// Mirror across the YZ center plane.
    pub x: bool,
    /// Mirror across the XZ center plane.
    pub y: bool,
    /// Mirror across the XY center plane.
    pub z: bool,
}

impl Mirror {
    /// No mirroring.
    pub const NONE: Mirror = Mirror {
        x: false,
        y: false,
        z: false,
    };

    /// Creates a mirror configuration.
    pub const fn new(x: bool, y: bool, z: bool) -> Self {
        Self { x, y, z }
    }

    /// `true` if mirroring is enabled on `axis`.
    #[inline]
    pub const fn enabled(&self, axis: Axis) -> bool {
        match axis {
            Axis::X => self.x,
            Axis::Y => self.y,
            Axis::Z => self.z,
        }
    }

    /// `true` if at least one axis is enabled.
    #[inline]
    pub const fn is_active(&self) -> bool {
        self.x || self.y || self.z
    }

    /// Enabled axes, in X, Y, Z order.
    pub fn axes(&self) -> impl Iterator<Item = Axis> + '_ {
        Axis::ALL.into_iter().filter(|a| self.enabled(*a))
    }

    /// `p` and all its mirror images inside `bounds` (original first, no duplicates).
    pub fn images(&self, p: IVec3, bounds: &IAabb) -> Vec<IVec3> {
        let mut out = vec![p];
        for axis in self.axes() {
            for i in 0..out.len() {
                let q = mirror_in_aabb(out[i], bounds, axis);
                if !out.contains(&q) {
                    out.push(q);
                }
            }
        }
        out
    }

    /// Expands a list of positions with their mirror images, removing
    /// duplicates while preserving first-seen order.
    pub fn expand(&self, positions: impl IntoIterator<Item = IVec3>, bounds: &IAabb) -> Vec<IVec3> {
        let mut seen = FxHashSet::default();
        let mut out = Vec::new();
        for p in positions {
            for q in self.images(p, bounds) {
                if seen.insert(q) {
                    out.push(q);
                }
            }
        }
        out
    }

    /// A brush hit and all its mirror images: the voxel is mirrored and the
    /// face flipped when it is perpendicular to a mirrored axis.
    pub fn hit_images(&self, hit: BrushHit, bounds: &IAabb) -> Vec<BrushHit> {
        let mut out = vec![hit];
        for axis in self.axes() {
            for i in 0..out.len() {
                let h = out[i];
                let face = if h.face.axis() == axis {
                    h.face.opposite()
                } else {
                    h.face
                };
                let m = BrushHit::new(mirror_in_aabb(h.voxel, bounds, axis), face);
                if !out.contains(&m) {
                    out.push(m);
                }
            }
        }
        out
    }
}
