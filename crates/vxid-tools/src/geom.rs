//! Integer geometry helpers shared by the tools: neighbourhoods, 90° rotations,
//! flips and wrapping inside boxes.

use glam::IVec3;
use serde::{Deserialize, Serialize};
use vxid_core::math::{Axis, IAabb};

/// The six face-adjacent neighbour offsets (6-neighbourhood).
pub const NEIGHBORS_6: [IVec3; 6] = [
    IVec3::new(1, 0, 0),
    IVec3::new(-1, 0, 0),
    IVec3::new(0, 1, 0),
    IVec3::new(0, -1, 0),
    IVec3::new(0, 0, 1),
    IVec3::new(0, 0, -1),
];

/// The four in-plane neighbour offsets of the plane perpendicular to `axis`.
pub fn plane_neighbors_4(axis: Axis) -> [IVec3; 4] {
    let (u, v) = axis.others();
    [u.unit(), -u.unit(), v.unit(), -v.unit()]
}

/// Direction of a quarter turn, using the right-hand rule around the
/// rotation axis (`Ccw` = counter-clockwise when looking down the axis from
/// its positive side, e.g. from above for Z).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Rotation {
    /// Clockwise quarter turn (-90°).
    Cw,
    /// Counter-clockwise quarter turn (+90°).
    #[default]
    Ccw,
}

impl Rotation {
    /// The opposite quarter turn.
    #[inline]
    pub const fn inverse(self) -> Rotation {
        match self {
            Rotation::Cw => Rotation::Ccw,
            Rotation::Ccw => Rotation::Cw,
        }
    }
}

/// Size of a box after a quarter turn around `axis` (the two other
/// dimensions are swapped).
#[inline]
pub fn rotated_size(size: IVec3, axis: Axis) -> IVec3 {
    let (u, v) = axis.others();
    let mut s = size;
    s[u.index()] = size[v.index()];
    s[v.index()] = size[u.index()];
    s
}

/// Rotates the local coordinate `p` of a box `[0, size)` by a quarter turn
/// around `axis`. The result lies in `[0, rotated_size(size, axis))`.
///
/// With `(u, v) = axis.others()`:
/// * `Ccw`: `u' = size.v - 1 - v`, `v' = u`
/// * `Cw` : `u' = v`, `v' = size.u - 1 - u`
#[inline]
pub fn rotate_in_box(p: IVec3, size: IVec3, axis: Axis, rot: Rotation) -> IVec3 {
    let (u, v) = axis.others();
    let (ui, vi) = (u.index(), v.index());
    let mut q = p;
    match rot {
        Rotation::Ccw => {
            q[ui] = size[vi] - 1 - p[vi];
            q[vi] = p[ui];
        }
        Rotation::Cw => {
            q[ui] = p[vi];
            q[vi] = size[ui] - 1 - p[ui];
        }
    }
    q
}

/// Flips the local coordinate `p` of a box `[0, size)` along `axis`.
#[inline]
pub fn flip_in_box(p: IVec3, size: IVec3, axis: Axis) -> IVec3 {
    let a = axis.index();
    let mut q = p;
    q[a] = size[a] - 1 - p[a];
    q
}

/// Mirrors the world coordinate `p` across the center plane of `b` along `axis`.
#[inline]
pub fn mirror_in_aabb(p: IVec3, b: &IAabb, axis: Axis) -> IVec3 {
    let a = axis.index();
    let mut q = p;
    q[a] = b.min[a] + b.max[a] - 1 - p[a];
    q
}

/// Wraps `p` into `b` (toroidal topology). `b` must not be empty.
#[inline]
pub fn wrap_in_aabb(p: IVec3, b: &IAabb) -> IVec3 {
    let s = b.size();
    let mut q = p;
    for a in 0..3 {
        q[a] = b.min[a] + (p[a] - b.min[a]).rem_euclid(s[a].max(1));
    }
    q
}

/// Component-wise floor division by 2.
#[inline]
pub fn floor_half(v: IVec3) -> IVec3 {
    IVec3::new(v.x.div_euclid(2), v.y.div_euclid(2), v.z.div_euclid(2))
}
