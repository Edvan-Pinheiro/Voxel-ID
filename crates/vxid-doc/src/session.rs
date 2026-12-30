//! Editing session — Facade over a [`Document`] and its undo [`History`].

use crate::commands::{
    library_snapshot, palette_snapshot, rig_snapshot, selection_snapshot, EditVoxels, ResizeModel,
};
use crate::{DocEvent, Document};
use glam::{UVec3, Vec3};
use vxid_anim::auto_rig;
use vxid_anim::channel::Channel;
use vxid_anim::library::AnimationLibrary;
use vxid_anim::pose::BonePose;
use vxid_anim::rig::{BoneKind, Rig};
use vxid_anim::BoneId;
use vxid_core::command::{Command, CompoundCommand, History, HistoryConfig};
use vxid_core::diff::VoxelDiff;
use vxid_core::palette::Palette;
use vxid_core::selection::Selection;
use vxid_core::voxel::{PartId, Voxel};

/// A document being edited plus its history.
///
/// All persistent mutations should go through the methods here so that they
/// are undoable and emit the right [`DocEvent`]s.
pub struct Session {
    doc: Document,
    history: History<Document>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new(Document::default())
    }
}

impl Session {
    /// Starts a session on `doc`.
    pub fn new(mut doc: Document) -> Self {
        doc.notify_all();
        Self {
            doc,
            history: History::new(HistoryConfig::default()),
        }
    }

    /// Read access to the document.
    #[inline]
    pub fn doc(&self) -> &Document {
        &self.doc
    }

    /// Raw mutable access. **Bypasses undo** — only for transient state
    /// (event draining, UI expansion flags…).
    #[inline]
    pub fn doc_mut_untracked(&mut self) -> &mut Document {
        &mut self.doc
    }

    /// Undo history.
    #[inline]
    pub fn history(&self) -> &History<Document> {
        &self.history
    }

    /// Changes the history limits.
    pub fn set_history_config(&mut self, cfg: HistoryConfig) {
        self.history.set_config(cfg);
    }

    /// Takes pending document events.
    pub fn drain_events(&mut self) -> Vec<DocEvent> {
        self.doc.events.drain().collect()
    }

    /// Replaces the whole document (new / open). Clears history.
    pub fn replace_document(&mut self, doc: Document) {
        self.doc = doc;
        self.history.clear();
        self.doc.notify_all();
    }

