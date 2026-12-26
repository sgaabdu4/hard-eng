//! The documented way of `SQLite` to change a table: a new one, a copy of the rows, the drop of the
//! old one and the rename of the new one to its name. Or the old one is renamed first and dropped at
//! the end. It passes only when the copy loses nothing.

use super::super::uses::{Of, Removal};
use super::super::{BREAKS, REMOVES};
use super::{File, Piece, Read, Tables};
use sqlparser::ast::{
    AlterTableOperation, GroupByExpr, Ident, Insert, ObjectType, RenameTableNameKind, Select,
    SelectItem, SetExpr, Statement, TableObject, TableWithJoins,
};
use sqlparser::tokenizer::{Token, Tokenizer};
use std::collections::BTreeSet;

/// Functions that give one row for many, when no `GROUP BY` and no `OVER` stands with them.
const AGGREGATES: [&str; 18] = [
    "ARRAY_AGG",
    "AVG",
    "BIT_AND",
    "BIT_OR",
    "BOOL_AND",
    "BOOL_OR",
    "COUNT",
    "EVERY",
    "GROUP_CONCAT",
    "JSON_AGG",
    "JSON_GROUP_ARRAY",
    "JSON_GROUP_OBJECT",
    "MAX",
    "MIN",
    "STRING_AGG",
    "SUM",
    "TOTAL",
    "JSONB_AGG",
];

/// A new table that takes the place of an old one.
pub(super) struct Rebuild<'a> {
    pub(super) new: String,
    /// The name that the rebuilt table has for the rest of the program.
    name: String,
    insert: &'a Insert,
    /// The statements between the copy and the end of the swap.
    after: &'a [Piece],
}

fn statement(piece: &Piece) -> Option<&Statement> {
    match &piece.read {
        Read::Statement(statement) => Some(statement),
        _ => None,
    }
}

