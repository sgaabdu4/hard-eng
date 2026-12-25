//! What each statement of a new migration removes or breaks, given what its earlier statements made.

use super::pieces::{self, Dialect, Piece, Read};
use super::{BREAKS, Told, UNREAD};
use columns::{Column, Key};
use sqlparser::ast::{
    AlterSchemaOperation, ColumnOption, CreateTable, ObjectName, Statement, TableConstraint,
    TableFactor, TableWithJoins,
};
use std::collections::{BTreeMap, BTreeSet};

mod alter;
mod columns;
mod rebuild;
mod removal;

/// A column that the change added.
#[derive(Clone, Copy)]
struct Added {
    /// Without `IF NOT EXISTS`, so no row held a value in it before.
    sure: bool,
    has_default: bool,
}

/// What the statements of one migrations folder leave behind, in the order in which they run.
#[derive(Default)]
pub(super) struct Tables {
    dialect: Dialect,
    /// Made by this change, `true` when it surely did not exist before.
    made: BTreeMap<String, bool>,
    added: BTreeMap<Key, Added>,
    /// The columns of each table whose `CREATE TABLE` was read, in order, without the computed ones.
    columns: BTreeMap<String, Option<Vec<String>>>,
    /// What each column is now, as far as the statements told it.
    shapes: BTreeMap<Key, Column>,
    /// What each column that this change altered was before it.
    before: BTreeMap<Key, Column>,
    /// Columns of unknown shape that this change made nullable.
    loosened: BTreeSet<Key>,
    /// The words of the statements that were not read. A table among them has no known columns.
    unread: BTreeSet<String>,
    rebuilt: BTreeSet<String>,
    /// The temporary tables of the file, which hide a table of the same name without a schema.
    temp: BTreeSet<String>,
    /// The old table of a rebuild under its new name, with the name that it had.
    aside: BTreeMap<String, String>,
}

/// One new file.
struct File<'a> {
    pieces: &'a [Piece],
    at: usize,
    line: u32,
    told: &'a mut Told,
}

impl Tables {
    pub(super) fn new(dialect: Dialect) -> Tables {
        Tables {
            dialect,
            ..Tables::default()
        }
    }

    /// An old migration only tells which tables and columns there are.
    pub(super) fn learn(&mut self, text: &str) {
        self.run(text, &mut Told::default());
        self.made.clear();
        self.added.clear();
        self.rebuilt.clear();
        self.before.clear();
        self.loosened.clear();
    }

    pub(super) fn run(&mut self, text: &str, told: &mut Told) {
        let asked = self.dialect;
        let (pieces, dialect) = pieces::statements(text, asked);
        self.dialect = dialect;
        self.temp.clear();
        self.aside.clear();
        let mut file = File {
            pieces: &pieces,
            at: 0,
            line: 1,
            told,
        };
        for (at, piece) in pieces.iter().enumerate() {
            (file.at, file.line) = (at, piece.line);
            match &piece.read {
                Read::Settled => {}
                Read::Statement(statement) => self.apply(statement, &mut file),
                Read::Unread { why, blocks } => {
                    let words = piece
                        .words
                        .split(|c: char| !c.is_alphanumeric() && c != '_');
                    self.unread.extend(words.map(str::to_owned));
                    file.told.skip(piece.line, why.as_str());
                    if *blocks {
                        let said = "this statement is not read, so what it removes is not known; write it in a plainer form, as a statement of its own";
                        file.told.find(piece.line, UNREAD, said.into());
                    }
                }
            }
        }
        self.dialect = asked;
    }

    /// `true` when the table, or the column of it, is there.
    pub(super) fn holds_now(&self, table: &str, column: Option<&str>) -> bool {
        let listed = self.columns.get(table);
        match column {
            None => listed.is_some(),
            Some(column) => {
                let key = (table.to_owned(), column.to_owned());
                let is_listed = listed
                    .and_then(Option::as_ref)
                    .is_some_and(|columns| columns.contains(&key.1));
                is_listed || self.shapes.contains_key(&key)
            }
        }
    }

    /// The tables and columns that are there, as far as each statement about them was read.
    pub(super) fn names(&self) -> Vec<String> {
        let listed = self.columns.iter().flat_map(|(table, columns)| {
            let columns = columns
                .iter()
                .flatten()
                .map(move |column| (table, Some(column)));
            std::iter::once((table, None)).chain(columns)
        });
        let shaped = self
            .shapes
            .keys()
            .map(|(table, column)| (table, Some(column)));
        listed
            .chain(shaped)
            .filter(|(table, _)| !table.starts_with("temp ") && !self.is_unread(table))
            .map(|(table, column)| match column {
                Some(column) => column.clone(),
                None => table.rsplit('.').next().unwrap_or(table).to_owned(),
            })
            .collect()
    }

    fn ident(&self, ident: &sqlparser::ast::Ident) -> String {
        self.dialect.name(&ident.value, ident.quote_style.is_some())
    }

    fn parts(&self, name: &ObjectName) -> Vec<String> {
        name.0
            .iter()
            .filter_map(|part| part.as_ident())
            .map(|part| self.ident(part))
            .collect()
    }

    /// The name of a thing that lasts, without the schema that each statement has anyway.
    fn lasting(&self, name: &ObjectName) -> String {
        let mut parts = self.parts(name);
        if parts.len() > 1
            && parts
                .first()
                .is_some_and(|it| it == "public" || it == "main")
        {
            parts.remove(0);
        }
        parts.join(".")
    }

