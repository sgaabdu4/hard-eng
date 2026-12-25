//! Each statement that changes a definition, or the table that one stands on.

use super::create::{clauses, signature};
use super::names::renamed_key;
use super::read::Code;
use super::{Definitions, Dialect, Key, Kind, parts};
use sqlparser::tokenizer::Token;
use std::ops::Range;

impl Definitions {
    pub(super) fn alter(&mut self, code: &Code<'_>, is_new: bool) {
        let at = code.after(1, &["MATERIALIZED"]);
        let kind = code.word(at);
        let at = code.after(at + 1, &["IF", "EXISTS"]);
        let at = code.after(at, &["ONLY"]);
        let Some((name, after)) = code.name(at) else {
            return;
        };
        match kind.as_str() {
            "TABLE" => {
                for step in code.list(after..code.len()) {
                    self.step(code, &name, step, is_new);
                }
            }
            "VIEW" => self.renamed(code, &[Kind::View], &name, None, after),
            "INDEX" => self.renamed(code, &[Kind::Index], &name, None, after),
            "FUNCTION" | "PROCEDURE" | "ROUTINE" => {
                let is_typed = code.dialect == Dialect::Postgres;
                let has_types = code.token(after) == Some(&Token::LParen);
                let written = if is_typed {
                    signature(code, name, after)
                } else {
                    name
                };
                let after = if has_types {
                    code.close(after) + 1
                } else {
                    after
                };
                let kinds = [Kind::Function, Kind::Procedure];
                self.renamed(code, &kinds, &written, None, after);
            }
            "TRIGGER" | "POLICY" if code.word(after) == "ON" => {
                let Some((table, after)) = code.name(after + 1) else {
                    return;
                };
                let kind = if kind == "POLICY" {
                    Kind::Policy
                } else {
                    Kind::Trigger
                };
                self.renamed(code, &[kind], &name, Some(&table), after);
                if kind == Kind::Policy && code.word(after) != "RENAME" {
                    self.alter_policy(code, &table, &name, after);
                }
            }
            _ => {}
        }
    }

    /// `RENAME TO` and `SET SCHEMA` at `at`.
    fn renamed(
        &mut self,
        code: &Code<'_>,
        kinds: &[Kind],
        name: &str,
        table: Option<&str>,
        at: usize,
    ) {
        let (base, types) = parts(name);
        let to = if code.is(at, &["RENAME", "TO"]) {
            code.ident(at + 2).map(|new| match base.rsplit_once('.') {
                Some((schema, _)) => format!("{schema}.{new}{types}"),
                None => format!("{new}{types}"),
            })
        } else if code.is(at, &["SET", "SCHEMA"]) {
            let last = base.rsplit('.').next().unwrap_or(base);
            code.ident(at + 2).map(|schema| match schema.as_str() {
                "public" => format!("{last}{types}"),
                _ => format!("{schema}.{last}{types}"),
            })
        } else {
            None
        };
        let Some(to) = to else {
            return;
        };
        self.rekey(|key| {
            let (of_name, of_types) = parts(&key.name);
            // With no types a routine is meant by its name alone.
            let is_named = key.name == name || types.is_empty() && of_name == name;
            let is_it = kinds.contains(&key.kind)
                && is_named
                && table.is_none_or(|table| key.table == table);
            let kept = if types.is_empty() { of_types } else { "" };
            is_it.then(|| Key {
                name: format!("{to}{kept}"),
                ..key.clone()
            })
        });
    }

    /// Each clause that `ALTER POLICY` states takes the place of the old one.
    fn alter_policy(&mut self, code: &Code<'_>, table: &str, name: &str, at: usize) {
        let stated = clauses(code, at);
        let key = Key {
            kind: Kind::Policy,
            table: table.to_owned(),
            name: name.to_owned(),
            extra: 0,
        };
        let definition = self.items.entry(key).or_default();
        for new in stated {
            if new.clause != "on" {
                definition.texts.retain(|old| old.clause != new.clause);
            }
            definition.texts.push(new);
        }
    }

    pub(super) fn rename_tables(&mut self, code: &Code<'_>) {
        for pair in code.list(2..code.len()) {
            let Some((from, at)) = code.name(pair.start) else {
                continue;
            };
            if let Some((to, _)) = code.name(code.after(at, &["TO"])) {
                self.rename_table(&from, &to);
            }
        }
    }

    fn rename_table(&mut self, from: &str, to: &str) {
        let to = match from.rsplit_once('.') {
            Some((schema, _)) if !to.contains('.') => format!("{schema}.{to}"),
            _ => to.to_owned(),
        };
        if self.tables.remove(from) {
            self.tables.insert(to.clone());
        }
        let is_mysql = self.is_mysql;
        self.rekey(|key| {
            (key.table == from).then(|| Key {
                table: to.clone(),
                name: if is_mysql && key.kind == Kind::ForeignKey {
                    renamed_key(&key.name, from, &to)
                } else {
                    key.name.clone()
                },
                ..key.clone()
            })
        });
        let moved: Vec<(String, String)> = self
            .gone
            .iter()
            .filter(|(of, _)| of == from)
            .cloned()
            .collect();
        for (of, column) in moved {
            self.gone.remove(&(of, column.clone()));
            self.gone.insert((to.clone(), column));
        }
        for definition in self.items.values_mut() {
            if let Some((target, _)) = &mut definition.target
                && target == from
            {
                target.clone_from(&to);
            }
        }
    }