impl Tables {
    /// The copy of the rows, when `old` is dropped to be replaced.
    pub(super) fn rebuild_of<'a>(&self, old: &str, file: &File<'a>) -> Option<Rebuild<'a>> {
        let (new, name, end) = if let Some(new) = self.aside.get(old) {
            (new.clone(), new.clone(), file.at)
        } else {
            let later = file.pieces.iter().enumerate().skip(file.at + 1);
            let (at, new) = later.into_iter().find_map(|(at, piece)| {
                let (from, to) = self.renamed(statement(piece)?)?;
                (to == old && self.made.contains_key(&from)).then_some((at, from))
            })?;
            (new, old.to_owned(), at)
        };
        let earlier = file.pieces.get(..file.at)?;
        let (at, insert) = earlier.iter().enumerate().rev().find_map(|(at, piece)| {
            let insert = self.copy_into(statement(piece)?, &new, old)?;
            Some((at, insert))
        })?;
        let after = file.pieces.get(at + 1..end)?;
        Some(Rebuild {
            new,
            name,
            insert,
            after,
        })
    }

    /// The `INSERT` that fills `new` with rows that it reads from `old`.
    fn copy_into<'a>(&self, statement: &'a Statement, new: &str, old: &str) -> Option<&'a Insert> {
        let Statement::Insert(insert) = statement else {
            return None;
        };
        let TableObject::TableName(into) = &insert.table else {
            return None;
        };
        let SetExpr::Select(select) = &*insert.source.as_ref()?.body else {
            return None;
        };
        let reads_old = select
            .from
            .iter()
            .any(|from| self.factor(&from.relation).as_deref() == Some(old));
        (self.name(into) == new && reads_old).then_some(insert)
    }

    /// `true` when a rename of `table` to `aside` starts a rebuild of `table`.
    pub(super) fn is_set_aside(&self, table: &str, aside: &str, file: &File<'_>) -> bool {
        let mut later = file.pieces.iter().skip(file.at + 1).filter_map(statement);
        let is_made = later.any(|one| {
            matches!(one, Statement::CreateTable(create) if self.lasting(&create.name) == table)
        });
        let is_filled = later.any(|one| self.copy_into(one, table, aside).is_some());
        let is_dropped = later.any(|one| self.drops(one, aside));
        is_made && is_filled && is_dropped
    }

    fn drops(&self, statement: &Statement, table: &str) -> bool {
        matches!(statement, Statement::Drop { object_type: ObjectType::Table, names, .. }
            if names.iter().any(|name| self.name(name) == table))
    }

    /// `true` when rows or a column of `table` go.
    fn empties(&self, statement: &Statement, table: &str) -> bool {
        match statement {
            Statement::Delete(delete) => self.emptied(delete).iter().any(|one| one == table),
            Statement::Truncate(truncate) => truncate
                .table_names
                .iter()
                .any(|one| self.name(&one.name) == table),
            Statement::CreateTable(create) => {
                !create.if_not_exists && self.lasting(&create.name) == table
            }
            Statement::AlterTable(alter) => {
                self.name(&alter.name) == table
                    && alter
                        .operations
                        .iter()
                        .any(|one| matches!(one, AlterTableOperation::DropColumn { .. }))
            }
            other => self.drops(other, table),
        }
    }

    fn renamed(&self, statement: &Statement) -> Option<(String, String)> {
        match statement {
            Statement::AlterTable(alter) => {
                let from = self.name(&alter.name);
                alter.operations.iter().find_map(|one| match one {
                    AlterTableOperation::RenameTable { table_name } => {
                        Some((from.clone(), self.target(&from, table_name)))
                    }
                    _ => None,
                })
            }
            Statement::RenameTable(renames) => renames
                .first()
                .map(|one| (self.name(&one.old_name), self.name(&one.new_name))),
            _ => None,
        }
    }

    /// `RENAME TO` gives a bare name, and the table stays in its schema.
    pub(super) fn target(&self, from: &str, name: &RenameTableNameKind) -> String {
        let (RenameTableNameKind::As(name) | RenameTableNameKind::To(name)) = name;
        let to = self.lasting(name);
        match from.rsplit_once('.') {
            Some((schema, _)) if !to.contains('.') => format!("{schema}.{to}"),
            _ => to,
        }
    }

    fn words(&self, item: &SelectItem) -> BTreeSet<String> {
        tokens(item)
            .into_iter()
            .filter_map(|token| match token {
                Token::Word(word) => Some(self.ident(&Ident {
                    value: word.value,
                    quote_style: word.quote_style,
                    span: sqlparser::tokenizer::Span::empty(),
                })),
                _ => None,
            })
            .collect()
    }

    pub(super) fn check_copy(&self, old: &str, rebuild: &Rebuild<'_>, file: &mut File<'_>) {
        let (name, new) = (&rebuild.name, &rebuild.new);
        let Some(select) = every_row(rebuild.insert) else {
            let what = format!("the rebuild of {name} does not copy every row");
            file.told.lose(file.line, REMOVES, what);
            return;
        };
        let mut after = rebuild.after.iter().filter_map(statement);
        if after.any(|one| self.empties(one, new)) {
            let what = format!(
                "the rebuild of {name} removes rows or a column of the new table after the copy"
            );
            file.told.lose(file.line, REMOVES, what);
            return;
        }
        let Some(columns) = self.known(old) else {
            let why = format!(
                "not judged, the old columns of {name} are not known, so its rebuild is not checked"
            );
            file.told.name(file.line, why);
            return;
        };
        let listed = &rebuild.insert.columns;
        let mut targets: Vec<String> = listed.iter().map(|one| self.lasting(one)).collect();
        let is_all = matches!(select.projection.as_slice(), [SelectItem::Wildcard(_)]);
        // With no target list each value goes to the column of the new table at its place.
        if targets.is_empty()
            && !is_all
            && let Some(held) = self.known(new)
            && held.len() == select.projection.len()
        {
            targets.clone_from(held);
        }
        let read: Vec<BTreeSet<String>> = select
            .projection
            .iter()
            .map(|item| self.words(item))
            .collect();
        for column in columns {
            let position = targets.iter().position(|one| one == column);
            let is_copied = if is_all {
                position.is_some()
                    || targets.is_empty()
                        && self.known(new).is_some_and(|held| held.contains(column))
            } else {
                position
                    .and_then(|at| read.get(at))
                    .is_some_and(|words| words.contains(column))
            };
            if is_copied {
                continue;
            }
            let moved = read
                .iter()
                .zip(&targets)
                .find(|(words, _)| words.contains(column));
            if let Some((_, to)) = moved {
                let what = format!(
                    "the rebuild of {name} renames the column {column} to {to}, so old code that still runs fails"
                );
                file.told.lose(file.line, BREAKS, what);
                continue;
            }
            let what = format!(
                "the rebuild of {name} does not copy the column {column}, so its data is lost"
            );
            // A column that the new table still holds is emptied, which is no removal of it.
            if self.known(new).is_some_and(|held| !held.contains(column)) {
                let removal = Removal {
                    thing: format!("the column {name}.{column}"),
                    names: vec![column.clone()],
                    label: None,
                    of: Of::Column(name.clone()),
                };
                file.told.gone(file.line, what, removal);
            } else {
                file.told.lose(file.line, REMOVES, what);
            }
        }
    }
}

