//! Integration tests for [`vxid_render::camera`].

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3};
use vxid_render::camera::{wrap_angle, OrbitCamera, ViewPreset};

const EPS: f32 = 1e-4;

#[test]
fn wrap_angle_keeps_range_minus_pi_to_pi() {
    assert!((wrap_angle(0.0) - 0.0).abs() < EPS);
    assert!((wrap_angle(PI) - PI).abs() < EPS);
    assert!((wrap_angle(-PI) - PI).abs() < EPS);
    assert!((wrap_angle(3.0 * PI) - PI).abs() < EPS);
    assert!((wrap_angle(2.0 * PI + 0.5) - 0.5).abs() < EPS);
}

#[test]
fn basis_vectors_are_orthonormal_and_right_handed() {
    for preset in ViewPreset::ALL {
        let mut cam = OrbitCamera::default();
        cam.set_view_instant(preset);

        let f = cam.forward();
        let r = cam.right();
        let u = cam.up();

        assert!(
            (f.length() - 1.0).abs() < EPS,
            "preset {preset:?} forward len"
        );
        assert!(
            (r.length() - 1.0).abs() < EPS,
            "preset {preset:?} right len"
        );
        assert!((u.length() - 1.0).abs() < EPS, "preset {preset:?} up len");
        assert!(f.dot(r).abs() < EPS, "preset {preset:?} f.r");
        assert!(f.dot(u).abs() < EPS, "preset {preset:?} f.u");
        assert!(r.dot(u).abs() < EPS, "preset {preset:?} r.u");
        assert!((r.cross(u) - (-f)).length() < EPS);
    }
}

#[test]
fn orbit_updates_angles_and_clamps_pitch() {
    let mut cam = OrbitCamera::new(Vec3::ZERO, 50.0);
    cam.set_view_instant(ViewPreset::Front);
    assert!(cam.ortho, "axis preset enables auto-ortho");

    // Orbiting leaves auto-ortho back to perspective and adjusts yaw/pitch.
    let initial_yaw = cam.yaw;
    cam.orbit(100.0, 50.0);
    assert!(!cam.ortho, "orbiting exits auto-ortho");
    assert!((cam.yaw - wrap_angle(initial_yaw - 100.0 * cam.orbit_speed)).abs() < EPS);
    assert!((cam.pitch - 50.0 * cam.orbit_speed).abs() < EPS);

    // Extreme vertical drag clamps pitch to [-pi/2, pi/2].
    cam.orbit(0.0, 100_000.0);
    assert!((cam.pitch - FRAC_PI_2).abs() < EPS);
    cam.orbit(0.0, -200_000.0);
    assert!((cam.pitch + FRAC_PI_2).abs() < EPS);
}

#[test]
fn pan_shifts_target_in_camera_plane() {
    let mut cam = OrbitCamera::new(Vec3::ZERO, 40.0);
    cam.set_view_instant(ViewPreset::Front); // looking along +Y: right = +X, up = +Z
    let vp = Vec2::new(800.0, 600.0);

    cam.pan(Vec2::new(40.0, 0.0), vp);
    assert!(
        cam.target.x < 0.0,
        "dragging right pans target left along -right"
    );
    assert!(cam.target.y.abs() < EPS);
    assert!(cam.target.z.abs() < EPS);

    let prev_x = cam.target.x;
    cam.pan(Vec2::new(0.0, 30.0), vp);
    assert!((cam.target.x - prev_x).abs() < EPS);
    assert!(cam.target.z > 0.0, "dragging down pans target up along +up");
}

