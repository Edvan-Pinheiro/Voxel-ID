//! Vector drawing helper used by every icon.
//!
//! Icons are authored on a 24 × 24 unit grid (like Material / Lucide icons),
//! with `(12, 12)` at the center. [`Pen`] maps that grid into the target rect,
//! supports an affine transform stack for animations (rotate / scale /
//! translate), scales stroke widths with the icon size and applies the
//! disabled / tint / opacity state to every color.

use std::f32::consts::TAU;

use egui::{epaint::PathStroke, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::theme::palette;

/// A point on the 24-unit grid.
pub(crate) type P = (f32, f32);

/// 2-D affine transform: `x' = a·x + c·y + tx`, `y' = b·x + d·y + ty`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Affine {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    tx: f32,
    ty: f32,
}

impl Affine {
    const IDENTITY: Affine = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    fn apply(&self, (x, y): P) -> P {
        (
            self.a * x + self.c * y + self.tx,
            self.b * x + self.d * y + self.ty,
        )
    }

    /// `self ∘ o`: applies `o` first, then `self`.
    fn then_local(self, o: Affine) -> Affine {
        Affine {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            tx: self.a * o.tx + self.c * o.ty + self.tx,
            ty: self.b * o.tx + self.d * o.ty + self.ty,
        }
    }

    fn scale_factor(&self) -> f32 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }
}

/// Drawing context of one icon.
pub(crate) struct Pen<'a> {
    painter: &'a Painter,
    center: Pos2,
    px: f32,
    xf: Affine,
    /// Eased hover amount `0..=1`.
    pub t: f32,
    /// Seconds since the hover started (drives looping animations).
    pub time: f32,
    /// The owning button is selected / toggled on.
    pub active: bool,
    disabled: bool,
    /// Extra opacity multiplier for fades (`0..=1`).
    pub alpha: f32,
    /// Main themable color (tint overrides it).
    pub pri: Color32,
    /// Secondary color.
    pub sec: Color32,
}