    /// `true` if there are unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.history.is_dirty()
    }

    /// Marks the document as saved.
    pub fn mark_saved(&mut self) {
        self.history.mark_saved();
    }

    // ------------------------------------------------------------ history

    /// Executes any command.
    pub fn execute(&mut self, cmd: Box<dyn Command<Document>>) {
        self.history.execute(cmd, &mut self.doc);
    }

    /// Undo. Returns the label of the undone step.
    pub fn undo(&mut self) -> Option<String> {
        self.history.undo(&mut self.doc)
    }

    /// Redo. Returns the label of the redone step.
    pub fn redo(&mut self) -> Option<String> {
        self.history.redo(&mut self.doc)
    }

    // ------------------------------------------------------------- voxels

    /// Applies a tool diff as one undo step. Returns `false` if the diff was empty.
    pub fn apply_diff(&mut self, label: &str, diff: VoxelDiff) -> bool {
        if diff.is_empty() {
            return false;
        }
        self.execute(Box::new(EditVoxels::new(label, diff)));
        true
    }

    /// Resizes the editing volume.
    pub fn resize(&mut self, size: UVec3) {
        if size != self.doc.model.size() {
            let cmd = ResizeModel::new(&self.doc, size);
            self.execute(Box::new(cmd));
        }
    }

    /// Applies a whole-volume operation result (diff + optional new size +
    /// optional new selection) as one undo step. Returns `false` if it was a no-op.
    pub fn apply_volume_edit(
        &mut self,
        label: &str,
        diff: VoxelDiff,
        new_size: Option<UVec3>,
        new_selection: Option<vxid_core::voxel::VoxelMask>,
    ) -> bool {
        let sel = new_selection.map(|m| {
            let mut s = Selection::new();
            s.set_mask(m);
            s
        });
        let cmd = crate::commands::EditVolume::new(&self.doc, label, diff, new_size, sel);
        if cmd.is_noop() {
            return false;
        }
        self.execute(Box::new(cmd));
        true
    }

    /// Replaces the selection.
    pub fn set_selection(&mut self, label: &str, sel: Selection) {
        if sel != self.doc.selection {
            let before = self.doc.selection.clone();
            self.execute(Box::new(selection_snapshot(label, before, sel)));
        }
    }

    /// Edits the palette through a closure. `mergeable` collapses continuous
    /// edits (color picker drags) into one undo step.
    pub fn edit_palette(&mut self, label: &str, mergeable: bool, f: impl FnOnce(&mut Palette)) {
        let before = self.doc.palette.clone();
        let mut after = before.clone();
        f(&mut after);
        if after != before {
            let mut cmd = palette_snapshot(label, before, after);
            if mergeable {
                cmd = cmd.mergeable();
            }
            self.execute(Box::new(cmd));
        }
    }

    // ---------------------------------------------------------------- rig

    /// Edits the rig through a closure (one undo step).
    pub fn edit_rig<R>(
        &mut self,
        label: &str,
        mergeable: bool,
        f: impl FnOnce(&mut Rig) -> R,
    ) -> R {
        let before = self.doc.rig.clone();
        let mut after = before.clone();
        let r = f(&mut after);
        if after != before {
            let mut cmd = rig_snapshot(label, before, after);
            if mergeable {
                cmd = cmd.mergeable();
            }
            self.execute(Box::new(cmd));
        }
        r
    }

    /// Turns the selected voxels into a new animated part (bone).
    ///
    /// The pivot is placed automatically at the contact surface with the
    /// surrounding body (editable afterwards). Returns the new bone id.
    pub fn create_part_from_selection(&mut self, name: &str) -> Option<BoneId> {
        if self.doc.selection.is_empty() {
            return None;
        }
        // Parent: the part the selection touches the most.
        let parent_part = self.dominant_neighbor_part();
        let parent_bone = parent_part.and_then(|p| self.doc.rig.bone_for_part(p).map(|b| b.id));

        let mut rig_after = self.doc.rig.clone();
        let id = rig_after
            .add_bone(name, BoneKind::Part, parent_bone, Vec3::ZERO)
            .ok()?;
        let part = rig_after.get(id)?.part;

        let mut diff = VoxelDiff::new();
        for p in self.doc.selection.iter() {
            let v = self.doc.model.get(p);
            if !v.is_empty() {
                diff.record(&self.doc.model, p, Voxel::with_part(v.color, part));
            }
        }
        // Pivot from the would-be model state.
        let mut preview = self.doc.model.clone();
        diff.apply(&mut preview);
        let pivot = auto_rig::suggest_pivot(&preview, part, parent_part.unwrap_or(0));
        if let Some(b) = rig_after.get_mut(id) {
            b.pivot = pivot;
        }

        let mut compound = CompoundCommand::new("Create Part");
        let mut rig_cmd = rig_snapshot("Create Part", self.doc.rig.clone(), rig_after);
        rig_cmd.apply(&mut self.doc);
        compound.push(Box::new(rig_cmd));
        let mut vox_cmd = EditVoxels::new("Create Part", diff);
        vox_cmd.apply(&mut self.doc);
        compound.push(Box::new(vox_cmd));
        self.history.push_applied(Box::new(compound));
        Some(id)
    }

    /// Assigns the selected voxels to an existing part (or the body with `part = 0`).
    pub fn assign_selection_to_part(&mut self, part: PartId) -> bool {
        let mut diff = VoxelDiff::new();
        for p in self.doc.selection.iter() {
            let v = self.doc.model.get(p);
            if !v.is_empty() {
                diff.record(&self.doc.model, p, Voxel::with_part(v.color, part));
            }
        }
        self.apply_diff("Assign Part", diff)
    }

    /// Adds a helper (control point) bone.
    pub fn add_helper(
        &mut self,
        name: &str,
        pivot: Vec3,
        parent: Option<BoneId>,
    ) -> Option<BoneId> {
        self.edit_rig("Add Control", false, |rig| {
            rig.add_bone(name, BoneKind::Helper, parent, pivot).ok()
        })
    }

    /// Deletes a bone: its voxels return to the parent part (or the body) and
    /// its animation tracks are removed. One undo step.
    pub fn delete_bone(&mut self, id: BoneId) -> bool {
        let Some(bone) = self.doc.rig.get(id).cloned() else {
            return false;
        };
        let target_part = bone
            .parent
            .and_then(|p| self.doc.rig.get(p))
            .filter(|p| p.kind == BoneKind::Part)
            .map_or(0, |p| p.part);

        let mut compound = CompoundCommand::new("Delete Part");
        if bone.kind == BoneKind::Part {
            let mut diff = VoxelDiff::new();
            for (p, v) in self.doc.model.iter_part(bone.part) {
                diff.record_raw(p, v, Voxel::with_part(v.color, target_part));
            }
            let mut c = EditVoxels::new("Delete Part", diff);
            c.apply(&mut self.doc);
            compound.push(Box::new(c));
        }
        let mut lib_after = self.doc.library.clone();
        lib_after.remove_bone_tracks(id);
        let mut lc = library_snapshot("Delete Part", self.doc.library.clone(), lib_after);
        lc.apply(&mut self.doc);
        compound.push(Box::new(lc));

        let mut rig_after = self.doc.rig.clone();
        let _ = rig_after.remove_bone(id);
        let mut rc = rig_snapshot("Delete Part", self.doc.rig.clone(), rig_after);
        rc.apply(&mut self.doc);
        compound.push(Box::new(rc));
        self.history.push_applied(Box::new(compound));
        true
    }

    /// Recomputes hierarchy and pivots automatically.
    pub fn auto_rig(&mut self) {
        let model = self.doc.model.clone();
        self.edit_rig("Auto Rig", false, |rig| {
            auto_rig::auto_rig(&model, rig);
        });
    }

    fn dominant_neighbor_part(&self) -> Option<PartId> {
        let mut counts: rustc_hash::FxHashMap<PartId, u32> = Default::default();
        for p in self.doc.selection.iter() {
            for f in vxid_core::math::Face::ALL {
                let q = p + f.normal();
                if self.doc.selection.contains(q) {
                    continue;
                }
                let v = self.doc.model.get(q);
                if !v.is_empty() {
                    *counts.entry(v.part).or_default() += 1;
                }
            }
        }
        counts
            .into_iter()
            .max_by_key(|(p, n)| (*n, std::cmp::Reverse(*p)))
            .map(|(p, _)| p)
    }

    // ---------------------------------------------------------- animation

    /// Edits the animation library through a closure (one undo step).
    pub fn edit_library<R>(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut AnimationLibrary) -> R,
    ) -> R {
        let before = self.doc.library.clone();
        let mut after = before.clone();
        let r = f(&mut after);
        if after != before {
            self.execute(Box::new(library_snapshot(label, before, after)));
        }
        r
    }

    /// Inserts keys for a bone on the active clip (creating a clip if needed).
    pub fn insert_keys(&mut self, bone: BoneId, pose: &BonePose, frame: f32, channels: &[Channel]) {
        self.edit_library("Insert Keyframe", |lib| {
            if lib.active_clip().is_none() {
                lib.create_clip("Action", None);
            }
            if let Some(clip) = lib.active_clip_mut() {
                clip.key_pose(bone, pose, frame, channels);
                if frame as i32 > clip.end {
                    clip.end = frame.ceil() as i32;
                }
            }
        });
    }

    /// Deletes keys on `frame` (for `bone`, or every bone with `None`).
    pub fn delete_keys(&mut self, bone: Option<BoneId>, frame: f32) {
        self.edit_library("Delete Keyframe", |lib| {
            if let Some(clip) = lib.active_clip_mut() {
                clip.remove_keys_at(bone, frame);
            }
        });
    }
}
