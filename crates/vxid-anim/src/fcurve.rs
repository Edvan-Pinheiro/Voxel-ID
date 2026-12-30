//! Blender-style F-Curves.

use crate::easing::{ease, Easing, Interpolation};
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// How Bézier handles of a key are computed (Blender handle types).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum HandleType {
    /// Automatic smooth handles, flattened at extremes to avoid overshoot (Blender default).
    #[default]
    AutoClamped,
    /// Automatic smooth handles (may overshoot).
    Auto,
    /// Handles point at the neighbouring keys (sharp corners).
    Vector,
    /// User-edited handles, kept aligned (colinear).
    Aligned,
    /// User-edited handles, fully independent.
    Free,
}

impl HandleType {
    /// `true` if handles are recomputed automatically.
    pub const fn is_automatic(self) -> bool {
        matches!(
            self,
            HandleType::AutoClamped | HandleType::Auto | HandleType::Vector
        )
    }
}

/// A key on an [`FCurve`]. Handles are absolute `(frame, value)` points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    /// Frame (may be fractional).
    pub frame: f32,
    /// Value.
    pub value: f32,
    /// Interpolation of the segment starting at this key.
    pub interpolation: Interpolation,
    /// Easing for dynamic interpolation modes.
    pub easing: Easing,
    /// Handle type (both sides).
    pub handle_type: HandleType,
    /// Left Bézier handle.
    pub left: Vec2,
    /// Right Bézier handle.
    pub right: Vec2,
}

impl Keyframe {
    /// New Bézier key with auto-clamped handles.
    pub fn new(frame: f32, value: f32) -> Self {
        Self {
            frame,
            value,
            interpolation: Interpolation::Bezier,
            easing: Easing::Auto,
            handle_type: HandleType::AutoClamped,
            left: Vec2::new(frame - 1.0, value),
            right: Vec2::new(frame + 1.0, value),
        }
    }

    /// Builder: sets the interpolation.
    pub fn with_interpolation(mut self, i: Interpolation) -> Self {
        self.interpolation = i;
        self
    }

    /// Builder: sets the easing.
    pub fn with_easing(mut self, e: Easing) -> Self {
        self.easing = e;
        self
    }

    /// `(frame, value)` as a vector.
    #[inline]
    pub fn point(&self) -> Vec2 {
        Vec2::new(self.frame, self.value)
    }
}

/// Behaviour outside of the key range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Extrapolation {
    /// Hold the first / last value.
    #[default]
    Constant,
    /// Repeat the curve (Blender "Cycles" modifier).
    Cyclic,
}

/// An animation curve for one scalar channel. Keys are kept sorted by frame.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FCurve {
    keys: Vec<Keyframe>,
    /// Extrapolation mode.
    #[serde(default)]
    pub extrapolation: Extrapolation,
}

/// Two keys closer than this (in frames) are considered on the same frame.
pub const FRAME_EPSILON: f32 = 1e-3;

impl FCurve {
    /// Empty curve.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sorted keys.
    #[inline]
    pub fn keys(&self) -> &[Keyframe] {
        &self.keys
    }

    /// Number of keys.
    #[inline]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// `true` if there are no keys.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Inserts a key or replaces the value of an existing key on the same frame.
    /// Returns the key index.
    pub fn insert(&mut self, frame: f32, value: f32) -> usize {
        self.insert_key(Keyframe::new(frame, value))
    }

    /// Inserts a fully specified key (replacing any key on the same frame).
    pub fn insert_key(&mut self, key: Keyframe) -> usize {
        let idx = match self.find(key.frame) {
            Some(i) => {
                let old = &mut self.keys[i];
                old.value = key.value;
                old.interpolation = key.interpolation;
                old.easing = key.easing;
                if !key.handle_type.is_automatic() {
                    old.handle_type = key.handle_type;
                    old.left = key.left;
                    old.right = key.right;
                }
                i
            }
            None => {
                let pos = self.keys.partition_point(|k| k.frame < key.frame);
                self.keys.insert(pos, key);
                pos
            }
        };
        self.recalc_handles();
        idx
    }

    /// Index of the key on `frame`, if any.
    pub fn find(&self, frame: f32) -> Option<usize> {
        self.keys
            .iter()
            .position(|k| (k.frame - frame).abs() < FRAME_EPSILON)
    }