impl<'a> Pen<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        painter: &'a Painter,
        rect: Rect,
        t: f32,
        time: f32,
        active: bool,
        disabled: bool,
        pri: Color32,
        sec: Color32,
    ) -> Self {
        let side = rect.width().min(rect.height());
        Pen {
            painter,
            center: rect.center(),
            px: side / 24.0,
            xf: Affine::IDENTITY,
            t: t.clamp(0.0, 1.0),
            time,
            active,
            disabled,
            alpha: 1.0,
            pri,
            sec,
        }
    }

    // ---- animation helpers --------------------------------------------------

    /// `sin(time · speed) · t` — a hover-gated oscillation in `-1..=1`.
    pub fn osc(&self, speed: f32) -> f32 {
        (self.time * speed).sin() * self.t
    }

    /// Hover-gated oscillation in `0..=1` (starts at 0).
    pub fn osc01(&self, speed: f32) -> f32 {
        (0.5 - 0.5 * (self.time * speed).cos()) * self.t
    }

    /// Hover-gated continuous rotation, wrapped to `period` so that fading out
    /// rewinds at most one period (use the shape's rotational symmetry).
    pub fn spin(&self, speed: f32, period: f32) -> f32 {
        (self.time * speed).rem_euclid(period) * self.t
    }

    /// Looping phase in `0..1` (not gated by hover).
    pub fn phase(&self, period_s: f32) -> f32 {
        (self.time / period_s).rem_euclid(1.0)
    }

    // ---- transform stack ----------------------------------------------------

    /// Current transform, to be restored with [`Pen::restore`].
    pub fn save(&self) -> Affine {
        self.xf
    }

    /// Restores a transform from [`Pen::save`].
    pub fn restore(&mut self, xf: Affine) {
        self.xf = xf;
    }

    /// Translates subsequent drawing.
    pub fn translate(&mut self, dx: f32, dy: f32) {
        self.xf = self.xf.then_local(Affine {
            tx: dx,
            ty: dy,
            ..Affine::IDENTITY
        });
    }

    /// Rotates subsequent drawing by `angle` radians around `(cx, cy)`.
    pub fn rotate(&mut self, cx: f32, cy: f32, angle: f32) {
        if angle == 0.0 {
            return;
        }
        let (s, c) = angle.sin_cos();
        self.translate(cx, cy);
        self.xf = self.xf.then_local(Affine {
            a: c,
            b: s,
            c: -s,
            d: c,
            tx: 0.0,
            ty: 0.0,
        });
        self.translate(-cx, -cy);
    }

    /// Scales subsequent drawing around `(cx, cy)`.
    pub fn scale(&mut self, cx: f32, cy: f32, sx: f32, sy: f32) {
        self.translate(cx, cy);
        self.xf = self.xf.then_local(Affine {
            a: sx,
            d: sy,
            ..Affine::IDENTITY
        });
        self.translate(-cx, -cy);
    }

    // ---- mapping ------------------------------------------------------------

    /// Maps a grid point to screen space.
    pub fn p(&self, pt: P) -> Pos2 {
        let (u, v) = self.xf.apply(pt);
        self.center + Vec2::new((u - 12.0) * self.px, (v - 12.0) * self.px)
    }

    fn pts(&self, pts: &[P]) -> Vec<Pos2> {
        pts.iter().map(|&q| self.p(q)).collect()
    }

    /// Maps a grid length (stroke width / radius) to points.
    pub fn len(&self, l: f32) -> f32 {
        l * self.px * self.xf.scale_factor()
    }

    fn stroke(&self, w: f32, c: Color32) -> Stroke {
        Stroke::new(self.len(w).max(0.6), self.col(c))
    }

    /// Applies disabled state and opacity to a color.
    pub fn col(&self, c: Color32) -> Color32 {
        let c = if self.disabled {
            let gray = ((c.r() as u32 + c.g() as u32 + c.b() as u32) / 3) as u8;
            palette::lerp(
                c,
                Color32::from_rgba_premultiplied(gray, gray, gray, c.a()),
                0.85,
            )
            .gamma_multiply(0.4)
        } else {
            c
        };
        if self.alpha < 1.0 {
            c.gamma_multiply(self.alpha.max(0.0))
        } else {
            c
        }
    }

    // ---- primitives ---------------------------------------------------------

    /// Open polyline.
    pub fn line(&self, pts: &[P], w: f32, c: Color32) {
        if pts.len() < 2 {
            return;
        }
        self.painter.add(Shape::line(
            self.pts(pts),
            PathStroke::from(self.stroke(w, c)),
        ));
    }

    /// Closed polyline.
    pub fn closed(&self, pts: &[P], w: f32, c: Color32) {
        self.painter.add(Shape::closed_line(
            self.pts(pts),
            PathStroke::from(self.stroke(w, c)),
        ));
    }

    /// Single segment with round caps.
    pub fn seg(&self, a: P, b: P, w: f32, c: Color32) {
        self.painter
            .line_segment([self.p(a), self.p(b)], self.stroke(w, c));
        let r = self.len(w) * 0.5;
        if r > 0.9 {
            let col = self.col(c);
            self.painter.circle_filled(self.p(a), r, col);
            self.painter.circle_filled(self.p(b), r, col);
        }
    }

    /// Filled convex polygon.
    pub fn poly(&self, pts: &[P], fill: Color32) {
        self.painter.add(Shape::convex_polygon(
            self.pts(pts),
            self.col(fill),
            Stroke::NONE,
        ));
    }

    /// Filled convex polygon with an outline.
    pub fn poly_s(&self, pts: &[P], fill: Color32, w: f32, c: Color32) {
        self.painter.add(Shape::convex_polygon(
            self.pts(pts),
            self.col(fill),
            self.stroke(w, c),
        ));
    }

    /// Filled circle.
    pub fn circle(&self, c: P, r: f32, fill: Color32) {
        self.painter
            .circle_filled(self.p(c), self.len(r), self.col(fill));
    }

    /// Filled circle with outline.
    pub fn circle_s(&self, c: P, r: f32, fill: Color32, w: f32, sc: Color32) {
        self.painter
            .circle(self.p(c), self.len(r), self.col(fill), self.stroke(w, sc));
    }

    /// Circle outline.
    pub fn ring(&self, c: P, r: f32, w: f32, col: Color32) {
        self.painter
            .circle_stroke(self.p(c), self.len(r), self.stroke(w, col));
    }

    /// Arc outline from `a0` to `a1` (radians, 0 = +x, clockwise on screen).
    pub fn arc(&self, c: P, r: f32, a0: f32, a1: f32, w: f32, col: Color32) {
        self.line(&arc_pts(c, r, r, a0, a1), w, col);
    }

    /// Filled ellipse (axis-aligned in grid space, transformed afterwards).
    pub fn ellipse(&self, c: P, rx: f32, ry: f32, fill: Color32) {
        self.poly(&arc_pts(c, rx, ry, 0.0, TAU), fill);
    }

    /// Ellipse outline.
    pub fn ellipse_s(&self, c: P, rx: f32, ry: f32, w: f32, col: Color32) {
        self.closed(&arc_pts(c, rx, ry, 0.0, TAU), w, col);
    }

    /// Filled rounded rectangle.
    pub fn rrect(&self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, fill: Color32) {
        self.poly(&rrect_pts(x0, y0, x1, y1, r), fill);
    }

    /// Rounded rectangle outline.
    pub fn rrect_s(&self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, w: f32, col: Color32) {
        self.closed(&rrect_pts(x0, y0, x1, y1, r), w, col);
    }

    /// Filled and outlined rounded rectangle.
    #[allow(clippy::too_many_arguments)]
    pub fn rrect_fs(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
        fill: Color32,
        w: f32,
        col: Color32,
    ) {
        self.poly_s(&rrect_pts(x0, y0, x1, y1, r), fill, w, col);
    }

    /// Dashed segment; `offset` (grid units) scrolls the dashes.
    #[allow(clippy::too_many_arguments)]
    pub fn dashed(&self, a: P, b: P, dash: f32, gap: f32, offset: f32, w: f32, c: Color32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 0.0 {
            return;
        }
        let (ux, uy) = (dx / len, dy / len);
        let period = dash + gap;
        let mut s = -(offset.rem_euclid(period));
        while s < len {
            let s0 = s.max(0.0);
            let s1 = (s + dash).min(len);
            if s1 > s0 {
                self.painter.line_segment(
                    [
                        self.p((a.0 + ux * s0, a.1 + uy * s0)),
                        self.p((a.0 + ux * s1, a.1 + uy * s1)),
                    ],
                    self.stroke(w, c),
                );
            }
            s += period;
        }
    }

    /// Dashed closed polygon outline.
    pub fn dashed_closed(&self, pts: &[P], dash: f32, gap: f32, offset: f32, w: f32, c: Color32) {
        let mut acc = offset;
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            self.dashed(a, b, dash, gap, acc, w, c);
            acc -= ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        }
    }

    /// Filled triangle arrow head with its tip at `tip`, pointing at `angle`.
    pub fn head(&self, tip: P, angle: f32, size: f32, c: Color32) {
        let (s, co) = angle.sin_cos();
        let back = (tip.0 - co * size, tip.1 - s * size);
        let (nx, ny) = (-s * size * 0.62, co * size * 0.62);
        self.poly(
            &[tip, (back.0 + nx, back.1 + ny), (back.0 - nx, back.1 - ny)],
            c,
        );
    }

    /// Straight arrow with a filled head.
    pub fn arrow(&self, from: P, to: P, w: f32, head: f32, c: Color32) {
        let ang = (to.1 - from.1).atan2(to.0 - from.0);
        let (s, co) = ang.sin_cos();
        let neck = (to.0 - co * head * 0.8, to.1 - s * head * 0.8);
        self.seg(from, neck, w, c);
        self.head(to, ang, head, c);
    }

    /// Arc with an arrow head at its end.
    #[allow(clippy::too_many_arguments)]
    pub fn arc_arrow(&self, c: P, r: f32, a0: f32, a1: f32, w: f32, head: f32, col: Color32) {
        let dir = if a1 >= a0 { 1.0 } else { -1.0 };
        let trim = head * 0.7 / r * dir;
        self.arc(c, r, a0, a1 - trim, w, col);
        let tip = (c.0 + r * a1.cos(), c.1 + r * a1.sin());
        let tangent = a1 + dir * std::f32::consts::FRAC_PI_2;
        self.head(tip, tangent, head, col);
    }

    /// Isometric cube centered at `c` with "radius" `s`.
    /// `faces` = `[top, left, right]` fill colors.
    pub fn cube(&self, c: P, s: f32, faces: [Color32; 3]) {
        let [top, left, right] = cube_faces(c, s);
        self.poly(&top, faces[0]);
        self.poly(&left, faces[1]);
        self.poly(&right, faces[2]);
    }

    /// Isometric cube with an outline and inner edges.
    pub fn cube_o(&self, c: P, s: f32, faces: [Color32; 3], w: f32, outline: Color32) {
        self.cube(c, s, faces);
        self.cube_edges(c, s, w, outline);
    }

    /// Isometric box with square footprint of edge `s` and height `h`;
    /// `front_top` is the front corner of the top face.
    /// `faces` = `[top, left, right]`.
    pub fn cuboid(&self, front_top: P, s: f32, h: f32, faces: [Color32; 3]) {
        let (fx, fy) = front_top;
        let k = s * 0.866;
        let top = [
            (fx, fy),
            (fx - k, fy - s * 0.5),
            (fx, fy - s),
            (fx + k, fy - s * 0.5),
        ];
        let left = [
            (fx, fy),
            (fx - k, fy - s * 0.5),
            (fx - k, fy - s * 0.5 + h),
            (fx, fy + h),
        ];
        let right = [
            (fx, fy),
            (fx, fy + h),
            (fx + k, fy - s * 0.5 + h),
            (fx + k, fy - s * 0.5),
        ];
        self.poly(&left, faces[1]);
        self.poly(&right, faces[2]);
        self.poly(&top, faces[0]);
    }

    /// Wireframe of an isometric cube (outer hexagon + the three inner edges).
    pub fn cube_edges(&self, c: P, s: f32, w: f32, col: Color32) {
        let h = hex(c, s);
        self.closed(&h, w, col);
        self.seg(c, h[0], w * 0.8, col);
        self.seg(c, h[2], w * 0.8, col);
        self.seg(c, h[4], w * 0.8, col);
    }

    /// Four-point sparkle star.
    pub fn sparkle(&self, c: P, r: f32, col: Color32) {
        if r <= 0.05 {
            return;
        }
        let k = r * 0.28;
        self.poly(
            &[
                (c.0, c.1 - r),
                (c.0 + k, c.1),
                (c.0, c.1 + r),
                (c.0 - k, c.1),
            ],
            col,
        );
        self.poly(
            &[
                (c.0 - r, c.1),
                (c.0, c.1 - k),
                (c.0 + r, c.1),
                (c.0, c.1 + k),
            ],
            col,
        );
    }

    /// Soft radial glow (several translucent discs).
    pub fn glow(&self, c: P, r: f32, col: Color32, strength: f32) {
        if strength <= 0.01 {
            return;
        }
        for i in 0..4 {
            let f = 1.0 - i as f32 * 0.22;
            self.circle(c, r * f, col.gamma_multiply(0.07 * strength));
        }
    }

    /// A tiny filled square ("pixel" / voxel seen from the front).
    pub fn pixel(&self, c: P, s: f32, col: Color32) {
        self.poly(
            &[
                (c.0 - s, c.1 - s),
                (c.0 + s, c.1 - s),
                (c.0 + s, c.1 + s),
                (c.0 - s, c.1 + s),
            ],
            col,
        );
    }
}

