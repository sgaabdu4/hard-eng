//! Each step of an `ALTER TABLE`, and each rename of a table.

use super::super::uses::{Of, Removal};
use super::super::{BREAKS, REMOVES, TYPE};
use super::columns::{Column, Key};
use super::{Added, File, Tables, is_computed};
use sqlparser::ast::{
    AlterColumnOperation, AlterTable, AlterTableOperation, ColumnDef, DataType, Expr,
};

impl Tables {
    /// Gives the key of the table after the rename.
    pub(super) fn rename(&mut self, from: &str, to: String, file: &mut File<'_>) -> String {
        if let Some(temporary) = from.strip_prefix("temp ") {
            self.temp.remove(temporary);
            let new = to.strip_prefix("temp ").unwrap_or(&to).to_owned();
            let key = format!("temp {new}");
            self.temp.insert(new);
            return key;
        }
        let made = self.made.remove(from);
        // A table that this change made takes a free name, also one that it freed by a drop.
        let is_aside = made.is_none() && self.is_set_aside(from, &to, file);
        if made.is_none() && !is_aside {
            let what =
                format!("the table {from} is renamed to {to}, so old code that still runs fails");
            file.told.lose(file.line, BREAKS, what);
        }
        if is_aside {
            self.aside.insert(to.clone(), from.to_owned());
        }
        // After a rebuild the new table holds the old rows, so it counts as old.
        if !self.rebuilt.remove(&to)
            && let Some(sure) = made
        {
            self.made.insert(to.clone(), sure);
        }
        if let Some(columns) = self.columns.remove(from) {
            self.columns.insert(to.clone(), columns);
        }
        self.move_table(from, &to);
        to
    }

    pub(super) fn alter(&mut self, alter: &AlterTable, file: &mut File<'_>) {
        let mut table = self.name(&alter.name);
        for operation in &alter.operations {
            match operation {
                AlterTableOperation::RenameTable { table_name } => {
                    let to = self.target(&table, table_name);
                    table = self.rename(&table, to, file);
                }
                other => self.alter_columns(&table, other, file),
            }
        }
    }

    fn alter_columns(&mut self, table: &str, operation: &AlterTableOperation, file: &mut File<'_>) {
        match operation {
            AlterTableOperation::AddColumn {
                column_def,
                if_not_exists,
                ..
            } => self.add(table, column_def, *if_not_exists, file),
            AlterTableOperation::AddConstraint { constraint, .. } => self.key(table, constraint),
            AlterTableOperation::DropColumn { column_names, .. } => {
                for column in column_names {
                    let key = (table.to_owned(), self.ident(column));
                    let is_added = self.forget_column(&key).is_some_and(|added| added.sure);
                    if self.may_hold(table) && !is_added {
                        let what = format!("the column {table}.{} is dropped with its data", key.1);
                        let removal = Removal {
                            thing: format!("the column {table}.{}", key.1),
                            names: vec![key.1.clone()],
                            label: None,
                            of: Of::Column(table.to_owned()),
                        };
                        file.told.gone(file.line, what, removal);
                    }
                    if let Some(Some(columns)) = self.columns.get_mut(table) {
                        columns.retain(|one| *one != key.1);
                    }
                }
            }
            AlterTableOperation::RenameColumn {
                old_column_name,
                new_column_name,
            } => {
                let (from, to) = (self.ident(old_column_name), self.ident(new_column_name));
                self.rename_column(table, from, &to, file);
            }
            AlterTableOperation::AlterColumn { column_name, op } => {
                let key = (table.to_owned(), self.ident(column_name));
                self.alter_column(&key, op, file);
            }
            AlterTableOperation::ChangeColumn {
                old_name,
                new_name,
                data_type,
                options,
                ..
            } => {
                let (from, to) = (self.ident(old_name), self.ident(new_name));
                let new = self.shape(data_type, options.iter());
                self.redefine(&(table.to_owned(), from.clone()), new, file);
                if from != to {
                    self.rename_column(table, from, &to, file);
                }
            }
            AlterTableOperation::ModifyColumn {
                col_name,
                data_type,
                options,
                ..
            } => {
                let new = self.shape(data_type, options.iter());
                self.redefine(&(table.to_owned(), self.ident(col_name)), new, file);
            }
            AlterTableOperation::DropPartitions { .. } if self.may_hold(table) => {
                let what = format!("a partition of {table} is dropped with its rows");
                file.told.lose(file.line, REMOVES, what);
            }
            _ => {}
        }
    }

    fn add(&mut self, table: &str, column: &ColumnDef, if_not_exists: bool, file: &mut File<'_>) {
        let name = self.ident(&column.name);
        let held = self.columns.get(table).and_then(Option::as_ref);
        // The column is there, so this step does nothing.
        if if_not_exists && held.is_some_and(|held| held.contains(&name)) {
            return;
        }
        let options = column.options.iter().map(|one| &one.option);
        let shape = self.shape(&column.data_type, options.clone());
        let has_default = shape.has_default;
        if shape.is_required == Some(true) && !has_default && !self.is_new(table) {
            let said = format!(
                "the new column {table}.{name} is NOT NULL with no default, so inserts of old code fail; give it a default or leave it nullable until the code writes it"
            );
            file.told.find(file.line, BREAKS, said);
        }
        if let Some(Some(columns)) = self.columns.get_mut(table)
            && !is_computed(options)
        {
            columns.push(name.clone());
        }
        let key = (table.to_owned(), name);
        self.forget_column(&key);
        self.shapes.insert(key.clone(), shape);
        let added = Added {
            sure: !if_not_exists,
            has_default,
        };
        self.added.insert(key, added);
    }

