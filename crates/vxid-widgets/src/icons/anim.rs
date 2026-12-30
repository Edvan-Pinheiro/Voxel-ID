//! Playback, keyframe, timeline and curve interpolation icons.

use std::f32::consts::PI;

use crate::theme::palette::*;

use super::pen::Pen;
use super::Icon;

pub(super) fn draw(p: &mut Pen, icon: Icon) {
    use Icon::*;
    match icon {
        Play => {
            let nudge = 0.8 * p.osc01(4.5);
            p.poly_s(
                &[
                    (7.0 + nudge, 4.8),
                    (19.2 + nudge, 12.0),
                    (7.0 + nudge, 19.2),
                ],
                p.pri,
                1.4,
                Color32::WHITE,
            );
        }
        Pause => {
            let pulse = 0.4 * p.osc(4.5);
            p.rrect_fs(
                6.0,
                5.0 - pulse,
                10.2,
                19.0 + pulse,
                1.2,
                p.pri,
                1.2,
                Color32::WHITE,
            );
            p.rrect_fs(
                13.8,
                5.0 + pulse,
                18.0,
                19.0 - pulse,
                1.2,
                p.pri,
                1.2,
                Color32::WHITE,
            );
        }
        Stop => {
            p.rrect_fs(5.8, 5.8, 18.2, 18.2, 1.8, p.pri, 1.4, Color32::WHITE);
        }
        StepForward => {
            let dx = 0.8 * p.osc01(4.5);
            p.poly(
                &[(5.5 + dx, 6.0), (14.5 + dx, 12.0), (5.5 + dx, 18.0)],
                p.pri,
            );
            p.rrect(16.0, 6.0, 18.8, 18.0, 0.9, p.sec);
        }
        StepBack => {
            let dx = -0.8 * p.osc01(4.5);
            p.poly(
                &[(18.5 + dx, 6.0), (9.5 + dx, 12.0), (18.5 + dx, 18.0)],
                p.pri,
            );
            p.rrect(5.2, 6.0, 8.0, 18.0, 0.9, p.sec);
        }
        JumpStart => {
            p.rrect(4.5, 5.5, 7.0, 18.5, 0.9, p.sec);
            p.poly(&[(13.5, 6.5), (7.5, 12.0), (13.5, 17.5)], p.pri);
            p.poly(&[(19.5, 6.5), (13.5, 12.0), (19.5, 17.5)], p.pri);
        }
        JumpEnd => {
            p.rrect(17.0, 5.5, 19.5, 18.5, 0.9, p.sec);
            p.poly(&[(4.5, 6.5), (10.5, 12.0), (4.5, 17.5)], p.pri);
            p.poly(&[(10.5, 6.5), (16.5, 12.0), (10.5, 17.5)], p.pri);
        }
        Loop => {
            let rot = p.spin(2.4, PI);
            let xf = p.save();
            p.rotate(12.0, 12.0, rot);
            p.arc_arrow((12.0, 12.0), 7.2, -0.3, PI * 0.8, 2.0, 3.2, p.pri);
            p.arc_arrow((12.0, 12.0), 7.2, PI - 0.3, PI * 1.8, 2.0, 3.2, p.sec);
            p.restore(xf);
        }
        PingPong => {
            let x = p.osc(5.0) * 3.5;
            p.arrow((5.0, 8.5), (19.0, 8.5), 1.8, 3.0, p.pri);
            p.arrow((19.0, 15.5), (5.0, 15.5), 1.8, 3.0, p.sec);
            p.circle((12.0 + x, 12.0), 1.8, Color32::WHITE);
        }
        Once => {
            p.arrow((4.5, 12.0), (17.5, 12.0), 2.0, 3.5, p.pri);
            p.rrect(18.0, 6.5, 20.2, 17.5, 0.8, p.sec);
        }
        Keyframe | KeyframeAdd | KeyframeRemove => {
            let s = 6.2 + 0.6 * p.osc01(4.5);
            let cx = if icon == Keyframe { 12.0 } else { 10.2 };
            let cy = 12.0;
            let d = [(cx, cy - s), (cx + s, cy), (cx, cy + s), (cx - s, cy)];
            p.poly_s(&d, p.pri, 1.5, Color32::WHITE);
            if icon == KeyframeAdd {
                let c = (18.0, 16.8);
                p.circle_s(c, 4.0, GREEN, 1.2, BG);
                p.seg((c.0 - 2.0, c.1), (c.0 + 2.0, c.1), 1.6, BG);
                p.seg((c.0, c.1 - 2.0), (c.0, c.1 + 2.0), 1.6, BG);
            } else if icon == KeyframeRemove {
                let c = (18.0, 16.8);
                p.circle_s(c, 4.0, RED, 1.2, BG);
                p.seg((c.0 - 2.0, c.1), (c.0 + 2.0, c.1), 1.6, BG);
            }
        }
        Clip => {
            // Film strip
            p.rrect_fs(4.0, 5.0, 20.0, 19.0, 1.8, PANEL, 1.6, p.pri);
            p.seg((4.0, 12.0), (20.0, 12.0), 1.3, p.pri);
            for x in [6.8, 12.0, 17.2] {
                p.pixel((x, 7.2), 1.0, p.sec);
                p.pixel((x, 16.8), 1.0, p.sec);
            }
        }
        Group => {
            p.rrect_s(3.8, 6.0, 16.5, 16.0, 1.8, 1.5, p.sec);
            p.rrect_fs(7.2, 8.5, 20.2, 19.0, 1.8, PANEL, 1.6, p.pri);
            p.poly(&[(11.5, 11.2), (16.8, 13.8), (11.5, 16.4)], p.sec);
        }
        Timeline => {
            let head_x = 12.0 + 4.0 * p.osc(3.5);
            p.seg((3.5, 8.0), (20.5, 8.0), 1.5, TEXT_WEAK);
            p.seg((3.5, 14.5), (20.5, 14.5), 1.5, TEXT_WEAK);
            for &(x, y) in &[(7.0, 8.0), (15.5, 8.0), (10.5, 14.5), (17.5, 14.5)] {
                p.poly(
                    &[(x, y - 2.2), (x + 2.2, y), (x, y + 2.2), (x - 2.2, y)],
                    p.sec,
                );
            }
            // Playhead
            p.seg((head_x, 4.5), (head_x, 19.5), 1.8, p.pri);
            p.poly(
                &[(head_x - 2.4, 3.8), (head_x + 2.4, 3.8), (head_x, 6.8)],
                p.pri,
            );
        }
        Graph => {
            p.line(&[(4.0, 4.5), (4.0, 19.5), (20.0, 19.5)], 1.5, TEXT_WEAK);
            let pts: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let u = i as f32 / 16.0;
                    let x = 5.0 + u * 14.5;
                    let y = 12.5 - (u * PI * 2.0 + p.time * 3.0 * p.t).sin() * 5.2;
                    (x, y)
                })
                .collect();
            p.line(&pts, 2.0, p.pri);
            p.circle(pts[4], 1.8, p.sec);
            p.circle(pts[12], 1.8, p.sec);
        }
        InterpConstant => {
            p.line(
                &[(4.5, 17.5), (12.0, 17.5), (12.0, 6.5), (19.5, 6.5)],
                2.2,
                p.pri,
            );
            p.circle((4.5, 17.5), 2.1, p.sec);
            p.circle((19.5, 6.5), 2.1, p.sec);
        }
        InterpLinear => {
            p.seg((4.5, 18.0), (19.5, 6.0), 2.2, p.pri);
            p.circle((4.5, 18.0), 2.2, p.sec);
            p.circle((19.5, 6.0), 2.2, p.sec);
        }
        InterpBezier => {
            let pts: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let u = i as f32 / 16.0;
                    let s = super::pen::smooth(u);
                    (4.5 + u * 15.0, 18.0 - s * 12.0)
                })
                .collect();
            p.seg((4.5, 18.0), (10.5, 18.0), 1.3, TEXT_WEAK);
            p.seg((19.5, 6.0), (13.5, 6.0), 1.3, TEXT_WEAK);
            p.circle((10.5, 18.0), 1.5, p.sec);
            p.circle((13.5, 6.0), 1.5, p.sec);
            p.line(&pts, 2.2, p.pri);
            p.circle((4.5, 18.0), 2.2, Color32::WHITE);
            p.circle((19.5, 6.0), 2.2, Color32::WHITE);
        }
        _ => {}
    }
}
