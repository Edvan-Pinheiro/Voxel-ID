//! Animatable channels of a bone (Blender: `location[0..3]`, `rotation_euler[0..3]`, `scale[0..3]`).

use serde::{Deserialize, Serialize};

/// A scalar animatable property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Channel {
    /// Location X (voxels).
    LocX,
    /// Location Y (voxels).
    LocY,
    /// Location Z (voxels).
    LocZ,
    /// Rotation X (degrees).
    RotX,
    /// Rotation Y (degrees).
    RotY,
    /// Rotation Z (degrees).
    RotZ,
    /// Scale X (factor).
    ScaleX,
    /// Scale Y (factor).
    ScaleY,
    /// Scale Z (factor).
    ScaleZ,
}

/// Group of three channels shown together in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChannelGroup {
    /// Location XYZ.
    Location,
    /// Rotation XYZ.
    Rotation,
    /// Scale XYZ.
    Scale,
}

impl ChannelGroup {
    /// All groups.
    pub const ALL: [ChannelGroup; 3] = [
        ChannelGroup::Location,
        ChannelGroup::Rotation,
        ChannelGroup::Scale,
    ];

    /// The three channels of the group.
    pub const fn channels(self) -> [Channel; 3] {
        match self {
            ChannelGroup::Location => [Channel::LocX, Channel::LocY, Channel::LocZ],
            ChannelGroup::Rotation => [Channel::RotX, Channel::RotY, Channel::RotZ],
            ChannelGroup::Scale => [Channel::ScaleX, Channel::ScaleY, Channel::ScaleZ],
        }
    }
}

impl Channel {
    /// All channels in canonical order.
    pub const ALL: [Channel; 9] = [
        Channel::LocX,
        Channel::LocY,
        Channel::LocZ,
        Channel::RotX,
        Channel::RotY,
        Channel::RotZ,
        Channel::ScaleX,
        Channel::ScaleY,
        Channel::ScaleZ,
    ];

    /// Rest value of the channel.
    pub const fn default_value(self) -> f32 {
        match self {
            Channel::ScaleX | Channel::ScaleY | Channel::ScaleZ => 1.0,
            _ => 0.0,
        }
    }

    /// Group of the channel.
    pub const fn group(self) -> ChannelGroup {
        match self {
            Channel::LocX | Channel::LocY | Channel::LocZ => ChannelGroup::Location,
            Channel::RotX | Channel::RotY | Channel::RotZ => ChannelGroup::Rotation,
            _ => ChannelGroup::Scale,
        }
    }

    /// Component index inside the group (0 = X, 1 = Y, 2 = Z).
    pub const fn component(self) -> usize {
        (self as usize) % 3
    }

    /// Stable short identifier (used by exporters / i18n keys).
    pub const fn key(self) -> &'static str {
        match self {
            Channel::LocX => "loc.x",
            Channel::LocY => "loc.y",
            Channel::LocZ => "loc.z",
            Channel::RotX => "rot.x",
            Channel::RotY => "rot.y",
            Channel::RotZ => "rot.z",
            Channel::ScaleX => "scale.x",
            Channel::ScaleY => "scale.y",
            Channel::ScaleZ => "scale.z",
        }
    }
}
