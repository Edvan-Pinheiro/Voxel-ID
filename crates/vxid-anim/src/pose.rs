//! Poses: evaluated channel values per bone.

use crate::channel::Channel;
use crate::BoneId;
use glam::{Quat, Vec3};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use vxid_core::math::{euler_deg_to_quat, Transform};

/// Local transform of a bone relative to its rest pose (Blender "pose bone").
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BonePose {
    /// Offset in voxels.
    pub location: Vec3,
    /// XYZ euler rotation in degrees.
    pub rotation: Vec3,
    /// Scale factors.
    pub scale: Vec3,
}

impl Default for BonePose {
    fn default() -> Self {
        Self::REST
    }
}

impl BonePose {
    /// The rest pose.
    pub const REST: BonePose = BonePose {
        location: Vec3::ZERO,
        rotation: Vec3::ZERO,
        scale: Vec3::ONE,
    };

    /// Rotation as a quaternion.
    #[inline]
    pub fn rotation_quat(&self) -> Quat {
        euler_deg_to_quat(self.rotation)
    }

    /// Reads one channel.
    pub fn get(&self, c: Channel) -> f32 {
        let i = c.component();
        match c.group() {
            crate::channel::ChannelGroup::Location => self.location[i],
            crate::channel::ChannelGroup::Rotation => self.rotation[i],
            crate::channel::ChannelGroup::Scale => self.scale[i],
        }
    }

    /// Writes one channel.
    pub fn set(&mut self, c: Channel, v: f32) {
        let i = c.component();
        match c.group() {
            crate::channel::ChannelGroup::Location => self.location[i] = v,
            crate::channel::ChannelGroup::Rotation => self.rotation[i] = v,
            crate::channel::ChannelGroup::Scale => self.scale[i] = v,
        }
    }

    /// TRS transform (pivot not included).
    pub fn to_transform(&self) -> Transform {
        Transform {
            translation: self.location,
            rotation: self.rotation_quat(),
            scale: self.scale,
        }
    }

    /// `true` if equal to the rest pose.
    pub fn is_rest(&self) -> bool {
        *self == Self::REST
    }
}

/// Pose of the whole rig. Missing bones are at rest.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    bones: FxHashMap<BoneId, BonePose>,
}

impl Pose {
    /// Rest pose.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pose of `bone` (rest if absent).
    #[inline]
    pub fn get(&self, bone: BoneId) -> BonePose {
        self.bones.get(&bone).copied().unwrap_or_default()
    }

    /// Sets the pose of `bone`.
    pub fn set(&mut self, bone: BoneId, p: BonePose) {
        if p.is_rest() {
            self.bones.remove(&bone);
        } else {
            self.bones.insert(bone, p);
        }
    }

    /// Mutable pose (inserting rest if absent).
    pub fn get_mut(&mut self, bone: BoneId) -> &mut BonePose {
        self.bones.entry(bone).or_default()
    }

    /// Clears every bone back to rest.
    pub fn clear(&mut self) {
        self.bones.clear();
    }

    /// Iterates non-rest bones.
    pub fn iter(&self) -> impl Iterator<Item = (BoneId, &BonePose)> {
        self.bones.iter().map(|(k, v)| (*k, v))
    }

    /// Overlays `other` on top of `self` (other wins).
    pub fn overlay(&mut self, other: &Pose) {
        for (k, v) in &other.bones {
            self.bones.insert(*k, *v);
        }
    }
}
