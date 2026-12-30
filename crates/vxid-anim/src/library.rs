//! Clip & group management.

use crate::clip::AnimationClip;
use crate::rig::unique_name;
use crate::{ClipId, GroupId};
use serde::{Deserialize, Serialize};
use vxid_core::id::IdAllocator;

/// A folder of clips (e.g. "Locomotion" containing Walk / Run / Jump).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimationGroup {
    /// Unique id.
    pub id: GroupId,
    /// Display name.
    pub name: String,
    /// Expanded in the UI.
    pub expanded: bool,
    /// Accent color (RGB) shown in the library panel.
    pub color: [u8; 3],
}

/// All clips and groups of a document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimationLibrary {
    clips: Vec<AnimationClip>,
    groups: Vec<AnimationGroup>,
    /// Clip currently edited / shown in the timeline.
    pub active: Option<ClipId>,
    clip_ids: IdAllocator,
    group_ids: IdAllocator,
}

impl Default for AnimationLibrary {
    fn default() -> Self {
        Self {
            clips: Vec::new(),
            groups: Vec::new(),
            active: None,
            clip_ids: IdAllocator::starting_at(1),
            group_ids: IdAllocator::starting_at(1),
        }
    }
}

const GROUP_COLORS: [[u8; 3]; 6] = [
    [56, 217, 245],
    [255, 154, 46],
    [120, 220, 110],
    [170, 130, 255],
    [235, 95, 120],
    [255, 220, 80],
];

impl AnimationLibrary {
    /// Empty library.
    pub fn new() -> Self {
        Self::default()
    }

    // ---------------------------------------------------------------- clips

    /// All clips.
    pub fn clips(&self) -> &[AnimationClip] {
        &self.clips
    }

    /// Clip by id.
    pub fn clip(&self, id: ClipId) -> Option<&AnimationClip> {
        self.clips.iter().find(|c| c.id == id)
    }

    /// Mutable clip by id.
    pub fn clip_mut(&mut self, id: ClipId) -> Option<&mut AnimationClip> {
        self.clips.iter_mut().find(|c| c.id == id)
    }

    /// Active clip.
    pub fn active_clip(&self) -> Option<&AnimationClip> {
        self.active.and_then(|id| self.clip(id))
    }

    /// Mutable active clip.
    pub fn active_clip_mut(&mut self) -> Option<&mut AnimationClip> {
        let id = self.active?;
        self.clip_mut(id)
    }

    /// Creates a clip with a unique name, makes it active and returns its id.
    pub fn create_clip(&mut self, name: &str, group: Option<GroupId>) -> ClipId {
        let id = ClipId(self.clip_ids.alloc());
        let mut clip = AnimationClip::new(id, self.unique_clip_name(name));
        clip.group = group.filter(|g| self.group(*g).is_some());
        self.clips.push(clip);
        self.active = Some(id);
        id
    }

    /// Duplicates a clip ("Walk" → "Walk.001").
    pub fn duplicate_clip(&mut self, id: ClipId) -> Option<ClipId> {
        let mut copy = self.clip(id)?.clone();
        let new_id = ClipId(self.clip_ids.alloc());
        copy.id = new_id;
        copy.name = self.unique_clip_name(&copy.name);
        self.clips.push(copy);
        self.active = Some(new_id);
        Some(new_id)
    }

    /// Removes a clip, returning it with its index (for undo).
    pub fn remove_clip(&mut self, id: ClipId) -> Option<(AnimationClip, usize)> {
        let i = self.clips.iter().position(|c| c.id == id)?;
        let clip = self.clips.remove(i);
        if self.active == Some(id) {
            self.active = self
                .clips
                .get(i.min(self.clips.len().saturating_sub(1)))
                .map(|c| c.id);
        }
        Some((clip, i))
    }

    /// Re-inserts a removed clip (undo).
    pub fn restore_clip(&mut self, clip: AnimationClip, index: usize) {
        self.clip_ids.observe(clip.id.0);
        let i = index.min(self.clips.len());
        self.clips.insert(i, clip);
    }

