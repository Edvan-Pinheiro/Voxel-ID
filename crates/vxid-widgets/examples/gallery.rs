//! Interactive gallery showcasing every `vxid-widgets` icon, theme accent,
//! locale, and widget primitive.

use eframe::egui;
use vxid_i18n::{language, set_language, t, Language};
use vxid_widgets::{
    badge, color_swatch, drag_row, icon_button_sized, icon_toggle, ivec3_edit, kbd_chip, palette,
    panel_header, prop_row, segmented, theme, toolbar, vec3_edit, Accent, Icon, IconCategory,
    SegmentItem, Theme, ToolTipExt,
};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Voxel-ID — Widget & Icon Gallery")
            .with_inner_size([1120.0, 740.0]),
        ..Default::default()
    };
    eframe::run_native(
        "vxid-widgets-gallery",
        options,
        Box::new(|_cc| Ok(Box::new(GalleryApp::default()))),
    )
}

struct GalleryApp {
    theme: Theme,
    grid_on: bool,
    wireframe_on: bool,
    pos: [f32; 3],
    dim: [i32; 3],
    brush_size: i32,
    active_swatch: usize,
}

impl Default for GalleryApp {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            grid_on: true,
            wireframe_on: false,
            pos: [0.0, 4.5, 12.0],
            dim: [32, 32, 32],
            brush_size: 3,
            active_swatch: 0,
        }
    }
}

impl eframe::App for GalleryApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        theme::apply(ctx, &self.theme);

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            toolbar(ui, |ui| {
                icon_button_sized(ui, Icon::Logo, 28.0).tip(
                    Some(Icon::Logo),
                    t!("app.name"),
                    t!("app.tagline"),
                    None,
                );
                ui.separator();

                let mut accent = self.theme.accent;
                let accents = [
                    SegmentItem::new(Accent::Cyan, None, t!("settings.accent.cyan")),
                    SegmentItem::new(Accent::Orange, None, t!("settings.accent.orange")),
                ];
                if segmented(ui, &mut accent, &accents) {
                    self.theme.accent = accent;
                }

                ui.separator();
                icon_toggle(ui, Icon::Grid, &mut self.grid_on).tip_key(
                    Some(Icon::Grid),
                    "view.grid",
                    Some("G"),
                );
                icon_toggle(ui, Icon::Wireframe, &mut self.wireframe_on).tip_key(
                    Some(Icon::Wireframe),
                    "view.wireframe",
                    Some("Z"),
                );

                ui.separator();
                let mut cur_lang = language();
                egui::ComboBox::from_id_salt("lang_combo")
                    .selected_text(cur_lang.native_name())
                    .show_ui(ui, |ui| {
                        for lang in Language::ALL {
                            if ui
                                .selectable_value(&mut cur_lang, lang, lang.native_name())
                                .changed()
                            {
                                set_language(cur_lang);
                            }
                        }
                    });
            });
        });

        egui::SidePanel::right("props_panel")
            .default_width(300.0)
            .show(ctx, |ui| {
                panel_header(
                    ui,
                    "sec_transform",
                    Some(Icon::Move),
                    t!("panel.transform"),
                    true,
                    |ui| {
                        prop_row(ui, t!("common.position"), |ui| {
                            vec3_edit(ui, &mut self.pos, 0.1);
                        });
                        prop_row(ui, t!("common.size"), |ui| {
                            ivec3_edit(ui, &mut self.dim, 1..=256);
                        });
                        drag_row(ui, t!("tool.size"), &mut self.brush_size, 1..=64, 0.2);
                    },
                );

                panel_header(
                    ui,
                    "sec_palette",
                    Some(Icon::Palette),
                    t!("panel.palette"),
                    true,
                    |ui| {
                        let cols = [
                            palette::CYAN,
                            palette::ORANGE,
                            palette::RED,
                            palette::GREEN,
                            palette::YELLOW,
                            palette::BLUE,
                            palette::PURPLE,
                        ];
                        ui.horizontal_wrapped(|ui| {
                            for (i, &c) in cols.iter().enumerate() {
                                if color_swatch(ui, c, self.active_swatch == i)
                                    .tip_key(Some(Icon::Palette), "palette.swatch", None)
                                    .clicked()
                                {
                                    self.active_swatch = i;
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            badge(ui, "glTF 2.0", palette::CYAN);
                            badge(ui, "OpenUSD", palette::ORANGE);
                            kbd_chip(ui, "Ctrl+S");
                        });
                    },
                );
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for cat in IconCategory::ALL {
                    ui.heading(cat.key());
                    ui.horizontal_wrapped(|ui| {
                        for &ic in Icon::ALL.iter().filter(|i| i.category() == cat) {
                            icon_button_sized(ui, ic, 38.0).tip(
                                Some(ic),
                                ic.key(),
                                "Hover to preview the procedural vector animation.",
                                None,
                            );
                        }
                    });
                    ui.add_space(8.0);
                }
            });
        });
    }
}
