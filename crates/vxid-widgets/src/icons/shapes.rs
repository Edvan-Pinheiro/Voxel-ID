//! Shape generator icons.

use crate::theme::palette::*;

use super::pen::{shaded, Pen};
use super::Icon;

pub(super) fn draw(p: &mut Pen, icon: Icon) {
    use Icon::*;
    match icon {
        Shapes => {
            let bob = p.osc(3.8) * 0.6;
            // Cube
            p.cube((7.8, 15.0), 4.0, shaded(p.pri));
            // Sphere
            p.circle((16.5, 14.8), 4.0, p.sec);
            p.circle((15.4, 13.5), 1.5, lerp(p.sec, Color32::WHITE, 0.55));
            // Cone on top
            p.poly_s(
                &[(12.0, 4.0 - bob), (16.8, 11.5 - bob), (7.2, 11.5 - bob)],
                lerp(p.pri, p.sec, 0.5),
                1.2,
                Color32::WHITE,
            );
        }
        Sphere => {
            let rot = p.osc(3.5) * 0.6;
            p.circle((12.0, 12.0), 8.0, shade(p.pri, 0.72));
            p.circle((10.8, 10.6), 6.2, p.pri);
            p.ellipse_s((12.0, 12.0), 8.0, 3.0 + rot * 0.4, 1.3, p.sec);
            p.ellipse_s((12.0, 12.0), 3.0 + rot * 0.4, 8.0, 1.3, Color32::WHITE);
            p.circle((9.2, 8.6), 1.8, Color32::WHITE);
        }
        Cylinder => {
            let dh = 0.8 * p.osc01(4.0);
            let top = 6.5 - dh;
            let bot = 17.5 + dh * 0.5;
            p.poly(&[(5.5, top), (18.5, top), (18.5, bot), (5.5, bot)], p.pri);
            p.ellipse((12.0, bot), 6.5, 2.6, shade(p.pri, 0.72));
            p.ellipse_s((12.0, top), 6.5, 2.6, 1.4, Color32::WHITE);
            p.ellipse((12.0, top), 6.2, 2.3, lerp(p.pri, p.sec, 0.45));
        }
        Cone => {
            let tip_y = 4.2 - 0.9 * p.osc01(4.2);
            p.ellipse((12.0, 18.0), 7.2, 2.8, shade(p.pri, 0.68));
            p.poly_s(
                &[(12.0, tip_y), (19.2, 18.0), (4.8, 18.0)],
                p.pri,
                1.3,
                Color32::WHITE,
            );
            p.ellipse_s((12.0, 18.0), 7.2, 2.8, 1.4, p.sec);
        }
        Torus => {
            let tilt = 0.14 * p.osc(3.8);
            let xf = p.save();
            p.rotate(12.0, 12.0, tilt);
            p.ellipse((12.0, 12.8), 8.5, 5.2, shade(p.pri, 0.68));
            p.ellipse((12.0, 11.6), 8.5, 5.2, p.pri);
            p.ellipse_s((12.0, 11.6), 8.5, 5.2, 1.4, Color32::WHITE);
            p.ellipse((12.0, 11.8), 3.6, 2.0, BG);
            p.ellipse_s((12.0, 11.8), 3.6, 2.0, 1.3, p.sec);
            p.restore(xf);
        }
        Pyramid => {
            let lift = 0.6 * p.osc01(4.2);
            // 3 stepped tiers
            p.cuboid((12.0, 16.2), 7.8, 2.4, shaded(shade(p.pri, 0.78)));
            p.cuboid((12.0, 12.8 - lift * 0.4), 5.4, 2.4, shaded(p.pri));
            p.cuboid((12.0, 9.4 - lift), 3.0, 2.4, shaded(p.sec));
        }
        Terrain => {
            let shift = p.osc(3.5) * 0.7;
            // Mountain silhouette + snow cap
            p.poly_s(
                &[
                    (3.0, 19.0),
                    (8.5, 8.5 + shift * 0.4),
                    (13.0, 13.5),
                    (16.8, 6.5 - shift * 0.5),
                    (21.0, 19.0),
                ],
                p.pri,
                1.4,
                Color32::WHITE,
            );
            p.poly(
                &[
                    (16.8, 6.5 - shift * 0.5),
                    (18.7, 11.2),
                    (16.8, 10.2),
                    (15.0, 11.2),
                ],
                p.sec,
            );
        }
        Menger => {
            let pulse = 1.0 + 0.06 * p.osc(4.0);
            p.cube_o(
                (12.0, 12.0),
                8.0 * pulse,
                shaded(p.pri),
                1.2,
                Color32::WHITE,
            );
            // Carved center holes on the 3 visible faces
            p.cube((12.0, 8.0), 2.1, [BG, BG, BG]);
            p.circle((9.0, 14.0), 1.6, BG);
            p.circle((15.0, 14.0), 1.6, BG);
            p.circle((12.0, 8.0), 1.3, p.sec);
        }
        _ => {}
    }
}
