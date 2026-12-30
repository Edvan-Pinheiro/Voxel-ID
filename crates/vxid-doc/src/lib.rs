//! # vxid-doc
//!
//! The **Document** is the aggregate root of a Voxel-ID project (DDD): every
//! persistent piece of state lives here and every mutation goes through an
//! undoable [`Command`](vxid_core::command::Command).
//!
//! * [`Document`] — model, palette, selection, rig, animation library, metadata.
//! * [`DocEvent`] — change notifications consumed by the renderer / UI (Observer).
//! * [`commands`] — concrete commands (voxel diffs, snapshots/Memento for rig & library…).
//! * [`Session`]  — Facade bundling a document with its history and offering
//!   high-level, intention-revealing operations.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod commands;
mod document;
mod event;
mod session;

pub use document::{Document, DocumentMeta};
pub use event::DocEvent;
pub use session::Session;

/// Re-export of the lower layers for convenience.
pub use vxid_anim as anim;
pub use vxid_core as core;
