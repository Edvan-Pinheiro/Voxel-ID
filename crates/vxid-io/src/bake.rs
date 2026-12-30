//! Baking poses into voxels.
//!
//! Formats without bones (MagicaVoxel) store animation as one voxel model per
//! frame. [`pose_voxels`] produces such a model by transforming every animated
//! part with its bone matrix. It uses **inverse mapping**: every target cell of
//! the transformed bounds samples the source voxel under its center
//! (nearest neighbour), so rotated or scaled parts never get holes.

use glam::{IVec3, Mat4, Vec3};
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;
use vxid_anim::clip::AnimationClip;
use vxid_anim::pose::Pose;
use vxid_core::math::IAabb;
use vxid_core::voxel::{PartId, Voxel};
use vxid_doc::Document;

/// Above this many target cells a part falls back to forward mapping.
const MAX_INVERSE_CELLS: u64 = 1 << 26;

/// Voxels of `doc` posed by `pose`, sorted by `(z, y, x)`.
///
/// The static body and parts without a (live) bone are copied unchanged;
/// animated parts are resampled and drawn on top, in part id order.
/// Parts whose matrix is singular (e.g. scale 0) disappear.
pub fn pose_voxels(doc: &Document, pose: &Pose) -> Vec<(IVec3, Voxel)> {
    let mats = doc.rig.part_matrices(pose);
    let mut out: FxHashMap<IVec3, Voxel> = FxHashMap::default();
    let mut moving: BTreeMap<PartId, (Mat4, IAabb)> = BTreeMap::new();
    for (p, v) in doc.model.iter() {
        match mats.get(&v.part) {
            Some(m) if !m.abs_diff_eq(Mat4::IDENTITY, 1e-6) => {
                moving
                    .entry(v.part)
                    .and_modify(|(_, b)| b.include(p))
                    .or_insert((*m, IAabb::single(p)));
            }
            _ => {
                out.insert(p, v);
            }
        }
    }
    for (part, (m, bounds)) in moving {
        let det = m.determinant();
        if !det.is_finite() || det.abs() < 1e-6 {
            continue;
        }
        let inv = m.inverse();
        let (lo, hi) = transformed_bounds(&m, &bounds);
        let size = (hi - lo).max(IVec3::ZERO);
        let cells = size.x as u64 * size.y as u64 * size.z as u64;
        if cells > MAX_INVERSE_CELLS {
            // Forward mapping (may leave holes, but bounded work).
            for (p, v) in doc.model.iter_part(part) {
                let t = m
                    .transform_point3(p.as_vec3() + Vec3::splat(0.5))
                    .floor()
                    .as_ivec3();
                out.insert(t, v);
            }
            continue;
        }
        for t in IAabb::new(lo, hi).iter() {
            let s = inv.transform_point3(t.as_vec3() + Vec3::splat(0.5)).floor();
            if !s.is_finite() {
                continue;
            }
            let s = s.as_ivec3();
            let v = doc.model.get(s);
            if !v.is_empty() && v.part == part {
                out.insert(t, v);
            }
        }
    }
    let mut v: Vec<(IVec3, Voxel)> = out.into_iter().collect();
    v.sort_unstable_by_key(|(p, _)| (p.z, p.y, p.x));
    v
}

/// Voxels of `doc` posed by `clip` at `frame` (see [`pose_voxels`]).
pub fn clip_frame_voxels(doc: &Document, clip: &AnimationClip, frame: f32) -> Vec<(IVec3, Voxel)> {
    pose_voxels(doc, &clip.evaluate(&doc.rig, frame))
}

/// Integer cell bounds `[lo, hi)` covering a voxel box transformed by `m`.
fn transformed_bounds(m: &Mat4, b: &IAabb) -> (IVec3, IVec3) {
    let (a, c) = (b.min.as_vec3(), b.max.as_vec3());
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for i in 0..8 {
        let p = Vec3::new(
            if i & 1 == 0 { a.x } else { c.x },
            if i & 2 == 0 { a.y } else { c.y },
            if i & 4 == 0 { a.z } else { c.z },
        );
        let q = m.transform_point3(p);
        lo = lo.min(q);
        hi = hi.max(q);
    }
    let limit = Vec3::splat(4.0 * vxid_core::voxel::MAX_DIMENSION as f32);
    let lo = lo.clamp(-limit, limit).floor().as_ivec3();
    let hi = hi.clamp(-limit, limit).ceil().as_ivec3();
    (lo, hi)
}
