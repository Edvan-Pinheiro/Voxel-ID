//! Generic Memento command.

use crate::{DocEvent, Document};
use std::any::Any;
use vxid_core::command::Command;

/// Function selecting a field of the document.
pub type Lens<S> = fn(&mut Document) -> &mut S;

/// Swaps a field between two stored states.
///
/// Consecutive snapshots of the same field with the same label merge into one
/// undo step (e.g. dragging a color picker or a pivot gizmo).
pub struct Snapshot<S: Clone + Send + 'static> {
    label: String,
    before: S,
    after: S,
    lens: Lens<S>,
    events: Vec<DocEvent>,
    mergeable: bool,
}

impl<S: Clone + Send + 'static> Snapshot<S> {
    /// Creates a snapshot command.
    pub fn new(label: &str, before: S, after: S, lens: Lens<S>, events: &[DocEvent]) -> Self {
        Self {
            label: label.to_owned(),
            before,
            after,
            lens,
            events: events.to_vec(),
            mergeable: false,
        }
    }

    /// Allows merging with the following snapshot of the same label.
    pub fn mergeable(mut self) -> Self {
        self.mergeable = true;
        self
    }

    fn emit(&self, doc: &mut Document) {
        for e in &self.events {
            doc.emit(e.clone());
        }
    }
}

impl<S: Clone + Send + 'static> Command<Document> for Snapshot<S> {
    fn label(&self) -> &str {
        &self.label
    }

    fn apply(&mut self, doc: &mut Document) {
        *(self.lens)(doc) = self.after.clone();
        self.emit(doc);
    }

    fn revert(&mut self, doc: &mut Document) {
        *(self.lens)(doc) = self.before.clone();
        self.emit(doc);
    }

    fn memory_bytes(&self) -> usize {
        // Rough estimate: rig / library / palette are small compared to voxels.
        2 * std::mem::size_of::<S>() + 1024
    }

    fn try_merge(&mut self, next: &dyn Command<Document>) -> bool {
        if !self.mergeable {
            return false;
        }
        match next.as_any().downcast_ref::<Snapshot<S>>() {
            Some(n)
                if n.mergeable
                    && n.label == self.label
                    && n.lens as usize == self.lens as usize =>
            {
                self.after = n.after.clone();
                true
            }
            _ => false,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
