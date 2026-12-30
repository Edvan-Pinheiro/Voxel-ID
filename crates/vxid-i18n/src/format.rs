//! `{name}` placeholder handling.

/// Returns the placeholder names used in `template`, sorted and deduplicated.
///
/// A placeholder is `{` followed by one or more `[A-Za-z0-9_]` characters and `}`.
/// Any other use of braces is treated as literal text.
pub fn placeholders(template: &str) -> Vec<&str> {
    let mut names = Vec::new();
    scan(template, |piece| {
        if let Piece::Placeholder(name) = piece {
            names.push(name);
        }
    });
    names.sort_unstable();
    names.dedup();
    names
}

/// Substitutes `{name}` placeholders with the matching value from `args`.
///
/// Placeholders without a matching argument are left untouched, which makes
/// missing arguments visible in the UI instead of silently disappearing.
pub fn format(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    scan(template, |piece| match piece {
        Piece::Text(text) => out.push_str(text),
        Piece::Placeholder(name) => match args.iter().find(|(k, _)| *k == name) {
            Some((_, value)) => out.push_str(value),
            None => {
                out.push('{');
                out.push_str(name);
                out.push('}');
            }
        },
    });
    out
}

enum Piece<'a> {
    Text(&'a str),
    Placeholder(&'a str),
}

fn scan<'a>(template: &'a str, mut emit: impl FnMut(Piece<'a>)) {
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let name_len = after
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        if name_len > 0 && after.as_bytes().get(name_len) == Some(&b'}') {
            if open > 0 {
                emit(Piece::Text(&rest[..open]));
            }
            emit(Piece::Placeholder(&after[..name_len]));
            rest = &after[name_len + 1..];
        } else {
            emit(Piece::Text(&rest[..open + 1]));
            rest = after;
        }
    }
    if !rest.is_empty() {
        emit(Piece::Text(rest));
    }
}