    /// Removes the key on `frame`. Returns it.
    pub fn remove_at_frame(&mut self, frame: f32) -> Option<Keyframe> {
        let i = self.find(frame)?;
        let k = self.keys.remove(i);
        self.recalc_handles();
        Some(k)
    }

    /// Removes key `i`.
    pub fn remove(&mut self, i: usize) -> Keyframe {
        let k = self.keys.remove(i);
        self.recalc_handles();
        k
    }

    /// Mutable access to key `i`. Call [`FCurve::recalc_handles`] afterwards
    /// (or use [`FCurve::update_key`]).
    pub fn key_mut(&mut self, i: usize) -> &mut Keyframe {
        &mut self.keys[i]
    }

    /// Edits a key through a closure, re-sorting and recomputing handles.
    pub fn update_key(&mut self, i: usize, f: impl FnOnce(&mut Keyframe)) {
        if let Some(k) = self.keys.get_mut(i) {
            let old_frame = k.frame;
            f(k);
            let delta = k.frame - old_frame;
            k.left.x += delta;
            k.right.x += delta;
        }
        self.sort();
    }

    /// Moves every key by `delta` frames.
    pub fn offset(&mut self, delta: f32) {
        for k in &mut self.keys {
            k.frame += delta;
            k.left.x += delta;
            k.right.x += delta;
        }
    }

    /// Scales key times around `pivot` (used when changing clip length).
    pub fn scale_time(&mut self, pivot: f32, factor: f32) {
        for k in &mut self.keys {
            k.frame = pivot + (k.frame - pivot) * factor;
        }
        self.sort();
    }

    /// Sets interpolation on every key.
    pub fn set_interpolation_all(&mut self, i: Interpolation) {
        for k in &mut self.keys {
            k.interpolation = i;
        }
    }

    fn sort(&mut self) {
        self.keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
        self.keys
            .dedup_by(|a, b| (a.frame - b.frame).abs() < FRAME_EPSILON);
        self.recalc_handles();
    }

    /// Frame range covered by keys.
    pub fn range(&self) -> Option<(f32, f32)> {
        Some((self.keys.first()?.frame, self.keys.last()?.frame))
    }

    /// Recomputes automatic handles (Auto, AutoClamped, Vector).
    pub fn recalc_handles(&mut self) {
        let n = self.keys.len();
        for i in 0..n {
            let ht = self.keys[i].handle_type;
            if !ht.is_automatic() {
                continue;
            }
            let cur = self.keys[i].point();
            let prev = (i > 0).then(|| self.keys[i - 1].point());
            let next = (i + 1 < n).then(|| self.keys[i + 1].point());
            let (left, right) = match ht {
                HandleType::Vector => (
                    prev.map_or(cur - Vec2::X, |p| cur + (p - cur) / 3.0),
                    next.map_or(cur + Vec2::X, |q| cur + (q - cur) / 3.0),
                ),
                _ => auto_handles(cur, prev, next, ht == HandleType::AutoClamped),
            };
            self.keys[i].left = left;
            self.keys[i].right = right;
        }
    }

    /// Evaluates the curve at `frame`. Empty curves return `default`.
    pub fn evaluate_or(&self, frame: f32, default: f32) -> f32 {
        if self.keys.is_empty() {
            default
        } else {
            self.evaluate(frame)
        }
    }

    /// Evaluates the curve at `frame` (panics-free; empty curve → 0).
    pub fn evaluate(&self, frame: f32) -> f32 {
        let (first, last) = match (self.keys.first(), self.keys.last()) {
            (Some(f), Some(l)) => (f, l),
            _ => return 0.0,
        };
        let mut frame = frame;
        if self.extrapolation == Extrapolation::Cyclic && last.frame > first.frame {
            let len = last.frame - first.frame;
            frame = first.frame + (frame - first.frame).rem_euclid(len);
        }
        if frame <= first.frame {
            return first.value;
        }
        if frame >= last.frame {
            return last.value;
        }
        // Binary search the segment [a, b] containing frame.
        let idx = self.keys.partition_point(|k| k.frame <= frame);
        let a = &self.keys[idx - 1];
        let b = &self.keys[idx];
        evaluate_segment(a, b, frame)
    }
}

