//! The statements that drop a thing or its rows.

use super::super::REMOVES;
use super::super::uses::{Of, Removal};
use super::Dialect;
use super::{File, Read, Tables};
use sqlparser::ast::{
    Delete, DropBehavior, Expr, FromTable, Merge, MergeAction, ObjectName, ObjectType,
    ReferentialAction, SetExpr, Statement, UtilityOption, Value,
};

impl Tables {
    pub(super) fn remove(&mut self, statement: &Statement, file: &mut File<'_>) {
        match statement {
            Statement::Drop {
                object_type,
                names,
                cascade,
                ..
            } => {
                for name in names {
                    self.drop(*object_type, name, *cascade, file);
                }
            }
            Statement::DropDomain(dropped)
                if dropped.drop_behavior == Some(DropBehavior::Cascade) =>
            {
                let what = format!(
                    "the domain {} is dropped with each column of it",
                    self.lasting(&dropped.name)
                );
                file.told.lose(file.line, REMOVES, what);
            }
            Statement::DropExtension(dropped)
                if dropped.cascade_or_restrict == Some(ReferentialAction::Cascade) =>
            {
                let what = "the extension is dropped with each column of its types".into();
                file.told.lose(file.line, REMOVES, what);
            }
            Statement::Truncate(truncate) => {
                for target in &truncate.table_names {
                    let table = self.name(&target.name);
                    if self.may_hold(&table) {
                        let said = format!(
                            "TRUNCATE removes every row of {table}; keep the rows, because no approval lets this pass"
                        );
                        file.told.find(file.line, REMOVES, said);
                    }
                }
            }
            Statement::Delete(delete) => self.delete(delete, file),
            Statement::Merge(merge) => self.merge(merge, file),
            Statement::Explain {
                analyze,
                options,
                statement,
                ..
            } if *analyze || options.iter().flatten().any(runs) => self.apply(statement, file),
            Statement::Query(query) => self.query(query, file),
            Statement::Insert(insert) => {
                if let Some(source) = &insert.source {
                    self.query(source, file);
                }
            }
            _ => {}
        }
    }

    /// A `DELETE` can stand inside a `WITH` of another statement.
    pub(super) fn query(&mut self, query: &sqlparser::ast::Query, file: &mut File<'_>) {
        for table in query.with.iter().flat_map(|with| &with.cte_tables) {
            self.query(&table.query, file);
        }
        self.body(&query.body, file);
    }

    fn body(&mut self, body: &SetExpr, file: &mut File<'_>) {
        match body {
            SetExpr::Delete(statement) | SetExpr::Insert(statement) => self.apply(statement, file),
            SetExpr::Query(query) => self.query(query, file),
            SetExpr::SetOperation { left, right, .. } => {
                self.body(left, file);
                self.body(right, file);
            }
            _ => {}
        }
    }

