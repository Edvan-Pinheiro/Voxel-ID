//! Concrete undoable commands operating on a [`Document`](crate::Document).
//!
//! * [`EditVoxels`] — applies a [`VoxelDiff`](vxid_core::diff::VoxelDiff) (all modelling tools).
//! * [`Snapshot`]   — generic Memento command: swaps a *before*/*after* copy of
//!   any document field selected by a lens function. Used for the rig, the
//!   animation library, the palette, the selection, metadata…
//! * [`ResizeModel`] — changes the volume bounds, cropping voxels outside.

mod snapshot;
mod volume;
mod voxels;

pub use snapshot::{Lens, Snapshot};
pub use volume::EditVolume;
pub use voxels::{EditVoxels, ResizeModel};

use crate::{DocEvent, Document};
use vxid_anim::library::AnimationLibrary;
use vxid_anim::rig::Rig;
use vxid_core::palette::Palette;
use vxid_core::selection::Selection;

/// Lens to [`Document::rig`].
pub fn rig_lens(d: &mut Document) -> &mut Rig {
    &mut d.rig
}

/// Lens to [`Document::library`].
pub fn library_lens(d: &mut Document) -> &mut AnimationLibrary {
    &mut d.library
}

/// Lens to [`Document::palette`].
pub fn palette_lens(d: &mut Document) -> &mut Palette {
    &mut d.palette
}

/// Lens to [`Document::selection`].
pub fn selection_lens(d: &mut Document) -> &mut Selection {
    &mut d.selection
}

/// Lens to [`Document::meta`].
pub fn meta_lens(d: &mut Document) -> &mut crate::DocumentMeta {
    &mut d.meta
}

/// Snapshot command for the rig.
pub fn rig_snapshot(label: &str, before: Rig, after: Rig) -> Snapshot<Rig> {
    Snapshot::new(
        label,
        before,
        after,
        rig_lens,
        &[DocEvent::RigChanged, DocEvent::AnimationChanged],
    )
}

/// Snapshot command for the animation library.
pub fn library_snapshot(
    label: &str,
    before: AnimationLibrary,
    after: AnimationLibrary,
) -> Snapshot<AnimationLibrary> {
    Snapshot::new(
        label,
        before,
        after,
        library_lens,
        &[DocEvent::AnimationChanged],
    )
}

/// Snapshot command for the palette.
pub fn palette_snapshot(label: &str, before: Palette, after: Palette) -> Snapshot<Palette> {
    Snapshot::new(
        label,
        before,
        after,
        palette_lens,
        &[DocEvent::PaletteChanged],
    )
}

/// Snapshot command for the selection.
pub fn selection_snapshot(label: &str, before: Selection, after: Selection) -> Snapshot<Selection> {
    Snapshot::new(
        label,
        before,
        after,
        selection_lens,
        &[DocEvent::SelectionChanged],
    )
}
