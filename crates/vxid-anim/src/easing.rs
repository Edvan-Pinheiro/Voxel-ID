//! Interpolation modes and Robert Penner easing equations (same set as Blender).

use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

/// Interpolation used between a keyframe and the next one.
///
/// As in Blender, the mode stored on the **left** key of a segment decides
/// how that segment is interpolated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Interpolation {
    /// Hold value until the next key.
    Constant,
    /// Straight line.
    Linear,
    /// Cubic Bézier using the key handles (Blender default).
    #[default]
    Bezier,
    /// Sinusoidal easing.
    Sine,
    /// Quadratic easing.
    Quad,
    /// Cubic easing.
    Cubic,
    /// Quartic easing.
    Quart,
    /// Quintic easing.
    Quint,
    /// Exponential easing.
    Expo,
    /// Circular easing.
    Circ,
    /// Overshooting easing.
    Back,
    /// Bouncing easing.
    Bounce,
    /// Elastic (spring) easing.
    Elastic,
}

impl Interpolation {
    /// Every mode, in UI order.
    pub const ALL: [Interpolation; 13] = [
        Interpolation::Constant,
        Interpolation::Linear,
        Interpolation::Bezier,
        Interpolation::Sine,
        Interpolation::Quad,
        Interpolation::Cubic,
        Interpolation::Quart,
        Interpolation::Quint,
        Interpolation::Expo,
        Interpolation::Circ,
        Interpolation::Back,
        Interpolation::Bounce,
        Interpolation::Elastic,
    ];

    /// `true` for the "dynamic effect" modes that use [`Easing`].
    pub const fn uses_easing(self) -> bool {
        !matches!(
            self,
            Interpolation::Constant | Interpolation::Linear | Interpolation::Bezier
        )
    }

    /// Stable identifier (i18n key suffix).
    pub const fn key(self) -> &'static str {
        match self {
            Interpolation::Constant => "constant",
            Interpolation::Linear => "linear",
            Interpolation::Bezier => "bezier",
            Interpolation::Sine => "sine",
            Interpolation::Quad => "quad",
            Interpolation::Cubic => "cubic",
            Interpolation::Quart => "quart",
            Interpolation::Quint => "quint",
            Interpolation::Expo => "expo",
            Interpolation::Circ => "circ",
            Interpolation::Back => "back",
            Interpolation::Bounce => "bounce",
            Interpolation::Elastic => "elastic",
        }
    }
}

/// Which end of the segment the easing affects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Easing {
    /// Blender's "Automatic": `In` for Back/Bounce/Elastic... we follow Blender
    /// which uses *Ease Out* for Bounce/Elastic and *Ease In* otherwise.
    #[default]
    Auto,
    /// Ease in (slow start).
    In,
    /// Ease out (slow end).
    Out,
    /// Ease in and out.
    InOut,
}

impl Easing {
    /// Every mode, in UI order.
    pub const ALL: [Easing; 4] = [Easing::Auto, Easing::In, Easing::Out, Easing::InOut];
}

/// Evaluates a normalized easing curve: `t ∈ [0,1] → [0,1]` (may overshoot for Back/Elastic).
pub fn ease(mode: Interpolation, easing: Easing, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let easing = match easing {
        Easing::Auto => match mode {
            Interpolation::Bounce | Interpolation::Elastic => Easing::Out,
            _ => Easing::In,
        },
        e => e,
    };
    let f_in = |x: f32| ease_in(mode, x);
    match easing {
        Easing::In | Easing::Auto => f_in(t),
        Easing::Out => 1.0 - f_in(1.0 - t),
        Easing::InOut => {
            if t < 0.5 {
                0.5 * f_in(2.0 * t)
            } else {
                1.0 - 0.5 * f_in(2.0 - 2.0 * t)
            }
        }
    }
}

/// The "ease in" variant of each curve; the others are derived by symmetry.
fn ease_in(mode: Interpolation, t: f32) -> f32 {
    match mode {
        Interpolation::Constant => 0.0,
        Interpolation::Linear | Interpolation::Bezier => t,
        Interpolation::Sine => 1.0 - (t * PI * 0.5).cos(),
        Interpolation::Quad => t * t,
        Interpolation::Cubic => t * t * t,
        Interpolation::Quart => t * t * t * t,
        Interpolation::Quint => t * t * t * t * t,
        Interpolation::Expo => {
            if t <= 0.0 {
                0.0
            } else {
                (2.0f32).powf(10.0 * (t - 1.0))
            }
        }
        Interpolation::Circ => 1.0 - (1.0 - t * t).max(0.0).sqrt(),
        Interpolation::Back => {
            const S: f32 = 1.70158;
            t * t * ((S + 1.0) * t - S)
        }
        Interpolation::Bounce => 1.0 - bounce_out(1.0 - t),
        Interpolation::Elastic => {
            if t <= 0.0 || t >= 1.0 {
                return t;
            }
            let p = 0.3;
            let s = p / 4.0;
            let t1 = t - 1.0;
            -((2.0f32).powf(10.0 * t1) * ((t1 - s) * (2.0 * PI) / p).sin())
        }
    }
}

fn bounce_out(t: f32) -> f32 {
    const N: f32 = 7.5625;
    const D: f32 = 2.75;
    if t < 1.0 / D {
        N * t * t
    } else if t < 2.0 / D {
        let t = t - 1.5 / D;
        N * t * t + 0.75
    } else if t < 2.5 / D {
        let t = t - 2.25 / D;
        N * t * t + 0.9375
    } else {
        let t = t - 2.625 / D;
        N * t * t + 0.984375
    }
}
