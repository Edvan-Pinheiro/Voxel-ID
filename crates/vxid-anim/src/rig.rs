//! The rig: a hierarchy of bones, each owning a voxel part and an anchor pivot.

use crate::pose::{BonePose, Pose};
use crate::BoneId;
use glam::{Mat4, Vec3};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use vxid_core::id::IdAllocator;
use vxid_core::voxel::PartId;

/// What a bone represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum BoneKind {
    /// Owns a group of voxels (an "animated part").
    #[default]
    Part,
    /// A helper / control point without voxels, used to move its children
    /// together (e.g. a "hips" control for both legs).
    Helper,
}

/// A bone of the rig.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bone {
    /// Unique id.
    pub id: BoneId,
    /// Display name.
    pub name: String,
    /// Kind.
    pub kind: BoneKind,
    /// Parent bone (`None` = attached to the static body / world).
    pub parent: Option<BoneId>,
    /// Voxel part owned by this bone (equal to `id` for [`BoneKind::Part`], 0 for helpers).
    pub part: PartId,
    /// Anchor point (rotation / scale origin) in model voxel space.
    pub pivot: Vec3,
    /// Display color (RGB) of the bone in the viewport / outliner.
    pub color: [u8; 3],
    /// Viewport visibility of the bone's voxels.
    pub visible: bool,
    /// Locked bones cannot be posed.
    pub locked: bool,
}

impl Bone {
    /// Pivot-relative local matrix of a pose: `T(pivot)·T(loc)·R·S·T(-pivot)`.
    pub fn local_matrix(&self, pose: &BonePose) -> Mat4 {
        Mat4::from_translation(self.pivot + pose.location)
            * Mat4::from_quat(pose.rotation_quat())
            * Mat4::from_scale(pose.scale)
            * Mat4::from_translation(-self.pivot)
    }
}

/// Errors returned by rig editing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RigError {
    /// Unknown bone.
    #[error("bone not found")]
    NotFound,
    /// Reparenting would create a cycle.
    #[error("operation would create a cycle in the hierarchy")]
    Cycle,
    /// Too many bones for the 16-bit part ids.
    #[error("too many bones")]
    Full,
}

/// Collection of bones.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rig {
    bones: Vec<Bone>,
    ids: IdAllocator,
}

impl Default for Rig {
    fn default() -> Self {
        Self {
            bones: Vec::new(),
            ids: IdAllocator::starting_at(1),
        }
    }
}

/// Pleasant distinct colors assigned to new bones.
const BONE_COLORS: [[u8; 3]; 8] = [
    [56, 217, 245],
    [255, 154, 46],
    [120, 220, 110],
    [235, 95, 120],
    [170, 130, 255],
    [255, 220, 80],
    [80, 160, 255],
    [255, 120, 200],
];

impl Rig {
    /// Empty rig.
    pub fn new() -> Self {
        Self::default()
    }

    /// All bones (creation order).
    #[inline]
    pub fn bones(&self) -> &[Bone] {
        &self.bones
    }

    /// Mutable slice of all bones (creation order).
    #[inline]
    pub fn bones_mut(&mut self) -> &mut [Bone] {
        &mut self.bones
    }

    /// Number of bones.
    #[inline]
    pub fn len(&self) -> usize {
        self.bones.len()
    }

