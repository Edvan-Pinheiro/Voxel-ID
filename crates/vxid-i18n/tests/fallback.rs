//! Fallback chain: current language → English → key; language parsing.

use std::sync::Mutex;

use vxid_i18n::{has_key, language, lookup, set_language, t, tr, tr_in, try_tr, Language};

/// The current language is process-global; serialize tests that change it.
static LOCK: Mutex<()> = Mutex::new(());

#[test]
fn switching_language_changes_translations() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_language(Language::English);
    assert_eq!(language(), Language::English);
    let en = tr("menu.file");
    assert_eq!(en, "File");
    for lang in &Language::ALL[1..] {
        set_language(*lang);
        assert_eq!(language(), *lang);
        assert_eq!(tr("menu.file"), lookup(*lang, "menu.file").unwrap());
    }
    set_language(Language::German);
    assert_eq!(
        t!("dialog.cancel"),
        lookup(Language::German, "dialog.cancel").unwrap()
    );
    set_language(Language::English);
}

#[test]
fn unknown_key_falls_back_to_key() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for lang in Language::ALL {
        set_language(lang);
        assert_eq!(tr("does.not.exist"), "does.not.exist");
        assert_eq!(try_tr("does.not.exist"), None);
    }
    set_language(Language::English);
    let dynamic = String::from("dynamic.missing.key");
    assert_eq!(tr(&dynamic), "dynamic.missing.key");
    assert!(!has_key(&dynamic));
}

#[test]
fn tr_in_does_not_touch_global_state() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_language(Language::English);
    assert_eq!(tr_in(Language::English, "app.name"), "Voxel-ID");
    let fr = tr_in(Language::French, "menu.edit");
    assert_eq!(fr, lookup(Language::French, "menu.edit").unwrap());
    assert_eq!(tr_in(Language::French, "zzz"), "zzz");
    assert_eq!(language(), Language::English);
}

#[test]
fn language_codes_round_trip() {
    for lang in Language::ALL {
        assert_eq!(Language::from_code(lang.code()), Some(lang));
        assert_eq!(lang.code().parse::<Language>(), Ok(lang));
        assert!(!lang.native_name().is_empty());
        assert_eq!(Language::ALL[lang.index()], lang);
    }
    assert_eq!(Language::PortugueseBr.native_name(), "Português (Brasil)");
}

#[test]
fn lenient_code_parsing() {
    assert_eq!(Language::from_code("pt_BR"), Some(Language::PortugueseBr));
    assert_eq!(Language::from_code("pt-pt"), Some(Language::PortugueseBr));
    assert_eq!(Language::from_code("EN-us"), Some(Language::English));
    assert_eq!(
        Language::from_code("de_DE.UTF-8@euro"),
        Some(Language::German)
    );
    assert_eq!(Language::from_code("fr-CA"), Some(Language::French));
    assert_eq!(Language::from_code("es-419"), Some(Language::Spanish));
    assert_eq!(Language::from_code("ja-JP"), None);
    assert_eq!(Language::from_code(""), None);
    assert!("xx".parse::<Language>().is_err());
}

#[test]
fn detect_returns_a_supported_language() {
    let lang = Language::detect();
    assert!(Language::ALL.contains(&lang));
}