    /// The table that a statement means. A temporary one has a key that no other table can have.
    fn name(&self, name: &ObjectName) -> String {
        let parts = self.parts(name);
        let temporary = match parts.as_slice() {
            [table] => Some(table),
            [schema, table] if schema == "pg_temp" || schema == "temp" => Some(table),
            _ => None,
        };
        match temporary.filter(|table| self.temp.contains(*table)) {
            Some(table) => format!("temp {table}"),
            None => self.lasting(name),
        }
    }

    /// `true` when rows or values of `key` can be there from before this change.
    fn may_hold(&self, key: &str) -> bool {
        !(key.starts_with("temp ") || self.made.get(key) == Some(&true))
    }

    /// `true` when this change made the table, so no old code and no old row knows it.
    fn is_new(&self, table: &str) -> bool {
        table.starts_with("temp ") || self.made.contains_key(table)
    }

    /// `true` when a statement that was not read can have changed the table.
    fn is_unread(&self, table: &str) -> bool {
        let last = table.rsplit('.').next().unwrap_or(table).to_lowercase();
        self.unread.contains(&last)
    }

    fn known(&self, table: &str) -> Option<&Vec<String>> {
        if self.is_unread(table) {
            return None;
        }
        self.columns.get(table)?.as_ref()
    }

    fn make(&mut self, kind: &str, name: &ObjectName, if_not_exists: bool) {
        let key = format!("{kind} {}", self.lasting(name));
        self.made.insert(key, !if_not_exists);
    }

    fn apply(&mut self, statement: &Statement, file: &mut File<'_>) {
        match statement {
            Statement::CreateTable(create) => self.create(create, file),
            Statement::CreateView(view) if view.materialized => {
                self.make("materialized view", &view.name, view.if_not_exists);
            }
            Statement::CreateType { name, .. } => self.make("type", name, false),
            Statement::CreateSchema {
                schema_name: sqlparser::ast::SchemaName::Simple(name),
                if_not_exists,
                ..
            } => self.make("schema", name, *if_not_exists),
            Statement::CreateDatabase {
                db_name,
                if_not_exists,
                ..
            } => self.make("database", db_name, *if_not_exists),
            Statement::AlterTable(alter) => self.alter(alter, file),
            Statement::AlterSchema(alter) => {
                let name = self.lasting(&alter.name);
                let is_renamed = alter
                    .operations
                    .iter()
                    .any(|one| matches!(one, AlterSchemaOperation::Rename { .. }));
                if is_renamed && !self.made.contains_key(&format!("schema {name}")) {
                    let what =
                        format!("the schema {name} is renamed, so old code that still runs fails");
                    file.told.lose(file.line, BREAKS, what);
                }
            }
            Statement::RenameTable(renames) => {
                for one in renames {
                    let (from, to) = (self.name(&one.old_name), self.name(&one.new_name));
                    self.rename(&from, to, file);
                }
            }
            other => self.remove(other, file),
        }
    }

    fn table_of(&self, from: &TableWithJoins) -> Option<String> {
        self.factor(&from.relation)
    }

    fn factor(&self, relation: &TableFactor) -> Option<String> {
        match relation {
            TableFactor::Table { name, .. } => Some(self.name(name)),
            _ => None,
        }
    }

    fn create(&mut self, create: &CreateTable, file: &mut File<'_>) {
        if create.temporary {
            let name = self.parts(&create.name).pop().unwrap_or_default();
            self.temp.insert(name);
            return;
        }
        let name = self.lasting(&create.name);
        if let Some(source) = &create.query {
            self.query(source, file);
        }
        // An earlier statement made it, so this one makes nothing.
        if create.if_not_exists && self.columns.contains_key(&name) {
            return;
        }
        if create.or_replace {
            self.replace(&name, file);
        }
        self.made.insert(name.clone(), !create.if_not_exists);
        self.forget_table(&name);
        let is_copied = create.query.is_some()
            || create.like.is_some()
            || create.clone.is_some()
            || create.partition_of.is_some()
            || create.inherits.is_some();
        if is_copied {
            self.columns.insert(name, None);
            return;
        }
        let mut columns = Vec::new();
        for definition in &create.columns {
            let column = self.ident(&definition.name);
            let options = definition.options.iter().map(|one| &one.option);
            let shape = self.shape(&definition.data_type, options);
            if !is_computed(definition.options.iter().map(|one| &one.option)) {
                columns.push(column.clone());
            }
            self.shapes.insert((name.clone(), column), shape);
        }
        for constraint in &create.constraints {
            self.key(&name, constraint);
        }
        self.columns.insert(name, Some(columns));
    }

    /// A column of a primary key holds no `NULL`.
    fn key(&mut self, table: &str, constraint: &TableConstraint) {
        let TableConstraint::PrimaryKey(key) = constraint else {
            return;
        };
        for part in &key.columns {
            if let sqlparser::ast::Expr::Identifier(column) = &part.column.expr {
                let key = (table.to_owned(), self.ident(column));
                self.keep_base(&key);
                if let Some(shape) = self.shapes.get_mut(&key) {
                    shape.is_key = true;
                    shape.is_required = Some(true);
                }
            }
        }
    }
}

fn is_computed<'a>(mut options: impl Iterator<Item = &'a ColumnOption>) -> bool {
    options.any(|one| {
        matches!(
            one,
            ColumnOption::Generated {
                generation_expr: Some(_),
                ..
            }
        )
    })
}

#[cfg(test)]
mod tests;