    /// The tables that a `DELETE` with no `WHERE` empties.
    pub(super) fn emptied(&self, delete: &Delete) -> Vec<String> {
        if delete.selection.is_some() || delete.limit.is_some() {
            return Vec::new();
        }
        let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) = &delete.from;
        let mut tables: Vec<String> = delete.tables.iter().map(|one| self.name(one)).collect();
        if tables.is_empty() {
            tables.extend(from.first().and_then(|one| self.factor(&one.relation)));
        }
        tables
    }

    fn delete(&mut self, delete: &Delete, file: &mut File<'_>) {
        for table in self.emptied(delete) {
            if self.may_hold(&table) {
                let said = format!(
                    "DELETE with no WHERE removes every row of {table}; limit it to the rows that are meant"
                );
                file.told.find(file.line, REMOVES, said);
            }
        }
    }

    fn merge(&mut self, merge: &Merge, file: &mut File<'_>) {
        let deletes = merge
            .clauses
            .iter()
            .any(|clause| matches!(clause.action, MergeAction::Delete { .. }));
        if let Some(table) = self.factor(&merge.table).filter(|_| deletes)
            && self.may_hold(&table)
        {
            let why = format!("not judged, this MERGE can delete rows of {table}");
            file.told.name(file.line, why);
        }
    }

    /// `CREATE OR REPLACE TABLE` drops the table that is there.
    pub(super) fn replace(&mut self, table: &str, file: &mut File<'_>) {
        if !self.may_hold(table) {
            return;
        }
        if self.columns.contains_key(table) {
            let what = format!("the table {table} is replaced, so all its rows are lost");
            file.told.lose(file.line, REMOVES, what);
        } else {
            let why = format!(
                "not judged, CREATE OR REPLACE TABLE removes the rows of {table} when it is there"
            );
            file.told.name(file.line, why);
        }
    }

    fn drop(&mut self, kind: ObjectType, name: &ObjectName, cascade: bool, file: &mut File<'_>) {
        let (key, what) = match kind {
            ObjectType::Table | ObjectType::ForeignTable => {
                let table = self.name(name);
                return self.drop_table(&table, file);
            }
            // MySQL calls a database a schema and drops it with its tables. PostgreSQL drops a
            // schema or a type without CASCADE only when nothing is in it or uses it.
            ObjectType::Schema if cascade || self.dialect == Dialect::MySql => {
                ("schema", "with all that it holds")
            }
            ObjectType::Database => ("database", "with all that it holds"),
            ObjectType::Type if cascade => ("type", "with each column of it"),
            ObjectType::MaterializedView if !self.is_made_again(name, file) => {
                ("materialized view", "with its stored rows")
            }
            _ => return,
        };
        let name = self.lasting(name);
        if self.may_hold(&format!("{key} {name}")) {
            let said = format!("the {key} {name} is dropped, {what}");
            file.told.lose(file.line, REMOVES, said);
        }
    }

    fn is_made_again(&self, name: &ObjectName, file: &File<'_>) -> bool {
        let wanted = self.lasting(name);
        let later = file.pieces.iter().skip(file.at + 1);
        later
            .filter_map(|piece| match &piece.read {
                Read::Statement(statement) => Some(&**statement),
                _ => None,
            })
            .any(|one| {
                matches!(one, Statement::CreateView(view)
                    if view.materialized && self.lasting(&view.name) == wanted)
            })
    }

    fn drop_table(&mut self, table: &str, file: &mut File<'_>) {
        if let Some(temporary) = table.strip_prefix("temp ") {
            self.temp.remove(temporary);
            return;
        }
        if self.may_hold(table) {
            if let Some(rebuild) = self.rebuild_of(table, file) {
                self.check_copy(table, &rebuild, file);
                // The new table holds the old rows, so it counts as old.
                if self.aside.remove(table).is_some() {
                    self.made.remove(&rebuild.new);
                } else {
                    self.rebuilt.insert(table.to_owned());
                }
            } else {
                let what = format!("the table {table} is dropped with all its rows");
                let name = table.rsplit('.').next().unwrap_or(table);
                let removal = Removal {
                    thing: format!("the table {table}"),
                    names: vec![name.to_owned()],
                    label: None,
                    of: Of::Table(table.to_owned()),
                };
                file.told.gone(file.line, what, removal);
            }
        }
        self.made.remove(table);
        self.columns.remove(table);
        self.forget_table(table);
    }
}

/// `EXPLAIN (ANALYZE)` runs its statement.
fn runs(option: &UtilityOption) -> bool {
    let is_analyze = ["analyze", "analyse"]
        .iter()
        .any(|one| option.name.value.eq_ignore_ascii_case(one));
    let is_off = option.arg.as_ref().is_some_and(|arg| match arg {
        Expr::Value(value) => match &value.value {
            Value::Boolean(on) => !on,
            other => other.to_string() == "0",
        },
        other => other.to_string().eq_ignore_ascii_case("off"),
    });
    is_analyze && !is_off
}