    /// One step of an `ALTER TABLE`.
    fn step(&mut self, code: &Code<'_>, table: &str, step: Range<usize>, is_new: bool) {
        let first = step.start;
        match code.word(first).as_str() {
            "ADD" => {
                let at = code.after(first + 1, &["COLUMN"]);
                let is_kept = code.is(at, &["IF", "NOT", "EXISTS"]);
                let at = code.after(at, &["IF", "NOT", "EXISTS"]);
                if !is_new && !is_kept {
                    self.add_later(code, table, at);
                }
                if let Some(column) = code.ident(at) {
                    self.gone.remove(&(table.to_owned(), column));
                }
                self.element(code, table, at..step.end, is_kept);
            }
            "DROP" => self.drop_step(code, table, first + 1, is_new),
            "ALTER" => {
                let at = code.after(first + 1, &["COLUMN"]);
                let Some(column) = code.ident(at) else {
                    return;
                };
                if code.is(at + 1, &["DROP", "EXPRESSION"]) {
                    self.forget_generated(table, &column);
                } else if code.is(at + 1, &["SET", "EXPRESSION"]) {
                    self.element(code, table, at..step.end, false);
                }
            }
            // MySQL states the whole column again, also without its expression.
            "MODIFY" | "CHANGE" => {
                let is_change = code.word(first) == "CHANGE";
                let at = code.after(first + 1, &["COLUMN"]);
                if let Some(column) = code.ident(at) {
                    self.forget_generated(table, &column);
                }
                let at = at + usize::from(is_change);
                if let Some(column) = code.ident(at) {
                    self.gone.remove(&(table.to_owned(), column));
                }
                self.element(code, table, at..step.end, false);
            }
            "RENAME" => self.rename_step(code, table, first + 1),
            _ => {}
        }
    }

    /// A view that was made before holds no column that its table gets now.
    fn add_later(&mut self, code: &Code<'_>, table: &str, at: usize) {
        let Some(column) = code.ident(at) else {
            return;
        };
        for definition in self.items.values_mut() {
            if definition.stars.iter().any(|one| one == table) {
                let added = (table.to_owned(), column.clone());
                definition.later.insert(added);
            }
        }
    }

    fn drop_step(&mut self, code: &Code<'_>, table: &str, at: usize, is_new: bool) {
        let constraint = if code.is(at, &["FOREIGN", "KEY"]) {
            Some(at + 2)
        } else {
            (code.word(at) == "CONSTRAINT").then_some(at + 1)
        };
        if let Some(at) = constraint {
            if let Some(name) = code.ident(code.after(at, &["IF", "EXISTS"])) {
                self.items.retain(|key, _| {
                    !(key.kind == Kind::ForeignKey && key.table == table && key.name == name)
                });
            }
            return;
        }
        let at = code.after(at, &["COLUMN"]);
        let Some(column) = code.ident(code.after(at, &["IF", "EXISTS"])) else {
            return;
        };
        self.forget_generated(table, &column);
        if is_new {
            self.gone.insert((table.to_owned(), column.clone()));
        }
        // PostgreSQL drops the indexes of a column with it. In the change that is what is judged.
        self.items.retain(|key, definition| {
            let goes = key.kind == Kind::ForeignKey || key.kind == Kind::Index && !is_new;
            !(goes && key.table == table && definition.own.contains(&column))
        });
    }

    fn forget_generated(&mut self, table: &str, column: &str) {
        self.items.retain(|key, _| {
            !(key.kind == Kind::Generated && key.table == table && key.name == column)
        });
    }

    fn rename_step(&mut self, code: &Code<'_>, table: &str, at: usize) {
        if code.word(at) == "TO" || code.word(at) == "AS" {
            if let Some((to, _)) = code.name(at + 1) {
                self.rename_table(table, &to);
            }
            return;
        }
        let is_constraint = code.word(at) == "CONSTRAINT";
        let at = if is_constraint {
            at + 1
        } else {
            code.after(at, &["COLUMN"])
        };
        let (Some(from), Some(to)) = (code.ident(at), code.ident(at + 2)) else {
            return;
        };
        if is_constraint {
            self.rekey(|key| {
                let is_it = key.kind == Kind::ForeignKey && key.table == table && key.name == from;
                is_it.then(|| Key {
                    name: to.clone(),
                    ..key.clone()
                })
            });
            return;
        }
        self.gone.remove(&(table.to_owned(), to.clone()));
        self.rekey(|key| {
            let is_it = key.kind == Kind::Generated && key.table == table && key.name == from;
            is_it.then(|| Key {
                name: to.clone(),
                ..key.clone()
            })
        });
        for (key, definition) in &mut self.items {
            let renamed = |column: &mut String| {
                if *column == from {
                    column.clone_from(&to);
                }
            };
            if key.table == table {
                definition.own.iter_mut().for_each(renamed);
            }
            if let Some((target, columns)) = &mut definition.target
                && target == table
            {
                columns.iter_mut().for_each(renamed);
            }
        }
    }
}
