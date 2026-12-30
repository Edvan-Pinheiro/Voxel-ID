//! Combined voxel + bounds + selection edit (results of whole-model operations).

use crate::{DocEvent, Document};
use glam::UVec3;
use std::any::Any;
use vxid_core::command::Command;
use vxid_core::diff::VoxelDiff;
use vxid_core::selection::Selection;

/// Applies a diff together with an optional bounds change and an optional
/// selection replacement — the shape of `vxid_tools::ops::OpResult`
/// (rotate / scale / crop change the model size, shift moves the selection).
pub struct EditVolume {
    label: String,
    diff: VoxelDiff,
    size: Option<(UVec3, UVec3)>,
    selection: Option<(Selection, Selection)>,
}

impl EditVolume {
    /// Builds the command from the current document state.
    pub fn new(
        doc: &Document,
        label: impl Into<String>,
        diff: VoxelDiff,
        new_size: Option<UVec3>,
        new_selection: Option<Selection>,
    ) -> Self {
        Self {
            label: label.into(),
            diff,
            size: new_size
                .filter(|s| *s != doc.model.size())
                .map(|s| (doc.model.size(), s)),
            selection: new_selection.map(|s| (doc.selection.clone(), s)),
        }
    }

    /// `true` if the command would change nothing.
    pub fn is_noop(&self) -> bool {
        self.diff.is_empty()
            && self.size.is_none()
            && self.selection.as_ref().is_none_or(|(a, b)| a == b)
    }

    fn notify(&self, doc: &mut Document) {
        if self.size.is_some() || self.diff.len() > 200_000 {
            doc.emit(DocEvent::ModelReplaced);
        } else if !self.diff.is_empty() {
            doc.emit(DocEvent::ChunksChanged(self.diff.touched_chunks()));
        }
        if self.selection.is_some() {
            doc.emit(DocEvent::SelectionChanged);
        }
    }
}

impl Command<Document> for EditVolume {
    fn label(&self) -> &str {
        &self.label
    }

    fn apply(&mut self, doc: &mut Document) {
        if let Some((_, new)) = self.size {
            let _ = doc.model.set_size(new);
        }
        self.diff.apply(&mut doc.model);
        if let Some((_, after)) = &self.selection {
            doc.selection = after.clone();
        }
        self.notify(doc);
    }

    fn revert(&mut self, doc: &mut Document) {
        self.diff.revert(&mut doc.model);
        if let Some((old, _)) = self.size {
            let _ = doc.model.set_size(old);
        }
        if let Some((before, _)) = &self.selection {
            doc.selection = before.clone();
        }
        self.notify(doc);
    }

    fn memory_bytes(&self) -> usize {
        self.diff.memory_bytes() + 128
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
