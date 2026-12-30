//! Placeholder substitution through `tr_args`, `t!` and `format`.

use std::sync::Mutex;

use vxid_i18n::{format, lookup, set_language, t, tr_args, tr_in, Language};

static LOCK: Mutex<()> = Mutex::new(());

#[test]
fn tr_args_substitutes_placeholders() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_language(Language::English);
    assert_eq!(
        tr_args("msg.saved", &[("name", "robot.vxid")]),
        "Saved robot.vxid"
    );
    assert_eq!(
        tr_args("status.cursor", &[("x", "1"), ("y", "-2"), ("z", "3")]),
        "X 1 · Y -2 · Z 3"
    );
}

#[test]
fn macro_accepts_display_values() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_language(Language::English);
    let count = 1234_u32;
    assert_eq!(t!("status.voxels", count = count), "1234 voxels");
    assert_eq!(t!("status.fps", fps = 59.5), "59.5 FPS");
    assert_eq!(
        t!("msg.clip_created", name = "Walk",),
        "Clip \"Walk\" created"
    );
    let plain: &'static str = t!("dialog.ok");
    assert_eq!(plain, "OK");
}

#[test]
fn every_language_substitutes() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for lang in Language::ALL {
        set_language(lang);
        let s = t!("anim.clip_default_name", n = 7);
        assert!(s.contains('7'), "{}: {s}", lang.code());
        assert!(!s.contains("{n}"));
        let template = tr_in(lang, "dialog.unsaved.message");
        assert_eq!(template, lookup(lang, "dialog.unsaved.message").unwrap());
        assert!(
            template.contains('\n'),
            "{}: \\n escape not resolved",
            lang.code()
        );
    }
    set_language(Language::English);
}

#[test]
fn missing_arguments_stay_visible() {
    assert_eq!(format::format("Saved {name}", &[]), "Saved {name}");
    assert_eq!(format::format("{a}{b}", &[("b", "2")]), "{a}2");
}

#[test]
fn literal_braces_are_preserved() {
    assert_eq!(
        format::format("{ not } {} {x", &[("x", "1")]),
        "{ not } {} {x"
    );
    assert_eq!(format::format("{x}{x}", &[("x", "ab")]), "abab");
    assert_eq!(format::format("é {n} ü", &[("n", "ß")]), "é ß ü");
}

#[test]
fn placeholder_listing() {
    assert_eq!(format::placeholders("{b} {a} {b} {} {x y}"), vec!["a", "b"]);
    assert!(format::placeholders("none").is_empty());
}