    fn rename_column(&mut self, table: &str, from: String, to: &str, file: &mut File<'_>) {
        let key = (table.to_owned(), from);
        if !self.added.contains_key(&key) && !self.is_new(table) {
            let what = format!(
                "the column {table}.{} is renamed to {to}, so old code that still runs fails",
                key.1
            );
            file.told.lose(file.line, BREAKS, what);
        }
        self.move_column(&key, to);
        if let Some(Some(columns)) = self.columns.get_mut(table) {
            for column in columns.iter_mut().filter(|column| **column == key.1) {
                to.clone_into(column);
            }
        }
    }

    /// `true` when no old row and no old code knows the column as it is.
    fn is_fresh(&self, key: &Key) -> bool {
        self.is_new(&key.0) || self.added.contains_key(key)
    }

    fn type_change(key: &Key, file: &mut File<'_>) {
        let what = format!(
            "the type of {}.{} changes, so stored values can be lost or refused",
            key.0, key.1
        );
        file.told.lose(file.line, TYPE, what);
    }

    fn retype(
        &mut self,
        key: &Key,
        data_type: &DataType,
        using: Option<&Expr>,
        file: &mut File<'_>,
    ) {
        let new = self.of_type(data_type);
        let is_kept = self.is_fresh(key)
            || self.base(key).is_some_and(|old| {
                self.holds(&old.kind, &new.kind)
                    && using.is_none_or(|using| self.is_cast_of(using, &key.1, &new))
            });
        if !is_kept {
            Self::type_change(key, file);
        }
        self.keep_base(key);
        match self.shapes.get_mut(key) {
            Some(column) => column.kind = new.kind,
            None => {
                self.shapes.insert(key.clone(), new);
            }
        }
    }

    /// `true` for the column itself, also with casts to its new type.
    fn is_cast_of(&self, using: &Expr, column: &str, new: &Column) -> bool {
        match using {
            Expr::Identifier(name) => self.ident(name) == column,
            Expr::Nested(inner) => self.is_cast_of(inner, column, new),
            Expr::Cast {
                expr, data_type, ..
            } => self.of_type(data_type).kind == new.kind && self.is_cast_of(expr, column, new),
            _ => false,
        }
    }

    /// `MODIFY` and `CHANGE` of `MySQL` state the whole column again.
    fn redefine(&mut self, key: &Key, mut new: Column, file: &mut File<'_>) {
        let old = self.base(key).cloned();
        if let Some(old) = &old {
            new.is_key |= old.is_key;
            if old.is_key {
                new.is_required = Some(true);
            }
        }
        if !self.is_fresh(key) {
            self.judge_redefined(key, old.as_ref(), &new, file);
        }
        self.keep_base(key);
        self.shapes.insert(key.clone(), new);
    }

    fn judge_redefined(&self, key: &Key, old: Option<&Column>, new: &Column, file: &mut File<'_>) {
        let kept = old.filter(|old| {
            let is_same_set = new.charset.is_none()
                || new.charset == old.charset
                || new.charset.as_deref() == Some("utf8mb4");
            self.holds(&old.kind, &new.kind) && old.is_computed == new.is_computed && is_same_set
        });
        let Some(old) = kept else {
            Self::type_change(key, file);
            return;
        };
        if new.is_required != Some(true) {
            return;
        }
        let (table, column) = key;
        if old.is_required != Some(true) {
            let said = format!(
                "the column {table}.{column} becomes NOT NULL, so old code that leaves it out fails; keep it nullable, because this check passes no such step yet"
            );
            file.told.find(file.line, BREAKS, said);
        } else if old.has_default && !new.has_default {
            let said = format!(
                "the column {table}.{column} loses its default, so inserts of old code that leave it out fail; state the default again"
            );
            file.told.find(file.line, BREAKS, said);
        }
    }

    fn alter_column(&mut self, key: &Key, operation: &AlterColumnOperation, file: &mut File<'_>) {
        let (table, column) = key;
        match operation {
            AlterColumnOperation::SetDataType {
                data_type, using, ..
            } => self.retype(key, data_type, using.as_ref(), file),
            AlterColumnOperation::SetNotNull => {
                let is_filled = self.added.get(key).is_some_and(|added| added.has_default);
                let was = self.base(key).and_then(|column| column.is_required);
                let is_put_back = was == Some(true) || was.is_none() && self.loosened.contains(key);
                if !self.is_new(table) && !is_filled && !is_put_back {
                    let said = format!(
                        "the column {table}.{column} becomes NOT NULL, so old code that leaves it out fails; keep it nullable, because this check passes no such step yet"
                    );
                    file.told.find(file.line, BREAKS, said);
                }
                self.require(key, true);
            }
            AlterColumnOperation::DropNotNull => {
                if self
                    .base(key)
                    .and_then(|column| column.is_required)
                    .is_none()
                {
                    self.loosened.insert(key.clone());
                }
                self.require(key, false);
            }
            AlterColumnOperation::SetDefault { .. } | AlterColumnOperation::DropDefault => {
                let has_default = matches!(operation, AlterColumnOperation::SetDefault { .. });
                if let Some(added) = self.added.get_mut(key) {
                    added.has_default = has_default;
                }
                self.keep_base(key);
                if let Some(column) = self.shapes.get_mut(key) {
                    column.has_default = has_default;
                }
            }
            _ => {}
        }
    }

    fn require(&mut self, key: &Key, is_required: bool) {
        self.keep_base(key);
        if let Some(column) = self.shapes.get_mut(key) {
            column.is_required = Some(is_required);
        }
    }
}
