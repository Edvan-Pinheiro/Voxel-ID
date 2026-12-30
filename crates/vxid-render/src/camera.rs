//! Blender-like **Z-up turntable** orbit camera.
//!
//! Pure math (no GPU dependency) so it is fully unit tested.
//!
//! * Spherical parametrisation around [`OrbitCamera::target`]: `yaw` rotates
//!   around world **Z**, `pitch` is the elevation above the XY plane.
//! * Perspective projection is an **infinite reverse-Z** projection (depth `1`
//!   at the near plane, `0` at infinity) for excellent depth precision with a
//!   `Depth32Float` buffer and no far clipping (the infinite grid needs it).
//! * Orthographic projection uses the same reverse-Z convention; its vertical
//!   extent equals the perspective frustum height at the target distance, so
//!   toggling `ortho` keeps the apparent size of the model.
//! * View presets and "frame bounds" are animated: call
//!   [`OrbitCamera::update`] every frame (it returns `true` while animating,
//!   so the editor can request a repaint).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Vec2, Vec3, Vec4Swizzles};
use vxid_core::math::Ray;

/// Standard viewpoints (Blender numpad equivalents).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewPreset {
    /// Looking along +Y (numpad 1). X points right, Z up.
    Front,
    /// Looking along -Y (ctrl + numpad 1).
    Back,
    /// Looking along +X (ctrl + numpad 3).
    Left,
    /// Looking along -X (numpad 3). Y points right, Z up.
    Right,
    /// Looking down -Z (numpad 7). X right, Y up.
    Top,
    /// Looking up +Z (ctrl + numpad 7). X right, Y down.
    Bottom,
    /// MagicaVoxel-like isometric-ish view from front/right/top.
    Iso,
}

impl ViewPreset {
    /// Every preset.
    pub const ALL: [ViewPreset; 7] = [
        ViewPreset::Front,
        ViewPreset::Back,
        ViewPreset::Left,
        ViewPreset::Right,
        ViewPreset::Top,
        ViewPreset::Bottom,
        ViewPreset::Iso,
    ];

    /// `(yaw, pitch)` in radians of this preset.
    pub fn angles(self) -> (f32, f32) {
        match self {
            ViewPreset::Front => (-FRAC_PI_2, 0.0),
            ViewPreset::Back => (FRAC_PI_2, 0.0),
            ViewPreset::Left => (PI, 0.0),
            ViewPreset::Right => (0.0, 0.0),
            ViewPreset::Top => (-FRAC_PI_2, FRAC_PI_2),
            ViewPreset::Bottom => (-FRAC_PI_2, -FRAC_PI_2),
            // atan(1/sqrt(2)) = 35.264° : the true isometric elevation.
            ViewPreset::Iso => (-PI / 4.0, 0.615_479_7),
        }
    }

    /// `true` for the six axis-aligned views (Blender's "auto perspective"
    /// switches those to orthographic).
    pub fn is_axis_aligned(self) -> bool {
        !matches!(self, ViewPreset::Iso)
    }
}

/// The animatable part of the camera state.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pose {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

/// An in-flight smooth transition.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Transition {
    from: Pose,
    to: Pose,
    elapsed: f32,
    duration: f32,
}

/// Z-up turntable orbit camera.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitCamera {
    /// Orbit pivot (world space).
    pub target: Vec3,
    /// Rotation around world Z in radians (`0` = camera on the +X side).
    pub yaw: f32,
    /// Elevation in radians, clamped to `[-π/2, π/2]`.
    pub pitch: f32,
    /// Distance from the eye to the target (also drives the ortho scale).
    pub distance: f32,
    /// Vertical field of view in radians.
    pub fov_y: f32,
    /// Orthographic projection when `true`.
    pub ortho: bool,
    /// Smallest allowed distance.
    pub min_distance: f32,
    /// Largest allowed distance.
    pub max_distance: f32,
    /// Orbit speed in radians per pixel of mouse movement.
    pub orbit_speed: f32,
    /// Distance factor applied per zoom step (e.g. `1.2`).
    pub zoom_step: f32,
    /// Duration of preset / framing transitions in seconds (`0` = instant).
    pub transition_time: f32,
    /// Blender's *Auto Perspective*: axis presets switch to orthographic and
    /// orbiting away switches back to perspective.
    pub auto_perspective: bool,
    /// `true` when `ortho` was enabled by auto perspective (so orbit reverts it).
    auto_ortho: bool,
    transition: Option<Transition>,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        let (yaw, pitch) = ViewPreset::Iso.angles();
        Self {
            target: Vec3::ZERO,
            yaw,
            pitch,
            distance: 64.0,
            fov_y: 40f32.to_radians(),
            ortho: false,
            min_distance: 0.5,
            max_distance: 20_000.0,
            orbit_speed: 0.0075,
            zoom_step: 1.2,
            transition_time: 0.28,
            auto_perspective: true,
            auto_ortho: false,
            transition: None,
        }
    }
}

