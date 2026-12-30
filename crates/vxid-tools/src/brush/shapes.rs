//! Shape rasterizers. Every function returns voxel coordinates (deterministic
//! order, no duplicates) and knows nothing about models: clipping and mode
//! handling are done by [`super::stroke`].
//!
//! Round shapes are *fitted in a box*: a cell belongs to the shape when its
//! **center** lies inside the ellipsoid / ellipse inscribed in the box, which
//! is how MagicaVoxel's sphere and circle brushes behave when dragging.

use crate::geom::{plane_neighbors_4, NEIGHBORS_6};
use glam::{IVec3, Vec3};
use rustc_hash::FxHashSet;
use vxid_core::math::{Axis, IAabb};

/// Small tolerance so that cells exactly on the surface are included.
const EPS: f32 = 1e-4;

/// 3D line between `a` and `b`, both endpoints included.
///
/// Integer DDA along the dominant axis: the result has exactly
/// `max(|b - a|) + 1` cells and consecutive cells differ by at most one step
/// on every axis (26-connected), like a 3D Bresenham line.
pub fn line(a: IVec3, b: IVec3) -> Vec<IVec3> {
    let d = b - a;
    let n = d.abs().max_element();
    if n == 0 {
        return vec![a];
    }
    let n64 = n as i64;
    // Rounds num / den to the nearest integer, ties away from zero.
    let round_div = |num: i64| -> i32 {
        let q = (2 * num.abs() + n64) / (2 * n64);
        (q * num.signum()) as i32
    };
    (0..=n as i64)
        .map(|i| {
            a + IVec3::new(
                round_div(d.x as i64 * i),
                round_div(d.y as i64 * i),
                round_div(d.z as i64 * i),
            )
        })
        .collect()
}

/// Solid box spanning the two (inclusive) corners.
pub fn box_filled(a: IVec3, b: IVec3) -> Vec<IVec3> {
    IAabb::from_corners(a, b).iter().collect()
}

/// Surface shell of the box spanning the two (inclusive) corners.
pub fn box_hollow(a: IVec3, b: IVec3) -> Vec<IVec3> {
    let bx = IAabb::from_corners(a, b);
    let last = bx.max - IVec3::ONE;
    bx.iter()
        .filter(|p| (0..3).any(|i| p[i] == bx.min[i] || p[i] == last[i]))
        .collect()
}

/// Box spanning two corners, filled or hollow.
pub fn cuboid(a: IVec3, b: IVec3, hollow: bool) -> Vec<IVec3> {
    if hollow {
        box_hollow(a, b)
    } else {
        box_filled(a, b)
    }
}

/// `true` if the center of cell `p` lies inside the ellipsoid inscribed in `bx`.
/// Only the axes listed in `axes` are tested (lets the same code do 2D discs).
fn inside_inscribed(p: IVec3, bx: &IAabb, axes: &[usize]) -> bool {
    let c = bx.center();
    let r = bx.size().as_vec3() * 0.5;
    let q = p.as_vec3() + Vec3::splat(0.5) - c;
    let s: f32 = axes.iter().map(|&i| (q[i] / r[i]).powi(2)).sum();
    s <= 1.0 + EPS
}

/// Keeps the cells of `cells` that have at least one neighbour (among
/// `offsets`) outside the set: the shell of a solid shape.
pub fn shell(cells: Vec<IVec3>, offsets: &[IVec3]) -> Vec<IVec3> {
    let set: FxHashSet<IVec3> = cells.iter().copied().collect();
    cells
        .into_iter()
        .filter(|p| offsets.iter().any(|d| !set.contains(&(*p + *d))))
        .collect()
}

/// Ellipsoid inscribed in the box spanning the two (inclusive) corners.
/// A cube box gives a sphere. `hollow` keeps only the 6-connected shell.
pub fn ellipsoid(a: IVec3, b: IVec3, hollow: bool) -> Vec<IVec3> {
    let bx = IAabb::from_corners(a, b);
    let cells: Vec<IVec3> = bx
        .iter()
        .filter(|p| inside_inscribed(*p, &bx, &[0, 1, 2]))
        .collect();
    if hollow {
        shell(cells, &NEIGHBORS_6)
    } else {
        cells
    }
}

/// Sphere of the given `radius` centered on voxel `center`: the ellipsoid
/// inscribed in the cube `[center - radius, center + radius]` (edge `2r + 1`).
/// `radius = 0` gives the single center voxel, `radius = 1` gives 19 voxels.
pub fn sphere(center: IVec3, radius: i32, hollow: bool) -> Vec<IVec3> {
    let r = IVec3::splat(radius.max(0));
    ellipsoid(center - r, center + r, hollow)
}

/// Ellipse / disc lying in the plane perpendicular to `axis` that contains
/// `a`, inscribed in the rectangle spanned by `a` and `b` projected on that
/// plane. `hollow` keeps only the 4-connected ring.
pub fn ellipse(a: IVec3, b: IVec3, axis: Axis, hollow: bool) -> Vec<IVec3> {
    let mut b2 = b;
    b2[axis.index()] = a[axis.index()];
    let bx = IAabb::from_corners(a, b2);
    let (u, v) = axis.others();
    let cells: Vec<IVec3> = bx
        .iter()
        .filter(|p| inside_inscribed(*p, &bx, &[u.index(), v.index()]))
        .collect();
    if hollow {
        shell(cells, &plane_neighbors_4(axis))
    } else {
        cells
    }
}

/// Circle of `radius` around `center` in the plane perpendicular to `axis`
/// (disc when `filled`, 4-connected ring otherwise).
pub fn circle(center: IVec3, radius: i32, axis: Axis, filled: bool) -> Vec<IVec3> {
    let (u, v) = axis.others();
    let r = radius.max(0);
    let d = u.unit() * r + v.unit() * r;
    ellipse(center - d, center + d, axis, !filled)
}

/// Elliptic cylinder fitted in the box spanned by the two corners, with its
/// axis along `axis`. `hollow` keeps the 6-connected shell (tube + caps).
pub fn cylinder(a: IVec3, b: IVec3, axis: Axis, hollow: bool) -> Vec<IVec3> {
    let bx = IAabb::from_corners(a, b);
    let (u, v) = axis.others();
    let cells: Vec<IVec3> = bx
        .iter()
        .filter(|p| inside_inscribed(*p, &bx, &[u.index(), v.index()]))
        .collect();
    if hollow {
        shell(cells, &NEIGHBORS_6)
    } else {
        cells
    }
}
