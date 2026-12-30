//! Viewport, visibility, lock, camera and lighting icons.

use std::f32::consts::{PI, TAU};

use crate::theme::palette::*;

use super::pen::{shaded, Pen};
use super::Icon;

pub(super) fn draw(p: &mut Pen, icon: Icon) {
    use Icon::*;
    match icon {
        Perspective => {
            let pull = 0.6 * p.osc(3.8);
            // Trapezoid converging toward vanishing point
            let front = [(4.5, 8.5), (19.5, 8.5), (19.5, 19.5), (4.5, 19.5)];
            let back = [
                (8.2, 4.5 + pull * 0.3),
                (15.8, 4.5 + pull * 0.3),
                (15.8, 12.5),
                (8.2, 12.5),
            ];
            for i in 0..4 {
                p.seg(front[i], back[i], 1.3, p.sec);
            }
            p.closed(&back, 1.4, TEXT_WEAK);
            p.closed(&front, 1.7, p.pri);
        }
        Ortho => {
            let rot = 0.08 * p.osc(3.5);
            let xf = p.save();
            p.rotate(12.0, 12.0, rot);
            p.cube((12.0, 12.0), 7.5, shaded(p.pri.gamma_multiply(0.45)));
            p.cube_edges((12.0, 12.0), 7.5, 1.6, p.pri);
            p.restore(xf);
        }
        Grid => {
            // Isometric ground grid
            let n = 4;
            for i in 0..=n {
                let u = i as f32 / n as f32;
                let a = (3.5 + u * 8.5, 12.5 - u * 5.0);
                let b = (12.0 + u * 8.5, 17.5 - u * 5.0);
                let c = (12.0 - u * 8.5, 7.5 + u * 5.0);
                let d = (20.5 - u * 8.5, 12.5 + u * 5.0);
                let col = if i == 2 { p.sec } else { p.pri };
                p.seg(a, b, 1.3, col);
                p.seg(c, d, 1.3, col);
            }
        }
        Bounds => {
            let e = 7.6 + 0.5 * p.osc(4.0);
            let h = super::pen::hex((12.0, 12.0), e);
            p.dashed_closed(&h, 2.2, 1.5, p.time * 3.5 * p.t, 1.6, p.pri);
            for &pt in &h {
                p.pixel(pt, 1.2, p.sec);
            }
        }
        Wireframe => {
            let rot = 0.1 * p.osc(3.8);
            let xf = p.save();
            p.rotate(12.0, 12.0, rot);
            p.cube_edges((12.0, 12.0), 7.8, 1.7, p.pri);
            let h = super::pen::hex((12.0, 12.0), 7.8);
            p.seg(h[1], h[5], 1.1, p.sec);
            p.seg(h[1], h[3], 1.1, p.sec);
            p.seg(h[3], h[5], 1.1, p.sec);
            p.restore(xf);
        }
        Eye => {
            let blink = 1.0 - 0.25 * p.osc01(4.5);
            p.ellipse_s((12.0, 12.0), 8.5, 5.2 * blink, 1.7, TEXT);
            p.circle((12.0, 12.0), 3.2 * blink.max(0.5), p.pri);
            p.circle((11.0, 11.0), 1.1, Color32::WHITE);
        }
        EyeClosed => {
            p.arc((12.0, 11.0), 7.5, 0.2, PI - 0.2, 1.8, p.pri);
            for &(x0, y0, x1, y1) in &[
                (7.0, 14.5, 5.5, 17.5),
                (12.0, 16.0, 12.0, 19.2),
                (17.0, 14.5, 18.5, 17.5),
            ] {
                p.seg((x0, y0), (x1, y1), 1.5, p.pri);
            }
        }
        Lock => {
            let shake = 0.5 * p.osc(6.0);
            let xf = p.save();
            p.translate(shake, 0.0);
            p.arc((12.0, 10.0), 4.2, PI, TAU, 2.0, p.sec);
            p.rrect_fs(5.5, 10.0, 18.5, 20.0, 2.0, p.pri, 1.4, Color32::WHITE);
            p.circle((12.0, 14.2), 1.5, BG);
            p.seg((12.0, 15.0), (12.0, 17.6), 1.6, BG);
            p.restore(xf);
        }
        Unlock => {
            let lift = 1.2 * p.osc01(4.5);
            p.arc((15.2, 8.8 - lift), 4.0, PI, TAU * 0.92, 2.0, p.sec);
            p.rrect_fs(5.5, 10.5, 18.5, 20.0, 2.0, p.pri, 1.4, Color32::WHITE);
            p.circle((12.0, 15.0), 1.6, BG);
        }
        FrameAll => {
            let d = 0.8 * p.osc01(4.5);
            // 4 corner brackets
            let (lo, hi) = (4.0 - d, 20.0 + d);
            p.line(&[(lo, lo + 4.2), (lo, lo), (lo + 4.2, lo)], 1.9, p.pri);
            p.line(&[(hi - 4.2, lo), (hi, lo), (hi, lo + 4.2)], 1.9, p.pri);
            p.line(&[(lo, hi - 4.2), (lo, hi), (lo + 4.2, hi)], 1.9, p.pri);
            p.line(&[(hi - 4.2, hi), (hi, hi), (hi, hi - 4.2)], 1.9, p.pri);
            p.cube((12.0, 12.0), 4.2, shaded(p.sec));
        }
        Camera => {
            let flash = p.osc01(5.0);
            p.rrect_fs(3.5, 7.5, 20.5, 19.0, 2.2, PANEL, 1.6, p.pri);
            p.poly(&[(8.0, 7.5), (9.8, 5.0), (14.2, 5.0), (16.0, 7.5)], p.pri);
            p.circle_s((12.0, 13.2), 3.8, BG, 1.8, p.sec);
            p.circle((12.0, 13.2), 1.6 + 0.6 * flash, p.pri);
            p.circle((17.5, 10.0), 1.0, p.sec);
        }
        Light => {
            let pulse = p.osc01(5.0);
            p.glow((12.0, 10.0), 9.0, p.pri, 0.5 + 0.5 * pulse);
            p.circle_s((12.0, 9.8), 5.2, p.pri, 1.4, Color32::WHITE);
            p.rrect_fs(9.2, 14.5, 14.8, 18.5, 1.0, METAL_LIGHT, 1.2, TEXT);
            p.seg((10.2, 20.0), (13.8, 20.0), 1.6, p.sec);
        }
        Sun => {
            let rot = p.spin(1.8, PI * 0.25);
            p.circle_s((12.0, 12.0), 4.6, p.pri, 1.4, Color32::WHITE);
            let xf = p.save();
            p.rotate(12.0, 12.0, rot);
            for i in 0..8 {
                let a = i as f32 * (TAU / 8.0);
                let (s, c) = a.sin_cos();
                p.seg(
                    (12.0 + c * 6.8, 12.0 + s * 6.8),
                    (12.0 + c * 9.5, 12.0 + s * 9.5),
                    1.7,
                    p.sec,
                );
            }
            p.restore(xf);
        }
        Fullscreen => {
            let d = 1.0 * p.osc01(4.5);
            for &(dx, dy) in &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let tip = (12.0 + dx * (6.8 + d), 12.0 + dy * (6.8 + d));
                p.arrow((12.0 + dx * 2.2, 12.0 + dy * 2.2), tip, 1.7, 2.8, p.pri);
            }
        }
        _ => {}
    }
}