/// Wraps an angle to `(-π, π]`.
#[inline]
pub fn wrap_angle(a: f32) -> f32 {
    let mut a = (a + PI).rem_euclid(TAU) - PI;
    if a <= -PI {
        a += TAU;
    }
    a
}

#[inline]
fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
    }
}

impl OrbitCamera {
    /// Camera looking at `target` from `distance` with the iso preset angles.
    pub fn new(target: Vec3, distance: f32) -> Self {
        Self {
            target,
            distance,
            ..Self::default()
        }
    }

    // ------------------------------------------------------------------ basis

    /// Unit vector from the target towards the eye.
    #[inline]
    pub fn back_dir(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(cp * cy, cp * sy, sp)
    }

    /// Viewing direction (eye → target), unit length.
    #[inline]
    pub fn forward(&self) -> Vec3 {
        -self.back_dir()
    }

    /// Screen-right direction in world space (always horizontal).
    #[inline]
    pub fn right(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        Vec3::new(-sy, cy, 0.0)
    }

    /// Screen-up direction in world space. Well defined even at `pitch = ±π/2`.
    #[inline]
    pub fn up(&self) -> Vec3 {
        self.right().cross(self.forward())
    }

    /// Eye position.
    #[inline]
    pub fn eye(&self) -> Vec3 {
        self.target + self.back_dir() * self.distance
    }

    /// Right handed view matrix.
    pub fn view(&self) -> Mat4 {
        Mat4::look_to_rh(self.eye(), self.forward(), self.up())
    }

    // ------------------------------------------------------------- projection

    /// Near plane distance of the perspective projection (adapts to zoom).
    #[inline]
    pub fn near(&self) -> f32 {
        (self.distance * 0.005).clamp(0.01, 5.0)
    }

    /// Half height of the orthographic view volume (world units).
    #[inline]
    pub fn ortho_half_height(&self) -> f32 {
        self.distance * (self.fov_y * 0.5).tan()
    }

    /// Depth extent used by the orthographic projection: the volume spans
    /// `[-extent, extent + 2·distance]` along the view direction from the eye,
    /// so geometry *behind* the eye is still visible (as in Blender).
    #[inline]
    pub fn ortho_extent(&self) -> f32 {
        (self.distance * 4.0).max(8192.0)
    }

    /// Projection matrix (reverse-Z, depth in `[0, 1]`, `1` = near).
    pub fn proj(&self, aspect: f32) -> Mat4 {
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        if self.ortho {
            let hh = self.ortho_half_height();
            let hw = hh * aspect;
            let e = self.ortho_extent();
            // Swapped near/far => reverse Z.
            Mat4::orthographic_rh(-hw, hw, -hh, hh, e + 2.0 * self.distance, -e)
        } else {
            Mat4::perspective_infinite_reverse_rh(self.fov_y, aspect, self.near())
        }
    }

