//! The `.lang` parser.

use std::borrow::Cow;

use vxid_i18n::parser::{is_valid_key, parse, unescape, ParseErrorKind};

#[test]
fn parses_keys_values_and_comments() {
    let src = "\u{FEFF}# header\n\n  a.b = Hello  \nc=World\n   # indented comment\nd.e = x = y\n";
    let p = parse(src);
    assert!(p.errors.is_empty());
    let pairs: Vec<_> = p
        .entries
        .iter()
        .map(|e| (e.key, e.value.as_ref()))
        .collect();
    assert_eq!(
        pairs,
        vec![("a.b", "Hello"), ("c", "World"), ("d.e", "x = y")]
    );
    assert_eq!(p.entries[0].line, 3);
    assert_eq!(p.entries[2].line, 6);
}

#[test]
fn handles_crlf_line_endings() {
    let p = parse("a = 1\r\nb = 2\r\n");
    assert_eq!(p.entries.len(), 2);
    assert_eq!(p.entries[1].value, "2");
}

#[test]
fn empty_values_are_allowed_by_the_parser() {
    let p = parse("a =\n");
    assert!(p.errors.is_empty());
    assert_eq!(p.entries[0].value, "");
}

#[test]
fn reports_malformed_lines() {
    let p = parse("good = 1\nno separator\n = empty\nbad key = 2\nok-key_2.x = 3\n");
    let kinds: Vec<_> = p.errors.iter().map(|e| (e.line, e.kind)).collect();
    assert_eq!(
        kinds,
        vec![
            (2, ParseErrorKind::MissingSeparator),
            (3, ParseErrorKind::EmptyKey),
            (4, ParseErrorKind::InvalidKey),
        ]
    );
    assert_eq!(p.entries.len(), 2);
    assert!(p.errors[0].to_string().contains("line 2"));
}

#[test]
fn keeps_duplicates_for_tooling() {
    let p = parse("a = 1\na = 2\n");
    assert_eq!(p.entries.len(), 2);
}

#[test]
fn unescapes_values() {
    assert_eq!(unescape(r"one\ntwo"), "one\ntwo");
    assert_eq!(unescape(r"tab\there"), "tab\there");
    assert_eq!(unescape(r"back\\slash"), "back\\slash");
    assert_eq!(unescape(r"keep \q"), "keep \\q");
    assert_eq!(unescape(r"trailing\"), "trailing\\");
    assert!(matches!(unescape("plain"), Cow::Borrowed(_)));
    let p = parse(r"k = a\nb");
    assert_eq!(p.entries[0].value, "a\nb");
}

#[test]
fn key_validation() {
    assert!(is_valid_key("tool.select_box.tip"));
    assert!(is_valid_key("a-b"));
    assert!(!is_valid_key(""));
    assert!(!is_valid_key("with space"));
    assert!(!is_valid_key("ünï"));
}
