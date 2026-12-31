use rusqlite::{Connection, Result, functions::FunctionFlags};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub(super) fn install(conn: &Connection) -> Result<()> {
    conn.create_scalar_function(
        "history_score",
        4,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let query = ctx.get_or_create_aux(0, |v| v.as_str().map(fold))?;
            let text = ctx.get_raw(1).as_str()?;
            let raw = ctx.get_raw(2).as_str_or_null()?;
            let typos = ctx.get::<bool>(3)?;
            let score = score(&query, text, typos).max(raw.and_then(|s| score(&query, s, typos)));
            Ok(score)
        },
    )
}

// Strips accents from Latin letters only: in other scripts they make a different letter (и and й).
fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    text.to_lowercase()
        .nfc()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match std::iter::once(c).nfd().next() {
            Some(base) if base.is_ascii_alphabetic() => base,
            _ => c,
        })
        .collect()
}

// Hindi vowel signs and the like are marks, not letters, but belong to the word.
fn in_word(c: char) -> bool {
    c.is_alphabetic() || is_combining_mark(c)
}

fn fuzzy(term: &str) -> bool {
    term.chars().count() >= 5 && term.chars().all(in_word)
}

fn score(query: &str, text: &str, typos: bool) -> Option<i64> {
    let text = fold(text);
    if text.contains(query) {
        return Some(2);
    }
    let mut rank = 1;
    for term in query.split_whitespace() {
        if text.contains(term) {
            continue;
        }
        if !typos
            || !fuzzy(term)
            || !text
                .split(|c: char| !in_word(c))
                .any(|word| one_edit(term, word))
        {
            return None;
        }
        rank -= 1;
    }
    Some(rank)
}

fn one_edit(a: &str, b: &str) -> bool {
    let mut a = a.chars();
    let mut b = b.chars();
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x == y => continue,
            (Some(x), Some(y)) => {
                let (left, right) = (a.as_str(), b.as_str());
                return left == right
                    || left.strip_prefix(y) == Some(right)
                    || right.strip_prefix(x) == Some(left)
                    || (a.next() == Some(y) && b.next() == Some(x) && a.as_str() == b.as_str());
            }
            _ => return a.next().is_none() && b.next().is_none(),
        }
    }
}
