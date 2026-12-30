//! Undo / redo stacks with a step and memory budget.

use super::Command;
use std::collections::VecDeque;

/// Limits of the [`History`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistoryConfig {
    /// Maximum number of undo steps kept.
    pub max_steps: usize,
    /// Maximum approximate memory of the undo stack in bytes.
    pub max_bytes: usize,
}

impl Default for HistoryConfig {
    fn default() -> Self {
        Self {
            max_steps: 512,
            max_bytes: 256 * 1024 * 1024,
        }
    }
}

/// Undo/redo manager for receiver `T`.
///
/// It also tracks a *revision* counter so the UI can tell whether the document
/// has unsaved changes (`is_dirty`).
pub struct History<T: 'static> {
    undo: VecDeque<Box<dyn Command<T>>>,
    redo: Vec<Box<dyn Command<T>>>,
    config: HistoryConfig,
    bytes: usize,
    revision: u64,
    saved_revision: u64,
    next_revision: u64,
    revisions: VecDeque<u64>,
    redo_revisions: Vec<u64>,
}

impl<T: 'static> Default for History<T> {
    fn default() -> Self {
        Self::new(HistoryConfig::default())
    }
}

impl<T: 'static> std::fmt::Debug for History<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("History")
            .field("undo", &self.undo.len())
            .field("redo", &self.redo.len())
            .field("bytes", &self.bytes)
            .finish()
    }
}

impl<T: 'static> History<T> {
    /// Creates an empty history.
    pub fn new(config: HistoryConfig) -> Self {
        Self {
            undo: VecDeque::new(),
            redo: Vec::new(),
            config,
            bytes: 0,
            revision: 0,
            saved_revision: 0,
            next_revision: 1,
            revisions: VecDeque::new(),
            redo_revisions: Vec::new(),
        }
    }

    /// Current configuration.
    pub fn config(&self) -> HistoryConfig {
        self.config
    }

    /// Updates limits (trims immediately).
    pub fn set_config(&mut self, config: HistoryConfig) {
        self.config = config;
        self.trim();
    }

    /// Applies `cmd` to `target` and records it.
    pub fn execute(&mut self, mut cmd: Box<dyn Command<T>>, target: &mut T) {
        cmd.apply(target);
        self.push_applied(cmd);
    }

    /// Records a command whose effect is **already** applied to the target
    /// (interactive tools apply live previews, then push the result).
    pub fn push_applied(&mut self, cmd: Box<dyn Command<T>>) {
        self.clear_redo();
        if let Some(last) = self.undo.back_mut() {
            if last.try_merge(cmd.as_ref()) {
                self.bytes = self.recount();
                self.revision = self.next_rev();
                if let Some(r) = self.revisions.back_mut() {
                    *r = self.revision;
                }
                return;
            }
        }
        self.bytes += cmd.memory_bytes();
        self.undo.push_back(cmd);
        self.revision = self.next_rev();
        self.revisions.push_back(self.revision);
        self.trim();
    }

    /// Undoes the last command. Returns its label.
    pub fn undo(&mut self, target: &mut T) -> Option<String> {
        let mut cmd = self.undo.pop_back()?;
        let rev = self.revisions.pop_back().unwrap_or(0);
        cmd.revert(target);
        self.bytes = self.bytes.saturating_sub(cmd.memory_bytes());
        let label = cmd.label().to_owned();
        self.redo.push(cmd);
        self.redo_revisions.push(rev);
        self.revision = self.revisions.back().copied().unwrap_or(0);
        Some(label)
    }

    /// Redoes the last undone command. Returns its label.
    pub fn redo(&mut self, target: &mut T) -> Option<String> {
        let mut cmd = self.redo.pop()?;
        let rev = self.redo_revisions.pop().unwrap_or(0);
        cmd.apply(target);
        self.bytes += cmd.memory_bytes();
        let label = cmd.label().to_owned();
        self.undo.push_back(cmd);
        self.revisions.push_back(rev);
        self.revision = rev;
        Some(label)
    }

    /// `true` if undo is possible.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// `true` if redo is possible.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Labels of the undo stack, oldest first.
    pub fn undo_labels(&self) -> impl Iterator<Item = &str> {
        self.undo.iter().map(|c| c.label())
    }

    /// Label of the next undo step.
    pub fn next_undo_label(&self) -> Option<&str> {
        self.undo.back().map(|c| c.label())
    }

    /// Label of the next redo step.
    pub fn next_redo_label(&self) -> Option<&str> {
        self.redo.last().map(|c| c.label())
    }

    /// Number of undo steps.
    pub fn len(&self) -> usize {
        self.undo.len()
    }

    /// `true` when there is nothing to undo.
    pub fn is_empty(&self) -> bool {
        self.undo.is_empty()
    }

    /// Approximate memory held by the undo stack.
    pub fn memory_bytes(&self) -> usize {
        self.bytes
    }

    /// Drops every step.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.revisions.clear();
        self.clear_redo();
        self.bytes = 0;
        self.revision = 0;
        self.saved_revision = 0;
    }

    /// Marks the current state as saved.
    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision;
    }

    /// `true` if the current state differs from the last saved state.
    pub fn is_dirty(&self) -> bool {
        self.revision != self.saved_revision
    }

    /// Monotonic revision id of the current state (changes on every edit/undo/redo).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn next_rev(&mut self) -> u64 {
        let r = self.next_revision;
        self.next_revision += 1;
        r
    }

    fn clear_redo(&mut self) {
        self.redo.clear();
        self.redo_revisions.clear();
    }

    fn recount(&self) -> usize {
        self.undo.iter().map(|c| c.memory_bytes()).sum()
    }

    fn trim(&mut self) {
        while self.undo.len() > self.config.max_steps
            || (self.bytes > self.config.max_bytes && self.undo.len() > 1)
        {
            if let Some(c) = self.undo.pop_front() {
                self.bytes = self.bytes.saturating_sub(c.memory_bytes());
                self.revisions.pop_front();
            }
        }
    }
}
