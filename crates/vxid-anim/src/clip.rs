//! Animation clips ("Actions" in Blender).

use crate::channel::Channel;
use crate::fcurve::{FCurve, Keyframe};
use crate::pose::{BonePose, Pose};
use crate::rig::Rig;
use crate::{BoneId, ClipId, GroupId};
use serde::{Deserialize, Serialize};

/// The F-Curve of one bone channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// Animated bone.
    pub bone: BoneId,
    /// Animated channel.
    pub channel: Channel,
    /// Curve.
    pub curve: FCurve,
}

/// A named animation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimationClip {
    /// Unique id.
    pub id: ClipId,
    /// Display name ("Walk", "Idle" …).
    pub name: String,
    /// Owning group (`None` = ungrouped).
    pub group: Option<GroupId>,
    /// Frames per second.
    pub fps: f32,
    /// First frame of the playback range.
    pub start: i32,
    /// Last frame of the playback range (inclusive).
    pub end: i32,
    /// Loop by default when played.
    pub looping: bool,
    tracks: Vec<Track>,
}

impl AnimationClip {
    /// New empty clip (24 fps, frames 0‥48, looping).
    pub fn new(id: ClipId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            group: None,
            fps: 24.0,
            start: 0,
            end: 48,
            looping: true,
            tracks: Vec::new(),
        }
    }

    /// All tracks.
    #[inline]
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// Duration in seconds of the playback range.
    pub fn duration_secs(&self) -> f32 {
        ((self.end - self.start).max(0) as f32) / self.fps.max(1.0)
    }

    /// Curve of a bone channel.
    pub fn curve(&self, bone: BoneId, channel: Channel) -> Option<&FCurve> {
        self.tracks
            .iter()
            .find(|t| t.bone == bone && t.channel == channel)
            .map(|t| &t.curve)
    }

    /// Mutable curve, created on demand.
    pub fn curve_mut(&mut self, bone: BoneId, channel: Channel) -> &mut FCurve {
        let idx = match self
            .tracks
            .iter()
            .position(|t| t.bone == bone && t.channel == channel)
        {
            Some(i) => i,
            None => {
                self.tracks.push(Track {
                    bone,
                    channel,
                    curve: FCurve::new(),
                });
                self.tracks.len() - 1
            }
        };
        &mut self.tracks[idx].curve
    }

    /// Inserts a key on one channel.
    pub fn insert_key(&mut self, bone: BoneId, channel: Channel, frame: f32, value: f32) {
        self.curve_mut(bone, channel).insert(frame, value);
    }

    /// Inserts a fully specified key.
    pub fn insert_keyframe(&mut self, bone: BoneId, channel: Channel, key: Keyframe) {
        self.curve_mut(bone, channel).insert_key(key);
    }

    /// Keys the given channels of a bone with the values of `pose` (Blender `I`).
    pub fn key_pose(&mut self, bone: BoneId, pose: &BonePose, frame: f32, channels: &[Channel]) {
        for &c in channels {
            self.insert_key(bone, c, frame, pose.get(c));
        }
    }

    /// Removes keys of `bone` on `frame` (all channels). Returns how many were removed.
    pub fn remove_keys_at(&mut self, bone: Option<BoneId>, frame: f32) -> usize {
        let mut n = 0;
        for t in &mut self.tracks {
            if bone.is_none_or(|b| b == t.bone) && t.curve.remove_at_frame(frame).is_some() {
                n += 1;
            }
        }
        self.prune_empty();
        n
    }

    /// Removes every track of a bone (bone deleted).
    pub fn remove_bone(&mut self, bone: BoneId) -> Vec<Track> {
        let (removed, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.tracks)
            .into_iter()
            .partition(|t| t.bone == bone);
        self.tracks = kept;
        removed
    }

    /// Re-adds tracks (undo of [`AnimationClip::remove_bone`]).
    pub fn restore_tracks(&mut self, tracks: Vec<Track>) {
        self.tracks.extend(tracks);
    }

    /// Drops tracks without keys.
    pub fn prune_empty(&mut self) {
        self.tracks.retain(|t| !t.curve.is_empty());
    }

    /// Sorted, deduplicated frames that hold at least one key
    /// (optionally restricted to a bone) — used by the dope sheet.
    pub fn key_frames(&self, bone: Option<BoneId>) -> Vec<f32> {
        let mut v: Vec<f32> = self
            .tracks
            .iter()
            .filter(|t| bone.is_none_or(|b| b == t.bone))
            .flat_map(|t| t.curve.keys().iter().map(|k| k.frame))
            .collect();
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < crate::fcurve::FRAME_EPSILON);
        v
    }

    /// `true` if `bone` has a key on `frame` (any channel).
    pub fn has_key(&self, bone: BoneId, frame: f32) -> bool {
        self.tracks
            .iter()
            .any(|t| t.bone == bone && t.curve.find(frame).is_some())
    }

    /// Moves all keys on `from` to `to` (dope sheet drag). Returns moved key count.
    pub fn move_keys(&mut self, bone: Option<BoneId>, from: f32, to: f32) -> usize {
        let mut n = 0;
        for t in &mut self.tracks {
            if bone.is_some_and(|b| b != t.bone) {
                continue;
            }
            if let Some(i) = t.curve.find(from) {
                t.curve.update_key(i, |k| k.frame = to);
                n += 1;
            }
        }
        n
    }

    /// Bones animated by this clip.
    pub fn animated_bones(&self) -> Vec<BoneId> {
        let mut v: Vec<BoneId> = self.tracks.iter().map(|t| t.bone).collect();
        v.sort();
        v.dedup();
        v
    }

    /// Evaluates the pose of a single bone.
    pub fn evaluate_bone(&self, bone: BoneId, frame: f32) -> BonePose {
        let mut p = BonePose::REST;
        for t in self.tracks.iter().filter(|t| t.bone == bone) {
            p.set(
                t.channel,
                t.curve.evaluate_or(frame, t.channel.default_value()),
            );
        }
        p
    }

    /// Evaluates the whole rig pose at `frame`.
    pub fn evaluate(&self, rig: &Rig, frame: f32) -> Pose {
        let mut pose = Pose::new();
        for b in rig.bones() {
            pose.set(b.id, self.evaluate_bone(b.id, frame));
        }
        pose
    }

    /// Extends the playback range to include every key.
    pub fn fit_range_to_keys(&mut self) {
        let frames = self.key_frames(None);
        if let (Some(a), Some(b)) = (frames.first(), frames.last()) {
            self.start = a.floor() as i32;
            self.end = (b.ceil() as i32).max(self.start + 1);
        }
    }
}