/// The `SELECT` of a copy that takes each row of one table, or `None`.
fn every_row(insert: &Insert) -> Option<&Select> {
    let query = insert.source.as_deref()?;
    let SetExpr::Select(select) = &*query.body else {
        return None;
    };
    let is_whole = |from: &[TableWithJoins]| matches!(from, [one] if one.joins.is_empty());
    let is_every = query.with.is_none()
        && query.limit_clause.is_none()
        && query.fetch.is_none()
        && is_whole(&select.from)
        && select.selection.is_none()
        && select.having.is_none()
        && select.distinct.is_none()
        && matches!(&select.group_by, GroupByExpr::Expressions(by, _) if by.is_empty())
        && !select.projection.iter().any(collapses)
        && insert.or.is_none()
        && insert.on.is_none()
        && !insert.ignore;
    is_every.then_some(select)
}

/// The tokens of a column of a `SELECT`, without the blanks.
fn tokens(item: &SelectItem) -> Vec<Token> {
    let dialect = sqlparser::dialect::GenericDialect {};
    let text = item.to_string();
    let mut found = Tokenizer::new(&dialect, &text)
        .tokenize()
        .unwrap_or_default();
    found.retain(|token| !matches!(token, Token::Whitespace(_)));
    found
}

/// The place after the `)` that closes the `(` at `open`, and whether a `,` stands at its top.
fn group(tokens: &[Token], open: usize) -> (usize, bool) {
    let (mut depth, mut has_comma) = (0_usize, false);
    for (at, token) in tokens.iter().enumerate().skip(open) {
        match token {
            Token::LParen => depth += 1,
            Token::RParen if depth == 1 => return (at + 1, has_comma),
            Token::RParen => depth = depth.saturating_sub(1),
            Token::Comma if depth == 1 => has_comma = true,
            _ => {}
        }
    }
    (tokens.len(), has_comma)
}

fn is_word(token: Option<&Token>, wanted: &str) -> bool {
    matches!(token, Some(Token::Word(word)) if word.value.eq_ignore_ascii_case(wanted))
}

/// `true` when the column of a `SELECT` holds an aggregate of the rows that it reads.
fn collapses(item: &SelectItem) -> bool {
    let tokens = tokens(item);
    let mut at = 0;
    while let Some(token) = tokens.get(at) {
        let is_open = tokens.get(at + 1) == Some(&Token::LParen);
        // What a subquery counts are its own rows.
        if *token == Token::LParen && is_word(tokens.get(at + 1), "SELECT") {
            at = group(&tokens, at).0;
            continue;
        }
        if is_open && AGGREGATES.iter().any(|one| is_word(Some(token), one)) {
            let (mut end, has_comma) = group(&tokens, at + 1);
            // `max` and `min` of two values are no aggregates in SQLite.
            let is_scalar =
                has_comma && (is_word(Some(token), "MAX") || is_word(Some(token), "MIN"));
            if is_word(tokens.get(end), "FILTER") {
                end = group(&tokens, end + 1).0;
            }
            if !is_scalar && !is_word(tokens.get(end), "OVER") {
                return true;
            }
        }
        at += 1;
    }
    false
}
