//! The dump of a database that a tool writes, such as `db/schema.sql` of `dbmate` or a
//! `structure.sql`. It names a removed thing until the tool runs again, so it is no use of it.

use super::pieces::{self, Dialect};
use sqlparser::tokenizer::{Token, TokenWithSpan};

/// The tables in which a tool of migrations writes which ones ran.
const RAN: [&str; 2] = ["schema_migrations", "ar_internal_metadata"];

/// The first lines that `pg_dump` and `mysqldump` write, and the mark of `dbmate`.
fn has_header(text: &str) -> bool {
    let is_dumped = |line: &str| {
        line == "-- PostgreSQL database dump"
            || line.starts_with("-- MySQL dump ")
            || line.starts_with("-- MariaDB dump ")
    };
    text.lines().take(10).any(is_dumped)
        || text
            .lines()
            .any(|line| line == "-- Dbmate schema migrations")
}

/// A dump of rows, such as a seed, is code that a test or a new database runs.
fn holds_rows(statement: &[TokenWithSpan]) -> bool {
    let words: Vec<String> = statement
        .iter()
        .filter_map(|token| match &token.token {
            Token::Word(word) => Some(word.value.to_lowercase()),
            _ => None,
        })
        .take(4)
        .collect();
    let [first, rest @ ..] = words.as_slice() else {
        return false;
    };
    let is_of_ran = rest.iter().any(|word| RAN.contains(&word.as_str()));
    first == "copy" || matches!(first.as_str(), "insert" | "replace") && !is_of_ran
}

pub(super) fn is_dump(path: &str, text: &[u8]) -> bool {
    let is_sql = path
        .rsplit_once('.')
        .is_some_and(|(_, ending)| ending.eq_ignore_ascii_case("sql"));
    let Some(text) = std::str::from_utf8(text).ok().filter(|_| is_sql) else {
        return false;
    };
    if !has_header(text) {
        return false;
    }
    let sources = pieces::sources(text, Dialect::Postgres);
    !sources.is_cut_off && !sources.statements.iter().any(|one| holds_rows(one))
}