/// Smooth automatic handles similar to Blender's `BKE_nurb_handle_calc`.
fn auto_handles(cur: Vec2, prev: Option<Vec2>, next: Option<Vec2>, clamped: bool) -> (Vec2, Vec2) {
    let dl = prev.map_or(1.0, |p| (cur.x - p.x).max(FRAME_EPSILON));
    let dr = next.map_or(1.0, |q| (q.x - cur.x).max(FRAME_EPSILON));
    let slope = match (prev, next) {
        (Some(p), Some(q)) => {
            let s = (q.y - p.y) / (q.x - p.x).max(FRAME_EPSILON);
            let extreme = (cur.y >= p.y && cur.y >= q.y) || (cur.y <= p.y && cur.y <= q.y);
            if clamped && extreme {
                0.0
            } else {
                s
            }
        }
        // End points: flat (Blender behaviour with constant extrapolation).
        _ => 0.0,
    };
    let mut left = Vec2::new(cur.x - dl / 3.0, cur.y - slope * dl / 3.0);
    let mut right = Vec2::new(cur.x + dr / 3.0, cur.y + slope * dr / 3.0);
    if clamped {
        // Prevent handles from overshooting neighbouring values.
        if let Some(p) = prev {
            let (lo, hi) = (p.y.min(cur.y), p.y.max(cur.y));
            left.y = left.y.clamp(lo, hi);
        }
        if let Some(q) = next {
            let (lo, hi) = (q.y.min(cur.y), q.y.max(cur.y));
            right.y = right.y.clamp(lo, hi);
        }
    }
    (left, right)
}

/// Interpolates between two consecutive keys.
pub fn evaluate_segment(a: &Keyframe, b: &Keyframe, frame: f32) -> f32 {
    let span = b.frame - a.frame;
    if span <= FRAME_EPSILON {
        return b.value;
    }
    let t = ((frame - a.frame) / span).clamp(0.0, 1.0);
    match a.interpolation {
        Interpolation::Constant => a.value,
        Interpolation::Linear => a.value + (b.value - a.value) * t,
        Interpolation::Bezier => bezier_segment(a, b, frame),
        mode => a.value + (b.value - a.value) * ease(mode, a.easing, t),
    }
}

/// Cubic Bézier evaluation where x is time: solve `x(u) = frame` for `u`,
/// then return `y(u)`. Handles are clamped inside the segment so x is monotonic.
fn bezier_segment(a: &Keyframe, b: &Keyframe, frame: f32) -> f32 {
    let p0 = a.point();
    let p3 = b.point();
    let mut p1 = a.right;
    let mut p2 = b.left;
    // Blender's "correct_bezpart": scale handles that exceed the segment length.
    let len = p3.x - p0.x;
    let h1 = p1.x - p0.x;
    let h2 = p3.x - p2.x;
    if h1 + h2 > len && h1 + h2 > 0.0 {
        let f = len / (h1 + h2);
        p1 = p0 + (p1 - p0) * f;
        p2 = p3 + (p2 - p3) * f;
    }
    p1.x = p1.x.clamp(p0.x, p3.x);
    p2.x = p2.x.clamp(p0.x, p3.x);

    let bez = |u: f32, c0: f32, c1: f32, c2: f32, c3: f32| {
        let iu = 1.0 - u;
        iu * iu * iu * c0 + 3.0 * iu * iu * u * c1 + 3.0 * iu * u * u * c2 + u * u * u * c3
    };
    let dbez = |u: f32, c0: f32, c1: f32, c2: f32, c3: f32| {
        let iu = 1.0 - u;
        3.0 * iu * iu * (c1 - c0) + 6.0 * iu * u * (c2 - c1) + 3.0 * u * u * (c3 - c2)
    };

    // Newton-Raphson with bisection fallback.
    let mut u = ((frame - p0.x) / len).clamp(0.0, 1.0);
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let x = bez(u, p0.x, p1.x, p2.x, p3.x) - frame;
        if x.abs() < 1e-5 {
            break;
        }
        if x > 0.0 {
            hi = u;
        } else {
            lo = u;
        }
        let d = dbez(u, p0.x, p1.x, p2.x, p3.x);
        let next = if d.abs() > 1e-6 { u - x / d } else { f32::NAN };
        u = if next.is_finite() && next > lo && next < hi {
            next
        } else {
            0.5 * (lo + hi)
        };
    }
    bez(u, p0.y, p1.y, p2.y, p3.y)
}
