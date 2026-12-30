//! Headless tests for all procedural vector icons.

use std::collections::HashSet;

use egui::{Pos2, Rect, Sense, Vec2};
use vxid_widgets::icons::{paint_icon, Icon, IconCategory, IconState};

#[test]
fn all_icon_keys_are_unique_and_roundtrip() {
    assert!(
        Icon::ALL.len() >= 110,
        "expected ~116 icons, found {}",
        Icon::ALL.len()
    );
    let mut seen = HashSet::new();
    for &icon in Icon::ALL {
        let key = icon.key();
        assert!(!key.is_empty(), "{icon:?} has empty key");
        assert!(seen.insert(key), "duplicate icon key {key:?} for {icon:?}");
        assert_eq!(Icon::from_key(key), Some(icon));
    }
    assert_eq!(Icon::from_key("does_not_exist"), None);
}

#[test]
fn every_category_has_at_least_one_icon() {
    for cat in IconCategory::ALL {
        assert!(!cat.key().is_empty());
        let count = Icon::ALL.iter().filter(|i| i.category() == cat).count();
        assert!(count > 0, "category {cat:?} has no icons");
    }
}

#[test]
fn paint_every_icon_at_multiple_hover_states_without_panicking() {
    let ctx = egui::Context::default();
    for &(hover, active, disabled, time) in &[
        (0.0, false, false, 0.0),
        (0.5, false, false, 0.35),
        (1.0, true, false, 1.25),
        (1.0, false, true, 2.50),
    ] {
        let mut shapes_emitted = 0usize;
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for &icon in Icon::ALL {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    let state = IconState {
                        hover,
                        active,
                        disabled,
                        time,
                        tint: None,
                    };
                    paint_icon(ui.painter(), rect, icon, state);
                }
                // Also test tiny and large rects
                let tiny = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::splat(8.0));
                let huge = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::splat(96.0));
                paint_icon(
                    ui.painter(),
                    tiny,
                    Icon::Logo,
                    IconState::hovered(hover, time),
                );
                paint_icon(
                    ui.painter(),
                    huge,
                    Icon::Logo,
                    IconState::hovered(hover, time),
                );
            });
        });
        shapes_emitted += out.shapes.len();
        assert!(shapes_emitted > Icon::ALL.len());
    }
}
