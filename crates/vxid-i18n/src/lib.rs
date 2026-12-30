//! # vxid-i18n — Voxel-ID localization
//!
//! * Locale catalogs live in `crates/vxid-i18n/locales/<code>.lang` and are
//!   embedded in the binary with `include_str!` (works on every target, incl. wasm).
//! * Each catalog is parsed lazily, once, on first use ([`std::sync::OnceLock`]).
//! * The current language is a process-wide setting ([`set_language`] / [`language`]).
//! * Lookups fall back: current language → English → the key itself, so a
//!   missing translation never breaks the UI.
//!
//! ```
//! use vxid_i18n::{t, set_language, Language};
//!
//! set_language(Language::English);
//! assert_eq!(t!("menu.file"), "File");
//! assert_eq!(t!("status.voxels", count = 42), "42 voxels");
//! assert_eq!(t!("no.such.key"), "no.such.key");
//! ```
//!
//! ## Adding a key
//! Add `my.key = Text` to `locales/en.lang` **and** to every other locale file
//! (the `completeness` test fails otherwise), then use `t!("my.key")`.
//!
//! ## Adding a language
//! Add a variant to [`Language`] (code / names / `from_code`), create
//! `locales/<code>.lang` with every English key, and register its source in
//! [`source`].

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod format;
mod language;
pub mod parser;

pub use language::{Language, UnknownLanguage};

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// Raw embedded `.lang` source of a language.
pub fn source(lang: Language) -> &'static str {
    match lang {
        Language::English => include_str!("../locales/en.lang"),
        Language::PortugueseBr => include_str!("../locales/pt-BR.lang"),
        Language::Spanish => include_str!("../locales/es.lang"),
        Language::French => include_str!("../locales/fr.lang"),
        Language::German => include_str!("../locales/de.lang"),
    }
}

/// Parsed catalog of one language.
struct Catalog {
    map: HashMap<&'static str, Cow<'static, str>>,
    /// Keys in file order (first occurrence).
    order: Vec<&'static str>,
}

impl Catalog {
    fn load(lang: Language) -> Catalog {
        let parsed = parser::parse(source(lang));
        let mut map = HashMap::with_capacity(parsed.entries.len());
        let mut order = Vec::with_capacity(parsed.entries.len());
        for entry in parsed.entries {
            if map.insert(entry.key, entry.value).is_none() {
                order.push(entry.key);
            }
        }
        Catalog { map, order }
    }
}

static CATALOGS: [OnceLock<Catalog>; Language::COUNT] =
    [const { OnceLock::new() }; Language::COUNT];

static CURRENT: AtomicU8 = AtomicU8::new(0);

fn catalog(lang: Language) -> &'static Catalog {
    CATALOGS[lang.index()].get_or_init(|| Catalog::load(lang))
}

/// Sets the process-wide interface language.
pub fn set_language(lang: Language) {
    CURRENT.store(lang.index() as u8, Ordering::Relaxed);
}

/// Returns the current interface language.
pub fn language() -> Language {
    Language::ALL
        .get(CURRENT.load(Ordering::Relaxed) as usize)
        .copied()
        .unwrap_or_default()
}

/// Looks `key` up in one specific language, without fallback.
pub fn lookup(lang: Language, key: &str) -> Option<&'static str> {
    catalog(lang).map.get(key).map(|v| v.as_ref())
}

/// Translates `key` in the current language, or `None` if neither the current
/// language nor English defines it.
pub fn try_tr(key: &str) -> Option<&'static str> {
    lookup(language(), key).or_else(|| lookup(Language::English, key))
}

/// Translates `key` in the current language.
///
/// Fallback chain: current language → English → `key` itself. With a
/// `&'static str` key (the usual case) the result is `&'static str`.
pub fn tr(key: &str) -> &str {
    try_tr(key).unwrap_or(key)
}

/// Translates `key` in a given language (same fallback chain as [`tr`]).
pub fn tr_in(lang: Language, key: &str) -> &str {
    lookup(lang, key)
        .or_else(|| lookup(Language::English, key))
        .unwrap_or(key)
}

/// Translates `key` and substitutes `{name}` placeholders.
///
/// ```
/// # vxid_i18n::set_language(vxid_i18n::Language::English);
/// let s = vxid_i18n::tr_args("msg.saved", &[("name", "robot.vxid")]);
/// assert_eq!(s, "Saved robot.vxid");
/// ```
pub fn tr_args(key: &str, args: &[(&str, &str)]) -> String {
    format::format(tr(key), args)
}

/// Returns `true` if the reference (English) catalog defines `key`.
pub fn has_key(key: &str) -> bool {
    lookup(Language::English, key).is_some()
}

/// Returns `true` if `lang`'s own catalog defines `key` (no fallback).
pub fn has_key_in(lang: Language, key: &str) -> bool {
    lookup(lang, key).is_some()
}

/// All keys of the reference (English) catalog, in file order.
pub fn keys() -> &'static [&'static str] {
    &catalog(Language::English).order
}

/// All keys defined by `lang`'s own catalog, in file order.
pub fn keys_in(lang: Language) -> &'static [&'static str] {
    &catalog(lang).order
}

/// Translation macro.
///
/// * `t!("key")` → `&'static str` (see [`tr`]);
/// * `t!("key", name = value, …)` → `String` with placeholders substituted;
///   values can be anything implementing [`std::fmt::Display`].
///
/// ```
/// # use vxid_i18n::t;
/// # vxid_i18n::set_language(vxid_i18n::Language::English);
/// let frame = 12;
/// assert_eq!(t!("status.frame", frame = frame), "Frame 12");
/// ```
#[macro_export]
macro_rules! t {
    ($key:expr $(,)?) => {
        $crate::tr($key)
    };
    ($key:expr, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::tr_args(
            $key,
            &[$((::core::stringify!($name), ::std::string::ToString::to_string(&$value).as_str())),+],
        )
    };
}