#[test]
fn zoom_and_zoom_at_respect_limits_and_anchor() {
    let mut cam = OrbitCamera::new(Vec3::new(16.0, 16.0, 16.0), 64.0);
    let d0 = cam.distance;
    cam.zoom(1.0);
    assert!(cam.distance < d0);
    cam.zoom(-1.0);
    assert!((cam.distance - d0).abs() < 1e-3);

    // Clamp to min/max distance.
    cam.zoom(100.0);
    assert!((cam.distance - cam.min_distance).abs() < EPS);
    cam.zoom(-150.0);
    assert!((cam.distance - cam.max_distance).abs() < EPS);

    // zoom_at at viewport center keeps target unchanged.
    cam.distance = 64.0;
    let target_before = cam.target;
    let vp = Vec2::new(1000.0, 800.0);
    cam.zoom_at(2.0, vp * 0.5, vp);
    assert!((cam.target - target_before).length() < 1e-3);
}

#[test]
fn view_presets_and_animated_transitions() {
    let mut cam = OrbitCamera::new(Vec3::ZERO, 50.0);
    cam.transition_time = 0.25;
    cam.set_view(ViewPreset::Top);
    assert!(cam.is_animating());
    assert!(cam.ortho, "Top is axis-aligned -> auto ortho");

    assert!(cam.update(0.10));
    assert!(cam.is_animating());
    assert!(!cam.update(0.20));
    assert!(!cam.is_animating());

    let (expected_yaw, expected_pitch) = ViewPreset::Top.angles();
    assert!((wrap_angle(cam.yaw - expected_yaw)).abs() < EPS);
    assert!((cam.pitch - expected_pitch).abs() < EPS);
    assert!((cam.forward() - (-Vec3::Z)).length() < EPS);
}

#[test]
fn ray_from_screen_and_world_to_screen_roundtrip_persp_and_ortho() {
    let vp = Vec2::new(1280.0, 720.0);

    for ortho in [false, true] {
        let mut cam = OrbitCamera::new(Vec3::new(16.0, 16.0, 16.0), 80.0);
        cam.ortho = ortho;

        // Center of the screen projects from `target` to `vp * 0.5`.
        let center_px = cam
            .world_to_screen(cam.target, vp)
            .expect("target is in front of camera");
        assert!((center_px - vp * 0.5).length() < 1e-2);

        // Ray through the center hits the target plane at `cam.target`.
        let center_ray = cam.ray_from_screen(vp * 0.5, vp);
        let n = cam.forward();
        let t = center_ray
            .intersect_plane(n, n.dot(cam.target))
            .expect("ray hits target plane");
        let hit = center_ray.at(t);
        assert!(
            (hit - cam.target).length() < 1e-3,
            "ortho={ortho} hit={hit:?}"
        );

        // Off-center world point projects to screen and ray-casts back to that point.
        let p = cam.target + cam.right() * 7.5 + cam.up() * -4.25;
        let screen_px = cam.world_to_screen(p, vp).expect("point is visible");
        let ray = cam.ray_from_screen(screen_px, vp);
        let tp = ray
            .intersect_plane(n, n.dot(p))
            .expect("ray intersects plane through p");
        let reconstructed = ray.at(tp);
        assert!(
            (reconstructed - p).length() < 1e-2,
            "ortho={ortho}: expected {p:?}, got {reconstructed:?}"
        );
    }
}

#[test]
fn frame_bounds_centers_target_and_fits_box() {
    let mut cam = OrbitCamera::default();
    let min = Vec3::new(0.0, 0.0, 0.0);
    let max = Vec3::new(32.0, 64.0, 16.0);
    cam.frame_bounds_instant(min, max);

    assert!((cam.target - Vec3::new(16.0, 32.0, 8.0)).length() < EPS);

    // Every corner of the framed box must project inside the viewport.
    let vp = Vec2::new(1024.0, 768.0);
    for z in [min.z, max.z] {
        for y in [min.y, max.y] {
            for x in [min.x, max.x] {
                let px = cam
                    .world_to_screen(Vec3::new(x, y, z), vp)
                    .expect("corner in front of camera");
                assert!(
                    px.x >= 0.0 && px.x <= vp.x && px.y >= 0.0 && px.y <= vp.y,
                    "corner ({x},{y},{z}) projected outside viewport: {px:?}"
                );
            }
        }
    }
}
