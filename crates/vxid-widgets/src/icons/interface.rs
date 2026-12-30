//! Generic UI, status, workspace and input device icons.

use std::f32::consts::{PI, TAU};

use crate::theme::palette::*;

use super::pen::{shaded, Pen};
use super::Icon;

pub(super) fn draw(p: &mut Pen, icon: Icon) {
    use Icon::*;
    match icon {
        Plus => {
            let s = 1.0 + 0.12 * p.osc01(4.5);
            let xf = p.save();
            p.scale(12.0, 12.0, s, s);
            p.seg((5.5, 12.0), (18.5, 12.0), 2.4, p.pri);
            p.seg((12.0, 5.5), (12.0, 18.5), 2.4, p.pri);
            p.restore(xf);
        }
        Minus => {
            p.seg((5.5, 12.0), (18.5, 12.0), 2.4, p.pri);
        }
        Rename => {
            let x = p.osc(4.5) * 1.0;
            p.rrect_fs(3.5, 7.5, 20.5, 16.5, 1.8, FIELD, 1.5, p.pri);
            // I-beam cursor
            let cx = 14.5 + x;
            p.seg((cx, 5.0), (cx, 19.0), 1.8, p.sec);
            p.seg((cx - 2.2, 5.0), (cx + 2.2, 5.0), 1.6, p.sec);
            p.seg((cx - 2.2, 19.0), (cx + 2.2, 19.0), 1.6, p.sec);
        }
        Duplicate => {
            let d = 0.8 * p.osc01(4.2);
            p.cube((9.2 - d * 0.4, 13.8), 4.2, shaded(p.sec));
            p.cube_o(
                (14.8 + d * 0.4, 10.5),
                4.5,
                shaded(p.pri),
                1.1,
                Color32::WHITE,
            );
        }
        Settings => {
            let rot = p.spin(2.0, TAU / 8.0);
            let xf = p.save();
            p.rotate(12.0, 12.0, rot);
            for i in 0..8 {
                let a = i as f32 * (TAU / 8.0);
                let (s, c) = a.sin_cos();
                p.seg(
                    (12.0 + c * 5.0, 12.0 + s * 5.0),
                    (12.0 + c * 8.6, 12.0 + s * 8.6),
                    2.6,
                    p.pri,
                );
            }
            p.circle_s((12.0, 12.0), 6.2, p.pri, 1.4, Color32::WHITE);
            p.circle_s((12.0, 12.0), 2.8, BG, 1.4, p.sec);
            p.restore(xf);
        }
        Language => {
            let sw = 0.8 * p.osc(3.5);
            p.ring((12.0, 12.0), 8.0, 1.7, p.pri);
            p.ellipse_s((12.0, 12.0), 4.0 + sw * 0.3, 8.0, 1.4, p.sec);
            p.seg((4.2, 12.0), (19.8, 12.0), 1.4, p.pri);
            p.seg((5.5, 8.2), (18.5, 8.2), 1.1, p.pri);
            p.seg((5.5, 15.8), (18.5, 15.8), 1.1, p.pri);
        }
        Help => {
            p.circle_s((12.0, 12.0), 8.5, p.pri.gamma_multiply(0.28), 1.7, p.pri);
            p.arc((12.0, 9.6), 2.4, PI * 1.1, PI * 0.25, 2.0, p.sec);
            p.seg((12.0, 12.0), (12.0, 13.8), 2.0, p.sec);
            p.circle((12.0, 16.8), 1.2, p.sec);
        }
        Info => {
            p.circle_s((12.0, 12.0), 8.5, p.pri.gamma_multiply(0.28), 1.7, p.pri);
            p.circle((12.0, 7.8), 1.3, p.sec);
            p.seg((12.0, 11.0), (12.0, 16.8), 2.2, p.sec);
        }
        Warning => {
            let tri = [(12.0, 4.0), (20.5, 19.2), (3.5, 19.2)];
            p.poly_s(&tri, p.pri, 1.5, Color32::WHITE);
            p.seg((12.0, 9.5), (12.0, 14.2), 2.1, p.sec);
            p.circle((12.0, 16.8), 1.2, p.sec);
        }
        Error => {
            p.circle_s((12.0, 12.0), 8.5, p.pri, 1.5, Color32::WHITE);
            p.seg((8.5, 8.5), (15.5, 15.5), 2.2, p.sec);
            p.seg((15.5, 8.5), (8.5, 15.5), 2.2, p.sec);
        }
        Check => {
            p.circle_s((12.0, 12.0), 8.5, p.pri.gamma_multiply(0.25), 1.6, p.pri);
            p.line(&[(7.2, 12.3), (10.6, 15.8), (17.0, 8.6)], 2.3, p.pri);
        }
        Close => {
            let rot = 0.15 * p.osc(4.5);
            let xf = p.save();
            p.rotate(12.0, 12.0, rot);
            let col = lerp(p.pri, p.sec, p.t);
            p.seg((6.2, 6.2), (17.8, 17.8), 2.2, col);
            p.seg((17.8, 6.2), (6.2, 17.8), 2.2, col);
            p.restore(xf);
        }
        Menu => {
            let d = 0.8 * p.osc(4.5);
            p.seg((4.5, 7.0), (19.5, 7.0), 2.1, p.pri);
            p.seg((4.5 + d, 12.0), (19.5 - d, 12.0), 2.1, p.sec);
            p.seg((4.5, 17.0), (19.5, 17.0), 2.1, p.pri);
        }
        ChevronDown => {
            let dy = 0.7 * p.osc01(4.5);
            p.line(
                &[(6.0, 9.2 + dy), (12.0, 15.2 + dy), (18.0, 9.2 + dy)],
                2.2,
                p.pri,
            );
        }
        ChevronRight => {
            let dx = 0.7 * p.osc01(4.5);
            p.line(
                &[(9.2 + dx, 6.0), (15.2 + dx, 12.0), (9.2 + dx, 18.0)],
                2.2,
                p.pri,
            );
        }
        Search => {
            let d = 0.6 * p.osc(4.5);
            p.ring((10.5 + d * 0.4, 10.5 + d * 0.4), 5.6, 2.0, p.pri);
            p.seg((14.6 + d * 0.4, 14.6 + d * 0.4), (19.5, 19.5), 2.4, p.sec);
        }
        WorkspaceModel => {
            let lift = 0.7 * p.osc(4.0);
            p.cube_o((12.0, 12.5 - lift), 7.0, shaded(p.pri), 1.3, Color32::WHITE);
            p.sparkle((18.5, 6.0), 2.2, p.sec);
        }
        WorkspaceAnimate => {
            let rot = 0.15 * p.osc(4.5);
            let xf = p.save();
            p.rotate(7.0, 16.5, rot);
            p.poly_s(
                &[(7.0, 16.5), (8.0, 12.2), (17.5, 6.5), (11.5, 15.5)],
                p.pri,
                1.4,
                Color32::WHITE,
            );
            p.restore(xf);
            // Keyframe diamond badge
            let d = [(17.5, 13.5), (20.2, 16.2), (17.5, 18.9), (14.8, 16.2)];
            p.poly_s(&d, p.sec, 1.0, Color32::WHITE);
        }
        WorkspaceRender => {
            p.cube((11.5, 13.5), 5.6, shaded(p.pri));
            p.circle((18.0, 6.0), 2.4, p.sec);
            for &(tx, ty) in &[(14.2, 8.2), (15.5, 10.0), (12.8, 6.5)] {
                p.seg((18.0, 6.0), (tx, ty), 1.3, p.sec);
            }
        }
        Keyboard => {
            p.rrect_fs(3.0, 6.5, 21.0, 18.5, 2.0, PANEL, 1.6, p.pri);
            for x in [6.5, 10.2, 13.8, 17.5] {
                p.pixel((x, 10.0), 1.0, p.sec);
            }
            p.seg((7.5, 14.8), (16.5, 14.8), 2.0, p.sec);
        }
        Mouse => {
            p.rrect_fs(6.5, 4.0, 17.5, 20.0, 5.2, PANEL, 1.7, p.pri);
            p.seg((12.0, 4.5), (12.0, 11.0), 1.4, p.pri);
            let wy = 7.8 + 0.8 * p.osc(4.5);
            p.seg((12.0, wy - 1.2), (12.0, wy + 1.2), 2.2, p.sec);
        }
        Touch => {
            let r = 4.2 + 1.6 * p.osc01(4.5);
            p.ring((12.0, 8.5), r, 1.4, p.sec);
            p.rrect_fs(9.8, 8.5, 14.2, 19.5, 2.1, p.pri, 1.3, Color32::WHITE);
            p.circle((12.0, 8.5), 1.5, Color32::WHITE);
        }
        _ => {}
    }
}
