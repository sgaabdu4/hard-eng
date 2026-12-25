//! Calls of `auth.uid()` and its like that a policy runs for each row.
//!
//! The database runs a `(select auth.uid())` once for each query when nothing in it depends on the
//! row. A call outside such a select, or in one that depends on the row, runs for each row.

use super::Code;
use super::names::Key;
use sqlparser::tokenizer::Token;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

const CALLS: [&str; 3] = ["uid", "jwt", "role"];
/// The schemas of a function that depends on no row.
const SCHEMAS: [&str; 2] = ["auth", "pg_catalog"];
const CLAUSES: [&str; 41] = [
    "ALL",
    "ANY",
    "ASC",
    "BY",
    "CROSS",
    "DESC",
    "EXCEPT",
    "EXISTS",
    "FETCH",
    "FIRST",
    "FROM",
    "FULL",
    "GROUP",
    "HAVING",
    "INNER",
    "INTERSECT",
    "JOIN",
    "LAST",
    "LEFT",
    "LIMIT",
    "NATURAL",
    "NEXT",
    "NULLS",
    "OFFSET",
    "ON",
    "ONLY",
    "ORDER",
    "OUTER",
    "RIGHT",
    "ROWS",
    "SOME",
    "UNION",
    "USING",
    "WHERE",
    "SET",
    "FOR",
    "WINDOW",
    "LATERAL",
    "ROW",
    "ESCAPE",
    "COLLATE",
];
const VALUES: [&str; 32] = [
    "SELECT",
    "NULL",
    "TRUE",
    "FALSE",
    "AND",
    "OR",
    "NOT",
    "IS",
    "IN",
    "LIKE",
    "ILIKE",
    "BETWEEN",
    "CASE",
    "WHEN",
    "THEN",
    "ELSE",
    "END",
    "AS",
    "CAST",
    "DISTINCT",
    "ARRAY",
    "CURRENT_USER",
    "SESSION_USER",
    "CURRENT_ROLE",
    "CURRENT_DATE",
    "CURRENT_TIME",
    "CURRENT_TIMESTAMP",
    "LOCALTIME",
    "LOCALTIMESTAMP",
    "USER",
    "SIMILAR",
    "OVERLAPS",
];
const TYPES: [&str; 33] = [
    "TEXT",
    "UUID",
    "INT",
    "INT2",
    "INT4",
    "INT8",
    "INTEGER",
    "BIGINT",
    "SMALLINT",
    "NUMERIC",
    "DECIMAL",
    "REAL",
    "FLOAT",
    "FLOAT4",
    "FLOAT8",
    "BOOLEAN",
    "BOOL",
    "JSON",
    "JSONB",
    "VARCHAR",
    "CHAR",
    "CHARACTER",
    "VARYING",
    "TIMESTAMPTZ",
    "TIMESTAMP",
    "DATE",
    "TIME",
    "INTERVAL",
    "REGROLE",
    "DOUBLE",
    "PRECISION",
    "WITH",
    "WITHOUT",
];

/// The columns of each table that a migration made.
pub(super) type Columns = BTreeMap<Key, BTreeSet<String>>;

fn is_name(code: &Code<'_>, at: usize) -> bool {
    matches!(code.token(at), Some(Token::Word(_)))
}

fn is_type(code: &Code<'_>, at: usize) -> bool {
    TYPES.contains(&code.word(at).as_str())
}

fn is_call(code: &Code<'_>, at: usize) -> bool {
    code.token(at + 1) == Some(&Token::LParen)
}

/// A type behind `::` or `AS`, or in front of a text such as `interval '1 day'`.
fn is_of_a_cast(code: &Code<'_>, at: usize) -> bool {
    let mut from = at;
    while from > 0 && is_type(code, from) && is_type(code, from - 1) {
        from -= 1;
    }
    let before = |back: usize| from.checked_sub(back).and_then(|at| code.token(at));
    let is_cast = before(1) == Some(&Token::DoubleColon)
        || from > 0 && code.word(from - 1) == "AS"
        || before(1) == Some(&Token::Period) && before(3) == Some(&Token::DoubleColon);
    let mut to = at;
    while is_type(code, to) {
        to += 1;
    }
    is_cast || to > at && matches!(code.token(to), Some(Token::SingleQuotedString(_)))
}

fn is_plain(code: &Code<'_>, at: usize, has_tables: bool) -> bool {
    let word = code.word(at);
    VALUES.contains(&word.as_str())
        || has_tables && CLAUSES.contains(&word.as_str())
        || is_call(code, at)
        || is_of_a_cast(code, at)
}

/// The tables of a select, the names that stand for them, and the places of both.
#[derive(Default)]
struct From {
    names: BTreeSet<String>,
    tables: BTreeSet<Key>,
    places: BTreeSet<usize>,
}

impl From {
    /// `None` when the select takes from something that is no table.
    fn of(code: &Code<'_>, range: Range<usize>) -> Option<From> {
        let mut found = From::default();
        let (mut depth, mut at) = (0_usize, range.start);
        while at < range.end {
            match code.token(at) {
                Some(Token::LParen) => depth += 1,
                Some(Token::RParen) => depth = depth.saturating_sub(1),
                _ if depth == 0 && matches!(code.word(at).as_str(), "FROM" | "JOIN") => {
                    at = found.table(code, at + 1)?;
                    while at < range.end && code.token(at) == Some(&Token::Comma) {
                        at = found.table(code, at + 1)?;
                    }
                    continue;
                }
                _ => {}
            }
            at += 1;
        }
        Some(found)
    }