    /// `proj(aspect) * view()`.
    #[inline]
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        self.proj(aspect) * self.view()
    }

    /// World units covered by one pixel at the target depth.
    #[inline]
    pub fn units_per_pixel(&self, viewport_height_px: f32) -> f32 {
        2.0 * self.ortho_half_height() / viewport_height_px.max(1.0)
    }

    // ------------------------------------------------------------ interaction

    fn leave_auto_ortho(&mut self) {
        if self.auto_ortho {
            self.ortho = false;
            self.auto_ortho = false;
        }
    }

    /// Orbits by a mouse delta in pixels (grab metaphor: dragging right turns
    /// the model to the right, dragging down shows it more from above).
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        self.finish_transition();
        self.leave_auto_ortho();
        self.yaw = wrap_angle(self.yaw - dx * self.orbit_speed);
        self.pitch = (self.pitch + dy * self.orbit_speed).clamp(-FRAC_PI_2, FRAC_PI_2);
    }

    /// Pans so that the point under the cursor follows the mouse.
    pub fn pan(&mut self, delta_px: Vec2, viewport_px: Vec2) {
        self.finish_transition();
        let upp = self.units_per_pixel(viewport_px.y);
        self.target += (-self.right() * delta_px.x + self.up() * delta_px.y) * upp;
    }

    /// Zooms by `steps` wheel notches (positive = closer).
    pub fn zoom(&mut self, steps: f32) {
        self.zoom_by(self.zoom_step.powf(steps));
    }

    /// Zooms by a multiplicative factor (`> 1` = closer), e.g. a pinch gesture.
    pub fn zoom_by(&mut self, factor: f32) {
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        self.finish_transition();
        self.distance = (self.distance / factor).clamp(self.min_distance, self.max_distance);
    }

    /// Zooms by `steps` keeping the point under `cursor_px` fixed on screen
    /// (Blender's *Zoom to Mouse Position*).
    pub fn zoom_at(&mut self, steps: f32, cursor_px: Vec2, viewport_px: Vec2) {
        self.finish_transition();
        let old = self.distance;
        let new = (old / self.zoom_step.powf(steps)).clamp(self.min_distance, self.max_distance);
        if new == old {
            return;
        }
        // Point under the cursor on the plane through the target facing the camera.
        let ray = self.ray_from_screen(cursor_px, viewport_px);
        let n = self.forward();
        let anchor = ray
            .intersect_plane(n, n.dot(self.target))
            .map_or(self.target, |t| ray.at(t));
        let k = new / old;
        self.target = anchor + (self.target - anchor) * k;
        self.distance = new;
    }

    /// Moves target and eye together along the view direction (world units).
    pub fn dolly(&mut self, amount: f32) {
        self.finish_transition();
        self.target += self.forward() * amount;
    }

    /// Distance needed to fit a sphere of `radius`.
    fn fit_distance(&self, radius: f32) -> f32 {
        let half = (self.fov_y * 0.5).max(0.01);
        (radius / half.sin() * 1.1).clamp(self.min_distance, self.max_distance)
    }

    fn framed_pose(&self, min: Vec3, max: Vec3) -> Pose {
        let (lo, hi) = (min.min(max), min.max(max));
        let radius = ((hi - lo).length() * 0.5).max(0.5);
        Pose {
            target: (lo + hi) * 0.5,
            yaw: self.yaw,
            pitch: self.pitch,
            distance: self.fit_distance(radius),
        }
    }

    /// Smoothly frames an axis aligned box ("View All" / "Frame Selected").
    pub fn frame_bounds(&mut self, min: Vec3, max: Vec3) {
        let to = self.framed_pose(min, max);
        self.start_transition(to);
    }

    /// Frames an axis aligned box immediately.
    pub fn frame_bounds_instant(&mut self, min: Vec3, max: Vec3) {
        let to = self.framed_pose(min, max);
        self.transition = None;
        self.apply(to);
    }

    fn preset_pose(&self, preset: ViewPreset) -> Pose {
        let (yaw, pitch) = preset.angles();
        Pose {
            target: self.target,
            // Shortest angular path from the current yaw.
            yaw: self.yaw + wrap_angle(yaw - self.yaw),
            pitch,
            distance: self.distance,
        }
    }

    fn preset_projection(&mut self, preset: ViewPreset) {
        if !self.auto_perspective {
            return;
        }
        if preset.is_axis_aligned() {
            if !self.ortho {
                self.ortho = true;
                self.auto_ortho = true;
            }
        } else {
            self.leave_auto_ortho();
        }
    }

    /// Smoothly rotates to a preset view.
    pub fn set_view(&mut self, preset: ViewPreset) {
        let to = self.preset_pose(preset);
        self.preset_projection(preset);
        self.start_transition(to);
    }

    /// Jumps to a preset view without animation.
    pub fn set_view_instant(&mut self, preset: ViewPreset) {
        let to = self.preset_pose(preset);
        self.preset_projection(preset);
        self.transition = None;
        self.apply(to);
    }

    /// Toggles perspective / orthographic (Blender numpad 5).
    pub fn toggle_ortho(&mut self) {
        self.ortho = !self.ortho;
        self.auto_ortho = false;
    }

    /// `true` while a transition is running.
    #[inline]
    pub fn is_animating(&self) -> bool {
        self.transition.is_some()
    }

    /// Advances transitions. Returns `true` while animating (request a repaint).
    pub fn update(&mut self, dt: f32) -> bool {
        let Some(mut tr) = self.transition else {
            return false;
        };
        tr.elapsed += dt.max(0.0);
        let t = if tr.duration <= 0.0 {
            1.0
        } else {
            tr.elapsed / tr.duration
        };
        if t >= 1.0 {
            self.transition = None;
            self.apply(tr.to);
            return false;
        }
        let e = ease_in_out_cubic(t);
        let (a, b) = (tr.from, tr.to);
        let pose = Pose {
            target: a.target.lerp(b.target, e),
            yaw: a.yaw + (b.yaw - a.yaw) * e,
            pitch: a.pitch + (b.pitch - a.pitch) * e,
            // Logarithmic interpolation feels uniform for zoom.
            distance: (a.distance.ln() + (b.distance.ln() - a.distance.ln()) * e).exp(),
        };
        self.apply(pose);
        self.transition = Some(tr);
        true
    }

    fn pose(&self) -> Pose {
        Pose {
            target: self.target,
            yaw: self.yaw,
            pitch: self.pitch,
            distance: self.distance,
        }
    }

    fn apply(&mut self, p: Pose) {
        self.target = p.target;
        self.yaw = if self.transition.is_some() {
            p.yaw
        } else {
            wrap_angle(p.yaw)
        };
        self.pitch = p.pitch.clamp(-FRAC_PI_2, FRAC_PI_2);
        self.distance = p.distance.clamp(self.min_distance, self.max_distance);
    }

    fn start_transition(&mut self, to: Pose) {
        if self.transition_time <= 0.0 {
            self.transition = None;
            self.apply(to);
            return;
        }
        self.transition = Some(Transition {
            from: self.pose(),
            to,
            elapsed: 0.0,
            duration: self.transition_time,
        });
    }

    /// Jumps to the end of the current transition (user interaction wins).
    fn finish_transition(&mut self) {
        if let Some(tr) = self.transition.take() {
            self.apply(tr.to);
        }
    }

    // ---------------------------------------------------------------- picking

    /// Normalized device coordinates of a pixel position.
    #[inline]
    fn ndc(pos_px: Vec2, viewport_px: Vec2) -> Vec2 {
        let vp = viewport_px.max(Vec2::ONE);
        Vec2::new(pos_px.x / vp.x * 2.0 - 1.0, 1.0 - pos_px.y / vp.y * 2.0)
    }

    /// World space picking ray through a pixel (origin top-left of the viewport).
    ///
    /// Perspective: starts at the eye. Orthographic: starts on the near plane
    /// (behind the eye) and points along [`OrbitCamera::forward`].
    pub fn ray_from_screen(&self, pos_px: Vec2, viewport_px: Vec2) -> Ray {
        let ndc = Self::ndc(pos_px, viewport_px);
        let aspect = viewport_px.x.max(1.0) / viewport_px.y.max(1.0);
        let (f, r, u) = (self.forward(), self.right(), self.up());
        if self.ortho {
            let hh = self.ortho_half_height();
            let origin =
                self.eye() + r * (ndc.x * hh * aspect) + u * (ndc.y * hh) - f * self.ortho_extent();
            Ray::new(origin, f)
        } else {
            let th = (self.fov_y * 0.5).tan();
            let dir = f + r * (ndc.x * th * aspect) + u * (ndc.y * th);
            Ray::new(self.eye(), dir)
        }
    }

    /// Projects a world point to viewport pixels. `None` when the point is
    /// behind a perspective camera.
    pub fn world_to_screen(&self, p: Vec3, viewport_px: Vec2) -> Option<Vec2> {
        let aspect = viewport_px.x.max(1.0) / viewport_px.y.max(1.0);
        let clip = self.view_proj(aspect) * p.extend(1.0);
        if clip.w <= 1e-6 {
            return None;
        }
        let ndc = clip.xy() / clip.w;
        Some(Vec2::new(
            (ndc.x + 1.0) * 0.5 * viewport_px.x,
            (1.0 - ndc.y) * 0.5 * viewport_px.y,
        ))
    }

    /// World X, Y and Z axes expressed in screen space, for the navigation
    /// gizmo: `x` = rightwards, `y` = **downwards** (egui convention),
    /// `z` = depth (positive = pointing away from the viewer; draw the axes
    /// with the largest `z` first).
    pub fn axis_basis(&self) -> [Vec3; 3] {
        let (r, u, f) = (self.right(), self.up(), self.forward());
        [Vec3::X, Vec3::Y, Vec3::Z].map(|a| Vec3::new(a.dot(r), -a.dot(u), a.dot(f)))
    }
}
