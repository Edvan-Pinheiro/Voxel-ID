//! Headless tests for `vxid_widgets::widgets`.

use vxid_widgets::{
    badge, color_swatch, drag_row, icon_button, icon_label_button, icon_selectable, icon_toggle,
    icon_widget, ivec3_edit, kbd_chip, palette, panel_header, prop_row, segmented, theme, toolbar,
    vec3_edit, Icon, SegmentItem, Theme, Tip, ToolTipExt,
};

#[test]
fn widgets_render_in_headless_context_without_panicking() {
    let ctx = egui::Context::default();
    let mut toggle = false;
    let mut mode = 0u8;
    let mut pos = [1.0f32, 2.0, 3.0];
    let mut dim = [16i32, 16, 16];
    let mut radius = 5i32;

    let out = ctx.run(egui::RawInput::default(), |ctx| {
        theme::apply(ctx, &Theme::default());
        egui::CentralPanel::default().show(ctx, |ui| {
            toolbar(ui, |ui| {
                icon_widget(ui, Icon::Logo, 22.0);
                icon_button(ui, Icon::Undo).tip_key(Some(Icon::Undo), "edit.undo", Some("Ctrl+Z"));
                icon_toggle(ui, Icon::Grid, &mut toggle).tip_key(
                    Some(Icon::Grid),
                    "view.grid",
                    Some("G"),
                );
                icon_selectable(ui, Icon::Paint, true).tip(
                    Some(Icon::Paint),
                    "Paint",
                    "Recolor voxels",
                    Some("P"),
                );
                icon_label_button(ui, Icon::Save, "Save");
            });

            let segs = [
                SegmentItem::icon_only(0u8, Icon::Attach, "tool.attach"),
                SegmentItem::icon_only(1u8, Icon::Erase, "tool.erase"),
                SegmentItem::new(2u8, Some(Icon::Paint), "Paint").tip_key("tool.paint"),
            ];
            let _ = segmented(ui, &mut mode, &segs);

            let body_ran = panel_header(
                ui,
                "transform_section",
                Some(Icon::Move),
                "Transform",
                true,
                |ui| {
                    prop_row(ui, "Position", |ui| {
                        vec3_edit(ui, &mut pos, 0.1);
                    });
                    prop_row(ui, "Size", |ui| {
                        ivec3_edit(ui, &mut dim, 1..=256);
                    });
                    drag_row(ui, "Radius", &mut radius, 1..=32, 0.25);
                    42usize
                },
            );
            assert_eq!(body_ran, Some(42));

            let collapsed = panel_header(
                ui,
                "collapsed_section",
                Some(Icon::Settings),
                "Collapsed",
                false,
                |_ui| 99usize,
            );
            assert_eq!(collapsed, None);

            ui.horizontal(|ui| {
                color_swatch(ui, palette::CYAN, true);
                color_swatch(ui, palette::ORANGE, false);
                badge(ui, "READY", palette::GREEN);
                kbd_chip(ui, "Shift+A");
            });

            // Also render Tip directly into a Ui to verify its layout code path
            Tip::from_key("tool.magic_wand")
                .icon(Icon::MagicWand)
                .shortcut("W")
                .show(ui);
        });
    });

    assert!(!out.shapes.is_empty());
}
