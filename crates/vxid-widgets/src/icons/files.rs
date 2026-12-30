//! File, import/export, image and palette icons.

use std::f32::consts::TAU;

use crate::theme::palette::*;

use super::pen::Pen;
use super::Icon;

pub(super) fn draw(p: &mut Pen, icon: Icon) {
    use Icon::*;
    match icon {
        New => {
            // Page with folded dog-ear corner + sparkle
            let page = [
                (5.5, 3.5),
                (14.5, 3.5),
                (18.5, 7.5),
                (18.5, 20.5),
                (5.5, 20.5),
            ];
            p.poly_s(&page, p.pri.gamma_multiply(0.3), 1.6, p.pri);
            p.line(
                &[(14.5, 3.5), (14.5, 7.5), (18.5, 7.5)],
                1.4,
                Color32::WHITE,
            );
            let s = 1.0 + 0.25 * p.osc01(5.0);
            p.sparkle((12.0, 13.5), 3.4 * s, p.sec);
        }
        Open | FolderOpen => {
            let flap = 1.1 * p.osc01(4.2);
            // Back tab
            p.poly_s(
                &[
                    (3.5, 6.0),
                    (9.5, 6.0),
                    (11.2, 8.0),
                    (19.5, 8.0),
                    (19.5, 19.0),
                    (3.5, 19.0),
                ],
                shade(p.pri, 0.72),
                1.4,
                p.pri,
            );
            // Front tilted flap
            p.poly_s(
                &[
                    (3.5, 19.0),
                    (5.5 + flap * 0.4, 10.5 + flap * 0.4),
                    (21.0, 10.5 + flap * 0.4),
                    (19.5, 19.0),
                ],
                p.sec,
                1.4,
                Color32::WHITE,
            );
        }
        Save | SaveAs => {
            // Floppy disk
            let body = [
                (4.5, 4.5),
                (16.5, 4.5),
                (19.5, 7.5),
                (19.5, 19.5),
                (4.5, 19.5),
            ];
            p.poly_s(&body, p.pri, 1.5, Color32::WHITE);
            p.rrect(8.0, 4.5, 15.5, 10.0, 0.8, METAL_LIGHT);
            p.rrect(7.2, 12.5, 16.8, 19.5, 1.0, PANEL);
            if icon == SaveAs {
                let wag = 0.6 * p.osc(4.5);
                p.seg((14.5, 16.5 + wag), (20.2, 10.8 + wag), 2.4, p.sec);
                p.circle((20.2, 10.8 + wag), 1.4, Color32::WHITE);
            } else {
                let glow = 0.5 + 0.5 * p.osc01(4.5);
                p.circle((12.0, 16.0), 1.8 * glow + 0.8, p.sec);
            }
        }
        Import => {
            let dy = 1.4 * p.osc01(4.5);
            // Tray at bottom
            p.line(
                &[(4.5, 14.5), (4.5, 19.5), (19.5, 19.5), (19.5, 14.5)],
                2.0,
                TEXT,
            );
            // Downward arrow into tray
            p.arrow((12.0, 4.0 + dy), (12.0, 15.5 + dy * 0.5), 2.2, 3.8, p.pri);
        }
        Export => {
            let dy = -1.4 * p.osc01(4.5);
            // Tray at bottom
            p.line(
                &[(4.5, 14.5), (4.5, 19.5), (19.5, 19.5), (19.5, 14.5)],
                2.0,
                TEXT,
            );
            // Upward arrow out of tray
            p.arrow((12.0, 15.5 + dy * 0.5), (12.0, 4.0 + dy), 2.2, 3.8, p.pri);
        }
        Image => {
            p.rrect_fs(4.0, 5.0, 20.0, 19.0, 2.0, PANEL, 1.6, p.pri);
            let sun_r = 2.0 + 0.4 * p.osc01(4.5);
            p.circle((8.5, 9.2), sun_r, YELLOW);
            p.poly(
                &[
                    (4.8, 18.2),
                    (10.2, 12.2),
                    (14.0, 15.8),
                    (16.5, 13.0),
                    (19.2, 18.2),
                ],
                p.sec,
            );
        }
        Palette => {
            let rot = 0.14 * p.osc(3.8);
            let xf = p.save();
            p.rotate(12.0, 12.0, rot);
            p.circle_s((12.0, 12.0), 8.2, p.pri, 1.5, Color32::WHITE);
            // Thumb hole
            p.circle((15.2, 15.2), 2.2, BG);
            // Paint dabs around the palette
            for (i, &col) in [CYAN, GREEN, YELLOW, RED, PURPLE].iter().enumerate() {
                let a = -2.4 + i as f32 * (TAU * 0.14);
                let (s, c) = a.sin_cos();
                p.circle((12.0 + c * 5.2, 12.0 + s * 5.2), 1.4, col);
            }
            p.restore(xf);
        }
        _ => {}
    }
}
