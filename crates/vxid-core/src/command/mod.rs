//! Generic Command pattern with an undo/redo [`History`].
//!
//! `T` is the *receiver* (usually the document). Commands are boxed trait
//! objects so any crate can add new undoable operations without touching the
//! history implementation (Open/Closed principle).

mod history;

pub use history::{History, HistoryConfig};

use std::any::Any;

/// An undoable operation on a receiver `T`.
pub trait Command<T>: Send + 'static {
    /// Short human readable label (shown in Edit ▸ Undo History).
    fn label(&self) -> &str;

    /// Performs (or re-performs) the operation.
    fn apply(&mut self, target: &mut T);

    /// Reverts the operation. Must exactly undo [`Command::apply`].
    fn revert(&mut self, target: &mut T);

    /// Approximate memory held by the command (for the history budget).
    fn memory_bytes(&self) -> usize {
        std::mem::size_of_val(self)
    }

    /// Attempts to absorb `next` (executed right after `self`) into `self`.
    /// Used to collapse continuous edits (e.g. dragging a slider) into a single
    /// undo step. Return `true` if merged — `next` is then discarded.
    fn try_merge(&mut self, _next: &dyn Command<T>) -> bool {
        false
    }

    /// Downcasting support for [`Command::try_merge`].
    fn as_any(&self) -> &dyn Any;
}

/// Several commands executed and reverted as one step (Composite pattern).
pub struct CompoundCommand<T> {
    label: String,
    children: Vec<Box<dyn Command<T>>>,
}

impl<T> CompoundCommand<T> {
    /// Creates an empty compound.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            children: Vec::new(),
        }
    }

    /// Adds an already-applied child.
    pub fn push(&mut self, cmd: Box<dyn Command<T>>) {
        self.children.push(cmd);
    }

    /// `true` if no child.
    pub fn is_empty(&self) -> bool {
        self.children.is_empty()
    }
}

impl<T: 'static> Command<T> for CompoundCommand<T> {
    fn label(&self) -> &str {
        &self.label
    }

    fn apply(&mut self, target: &mut T) {
        for c in &mut self.children {
            c.apply(target);
        }
    }

    fn revert(&mut self, target: &mut T) {
        for c in self.children.iter_mut().rev() {
            c.revert(target);
        }
    }

    fn memory_bytes(&self) -> usize {
        self.children.iter().map(|c| c.memory_bytes()).sum()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A command built from two closures — handy for small property edits.
pub struct FnCommand<T, A, R>
where
    A: FnMut(&mut T) + Send + 'static,
    R: FnMut(&mut T) + Send + 'static,
{
    label: String,
    apply: A,
    revert: R,
    _marker: std::marker::PhantomData<fn(&mut T)>,
}

impl<T, A, R> FnCommand<T, A, R>
where
    A: FnMut(&mut T) + Send + 'static,
    R: FnMut(&mut T) + Send + 'static,
{
    /// Creates a closure based command.
    pub fn new(label: impl Into<String>, apply: A, revert: R) -> Self {
        Self {
            label: label.into(),
            apply,
            revert,
            _marker: std::marker::PhantomData,
        }
    }
}

impl<T: 'static, A, R> Command<T> for FnCommand<T, A, R>
where
    A: FnMut(&mut T) + Send + 'static,
    R: FnMut(&mut T) + Send + 'static,
{
    fn label(&self) -> &str {
        &self.label
    }
    fn apply(&mut self, target: &mut T) {
        (self.apply)(target)
    }
    fn revert(&mut self, target: &mut T) {
        (self.revert)(target)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
