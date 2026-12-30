//! Tiny parser for the `.lang` locale format.
//!
//! ```text
//! # comment
//! menu.file = File
//! dialog.unsaved.message = Save "{name}"?\nChanges will be lost.
//! ```
//!
//! * one `key = value` per line; key and value are trimmed;
//! * blank lines and lines starting with `#` are ignored;
//! * escapes in values: `\n` (newline), `\t` (tab), `\\` (backslash);
//!   unknown escapes are kept verbatim;
//! * keys may contain ASCII letters, digits, `_`, `-` and `.`;
//! * a leading UTF-8 BOM is ignored.
//!
//! The parser never fails as a whole: malformed lines are reported in
//! [`Parsed::errors`] and skipped, duplicates are kept in [`Parsed::entries`]
//! (lookups use the last one) so tooling can detect them.

use std::borrow::Cow;
use std::fmt;

/// One `key = value` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    /// The key, borrowed from the source.
    pub key: &'a str,
    /// The unescaped value (borrowed when it contains no escapes).
    pub value: Cow<'a, str>,
    /// 1-based line number in the source.
    pub line: usize,
}

/// What went wrong on a malformed line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// The line has no `=` separator.
    MissingSeparator,
    /// The key is empty.
    EmptyKey,
    /// The key contains characters other than `[A-Za-z0-9_.-]`.
    InvalidKey,
}

/// A malformed line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// 1-based line number.
    pub line: usize,
    /// Error category.
    pub kind: ParseErrorKind,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            ParseErrorKind::MissingSeparator => "missing `=` separator",
            ParseErrorKind::EmptyKey => "empty key",
            ParseErrorKind::InvalidKey => "invalid character in key",
        };
        write!(f, "line {}: {what}", self.line)
    }
}

impl std::error::Error for ParseError {}

/// Result of parsing a whole file.
#[derive(Clone, Debug, Default)]
pub struct Parsed<'a> {
    /// Valid entries in file order (duplicates included).
    pub entries: Vec<Entry<'a>>,
    /// Malformed lines that were skipped.
    pub errors: Vec<ParseError>,
}

/// Returns `true` if `key` is a syntactically valid key.
pub fn is_valid_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

/// Parses `.lang` source text.
pub fn parse(src: &str) -> Parsed<'_> {
    let src = src.strip_prefix('\u{FEFF}').unwrap_or(src);
    let mut out = Parsed::default();
    for (i, raw) in src.lines().enumerate() {
        let line = i + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            out.errors.push(ParseError {
                line,
                kind: ParseErrorKind::MissingSeparator,
            });
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            out.errors.push(ParseError {
                line,
                kind: ParseErrorKind::EmptyKey,
            });
            continue;
        }
        if !is_valid_key(key) {
            out.errors.push(ParseError {
                line,
                kind: ParseErrorKind::InvalidKey,
            });
            continue;
        }
        out.entries.push(Entry {
            key,
            value: unescape(value.trim()),
            line,
        });
    }
    out
}

/// Resolves `\n`, `\t` and `\\` escapes. Borrows when nothing changes.
pub fn unescape(value: &str) -> Cow<'_, str> {
    if !value.contains('\\') {
        return Cow::Borrowed(value);
    }
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    Cow::Owned(out)
}
