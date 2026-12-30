//! Voxel editing commands.

use crate::{DocEvent, Document};
use glam::UVec3;
use std::any::Any;
use vxid_core::command::Command;
use vxid_core::diff::VoxelDiff;
use vxid_core::voxel::Voxel;

/// Applies a [`VoxelDiff`] (produced by any tool) to the model.
pub struct EditVoxels {
    label: String,
    diff: VoxelDiff,
}

impl EditVoxels {
    /// Wraps a diff.
    pub fn new(label: impl Into<String>, diff: VoxelDiff) -> Self {
        Self {
            label: label.into(),
            diff,
        }
    }

    /// The wrapped diff.
    pub fn diff(&self) -> &VoxelDiff {
        &self.diff
    }

    fn notify(&self, doc: &mut Document) {
        // Large edits: a full rebuild is cheaper than tracking many chunks.
        if self.diff.len() > 200_000 {
            doc.emit(DocEvent::ModelReplaced);
        } else {
            doc.emit(DocEvent::ChunksChanged(self.diff.touched_chunks()));
        }
        // Erased voxels may have been selected.
        if !doc.selection.is_empty() && self.diff.iter().any(|(_, _, a)| a.is_empty()) {
            let before = doc.selection.len();
            doc.selection.prune(&doc.model);
            if doc.selection.len() != before {
                doc.emit(DocEvent::SelectionChanged);
            }
        }
    }
}

impl Command<Document> for EditVoxels {
    fn label(&self) -> &str {
        &self.label
    }

    fn apply(&mut self, doc: &mut Document) {
        self.diff.apply(&mut doc.model);
        self.notify(doc);
    }

    fn revert(&mut self, doc: &mut Document) {
        self.diff.revert(&mut doc.model);
        self.notify(doc);
    }

    fn memory_bytes(&self) -> usize {
        self.diff.memory_bytes() + 64
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Changes the editing bounds; voxels left outside are removed (and restored on undo).
pub struct ResizeModel {
    before: UVec3,
    after: UVec3,
    cropped: VoxelDiff,
}

impl ResizeModel {
    /// Creates a resize command.
    pub fn new(doc: &Document, after: UVec3) -> Self {
        let mut cropped = VoxelDiff::new();
        let max = after.as_ivec3();
        for (p, v) in doc.model.iter() {
            if p.cmpge(max).any() {
                cropped.record_raw(p, v, Voxel::EMPTY);
            }
        }
        Self {
            before: doc.model.size(),
            after,
            cropped,
        }
    }
}

impl Command<Document> for ResizeModel {
    fn label(&self) -> &str {
        "Resize"
    }

    fn apply(&mut self, doc: &mut Document) {
        if doc.model.set_size(self.after).is_ok() {
            self.cropped.apply(&mut doc.model);
        }
        doc.selection.prune(&doc.model);
        doc.emit(DocEvent::ModelReplaced);
        doc.emit(DocEvent::SelectionChanged);
    }

    fn revert(&mut self, doc: &mut Document) {
        let _ = doc.model.set_size(self.before);
        self.cropped.revert(&mut doc.model);
        doc.emit(DocEvent::ModelReplaced);
    }

    fn memory_bytes(&self) -> usize {
        self.cropped.memory_bytes() + 64
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
