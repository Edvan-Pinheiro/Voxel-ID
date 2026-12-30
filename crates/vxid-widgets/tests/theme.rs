//! Tests for `vxid_widgets::theme`.

use egui::{Pos2, RawInput, Rect, Vec2};
use vxid_widgets::theme::{self, palette, Accent, LayoutClass, Metrics, Theme};

#[test]
fn accent_codes_and_colors_roundtrip() {
    for acc in Accent::ALL {
        assert_eq!(Accent::from_code(acc.code()), Some(acc));
        assert_ne!(acc.other(), acc);
        assert_eq!(acc.other().other(), acc);
        assert!(vxid_i18n::has_key(acc.i18n_key()));
    }
    assert_eq!(Accent::from_code("unknown"), None);
    assert_eq!(Accent::Cyan.color(), palette::CYAN);
    assert_eq!(Accent::Orange.color(), palette::ORANGE);
}

#[test]
fn layout_class_thresholds() {
    assert_eq!(LayoutClass::from_width(360.0), LayoutClass::Phone);
    assert!(LayoutClass::Phone.is_compact());

    assert_eq!(LayoutClass::from_width(768.0), LayoutClass::Tablet);
    assert!(LayoutClass::Tablet.is_compact());

    assert_eq!(LayoutClass::from_width(1440.0), LayoutClass::Desktop);
    assert!(!LayoutClass::Desktop.is_compact());
}

#[test]
fn theme_apply_updates_context_and_metrics() {
    let ctx = egui::Context::default();
    let t_cyan = Theme {
        accent: Accent::Cyan,
        ui_scale: 1.25,
        touch_mode: false,
    };
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        ..Default::default()
    };
    let _ = ctx.run(input.clone(), |ctx| {
        theme::apply(ctx, &t_cyan);
        assert_eq!(theme::current(ctx), t_cyan);
        assert_eq!(theme::accent_color(ctx), palette::CYAN);
        assert_eq!(t_cyan.metrics(), Metrics::DESKTOP);
        assert_eq!(LayoutClass::of(ctx), LayoutClass::Desktop);
    });

    let t_orange_touch = Theme {
        accent: Accent::Orange,
        ui_scale: 1.0,
        touch_mode: true,
    };
    let _ = ctx.run(input, |ctx| {
        theme::apply(ctx, &t_orange_touch);
        assert_eq!(theme::current(ctx), t_orange_touch);
        assert_eq!(theme::accent_color(ctx), palette::ORANGE);
        assert_eq!(t_orange_touch.metrics(), Metrics::TOUCH);
        assert!(t_orange_touch.metrics().button > Metrics::DESKTOP.button);
    });
}
