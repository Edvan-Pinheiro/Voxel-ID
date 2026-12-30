//! Brand logo and tool icons (selection, brushes, transforms, rig, mirror).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::theme::palette::*;

use super::pen::{shaded, Pen, METAL_FACES};
use super::Icon;

pub(super) fn draw(p: &mut Pen, icon: Icon) {
    use Icon::*;
    match icon {
        Logo => {
            let bob = p.osc(3.2) * 0.7;
            // RGB axes
            p.seg((12.0, 12.5), (20.5, 17.2), 1.6, AXIS_X);
            p.seg((12.0, 12.5), (3.5, 17.2), 1.6, AXIS_Y);
            p.seg((12.0, 12.5), (12.0, 2.8), 1.6, AXIS_Z);
            // Base metallic cubes
            p.cube_o((7.8, 14.5), 3.6, METAL_FACES, 0.9, BG);
            p.cube_o((16.2, 14.5), 3.6, METAL_FACES, 0.9, BG);
            // Glowing accent cubes
            p.cube_o((12.0, 16.8), 3.6, shaded(p.sec), 0.9, BG);
            p.cube_o((12.0, 8.2 - bob), 4.2, shaded(p.pri), 1.0, Color32::WHITE);
            if p.t > 0.05 || p.active {
                p.sparkle((18.5, 5.5), 2.2 * p.t.max(0.5), Color32::WHITE);
            }
        }
        Select => {
            let tilt = -0.12 * p.osc(4.0);
            let xf = p.save();
            p.rotate(9.0, 9.0, tilt);
            let pts = [
                (5.5, 3.5),
                (5.5, 18.5),
                (9.8, 14.8),
                (12.8, 20.5),
                (15.2, 19.3),
                (12.2, 13.6),
                (17.8, 13.6),
            ];
            p.poly_s(&pts, p.pri, 1.3, Color32::WHITE);
            p.restore(xf);
        }
        SelectBox => {
            let off = p.time * 4.5 * p.t;
            let pad = 0.6 * p.osc(3.5);
            let (x0, y0, x1, y1) = (4.0 - pad, 4.0 - pad, 20.0 + pad, 20.0 + pad);
            p.dashed_closed(
                &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)],
                2.2,
                1.8,
                off,
                1.6,
                p.pri,
            );
            for &(cx, cy) in &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)] {
                p.pixel((cx, cy), 1.3, p.sec);
            }
            p.cube((12.0, 12.5), 3.8, shaded(p.pri));
        }
        MagicWand => {
            let wag = 0.14 * p.osc(5.0);
            let xf = p.save();
            p.rotate(12.0, 12.0, wag);
            p.seg((4.5, 19.5), (15.5, 8.5), 2.6, METAL);
            p.seg((12.5, 11.5), (15.5, 8.5), 2.8, p.pri);
            p.restore(xf);
            let s = 1.0 + 0.35 * p.osc01(6.0);
            p.sparkle((17.5, 6.5), 3.4 * s, p.sec);
            p.sparkle((9.0, 5.5), 2.0 * (0.6 + 0.4 * p.t), p.pri);
            p.sparkle((19.5, 13.0), 1.8 * (0.6 + 0.4 * p.t), Color32::WHITE);
        }
        Attach => {
            let drop = (1.0 - p.osc01(4.0)) * 1.2 * p.t;
            p.cube((10.0, 13.5 + drop * 0.3), 5.2, shaded(p.pri));
            let c = (17.5, 6.8);
            p.circle_s(c, 4.2, p.sec, 1.2, BG);
            p.seg((c.0 - 2.2, c.1), (c.0 + 2.2, c.1), 1.7, BG);
            p.seg((c.0, c.1 - 2.2), (c.0, c.1 + 2.2), 1.7, BG);
        }
        Erase => {
            let slide = p.osc(4.5) * 1.1;
            let xf = p.save();
            p.translate(slide, -slide * 0.4);
            // Pink/red + white two-part eraser block
            p.poly_s(
                &[(4.5, 14.5), (12.5, 6.5), (19.5, 11.5), (11.5, 19.5)],
                p.pri,
                1.3,
                Color32::WHITE,
            );
            p.poly(
                &[(4.5, 14.5), (8.5, 10.5), (15.5, 15.5), (11.5, 19.5)],
                p.sec,
            );
            p.restore(xf);
            p.seg((4.0, 20.0), (20.0, 20.0), 1.5, TEXT_WEAK);
        }
        Paint => {
            let wag = 0.18 * p.osc(4.5);
            let xf = p.save();
            p.rotate(12.0, 12.0, wag);
            // Handle
            p.seg((18.5, 4.5), (11.5, 11.5), 2.4, METAL_LIGHT);
            // Ferrule
            p.seg((12.5, 10.5), (10.2, 12.8), 3.0, METAL_DARK);
            // Bristles
            p.poly(
                &[
                    (10.5, 12.0),
                    (12.5, 14.0),
                    (7.5, 18.5),
                    (4.5, 19.0),
                    (6.0, 15.5),
                ],
                p.pri,
            );
            p.restore(xf);
            // Paint drop
            let r = 1.8 + 0.6 * p.osc01(5.0);
            p.circle((17.0, 17.5), r, p.sec);
        }
        BrushVoxel => {
            let pulse = 1.0 + 0.1 * p.osc(4.0);
            p.cube_o(
                (12.0, 12.5),
                6.5 * pulse,
                shaded(p.pri),
                1.2,
                Color32::WHITE,
            );
        }
        BrushLine => {
            let a = (5.5, 18.5);
            let b = (18.5, 5.5);
            p.seg(a, b, 2.0, p.sec);
            for i in 0..4 {
                let u = i as f32 / 3.0;
                let cx = a.0 + (b.0 - a.0) * u;
                let cy = a.1 + (b.1 - a.1) * u;
                let s = if i == 3 {
                    2.5 + 0.5 * p.osc01(5.0)
                } else {
                    2.4
                };
                p.cube((cx, cy), s, shaded(p.pri));
            }
        }
        BrushBox => {
            let h = 6.5 + 1.4 * p.osc01(4.0);
            p.cuboid((12.0, 12.5 - (h - 6.5) * 0.5), 6.2, h, shaded(p.pri));
            p.cube_edges((12.0, 12.5), 6.2, 1.0, Color32::WHITE);
        }
        BrushSphere => {
            let r = 7.5;
            p.circle((12.0, 12.0), r, shade(p.pri, 0.72));
            p.circle((10.8, 10.8), r * 0.78, p.pri);
            p.circle((9.2, 8.8), r * 0.34, lerp(p.pri, Color32::WHITE, 0.65));
            p.ellipse_s((12.0, 12.0), r, r * 0.38, 1.1, p.sec.gamma_multiply(0.8));
        }
        BrushCircle => {
            let tilt = 0.08 * p.osc(4.0);
            let xf = p.save();
            p.rotate(12.0, 12.0, tilt);
            p.ellipse((12.0, 13.2), 8.2, 4.6, shade(p.pri, 0.65));
            p.ellipse((12.0, 11.5), 8.2, 4.6, p.pri);
            p.ellipse_s((12.0, 11.5), 8.2, 4.6, 1.3, Color32::WHITE);
            p.circle((12.0, 11.5), 1.5, p.sec);
            p.restore(xf);
        }
        BrushFace => {
            let lift = 1.6 + 1.4 * p.osc01(4.5);
            p.cube((12.0, 14.5), 5.2, METAL_FACES);
            let top = super::pen::cube_faces((12.0, 14.5 - lift), 5.2)[0];
            p.poly_s(&top, p.pri, 1.2, Color32::WHITE);
            p.arrow((12.0, 11.5), (12.0, 4.0), 1.8, 3.0, p.sec);
        }
        Fill => {
            let tilt = 0.22 * p.osc01(4.0);
            let xf = p.save();
            p.rotate(11.0, 11.0, tilt);
            p.poly_s(
                &[(6.0, 10.5), (12.5, 4.5), (17.5, 9.5), (11.0, 15.5)],
                METAL_LIGHT,
                1.4,
                TEXT,
            );
            p.arc((9.5, 7.5), 3.2, PI * 0.9, TAU * 0.95, 1.4, TEXT_WEAK);
            p.restore(xf);
            // Pouring paint stream & puddle
            p.poly(&[(16.2, 10.2), (18.8, 14.5), (15.2, 14.5)], p.pri);
            p.ellipse((15.5, 18.8), 4.8 + p.osc01(4.0), 2.0, p.pri);
        }
        Picker => {
            let bob = p.osc(4.5) * 0.8;
            let xf = p.save();
            p.translate(bob * 0.5, -bob);
            // Eyedropper glass tube
            p.seg((6.0, 18.0), (14.5, 9.5), 3.0, TEXT);
            p.seg((6.8, 17.2), (12.5, 11.5), 1.8, p.pri);
            // Crossbar + rubber bulb
            p.seg((12.0, 7.0), (17.0, 12.0), 2.2, METAL_LIGHT);
            p.seg((14.5, 9.5), (18.2, 5.8), 4.2, p.sec);
            p.restore(xf);
            p.circle((5.2, 19.2), 1.6, p.pri);
        }
        Move => {
            let d = 0.9 * p.osc01(4.5);
            p.arrow((12.0, 12.0), (12.0, 3.2 - d), 1.8, 3.0, AXIS_Z);
            p.arrow((12.0, 12.0), (12.0, 20.8 + d), 1.8, 3.0, AXIS_Z);
            p.arrow((12.0, 12.0), (3.2 - d, 12.0), 1.8, 3.0, AXIS_Y);
            p.arrow((12.0, 12.0), (20.8 + d, 12.0), 1.8, 3.0, AXIS_X);
            p.circle_s((12.0, 12.0), 2.3, p.sec, 1.2, BG);
        }
        Rotate => {
            let a = p.spin(2.6, PI);
            let xf = p.save();
            p.rotate(12.0, 12.0, a);
            p.arc_arrow((12.0, 12.0), 7.8, -0.4, PI * 0.75, 2.0, 3.4, p.pri);
            p.arc_arrow((12.0, 12.0), 7.8, PI - 0.4, PI * 1.75, 2.0, 3.4, p.sec);
            p.restore(xf);
            p.circle((12.0, 12.0), 2.0, TEXT);
        }
        Scale => {
            let s = 1.0 + 0.14 * p.osc(4.0);
            p.rrect_s(4.5, 9.5, 14.5, 19.5, 1.5, 1.5, TEXT_WEAK);
            let hi = 18.5 + 1.2 * (s - 1.0) * 6.0;
            p.arrow((9.5, 14.5), (hi, 24.0 - hi), 2.0, 3.4, p.pri);
            p.pixel((18.5, 5.5), 2.0, p.sec);
        }
        Pivot => {
            let rot = p.spin(1.8, FRAC_PI_2);
            let xf = p.save();
            p.rotate(12.0, 12.0, rot);
            p.ring((12.0, 12.0), 6.8, 1.6, p.pri);
            for &(x0, y0, x1, y1) in &[
                (12.0, 2.5, 12.0, 6.2),
                (12.0, 17.8, 12.0, 21.5),
                (2.5, 12.0, 6.2, 12.0),
                (17.8, 12.0, 21.5, 12.0),
            ] {
                p.seg((x0, y0), (x1, y1), 1.6, p.pri);
            }
            p.restore(xf);
            p.circle_s((12.0, 12.0), 2.4, p.sec, 1.0, Color32::WHITE);
        }
        Bone => {
            let wag = 0.15 * p.osc(4.0);
            let xf = p.save();
            p.rotate(6.5, 17.5, wag);
            let oct = [(6.5, 17.5), (7.2, 12.8), (17.5, 6.5), (11.2, 16.8)];
            p.poly_s(&oct, p.pri.gamma_multiply(0.55), 1.6, p.pri);
            p.circle_s((6.5, 17.5), 2.3, p.sec, 1.2, Color32::WHITE);
            p.circle_s((17.5, 6.5), 1.7, p.pri, 1.0, Color32::WHITE);
            p.restore(xf);
        }
        Helper => {
            let rot = 0.2 * p.osc(3.5);
            let xf = p.save();
            p.rotate(12.0, 12.0, rot);
            p.seg((4.0, 12.0), (20.0, 12.0), 1.5, AXIS_X);
            p.seg((12.0, 4.0), (12.0, 20.0), 1.5, AXIS_Z);
            p.seg((6.8, 17.2), (17.2, 6.8), 1.5, AXIS_Y);
            let d = [(12.0, 6.2), (17.8, 12.0), (12.0, 17.8), (6.2, 12.0)];
            p.closed(&d, 1.6, p.pri);
            p.circle((12.0, 12.0), 2.0, p.sec);
            p.restore(xf);
        }
        AutoRig => {
            let wave = 0.8 * p.osc(4.5);
            // Head + torso + limbs hierarchy
            let head = (12.0, 5.2);
            let neck = (12.0, 9.0);
            let hip = (12.0, 14.8);
            p.seg(head, hip, 2.0, p.pri);
            p.seg(neck, (6.0, 12.5 - wave), 1.8, p.pri);
            p.seg(neck, (18.0, 12.5 + wave), 1.8, p.pri);
            p.seg(hip, (7.8, 20.2), 1.8, p.pri);
            p.seg(hip, (16.2, 20.2), 1.8, p.pri);
            p.circle_s(head, 2.3, p.sec, 1.2, Color32::WHITE);
            for &jt in &[neck, hip, (6.0, 12.5 - wave), (18.0, 12.5 + wave)] {
                p.circle(jt, 1.5, Color32::WHITE);
            }
            p.sparkle((18.8, 5.2), 2.2 * (0.6 + 0.4 * p.t), p.sec);
        }
        Mirror | MirrorX | MirrorY | MirrorZ => {
            let d = 0.8 * p.osc(4.0);
            let plane_col = match icon {
                MirrorX => AXIS_X,
                MirrorY => AXIS_Y,
                MirrorZ => AXIS_Z,
                _ => p.sec,
            };
            p.dashed((12.0, 3.0), (12.0, 21.0), 2.2, 1.6, 0.0, 1.8, plane_col);
            p.poly_s(
                &[(9.5 - d, 7.0), (9.5 - d, 17.0), (4.2 - d, 12.0)],
                p.pri,
                1.3,
                Color32::WHITE,
            );
            p.poly_s(
                &[(14.5 + d, 7.0), (14.5 + d, 17.0), (19.8 + d, 12.0)],
                p.pri.gamma_multiply(0.55),
                1.3,
                plane_col,
            );
        }
        _ => {}
    }
}