    /// Renames a clip (made unique among the other clips). Returns the final name.
    pub fn rename_clip(&mut self, id: ClipId, name: &str) -> Option<String> {
        self.clip(id)?;
        let unique = unique_name(name, |n| {
            self.clips.iter().any(|c| c.id != id && c.name == n)
        });
        self.clip_mut(id)?.name = unique.clone();
        Some(unique)
    }

    /// Moves a clip into a group (`None` = ungrouped).
    pub fn move_clip_to_group(&mut self, id: ClipId, group: Option<GroupId>) -> bool {
        if group.is_some_and(|g| self.group(g).is_none()) {
            return false;
        }
        match self.clip_mut(id) {
            Some(c) => {
                c.group = group;
                true
            }
            None => false,
        }
    }

    /// Clips of a group (`None` = ungrouped clips), in library order.
    pub fn clips_in_group(&self, group: Option<GroupId>) -> impl Iterator<Item = &AnimationClip> {
        self.clips.iter().filter(move |c| c.group == group)
    }

    /// Moves a clip one slot up / down in the list.
    pub fn reorder_clip(&mut self, id: ClipId, delta: isize) {
        if let Some(i) = self.clips.iter().position(|c| c.id == id) {
            let j = (i as isize + delta).clamp(0, self.clips.len() as isize - 1) as usize;
            self.clips.swap(i, j);
        }
    }

    fn unique_clip_name(&self, base: &str) -> String {
        unique_name(base, |n| self.clips.iter().any(|c| c.name == n))
    }

    // --------------------------------------------------------------- groups

    /// All groups.
    pub fn groups(&self) -> &[AnimationGroup] {
        &self.groups
    }

    /// Group by id.
    pub fn group(&self, id: GroupId) -> Option<&AnimationGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    /// Mutable group by id.
    pub fn group_mut(&mut self, id: GroupId) -> Option<&mut AnimationGroup> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    /// Creates a group.
    pub fn create_group(&mut self, name: &str) -> GroupId {
        let raw = self.group_ids.alloc();
        let id = GroupId(raw);
        let name = unique_name(name, |n| self.groups.iter().any(|g| g.name == n));
        self.groups.push(AnimationGroup {
            id,
            name,
            expanded: true,
            color: GROUP_COLORS[(raw as usize - 1) % GROUP_COLORS.len()],
        });
        id
    }

    /// Renames a group.
    pub fn rename_group(&mut self, id: GroupId, name: &str) -> Option<String> {
        self.group(id)?;
        let unique = unique_name(name, |n| {
            self.groups.iter().any(|g| g.id != id && g.name == n)
        });
        self.group_mut(id)?.name = unique.clone();
        Some(unique)
    }

    /// Removes a group. Its clips become ungrouped unless `delete_clips` is set.
    /// Returns the group, its index and the affected clips (for undo).
    pub fn remove_group(
        &mut self,
        id: GroupId,
        delete_clips: bool,
    ) -> Option<(AnimationGroup, usize, Vec<(AnimationClip, usize)>)> {
        let gi = self.groups.iter().position(|g| g.id == id)?;
        let group = self.groups.remove(gi);
        let mut affected = Vec::new();
        if delete_clips {
            let ids: Vec<ClipId> = self.clips_in_group(Some(id)).map(|c| c.id).collect();
            for cid in ids {
                if let Some(entry) = self.remove_clip(cid) {
                    affected.push(entry);
                }
            }
        } else {
            for (i, c) in self.clips.iter_mut().enumerate() {
                if c.group == Some(id) {
                    affected.push((c.clone(), i));
                    c.group = None;
                }
            }
        }
        Some((group, gi, affected))
    }

    /// Re-inserts a removed group (undo).
    pub fn restore_group(&mut self, group: AnimationGroup, index: usize) {
        self.group_ids.observe(group.id.0);
        let i = index.min(self.groups.len());
        self.groups.insert(i, group);
    }

    /// Removes every track of `bone` from all clips (bone deleted).
    pub fn remove_bone_tracks(
        &mut self,
        bone: crate::BoneId,
    ) -> Vec<(ClipId, Vec<crate::clip::Track>)> {
        self.clips
            .iter_mut()
            .map(|c| (c.id, c.remove_bone(bone)))
            .filter(|(_, t)| !t.is_empty())
            .collect()
    }
}
