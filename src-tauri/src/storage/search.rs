use rusqlite::{Connection, Result, functions::FunctionFlags};
use unicode_normalization::UnicodeNormalization;

pub(super) fn install(conn: &Connection) -> Result<()> {
    conn.create_scalar_function(
        "history_score",
        4,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let query = ctx.get_or_create_aux(0, |v| v.as_str().map(fold))?;
            let text = ctx.get_raw(1).as_str()?;
            let raw = ctx.get_raw(2).as_str_or_null()?;
            let fuzzy = ctx.get::<bool>(3)?;
            let score = score(&query, text, fuzzy).max(raw.and_then(|s| score(&query, s, fuzzy)));
            Ok(score)
        },
    )?;
    for (index, tokenizer) in [
        ("history_fts", "trigram remove_diacritics 1"),
        (
            "history_words",
            "unicode61 remove_diacritics 2 categories ''L*''",
        ),
    ] {
        if conn.table_exists(None, index)? {
            continue;
        }
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(&format!(
            "CREATE VIRTUAL TABLE {index} USING fts5(
                text, raw_text, content='transcriptions', tokenize='{tokenizer}', detail=none, columnsize=0
             );
             CREATE TRIGGER {index}_insert AFTER INSERT ON transcriptions BEGIN
                INSERT INTO {index}(rowid,text,raw_text) VALUES(new.rowid,new.text,new.raw_text);
             END;
             CREATE TRIGGER {index}_delete AFTER DELETE ON transcriptions BEGIN
                INSERT INTO {index}({index},rowid,text,raw_text) VALUES('delete',old.rowid,old.text,old.raw_text);
             END;
             CREATE TRIGGER {index}_update AFTER UPDATE OF text,raw_text ON transcriptions BEGIN
                INSERT INTO {index}({index},rowid,text,raw_text) VALUES('delete',old.rowid,old.text,old.raw_text);
                INSERT INTO {index}(rowid,text,raw_text) VALUES(new.rowid,new.text,new.raw_text);
             END;
             INSERT INTO {index}({index}) VALUES('rebuild');"
        ))?;
        tx.commit()?;
    }
    conn.execute_batch("CREATE VIRTUAL TABLE IF NOT EXISTS temp.history_vocab USING fts5vocab(main, history_words, row)")
}

// Folds the same Latin accents as SQLite's remove_diacritics, so scoring and the index agree.
fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    text.to_lowercase()
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match std::iter::once(c).nfd().next() {
            Some(base) if base.is_ascii_alphabetic() => base,
            _ => c,
        })
        .collect()
}

fn fuzzy(term: &str) -> bool {
    term.chars().count() >= 5 && term.chars().all(char::is_alphabetic)
}

fn trigrams(term: &str) -> String {
    let chars: Vec<_> = term.chars().collect();
    let quote = |s: &[char]| format!("\"{}\"", s.iter().collect::<String>().replace('"', "\"\""));
    let first = quote(&chars[..3]);
    if chars.len() == 3 {
        first
    } else {
        format!("({first} AND {})", quote(&chars[chars.len() - 3..]))
    }
}

pub(super) fn candidates(conn: &Connection, query: &str, typos: bool) -> Result<Option<String>> {
    let query = fold(query);
    let terms: Vec<_> = query
        .split_whitespace()
        .filter(|s| s.chars().count() >= 3 && !s.contains('\0'))
        .take(16)
        .collect();
    let mut clauses: Vec<_> = terms.iter().map(|term| trigrams(term)).collect();
    let fuzzy_terms: Vec<_> = terms
        .iter()
        .enumerate()
        .filter(|(_, term)| typos && fuzzy(term))
        .collect();
    if !fuzzy_terms.is_empty() {
        let mut stmt = conn.prepare("SELECT term FROM history_vocab")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let word = row.get_ref(0)?.as_str()?;
            for &(index, &term) in &fuzzy_terms {
                if term != word && one_edit(term, word) {
                    clauses[index].push_str(" OR ");
                    clauses[index].push_str(&trigrams(word));
                }
            }
        }
    }
    Ok((!clauses.is_empty()).then(|| format!("({})", clauses.join(") AND ("))))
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
                .split(|c: char| !c.is_alphabetic())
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
