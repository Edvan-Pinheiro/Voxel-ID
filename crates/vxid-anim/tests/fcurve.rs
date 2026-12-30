//! F-Curve & easing tests.

use vxid_anim::easing::{ease, Easing, Interpolation};
use vxid_anim::fcurve::{Extrapolation, FCurve, HandleType, Keyframe};

#[test]
fn empty_and_single_key() {
    let mut c = FCurve::new();
    assert_eq!(c.evaluate_or(5.0, 1.5), 1.5);
    c.insert(10.0, 3.0);
    assert_eq!(c.evaluate(0.0), 3.0);
    assert_eq!(c.evaluate(99.0), 3.0);
}

#[test]
fn keys_stay_sorted_and_replace_same_frame() {
    let mut c = FCurve::new();
    c.insert(10.0, 1.0);
    c.insert(0.0, 0.0);
    c.insert(5.0, 2.0);
    c.insert(5.0, 4.0);
    let frames: Vec<f32> = c.keys().iter().map(|k| k.frame).collect();
    assert_eq!(frames, vec![0.0, 5.0, 10.0]);
    assert_eq!(c.keys()[1].value, 4.0);
}

#[test]
fn constant_and_linear() {
    let mut c = FCurve::new();
    c.insert_key(Keyframe::new(0.0, 0.0).with_interpolation(Interpolation::Linear));
    c.insert(10.0, 10.0);
    assert!((c.evaluate(2.5) - 2.5).abs() < 1e-4);
    c.update_key(0, |k| k.interpolation = Interpolation::Constant);
    assert_eq!(c.evaluate(9.9), 0.0);
    assert_eq!(c.evaluate(10.0), 10.0);
}

#[test]
fn bezier_hits_keys_and_is_smooth() {
    let mut c = FCurve::new();
    c.insert(0.0, 0.0);
    c.insert(10.0, 10.0);
    c.insert(20.0, 0.0);
    assert!((c.evaluate(0.0)).abs() < 1e-4);
    assert!((c.evaluate(10.0) - 10.0).abs() < 1e-3);
    // Auto-clamped: the extreme at frame 10 has a flat tangent → never overshoots.
    for i in 0..=200 {
        let v = c.evaluate(i as f32 * 0.1);
        assert!((-1e-3..=10.0 + 1e-3).contains(&v), "overshoot at {i}: {v}");
    }
    // Ease in/out: midpoint of the first segment is exactly half way by symmetry.
    assert!((c.evaluate(5.0) - 5.0).abs() < 0.05);
    // Slow start (ease in): value at frame 1 below the linear value.
    assert!(c.evaluate(1.0) < 1.0);
}

#[test]
fn vector_handles_are_linear() {
    let mut c = FCurve::new();
    let mut a = Keyframe::new(0.0, 0.0);
    a.handle_type = HandleType::Vector;
    let mut b = Keyframe::new(12.0, 6.0);
    b.handle_type = HandleType::Vector;
    c.insert_key(a);
    c.insert_key(b);
    assert!((c.evaluate(6.0) - 3.0).abs() < 1e-3);
}

#[test]
fn cyclic_extrapolation() {
    let mut c = FCurve::new();
    c.insert_key(Keyframe::new(0.0, 0.0).with_interpolation(Interpolation::Linear));
    c.insert(10.0, 10.0);
    c.extrapolation = Extrapolation::Cyclic;
    assert!((c.evaluate(12.5) - 2.5).abs() < 1e-3);
}

#[test]
fn offset_and_remove() {
    let mut c = FCurve::new();
    c.insert(0.0, 1.0);
    c.insert(4.0, 2.0);
    c.offset(10.0);
    assert_eq!(c.range(), Some((10.0, 14.0)));
    assert!(c.remove_at_frame(10.0).is_some());
    assert_eq!(c.len(), 1);
}

#[test]
fn easing_endpoints() {
    for mode in Interpolation::ALL {
        if mode == Interpolation::Constant {
            continue;
        }
        for e in Easing::ALL {
            assert!(ease(mode, e, 0.0).abs() < 1e-3, "{mode:?} {e:?} at 0");
            assert!(
                (ease(mode, e, 1.0) - 1.0).abs() < 1e-3,
                "{mode:?} {e:?} at 1"
            );
        }
    }
}

#[test]
fn easing_shapes() {
    assert!(ease(Interpolation::Quad, Easing::In, 0.5) < 0.5);
    assert!(ease(Interpolation::Quad, Easing::Out, 0.5) > 0.5);
    assert!((ease(Interpolation::Cubic, Easing::InOut, 0.5) - 0.5).abs() < 1e-4);
    // Back overshoots below zero when easing in.
    assert!(ease(Interpolation::Back, Easing::In, 0.2) < 0.0);
}
