//! Playback state machine (State pattern).

use crate::library::AnimationLibrary;
use crate::{ClipId, GroupId};
use serde::{Deserialize, Serialize};

/// Playback state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PlayState {
    /// Not playing; frame is at the start.
    #[default]
    Stopped,
    /// Advancing.
    Playing,
    /// Frozen on the current frame.
    Paused,
}

/// What happens at the end of the range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum LoopMode {
    /// Use the clip's own `looping` flag.
    #[default]
    ClipDefault,
    /// Play once and stop on the last frame.
    Once,
    /// Restart from the beginning.
    Loop,
    /// Bounce back and forth.
    PingPong,
}

/// What the player plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaybackTarget {
    /// A single clip.
    Clip(ClipId),
    /// Every clip of a group in sequence (playlist).
    Group(GroupId),
}

/// Animation player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Player {
    state: PlayState,
    /// Current (fractional) frame.
    pub frame: f32,
    /// Speed multiplier (1 = real time, negative = reverse).
    pub speed: f32,
    /// End-of-range behaviour.
    pub loop_mode: LoopMode,
    target: Option<PlaybackTarget>,
    /// Clip currently sounding (differs from the target when playing a group).
    current_clip: Option<ClipId>,
    direction: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            state: PlayState::Stopped,
            frame: 0.0,
            speed: 1.0,
            loop_mode: LoopMode::ClipDefault,
            target: None,
            current_clip: None,
            direction: 1.0,
        }
    }
}

impl Player {
    /// New stopped player.
    pub fn new() -> Self {
        Self::default()
    }

    /// Current state.
    #[inline]
    pub fn state(&self) -> PlayState {
        self.state
    }

    /// `true` while playing.
    #[inline]
    pub fn is_playing(&self) -> bool {
        self.state == PlayState::Playing
    }

    /// Current target.
    pub fn target(&self) -> Option<PlaybackTarget> {
        self.target
    }

    /// Clip being evaluated right now.
    pub fn current_clip(&self) -> Option<ClipId> {
        self.current_clip
    }

    /// Selects what to play (does not start playback).
    pub fn set_target(&mut self, lib: &AnimationLibrary, target: PlaybackTarget) {
        self.target = Some(target);
        self.current_clip = match target {
            PlaybackTarget::Clip(c) => Some(c),
            PlaybackTarget::Group(g) => lib.clips_in_group(Some(g)).next().map(|c| c.id),
        };
        if let Some(c) = self.current_clip.and_then(|id| lib.clip(id)) {
            self.frame = c.start as f32;
        }
        self.direction = 1.0;
    }

    /// Starts / resumes playback.
    pub fn play(&mut self, lib: &AnimationLibrary) {
        if self.target.is_none() {
            if let Some(active) = lib.active {
                self.set_target(lib, PlaybackTarget::Clip(active));
            }
        }
        if self.current_clip.is_some() {
            self.state = PlayState::Playing;
        }
    }

    /// Pauses on the current frame.
    pub fn pause(&mut self) {
        if self.state == PlayState::Playing {
            self.state = PlayState::Paused;
        }
    }

    /// Toggles play / pause.
    pub fn toggle(&mut self, lib: &AnimationLibrary) {
        if self.is_playing() {
            self.pause();
        } else {
            self.play(lib);
        }
    }

    /// Stops and rewinds to the start of the current clip.
    pub fn stop(&mut self, lib: &AnimationLibrary) {
        self.state = PlayState::Stopped;
        self.direction = 1.0;
        if let Some(PlaybackTarget::Group(g)) = self.target {
            self.current_clip = lib.clips_in_group(Some(g)).next().map(|c| c.id);
        }
        if let Some(c) = self.current_clip.and_then(|id| lib.clip(id)) {
            self.frame = c.start as f32;
        }
    }

    /// Jumps to a frame (scrubbing). Pauses if playing was stopped.
    pub fn seek(&mut self, frame: f32) {
        self.frame = frame;
        if self.state == PlayState::Stopped {
            self.state = PlayState::Paused;
        }
    }

    /// Steps by whole frames.
    pub fn step(&mut self, lib: &AnimationLibrary, frames: i32) {
        self.pause();
        let Some(c) = self.current_clip.and_then(|id| lib.clip(id)) else {
            self.frame += frames as f32;
            return;
        };
        let f = (self.frame.round() as i32 + frames).clamp(c.start, c.end);
        self.frame = f as f32;
    }

    /// Advances playback by `dt` seconds. Returns `true` if the frame changed.
    pub fn tick(&mut self, lib: &AnimationLibrary, dt: f32) -> bool {
        if self.state != PlayState::Playing {
            return false;
        }
        let Some(clip) = self.current_clip.and_then(|id| lib.clip(id)) else {
            self.state = PlayState::Stopped;
            return false;
        };
        let (start, end) = (clip.start as f32, clip.end.max(clip.start + 1) as f32);
        let mode = match self.loop_mode {
            LoopMode::ClipDefault if clip.looping => LoopMode::Loop,
            LoopMode::ClipDefault => LoopMode::Once,
            m => m,
        };
        self.frame += dt * clip.fps * self.speed * self.direction;

        if self.frame > end || self.frame < start {
            // Group playlist: advance to the next clip instead of looping.
            if let Some(PlaybackTarget::Group(g)) = self.target {
                if self.frame > end {
                    let ids: Vec<ClipId> = lib.clips_in_group(Some(g)).map(|c| c.id).collect();
                    let pos = ids.iter().position(|id| Some(*id) == self.current_clip);
                    let next = pos.and_then(|p| ids.get(p + 1)).copied();
                    match (next, mode) {
                        (Some(n), _) => {
                            self.current_clip = Some(n);
                            self.frame = lib.clip(n).map_or(0.0, |c| c.start as f32);
                            return true;
                        }
                        (None, LoopMode::Once) => {
                            self.frame = end;
                            self.state = PlayState::Paused;
                            return true;
                        }
                        (None, _) => {
                            self.current_clip = ids.first().copied();
                            self.frame = self
                                .current_clip
                                .and_then(|c| lib.clip(c))
                                .map_or(0.0, |c| c.start as f32);
                            return true;
                        }
                    }
                }
            }
            let len = end - start;
            match mode {
                LoopMode::Once | LoopMode::ClipDefault => {
                    self.frame = self.frame.clamp(start, end);
                    self.state = PlayState::Paused;
                }
                LoopMode::Loop => {
                    self.frame = start + (self.frame - start).rem_euclid(len);
                }
                LoopMode::PingPong => {
                    if self.frame > end {
                        self.frame = end - (self.frame - end);
                    } else {
                        self.frame = start + (start - self.frame);
                    }
                    self.frame = self.frame.clamp(start, end);
                    self.direction = -self.direction;
                }
            }
        }
        true
    }
}
