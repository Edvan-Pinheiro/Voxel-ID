//! Every locale must define exactly the English key set, without duplicates,
//! with matching placeholders and no malformed lines.

use std::collections::HashSet;

use vxid_i18n::{format::placeholders, keys, keys_in, lookup, parser, source, Language};

#[test]
fn every_locale_parses_without_errors() {
    for lang in Language::ALL {
        let parsed = parser::parse(source(lang));
        assert!(
            parsed.errors.is_empty(),
            "{}: malformed lines: {:?}",
            lang.code(),
            parsed.errors
        );
        assert!(!parsed.entries.is_empty(), "{} is empty", lang.code());
    }
}

#[test]
fn no_duplicate_keys() {
    for lang in Language::ALL {
        let parsed = parser::parse(source(lang));
        let mut seen = HashSet::new();
        let dups: Vec<_> = parsed
            .entries
            .iter()
            .filter(|e| !seen.insert(e.key))
            .map(|e| format!("{} (line {})", e.key, e.line))
            .collect();
        assert!(dups.is_empty(), "{}: duplicate keys: {dups:?}", lang.code());
    }
}

#[test]
fn every_english_key_is_translated() {
    for lang in Language::ALL {
        let missing: Vec<_> = keys()
            .iter()
            .filter(|k| lookup(lang, k).is_none())
            .collect();
        assert!(
            missing.is_empty(),
            "{}: missing keys: {missing:?}",
            lang.code()
        );
    }
}

#[test]
fn no_extra_keys() {
    let english: HashSet<_> = keys().iter().copied().collect();
    for lang in Language::ALL {
        let extra: Vec<_> = keys_in(lang)
            .iter()
            .filter(|k| !english.contains(*k))
            .collect();
        assert!(extra.is_empty(), "{}: unknown keys: {extra:?}", lang.code());
    }
}

#[test]
fn placeholders_match_english() {
    for lang in Language::ALL {
        for key in keys() {
            let en = lookup(Language::English, key).unwrap();
            let other = lookup(lang, key).unwrap_or(en);
            assert_eq!(
                placeholders(en),
                placeholders(other),
                "{}: placeholder mismatch for `{key}`",
                lang.code()
            );
        }
    }
}

#[test]
fn no_empty_values() {
    for lang in Language::ALL {
        for key in keys_in(lang) {
            assert!(
                !lookup(lang, key).unwrap().trim().is_empty(),
                "{}: empty value for `{key}`",
                lang.code()
            );
        }
    }
}

#[test]
fn catalog_is_comprehensive() {
    assert!(keys().len() >= 350, "only {} keys", keys().len());
    for ns in [
        "app.",
        "menu.",
        "workspace.",
        "tool.",
        "edit.",
        "gen.",
        "view.",
        "anim.",
        "rig.",
        "palette.",
        "panel.",
        "settings.",
        "io.",
        "status.",
        "dialog.",
        "msg.",
    ] {
        assert!(
            keys().iter().any(|k| k.starts_with(ns)),
            "namespace `{ns}` is empty"
        );
    }
}

#[test]
fn every_tool_has_a_tooltip() {
    let tools = [
        "select_box",
        "magic_wand",
        "attach",
        "erase",
        "paint",
        "brush_voxel",
        "brush_line",
        "brush_box",
        "brush_sphere",
        "brush_circle",
        "brush_face",
        "fill",
        "picker",
        "move",
        "pivot",
        "bone",
        "helper",
        "auto_rig",
        "mirror_x",
        "mirror_y",
        "mirror_z",
    ];
    for tool in tools {
        let label = format!("tool.{tool}");
        assert!(vxid_i18n::has_key(&label), "missing {label}");
        assert!(
            vxid_i18n::has_key(&format!("{label}.tip")),
            "missing {label}.tip"
        );
    }
}

#[test]
fn translations_differ_from_english() {
    // Sanity check that locale files are really translated, not copied.
    for lang in &Language::ALL[1..] {
        let same = keys()
            .iter()
            .filter(|k| k.ends_with(".tip"))
            .filter(|k| lookup(*lang, k) == lookup(Language::English, k))
            .count();
        assert!(
            same < 5,
            "{}: {same} tooltips identical to English",
            lang.code()
        );
    }
}
