//! Supported interface languages.

use std::fmt;

/// An interface language with an embedded translation catalog.
///
/// The discriminant order is stable and matches [`Language::ALL`];
/// [`Language::index`] can be used to index per-language tables.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Language {
    /// English (`en`) — the reference catalog and final fallback.
    #[default]
    English,
    /// Brazilian Portuguese (`pt-BR`).
    PortugueseBr,
    /// Spanish (`es`).
    Spanish,
    /// French (`fr`).
    French,
    /// German (`de`).
    German,
}

impl Language {
    /// Every supported language, in menu order.
    pub const ALL: [Language; 5] = [
        Language::English,
        Language::PortugueseBr,
        Language::Spanish,
        Language::French,
        Language::German,
    ];

    /// Number of supported languages.
    pub const COUNT: usize = Self::ALL.len();

    /// Stable index of the language in [`Language::ALL`].
    pub const fn index(self) -> usize {
        self as usize
    }

    /// BCP-47 code, also the locale file stem (`locales/<code>.lang`).
    pub const fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::PortugueseBr => "pt-BR",
            Language::Spanish => "es",
            Language::French => "fr",
            Language::German => "de",
        }
    }

    /// Name of the language written in that language (for language pickers).
    pub const fn native_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::PortugueseBr => "Português (Brasil)",
            Language::Spanish => "Español",
            Language::French => "Français",
            Language::German => "Deutsch",
        }
    }

    /// Name of the language in English.
    pub const fn english_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::PortugueseBr => "Portuguese (Brazil)",
            Language::Spanish => "Spanish",
            Language::French => "French",
            Language::German => "German",
        }
    }

    /// Parses a locale code leniently.
    ///
    /// Matching is case-insensitive, accepts `-` or `_` separators, ignores
    /// encodings/modifiers (`de_DE.UTF-8@euro`) and falls back to the primary
    /// subtag, so `"pt"`, `"pt_PT"`, `"en-US"` or `"fr-CA"` all resolve.
    /// Returns `None` for unsupported languages.
    pub fn from_code(code: &str) -> Option<Language> {
        let code = code.trim();
        let code = code.split(['.', '@']).next().unwrap_or("");
        let mut parts = code.split(['-', '_']);
        let primary = parts.next()?.to_ascii_lowercase();
        match primary.as_str() {
            "en" => Some(Language::English),
            "pt" => Some(Language::PortugueseBr),
            "es" => Some(Language::Spanish),
            "fr" => Some(Language::French),
            "de" => Some(Language::German),
            _ => None,
        }
    }

    /// Detects the user's preferred language from the operating system
    /// (or the browser on the web). Falls back to [`Language::English`].
    pub fn detect() -> Language {
        sys_locale::get_locales()
            .find_map(|code| Language::from_code(&code))
            .unwrap_or_default()
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.native_name())
    }
}

impl std::str::FromStr for Language {
    type Err = UnknownLanguage;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Language::from_code(s).ok_or_else(|| UnknownLanguage(s.to_owned()))
    }
}

/// Error returned when parsing an unsupported language code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownLanguage(pub String);

impl fmt::Display for UnknownLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unsupported language code `{}`", self.0)
    }
}

impl std::error::Error for UnknownLanguage {}
