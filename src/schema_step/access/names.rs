//! The names of tables and views as a statement writes them, and the clauses behind them.

use super::Code;
use sqlparser::tokenizer::Token;
use std::ops::Range;

/// The schema and the name of a table or a view.
pub(super) type Key = (String, String);

/// Stands for a name that a string holds a place for, such as `%I`.
pub(super) const OPEN: &str = "open_name";

/// A name with its schema when one is written, and the place after it.
pub(super) fn written(code: &Code<'_>, at: usize) -> Option<(Option<String>, String, usize)> {
    let mut parts = vec![code.ident(at)?];
    let mut at = at + 1;
    while code.token(at) == Some(&Token::Period) {
        parts.push(code.ident(at + 1)?);
        at += 2;
    }
    let name = parts.pop()?;
    Some((parts.pop(), name, at))
}

pub(super) fn shown(key: &Key) -> String {
    format!("{}.{}", key.0, key.1)
}

pub(super) fn has(code: &Code<'_>, range: Range<usize>, words: &[&str]) -> bool {
    code.find(range, words).is_some()
}

/// The place after `IF EXISTS`, `IF NOT EXISTS` and `ONLY`.
pub(super) fn past_conditions(code: &Code<'_>, at: usize) -> usize {
    let at = code.after(at, &["IF", "NOT", "EXISTS"]);
    let at = code.after(at, &["IF", "EXISTS"]);
    code.after(at, &["ONLY"])
}

/// Whether `security_invoker` stands in the options at `open`, and its value.
pub(super) fn invoker(code: &Code<'_>, open: usize) -> Option<bool> {
    if code.token(open) != Some(&Token::LParen) {
        return None;
    }
    let mut found = None;
    for part in code.list(open + 1..code.close(open)) {
        if code.ident(part.start).as_deref() != Some("security_invoker") {
            continue;
        }
        let said = (part.start + 1..part.end).rev().find_map(|at| {
            let said = match code.token(at)? {
                Token::Number(number, _) => number.clone(),
                _ => code.ident(at)?,
            };
            Some(said.to_lowercase())
        });
        found = Some(said.is_none_or(|said| matches!(said.as_str(), "true" | "on" | "1" | "yes")));
    }
    found
}