    /// `true` if the rig has no bones.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.bones.is_empty()
    }

    /// Bone by id.
    pub fn get(&self, id: BoneId) -> Option<&Bone> {
        self.bones.iter().find(|b| b.id == id)
    }

    /// Mutable bone by id.
    pub fn get_mut(&mut self, id: BoneId) -> Option<&mut Bone> {
        self.bones.iter_mut().find(|b| b.id == id)
    }

    /// Bone owning a voxel part.
    pub fn bone_for_part(&self, part: PartId) -> Option<&Bone> {
        if part == 0 {
            return None;
        }
        self.bones
            .iter()
            .find(|b| b.kind == BoneKind::Part && b.part == part)
    }

    /// Bone by name.
    pub fn find_by_name(&self, name: &str) -> Option<&Bone> {
        self.bones.iter().find(|b| b.name == name)
    }

    /// Creates a bone and returns its id. Part bones own the part id equal to their id.
    pub fn add_bone(
        &mut self,
        name: impl Into<String>,
        kind: BoneKind,
        parent: Option<BoneId>,
        pivot: Vec3,
    ) -> Result<BoneId, RigError> {
        if let Some(p) = parent {
            self.get(p).ok_or(RigError::NotFound)?;
        }
        let raw = self.ids.alloc();
        if raw > PartId::MAX as u32 {
            return Err(RigError::Full);
        }
        let id = BoneId(raw);
        let name = self.unique_name(&name.into());
        let color = BONE_COLORS[(raw as usize - 1) % BONE_COLORS.len()];
        self.bones.push(Bone {
            id,
            name,
            kind,
            parent,
            part: if kind == BoneKind::Part {
                raw as PartId
            } else {
                0
            },
            pivot,
            color,
            visible: true,
            locked: false,
        });
        Ok(id)
    }

    /// Re-inserts a previously removed bone (undo support). Keeps its id.
    pub fn restore_bone(&mut self, bone: Bone, index: usize) {
        self.ids.observe(bone.id.0);
        let index = index.min(self.bones.len());
        self.bones.insert(index, bone);
    }

    /// Removes a bone; its children are re-parented to its parent.
    /// Returns the removed bone, its index and the list of re-parented children.
    pub fn remove_bone(&mut self, id: BoneId) -> Result<(Bone, usize, Vec<BoneId>), RigError> {
        let index = self
            .bones
            .iter()
            .position(|b| b.id == id)
            .ok_or(RigError::NotFound)?;
        let bone = self.bones.remove(index);
        let mut children = Vec::new();
        for b in &mut self.bones {
            if b.parent == Some(id) {
                b.parent = bone.parent;
                children.push(b.id);
            }
        }
        Ok((bone, index, children))
    }

    /// Changes the parent of a bone, refusing cycles.
    pub fn set_parent(&mut self, id: BoneId, parent: Option<BoneId>) -> Result<(), RigError> {
        if let Some(p) = parent {
            if p == id || self.is_descendant(p, id) {
                return Err(RigError::Cycle);
            }
            self.get(p).ok_or(RigError::NotFound)?;
        }
        self.get_mut(id).ok_or(RigError::NotFound)?.parent = parent;
        Ok(())
    }

    /// `true` if `node` is a (transitive) child of `ancestor`.
    pub fn is_descendant(&self, node: BoneId, ancestor: BoneId) -> bool {
        let mut cur = self.get(node).and_then(|b| b.parent);
        let mut guard = 0;
        while let Some(c) = cur {
            if c == ancestor {
                return true;
            }
            cur = self.get(c).and_then(|b| b.parent);
            guard += 1;
            if guard > self.bones.len() {
                return false;
            }
        }
        false
    }

    /// Renames a bone (made unique among the *other* bones).
    pub fn rename(&mut self, id: BoneId, name: &str) -> Result<String, RigError> {
        let unique = unique_name(name, |n| {
            self.bones.iter().any(|b| b.id != id && b.name == n)
        });
        let b = self.get_mut(id).ok_or(RigError::NotFound)?;
        b.name = unique.clone();
        Ok(unique)
    }

    /// Direct children of `parent` (`None` = top level bones).
    pub fn children(&self, parent: Option<BoneId>) -> impl Iterator<Item = &Bone> {
        self.bones.iter().filter(move |b| b.parent == parent)
    }

    /// Bones ordered so that every parent precedes its children.
    pub fn hierarchy_order(&self) -> Vec<BoneId> {
        let mut out = Vec::with_capacity(self.bones.len());
        let mut stack: Vec<BoneId> = self.children(None).map(|b| b.id).collect();
        stack.reverse();
        while let Some(id) = stack.pop() {
            out.push(id);
            let mut kids: Vec<BoneId> = self.children(Some(id)).map(|b| b.id).collect();
            kids.reverse();
            stack.extend(kids);
        }
        out
    }

    /// Depth of a bone in the hierarchy (top level = 0).
    pub fn depth(&self, id: BoneId) -> usize {
        let mut d = 0;
        let mut cur = self.get(id).and_then(|b| b.parent);
        while let Some(c) = cur {
            d += 1;
            if d > self.bones.len() {
                break;
            }
            cur = self.get(c).and_then(|b| b.parent);
        }
        d
    }

    /// World (model space) matrix of every bone for `pose`.
    pub fn world_matrices(&self, pose: &Pose) -> FxHashMap<BoneId, Mat4> {
        let mut out = FxHashMap::default();
        for id in self.hierarchy_order() {
            let Some(bone) = self.get(id) else { continue };
            let local = bone.local_matrix(&pose.get(id));
            let world = match bone.parent.and_then(|p| out.get(&p)) {
                Some(parent) => *parent * local,
                None => local,
            };
            out.insert(id, world);
        }
        out
    }

    /// Matrices indexed by voxel part (only part bones), ready for rendering.
    pub fn part_matrices(&self, pose: &Pose) -> FxHashMap<PartId, Mat4> {
        let world = self.world_matrices(pose);
        self.bones
            .iter()
            .filter(|b| b.kind == BoneKind::Part)
            .filter_map(|b| world.get(&b.id).map(|m| (b.part, *m)))
            .collect()
    }

    /// Current pivot position of every bone after applying `pose`.
    pub fn posed_pivots(&self, pose: &Pose) -> FxHashMap<BoneId, Vec3> {
        let world = self.world_matrices(pose);
        self.bones
            .iter()
            .filter_map(|b| {
                world
                    .get(&b.id)
                    .map(|m| (b.id, m.transform_point3(b.pivot)))
            })
            .collect()
    }

    /// Blender-style unique name: `Arm`, `Arm.001`, `Arm.002` …
    pub fn unique_name(&self, base: &str) -> String {
        unique_name(base, |n| self.bones.iter().any(|b| b.name == n))
    }
}

/// Produces `base`, `base.001`, … until `exists` returns false.
pub fn unique_name(base: &str, exists: impl Fn(&str) -> bool) -> String {
    let base = base.trim();
    let base = if base.is_empty() { "Item" } else { base };
    if !exists(base) {
        return base.to_owned();
    }
    // Strip an existing numeric suffix so "Arm.001" → "Arm.002".
    let stem = match base.rsplit_once('.') {
        Some((s, n)) if n.len() == 3 && n.chars().all(|c| c.is_ascii_digit()) => s,
        _ => base,
    };
    (1..)
        .map(|i| format!("{stem}.{i:03}"))
        .find(|n| !exists(n))
        .expect("infinite iterator")
}
