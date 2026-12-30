//! # vxid-anim
//!
//! Keyframe animation for voxel models, modelled after Blender:
//!
//! * [`rig`]      — bones ("animated parts") with an anchor **pivot**, hierarchy and helpers.
//! * [`auto_rig`] — automatic hierarchy + pivot detection from voxel contact surfaces.
//! * [`fcurve`]   — per-channel F-Curves with Constant / Linear / Bézier / Penner easings.
//! * [`clip`]     — a named animation (set of F-Curves + frame range + fps).
//! * [`library`]  — clip & group management (create, rename, duplicate, delete, group).
//! * [`player`]   — playback state machine (clip or whole group playlist).
//! * [`pose`]     — evaluation of clips into bone matrices.
//!
//! Rendering never re-meshes during playback: each bone owns a voxel *part*
//! (`vxid_core::voxel::PartId`) that is meshed once and drawn with the bone's matrix.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod auto_rig;
pub mod channel;
pub mod clip;
pub mod easing;
pub mod fcurve;
pub mod library;
pub mod player;
pub mod pose;
pub mod rig;

vxid_core::define_id!(
    /// Identifier of a [`rig::Bone`].
    BoneId
);
vxid_core::define_id!(
    /// Identifier of a [`clip::AnimationClip`].
    ClipId
);
vxid_core::define_id!(
    /// Identifier of a [`library::AnimationGroup`].
    GroupId
);

/// Convenient glob import.
pub mod prelude {
    pub use crate::channel::{Channel, ChannelGroup};
    pub use crate::clip::{AnimationClip, Track};
    pub use crate::easing::{Easing, Interpolation};
    pub use crate::fcurve::{FCurve, HandleType, Keyframe};
    pub use crate::library::{AnimationGroup, AnimationLibrary};
    pub use crate::player::{LoopMode, PlayState, PlaybackTarget, Player};
    pub use crate::pose::{BonePose, Pose};
    pub use crate::rig::{Bone, BoneKind, Rig};
    pub use crate::{BoneId, ClipId, GroupId};
}