/// Points of an elliptic arc.
pub(crate) fn arc_pts(c: P, rx: f32, ry: f32, a0: f32, a1: f32) -> Vec<P> {
    let span = (a1 - a0).abs();
    let n = ((span / TAU) * 40.0).ceil().max(4.0) as usize;
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            (c.0 + rx * a.cos(), c.1 + ry * a.sin())
        })
        .collect()
}

/// Points of a rounded rectangle (clockwise).
pub(crate) fn rrect_pts(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Vec<P> {
    let r = r.min((x1 - x0) * 0.5).min((y1 - y0) * 0.5).max(0.0);
    if r <= 0.01 {
        return vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    }
    let q = std::f32::consts::FRAC_PI_2;
    let mut v = Vec::with_capacity(24);
    for (cx, cy, a) in [
        (x1 - r, y0 + r, -q),
        (x1 - r, y1 - r, 0.0),
        (x0 + r, y1 - r, q),
        (x0 + r, y0 + r, 2.0 * q),
    ] {
        for i in 0..=5 {
            let ang = a + q * i as f32 / 5.0;
            v.push((cx + r * ang.cos(), cy + r * ang.sin()));
        }
    }
    v
}

/// Hexagon of an isometric cube: `[top, upper-right, lower-right, bottom,
/// lower-left, upper-left]`.
pub(crate) fn hex(c: P, s: f32) -> [P; 6] {
    let k = s * 0.866;
    [
        (c.0, c.1 - s),
        (c.0 + k, c.1 - s * 0.5),
        (c.0 + k, c.1 + s * 0.5),
        (c.0, c.1 + s),
        (c.0 - k, c.1 + s * 0.5),
        (c.0 - k, c.1 - s * 0.5),
    ]
}

/// `[top, left, right]` faces of an isometric cube.
pub(crate) fn cube_faces(c: P, s: f32) -> [[P; 4]; 3] {
    let h = hex(c, s);
    [
        [h[5], h[0], h[1], c],
        [h[5], c, h[3], h[4]],
        [c, h[1], h[2], h[3]],
    ]
}

/// Face colors `[top, left, right]` derived from one base color.
pub(crate) fn shaded(base: Color32) -> [Color32; 3] {
    [
        palette::lerp(base, Color32::WHITE, 0.35),
        base,
        palette::shade(base, 0.62),
    ]
}

/// Metallic gray cube faces (as in the Voxel-ID logo).
pub(crate) const METAL_FACES: [Color32; 3] =
    [palette::METAL_LIGHT, palette::METAL, palette::METAL_DARK];

/// Standard easing: cubic ease-out.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Smoothstep easing.
pub(crate) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
