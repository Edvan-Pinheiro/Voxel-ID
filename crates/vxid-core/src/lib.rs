//! # vxid-core
//!
//! The foundation layer of **Voxel-ID**. It has no knowledge of rendering, UI
//! or file formats; it only models *what a voxel scene is* and *how it changes*.
//!
//! | Module        | Responsibility                                               |
//! |---------------|--------------------------------------------------------------|
//! | [`math`]      | glam re-exports, integer AABB, axis helpers, transforms      |
//! | [`id`]        | strongly-typed IDs (newtype pattern)                         |
//! | [`voxel`]     | sparse chunked voxel storage + bit masks                     |
//! | [`palette`]   | 256-color palette and PBR-lite materials                     |
//! | [`selection`] | voxel selection built on [`voxel::VoxelMask`]                |
//! | [`diff`]      | reversible voxel change sets                                 |
//! | [`command`]   | generic Command pattern + undo/redo [`command::History`]     |
//! | [`event`]     | Observer pattern: lightweight queued event bus               |
//!
//! Coordinate convention: **Z is up** (same as MagicaVoxel and Blender).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod command;
pub mod diff;
pub mod error;
pub mod event;
pub mod id;
pub mod math;
pub mod palette;
pub mod selection;
pub mod voxel;

/// Convenient glob import for downstream crates.
pub mod prelude {
    pub use crate::command::{Command, History};
    pub use crate::diff::VoxelDiff;
    pub use crate::error::{CoreError, CoreResult};
    pub use crate::event::EventBus;
    pub use crate::math::*;
    pub use crate::palette::{Material, MaterialKind, Palette, Rgba};
    pub use crate::selection::Selection;
    pub use crate::voxel::{ColorIndex, PartId, Voxel, VoxelMask, VoxelModel, CHUNK_SIZE};
}
