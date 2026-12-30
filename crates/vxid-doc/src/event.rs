//! Document change notifications.

use glam::IVec3;
use rustc_hash::FxHashSet;

/// Something in the document changed. Consumers drain these once per frame.
#[derive(Debug, Clone, PartialEq)]
pub enum DocEvent {
    /// Voxels inside these chunks changed (re-mesh them).
    ChunksChanged(FxHashSet<IVec3>),
    /// Everything must be rebuilt (load, resize, large operations).
    ModelReplaced,
    /// Palette colors or materials changed (re-upload palette texture).
    PaletteChanged,
    /// Selection changed (rebuild the selection overlay).
    SelectionChanged,
    /// Bones changed (hierarchy, pivots, visibility).
    RigChanged,
    /// Clips / groups / keys changed.
    AnimationChanged,
    /// Metadata changed (name, notes).
    MetaChanged,
}
