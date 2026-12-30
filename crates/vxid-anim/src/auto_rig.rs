//! Automatic rigging.
//!
//! Default behaviour is intentionally simple (the user asked for an automatic,
//! editable rig):
//!
//! 1. Build a **contact graph** between voxel parts — two parts touch when a
//!    voxel of one is face-adjacent to a voxel of the other.
//! 2. Breadth-first search from the static body (part 0, or the biggest part)
//!    gives each bone the parent it touches the most.
//! 3. A bone's **pivot** is the centroid of its contact surface with the parent
//!    (a shoulder for an arm, a hip for a leg). Without contact, the pivot is the
//!    bottom-center of the part.

use crate::rig::{BoneKind, Rig};
use crate::BoneId;
use glam::{IVec3, Vec3};
use rustc_hash::FxHashMap;
use std::collections::VecDeque;
use vxid_core::math::Face;
use vxid_core::voxel::{PartId, VoxelModel};

/// Contact statistics between two parts.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Contact {
    /// Number of touching voxel faces.
    pub faces: u32,
    /// Sum of contact face centers (divide by `faces` for the centroid).
    pub sum: Vec3,
}

impl Contact {
    /// Centroid of the contact surface.
    pub fn centroid(&self) -> Vec3 {
        if self.faces == 0 {
            Vec3::ZERO
        } else {
            self.sum / self.faces as f32
        }
    }
}

/// Undirected contact graph keyed by `(min part, max part)`.
pub fn contact_graph(model: &VoxelModel) -> FxHashMap<(PartId, PartId), Contact> {
    let mut g: FxHashMap<(PartId, PartId), Contact> = FxHashMap::default();
    for (p, v) in model.iter() {
        // Only look at positive neighbours so each face pair is counted once.
        for f in [Face::PosX, Face::PosY, Face::PosZ] {
            let q = p + f.normal();
            let w = model.get(q);
            if w.is_empty() || w.part == v.part {
                continue;
            }
            let key = (v.part.min(w.part), v.part.max(w.part));
            let c = g.entry(key).or_default();
            c.faces += 1;
            c.sum += p.as_vec3() + Vec3::splat(0.5) + f.normal().as_vec3() * 0.5;
        }
    }
    g
}

/// Bottom-center of a part's voxels (fallback pivot).
pub fn bottom_center(model: &VoxelModel, part: PartId) -> Option<Vec3> {
    let mut min = IVec3::MAX;
    let mut max = IVec3::MIN;
    let mut any = false;
    for (p, _) in model.iter_part(part) {
        min = min.min(p);
        max = max.max(p + IVec3::ONE);
        any = true;
    }
    any.then(|| {
        let c = (min.as_vec3() + max.as_vec3()) * 0.5;
        Vec3::new(c.x, c.y, min.z as f32)
    })
}

/// Suggested pivot of `part` given its parent part.
pub fn suggest_pivot(model: &VoxelModel, part: PartId, parent: PartId) -> Vec3 {
    let graph = contact_graph(model);
    let key = (part.min(parent), part.max(parent));
    match graph.get(&key) {
        Some(c) if c.faces > 0 => c.centroid(),
        _ => bottom_center(model, part).unwrap_or(Vec3::ZERO),
    }
}

/// What [`auto_rig`] changed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutoRigReport {
    /// `(bone, new parent, new pivot)` for every processed bone.
    pub assignments: Vec<(BoneId, Option<BoneId>, Vec3)>,
}

/// Computes the automatic hierarchy and pivots without mutating the rig.
pub fn plan_auto_rig(model: &VoxelModel, rig: &Rig) -> AutoRigReport {
    let graph = contact_graph(model);
    let part_bones: Vec<(PartId, BoneId)> = rig
        .bones()
        .iter()
        .filter(|b| b.kind == BoneKind::Part)
        .map(|b| (b.part, b.id))
        .collect();
    let bone_of = |part: PartId| part_bones.iter().find(|(p, _)| *p == part).map(|(_, b)| *b);

    // Adjacency list with contact weights.
    let mut adj: FxHashMap<PartId, Vec<(PartId, u32)>> = FxHashMap::default();
    for ((a, b), c) in &graph {
        adj.entry(*a).or_default().push((*b, c.faces));
        adj.entry(*b).or_default().push((*a, c.faces));
    }
    for list in adj.values_mut() {
        // Strongest contact first → BFS picks the most attached parent.
        list.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
    }

    // Root: the body (part 0) if it has voxels, otherwise the largest part.
    let mut counts: FxHashMap<PartId, usize> = FxHashMap::default();
    for (_, v) in model.iter() {
        *counts.entry(v.part).or_default() += 1;
    }
    let root = if counts.contains_key(&0) {
        Some(0)
    } else {
        counts
            .iter()
            .max_by_key(|(p, n)| (**n, std::cmp::Reverse(**p)))
            .map(|(p, _)| *p)
    };

    let mut parent_of: FxHashMap<PartId, Option<PartId>> = FxHashMap::default();
    let mut queue = VecDeque::new();
    if let Some(r) = root {
        parent_of.insert(r, None);
        queue.push_back(r);
    }
    while let Some(cur) = queue.pop_front() {
        for (n, _) in adj.get(&cur).into_iter().flatten() {
            if !parent_of.contains_key(n) {
                parent_of.insert(*n, Some(cur));
                queue.push_back(*n);
            }
        }
    }

    let mut report = AutoRigReport::default();
    for (part, bone) in &part_bones {
        let parent_part = parent_of.get(part).copied().flatten();
        let parent_bone = parent_part.and_then(bone_of);
        let pivot = match parent_part {
            Some(pp) => {
                let key = ((*part).min(pp), (*part).max(pp));
                graph
                    .get(&key)
                    .map(|c| c.centroid())
                    .unwrap_or_else(|| bottom_center(model, *part).unwrap_or(Vec3::ZERO))
            }
            None => bottom_center(model, *part)
                .or_else(|| rig.get(*bone).map(|b| b.pivot))
                .unwrap_or(Vec3::ZERO),
        };
        report.assignments.push((*bone, parent_bone, pivot));
    }
    report
}

/// Applies [`plan_auto_rig`] to the rig. Helper bones are left untouched.
pub fn auto_rig(model: &VoxelModel, rig: &mut Rig) -> AutoRigReport {
    let report = plan_auto_rig(model, rig);
    for (bone, parent, pivot) in &report.assignments {
        // Cycles are impossible (BFS tree) but stay defensive.
        let _ = rig.set_parent(*bone, *parent);
        if let Some(b) = rig.get_mut(*bone) {
            b.pivot = *pivot;
        }
    }
    report
}