    fn table(&mut self, code: &Code<'_>, at: usize) -> Option<usize> {
        let from = code.after(at, &["ONLY"]);
        if code.word(from) == "LATERAL" || !is_name(code, from) {
            return None;
        }
        let (schema, name, mut after) = super::names::written(code, from)?;
        let schema = schema.unwrap_or_else(|| "public".into());
        let mut alias = name.clone();
        self.tables.insert((schema, name));
        after = code.after(after, &["AS"]);
        if is_name(code, after) && !CLAUSES.contains(&code.word(after).as_str()) {
            alias = code.ident(after)?;
            after += 1;
        }
        self.names.insert(alias);
        self.places.extend(at..after);
        Some(after)
    }

    /// Whether a column with no table in front is one of these tables.
    fn holds(&self, column: &str, outer: &BTreeSet<String>, columns: &Columns) -> bool {
        if self.tables.is_empty() {
            return false;
        }
        let known: Vec<Option<&BTreeSet<String>>> =
            self.tables.iter().map(|table| columns.get(table)).collect();
        let is_here = known.iter().flatten().any(|names| names.contains(column));
        is_here || known.iter().any(Option::is_none) && !outer.contains(column)
    }
}

/// Whether nothing in the select in `range` depends on the row of the policy.
fn runs_once(
    code: &Code<'_>,
    range: Range<usize>,
    outer: &BTreeSet<String>,
    columns: &Columns,
) -> bool {
    let Some(from) = From::of(code, range.clone()) else {
        return false;
    };
    let mut at = range.start;
    while at < range.end {
        if from.places.contains(&at) || !is_name(code, at) {
            at += 1;
            continue;
        }
        let is_quoted = code.word(at).is_empty();
        let name = code.ident(at).unwrap_or_default();
        let has_part = code.token(at + 1) == Some(&Token::Period) && is_name(code, at + 2);
        let is_free = if code.word(at) == "LATERAL" {
            false
        } else if is_of_a_cast(code, at) {
            true
        } else if has_part {
            let is_function = is_call(code, at + 2);
            is_function && SCHEMAS.contains(&name.as_str())
                || !is_function && from.names.contains(&name)
        } else {
            !is_quoted && is_plain(code, at, !from.tables.is_empty())
                || from.holds(&name, outer, columns)
        };
        if !is_free {
            return false;
        }
        at += if has_part { 3 } else { 1 };
    }
    true
}

/// The `( )` in `range` that start with `SELECT`, each as the range of its inside.
fn selects(code: &Code<'_>, range: Range<usize>) -> Vec<Range<usize>> {
    let mut open = Vec::new();
    let mut found = Vec::new();
    for at in range {
        match code.token(at) {
            Some(Token::LParen) => open.push(at),
            Some(Token::RParen) => {
                if let Some(start) = open.pop()
                    && code.word(start + 1) == "SELECT"
                {
                    found.push(start + 1..at);
                }
            }
            _ => {}
        }
    }
    found
}

/// The columns that the clause names outside each select.
fn outer_columns(
    code: &Code<'_>,
    range: Range<usize>,
    inside: &[Range<usize>],
) -> BTreeSet<String> {
    range
        .filter(|at| is_name(code, *at) && !inside.iter().any(|one| one.contains(at)))
        .filter(|at| code.token(at + 1) != Some(&Token::Period) && !is_plain(code, *at, true))
        .filter_map(|at| code.ident(at))
        .collect()
}

/// The clause after `words`, without its `( )`.
pub(super) fn clause(code: &Code<'_>, from: usize, words: &[&str]) -> Option<Range<usize>> {
    let open = code.find(from..code.len(), words)? + words.len();
    (code.token(open) == Some(&Token::LParen)).then(|| open + 1..code.close(open))
}

/// The place and the name of each call in `range` that runs for each row.
pub(super) fn slow(
    code: &Code<'_>,
    range: Range<usize>,
    all: &[Range<usize>],
    own: Option<&BTreeSet<String>>,
    columns: &Columns,
) -> Vec<(u32, String)> {
    let calls: Vec<(usize, String)> = range
        .clone()
        .filter(|at| code.ident(*at).as_deref() == Some("auth"))
        .filter(|at| code.token(at + 1) == Some(&Token::Period) && is_call(code, at + 2))
        .filter(|at| code.token(at + 4) == Some(&Token::RParen))
        .filter_map(|at| Some((at, code.ident(at + 2)?)))
        .filter(|(_, name)| CALLS.contains(&name.as_str()))
        .collect();
    if calls.is_empty() {
        return Vec::new();
    }
    let inside: Vec<Range<usize>> = all
        .iter()
        .flat_map(|one| selects(code, one.clone()))
        .collect();
    let mut outer = own.cloned().unwrap_or_default();
    for one in all {
        outer.extend(outer_columns(code, one.clone(), &inside));
    }
    let mut known: BTreeMap<usize, bool> = BTreeMap::new();
    let mut found = Vec::new();
    for (at, name) in calls {
        let nearest = inside
            .iter()
            .filter(|one| one.contains(&at))
            .max_by_key(|one| one.start);
        let is_once = nearest.is_some_and(|one| {
            *known
                .entry(one.start)
                .or_insert_with(|| runs_once(code, one.clone(), &outer, columns))
        });
        if !is_once {
            found.push((code.line(at), format!("auth.{name}()")));
        }
    }
    found
}
