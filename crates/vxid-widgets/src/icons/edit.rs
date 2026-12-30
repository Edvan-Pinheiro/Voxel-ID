//! Edit operation and clipboard icons.

use std::f32::consts::{FRAC_PI_2, PI};

use crate::theme::palette::*;

use super::pen::{shaded, Pen};
use super::Icon;

pub(super) fn draw(p: &mut Pen, icon: Icon) {
    use Icon::*;
    match icon {
        Undo => {
            let sw = -0.22 * p.osc01(4.5);
            let xf = p.save();
            p.rotate(12.0, 13.0, sw);
            p.arc_arrow((12.5, 13.2), 6.8, PI * 0.22, -PI * 0.85, 2.2, 3.8, p.pri);
            p.restore(xf);
        }
        Redo => {
            let sw = 0.22 * p.osc01(4.5);
            let xf = p.save();
            p.rotate(12.0, 13.0, sw);
            p.arc_arrow((11.5, 13.2), 6.8, PI * 0.78, PI * 1.85, 2.2, 3.8, p.pri);
            p.restore(xf);
        }
        Copy => {
            let d = 0.9 * p.osc01(4.0);
            p.rrect_s(4.5, 4.5, 14.5, 15.5, 1.8, 1.5, TEXT_WEAK);
            p.rrect_fs(
                8.5 + d * 0.5,
                7.5 + d * 0.5,
                19.0 + d * 0.5,
                19.5 + d * 0.5,
                1.8,
                PANEL,
                1.7,
                p.pri,
            );
            p.seg((11.0 + d * 0.5, 11.5), (16.5 + d * 0.5, 11.5), 1.4, p.sec);
            p.seg((11.0 + d * 0.5, 15.0), (15.5 + d * 0.5, 15.0), 1.4, TEXT);
        }
        Paste => {
            let drop = 1.0 * p.osc01(4.5);
            // Clipboard board
            p.rrect_fs(5.0, 5.5, 19.0, 20.5, 2.0, PANEL, 1.6, TEXT_WEAK);
            // Clip at top
            p.rrect_fs(8.8, 3.5, 15.2, 7.0, 1.2, p.sec, 1.2, Color32::WHITE);
            // Pasted voxel on board
            p.cube((12.0, 13.8 + drop * 0.5), 4.0, shaded(p.pri));
        }
        Cut => {
            let snip = 0.22 * p.osc(5.5);
            // Blades
            let xf = p.save();
            p.rotate(11.0, 12.0, snip);
            p.seg((7.0, 16.5), (19.5, 6.0), 2.0, METAL_LIGHT);
            p.restore(xf);
            let xf = p.save();
            p.rotate(11.0, 12.0, -snip);
            p.seg((7.0, 7.5), (19.5, 18.0), 2.0, METAL_LIGHT);
            p.restore(xf);
            p.ring((6.5, 7.0), 2.8, 1.8, p.pri);
            p.ring((6.5, 17.0), 2.8, 1.8, p.sec);
            p.circle((11.0, 12.0), 1.3, Color32::WHITE);
        }
        Trash => {
            let lid = -0.28 * p.osc01(4.5);
            // Body
            p.poly_s(
                &[(6.5, 8.5), (17.5, 8.5), (16.3, 20.0), (7.7, 20.0)],
                p.pri.gamma_multiply(0.28),
                1.6,
                p.pri,
            );
            p.seg((10.2, 11.2), (10.5, 17.2), 1.4, p.sec);
            p.seg((13.8, 11.2), (13.5, 17.2), 1.4, p.sec);
            // Lid
            let xf = p.save();
            p.rotate(6.0, 7.0, lid);
            p.seg((5.0, 6.8), (19.0, 6.8), 2.0, p.pri);
            p.rrect_s(9.8, 4.2, 14.2, 6.8, 0.8, 1.5, p.sec);
            p.restore(xf);
        }
        Clear => {
            let s = 1.0 - 0.15 * p.osc01(4.5);
            let xf = p.save();
            p.scale(12.0, 12.0, s, s);
            p.cube_edges((12.0, 12.0), 7.2, 1.4, TEXT_WEAK);
            p.restore(xf);
            p.seg((6.5, 6.5), (17.5, 17.5), 2.2, p.pri);
            p.seg((17.5, 6.5), (6.5, 17.5), 2.2, p.pri);
        }
        Invert => {
            let rot = p.spin(2.4, PI);
            let xf = p.save();
            p.rotate(12.0, 12.0, rot);
            p.arc((12.0, 12.0), 7.5, -FRAC_PI_2, FRAC_PI_2, 1.8, p.pri);
            p.poly(
                &super::pen::arc_pts((12.0, 12.0), 7.5, 7.5, FRAC_PI_2, PI * 1.5),
                p.pri,
            );
            p.ring((12.0, 12.0), 7.5, 1.6, Color32::WHITE);
            p.circle((12.0, 8.2), 1.6, p.sec);
            p.circle((12.0, 15.8), 1.6, BG);
            p.restore(xf);
        }
        Flip => {
            let d = 1.0 * p.osc(4.5);
            p.poly_s(
                &[(4.5, 8.0), (10.0, 5.5), (10.0, 18.5), (4.5, 16.0)],
                p.pri,
                1.2,
                Color32::WHITE,
            );
            p.poly_s(
                &[(19.5, 8.0), (14.0, 5.5), (14.0, 18.5), (19.5, 16.0)],
                p.sec.gamma_multiply(0.75),
                1.2,
                p.sec,
            );
            p.arrow(
                (9.5 - d * 0.4, 12.0),
                (14.8 + d * 0.4, 12.0),
                1.7,
                2.8,
                Color32::WHITE,
            );
        }
        Rotate90 => {
            let rot = FRAC_PI_2 * p.osc01(3.8);
            let xf = p.save();
            p.rotate(12.0, 13.5, rot);
            p.cube((12.0, 13.5), 4.6, shaded(p.pri));
            p.restore(xf);
            p.arc_arrow((12.0, 13.5), 8.2, -PI * 0.78, -PI * 0.2, 1.9, 3.2, p.sec);
        }
        Shift => {
            let dx = 1.8 * p.osc(4.2);
            for (i, &(x, col)) in [(6.5, p.sec), (12.0, p.pri), (17.5, p.sec)]
                .iter()
                .enumerate()
            {
                let s = if i == 1 { 3.1 } else { 2.5 };
                p.cube((x + dx * 0.5, 10.2), s, shaded(col));
            }
            p.arrow((5.0, 18.0), (19.0, 18.0), 1.8, 3.0, p.pri);
        }
        ScaleUp => {
            let grow = 1.0 + 0.16 * p.osc01(4.2);
            p.cube_edges((8.5, 15.0), 3.6, 1.2, TEXT_WEAK);
            p.cube((13.5, 10.5), 4.8 * grow, shaded(p.pri));
            p.arrow((6.5, 17.5), (18.5, 5.5), 1.8, 3.2, p.sec);
        }
        ScaleDown => {
            let shrink = 1.0 - 0.16 * p.osc01(4.2);
            p.cube_edges((13.5, 10.0), 5.6, 1.2, TEXT_WEAK);
            p.cube((8.8, 14.8), 3.8 * shrink, shaded(p.pri));
            p.arrow((18.0, 6.0), (7.5, 16.5), 1.8, 3.2, p.sec);
        }
        Hollow => {
            let pulse = 1.0 + 0.08 * p.osc(4.0);
            p.cube_edges((12.0, 12.0), 7.5, 1.7, p.pri);
            p.cube((12.0, 12.0), 3.3 * pulse, [BG, BG, BG]);
            p.cube_edges((12.0, 12.0), 3.6 * pulse, 1.2, p.sec);
        }
        Outline => {
            let expand = 7.4 + 0.8 * p.osc01(4.2);
            p.cube_edges((12.0, 12.0), expand, 2.0, p.sec);
            p.cube((12.0, 12.0), 4.6, shaded(p.pri));
        }
        Erode => {
            let s = 5.4 - 0.7 * p.osc01(4.5);
            p.dashed_closed(
                &super::pen::hex((12.0, 12.0), 7.6),
                2.0,
                1.6,
                p.time * 3.0,
                1.3,
                TEXT_WEAK,
            );
            p.cube((12.0, 12.0), s, shaded(p.pri));
        }
        Crop => {
            let pad = 0.7 * p.osc01(4.0);
            // Two L-shaped crop brackets
            p.line(
                &[(4.0, 8.0), (16.0 - pad, 8.0), (16.0 - pad, 20.0)],
                2.0,
                p.pri,
            );
            p.line(
                &[(8.0 + pad, 4.0), (8.0 + pad, 16.0), (20.0, 16.0)],
                2.0,
                p.sec,
            );
            p.pixel((12.0, 12.0), 2.0, p.pri);
        }
        Center => {
            let pull = 1.0 - 0.45 * p.osc01(4.0);
            p.ring((12.0, 12.0), 8.0, 1.3, TEXT_WEAK);
            for &(fx, fy, tx, ty) in &[
                (12.0, 3.0, 12.0, 7.2),
                (12.0, 21.0, 12.0, 16.8),
                (3.0, 12.0, 7.2, 12.0),
                (21.0, 12.0, 16.8, 12.0),
            ] {
                p.arrow(
                    (fx, fy),
                    (12.0 + (tx - 12.0) * pull, 12.0 + (ty - 12.0) * pull),
                    1.5,
                    2.4,
                    p.sec,
                );
            }
            p.cube((12.0, 12.0), 3.3, shaded(p.pri));
        }
        ReplaceColor => {
            let sw = p.osc01(4.0);
            let c1 = lerp(p.pri, p.sec, sw);
            let c2 = lerp(p.sec, p.pri, sw);
            p.cube((7.5, 14.5), 4.0, shaded(c1));
            p.cube((16.5, 9.5), 4.0, shaded(c2));
            p.arc_arrow(
                (12.0, 12.0),
                6.8,
                -PI * 0.85,
                -PI * 0.25,
                1.8,
                2.8,
                Color32::WHITE,
            );
        }
        Noise => {
            let phase = p.phase(1.2) * std::f32::consts::TAU * p.t;
            let cells = [
                (6.0, 6.0, p.pri),
                (12.0, 6.0, p.sec),
                (18.0, 6.0, TEXT_WEAK),
                (6.0, 12.0, p.sec),
                (12.0, 12.0, p.pri),
                (18.0, 12.0, p.pri),
                (6.0, 18.0, TEXT_WEAK),
                (12.0, 18.0, p.sec),
                (18.0, 18.0, p.pri),
            ];
            for (i, &(x, y, col)) in cells.iter().enumerate() {
                let wobble = ((phase + i as f32 * 1.3).sin()) * 0.4 * p.t;
                p.pixel((x, y + wobble), 2.1, col);
            }
        }
        _ => {}
    }
}
