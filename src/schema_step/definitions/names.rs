//! The names that the database gives to what is made with none.

use super::{Definitions, Dialect, Key, Kind};
use crate::schema_step::pieces;
use sqlparser::tokenizer::Token;

/// A column named `engine` is compared with a value in quotes, never with one of these words.
const ENGINES: [&str; 5] = ["ARCHIVE", "ARIA", "INNODB", "MEMORY", "MYISAM"];
/// The longest name that PostgreSQL keeps.
const LONGEST: usize = 63;

fn cut(name: &str, length: usize) -> &str {
    let mut at = length.min(name.len());
    while !name.is_char_boundary(at) {
        at -= 1;
    }
    name.get(..at).unwrap_or(name)
}

fn last(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn schema(name: &str) -> Option<&str> {
    name.rsplit_once('.').map(|(schema, _)| schema)
}

/// `table_columns_label` as PostgreSQL cuts it: the longer of the two names loses first.
fn object_name(table: &str, columns: &str, label: &str) -> String {
    let columns = cut(columns, LONGEST);
    let marks = label.len() + 1 + usize::from(!columns.is_empty());
    let (mut of_table, mut of_columns) = (table.len(), columns.len());
    while of_table + of_columns + marks > LONGEST {
        if of_table > of_columns {
            of_table -= 1;
        } else {
            of_columns -= 1;
        }
    }
    let table = cut(table, of_table);
    if columns.is_empty() {
        format!("{table}_{label}")
    } else {
        format!("{table}_{}_{label}", cut(columns, of_columns))
    }
}

/// The first of `label`, `label1`, `label2` and so on whose name is free.
fn numbered(table: &str, columns: &str, label: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let mut name = object_name(last(table), columns, label);
    let mut number = 0_usize;
    while is_taken(&name) {
        number += 1;
        name = object_name(last(table), columns, &format!("{label}{number}"));
    }
    name
}

impl Definitions {
    /// An index name is taken for each table of one schema.
    pub(super) fn index_name(&self, table: &str, columns: &[String]) -> String {
        numbered(table, &columns.join("_"), "idx", |name| {
            self.items.keys().any(|key| {
                key.kind == Kind::Index && key.name == name && schema(&key.table) == schema(table)
            })
        })
    }

    /// The name of a foreign key that states none. `MySQL` counts them for each table, and ignores
    /// one that stands behind its column, so that one takes no number.
    pub(super) fn key_name(
        &self,
        table: &str,
        columns: &[String],
        is_inline: bool,
        is_kept: bool,
    ) -> String {
        let columns_joined = columns.join("_");
        if self.is_mysql && !is_inline {
            let prefix = format!("{}_ibfk_", last(table));
            let from = key_of(table, &prefix);
            let held = self.items.range(from..).map(|(key, _)| key);
            let held = held.map_while(|key| {
                let is_of_it = key.kind == Kind::ForeignKey && key.table == table;
                is_of_it.then(|| key.name.strip_prefix(&prefix)).flatten()
            });
            let numbers = held.filter_map(|number| number.parse().ok());
            let highest: usize = numbers.max().unwrap_or(0);
            return format!("{prefix}{}", highest + 1);
        }
        numbered(table, &columns_joined, "fkey", |name| {
            let held = self.items.get(&key_of(table, name));
            // `IF NOT EXISTS` of a column that is there makes no second key.
            held.is_some_and(|definition| !(is_kept && definition.own == columns))
        })
    }
}

fn key_of(table: &str, name: &str) -> Key {
    Key {
        kind: Kind::ForeignKey,
        table: table.to_owned(),
        name: name.to_owned(),
        extra: 0,
    }
}

/// The name that `MySQL` gives to a key of `from` after the table is renamed to `to`.
pub(super) fn renamed_key(name: &str, from: &str, to: &str) -> String {
    let number = name
        .strip_prefix(last(from))
        .and_then(|rest| rest.strip_prefix("_ibfk_"));
    number.map_or_else(
        || name.to_owned(),
        |number| format!("{}_ibfk_{number}", last(to)),
    )
}

/// Whether a migration has a form that only `MySQL` writes.
pub(crate) fn shows_mysql(text: &str, dialect: Dialect) -> bool {
    let sources = pieces::sources(text, dialect);
    sources.dialect == Dialect::MySql
        || sources.statements.iter().any(|tokens| {
            let words: Vec<String> = tokens
                .iter()
                .filter(|one| !matches!(one.token, Token::Whitespace(_)))
                .map(|one| one.token.to_string().to_ascii_uppercase())
                .collect();
            words.windows(3).any(|three| {
                matches!(three, [engine, is, of] if engine == "ENGINE" && is == "=" && ENGINES.contains(&of.as_str()))
            }) || words
                    .windows(3)
                    .any(|three| three == ["DROP", "FOREIGN", "KEY"])
        })
}

/// Blanks each `column` that is written with `table` in front, and tells whether there was one.
pub(super) fn without_of_table(text: &str, table: &str, column: &str) -> Option<String> {
    let is_of_name = |c: char| c.is_alphanumeric() || c == '_';
    let quote = ['"', '`'];
    let mut spans = Vec::new();
    for (at, _) in text.match_indices('.') {
        let before = text.get(..at)?;
        let before = before.strip_suffix(quote).unwrap_or(before);
        let from = before.trim_end_matches(is_of_name).len();
        let after = text.get(at + 1..)?;
        let after = after.strip_prefix(quote).unwrap_or(after);
        let length = after.find(|c| !is_of_name(c)).unwrap_or(after.len());
        let is_table = before
            .get(from..)
            .is_some_and(|it| it.eq_ignore_ascii_case(last(table)));
        let is_column = after
            .get(..length)
            .is_some_and(|it| it.eq_ignore_ascii_case(column));
        if is_table && is_column {
            let start = text.len() - after.len();
            spans.push(start..start + length);
        }
    }
    if spans.is_empty() {
        return None;
    }
    let mut left = text.to_owned();
    for span in spans {
        let blanks = " ".repeat(span.len());
        left.replace_range(span, &blanks);
    }
    Some(left)
}
