//! Each statement that takes a definition away.

use super::create::signature;
use super::read::Code;
use super::{Definitions, Dialect, Key, Kind};
use sqlparser::tokenizer::Token;

impl Definitions {
    pub(super) fn drop(&mut self, code: &Code<'_>) {
        let at = code.after(1, &["MATERIALIZED"]);
        let at = code.after(at, &["FOREIGN"]);
        let at = code.after(at, &["EVENT"]);
        let is_cascade = (0..code.len()).any(|at| code.word(at) == "CASCADE");
        if is_cascade && code.word(at) == "SCHEMA" {
            let at = code.after(at + 1, &["IF", "EXISTS"]);
            for one in code.list(at..code.len()) {
                if let Some((name, _)) = code.name(one.start) {
                    self.drop_schema(&name);
                }
            }
            return;
        }
        // `DROP EVENT name` of MySQL has no second word for the kind.
        let kind = match code.word(at).as_str() {
            "TABLE" => None,
            "FUNCTION" => Some(Kind::Function),
            "PROCEDURE" | "ROUTINE" => Some(Kind::Procedure),
            "VIEW" => Some(Kind::View),
            "TRIGGER" => Some(Kind::Trigger),
            "POLICY" => Some(Kind::Policy),
            "RULE" => Some(Kind::Rule),
            "INDEX" => Some(Kind::Index),
            _ if code.word(1) == "EVENT" => Some(Kind::Event),
            _ => return,
        };
        let is_event = kind == Some(Kind::Event);
        let at = if is_event { at } else { at + 1 };
        let at = code.after(at, &["CONCURRENTLY"]);
        let at = code.after(at, &["IF", "EXISTS"]);
        let on = code.find(at..code.len(), &["ON"]);
        let table = on.and_then(|on| code.name(on + 1)).map(|(table, _)| table);
        for one in code.list(at..on.unwrap_or(code.len())) {
            let Some((name, after)) = code.name(one.start) else {
                continue;
            };
            match kind {
                None => self.drop_table(&name),
                Some(kind) => {
                    self.forget(code, kind, &name, after, table.as_deref());
                    if is_cascade && kind == Kind::Function {
                        self.forget_runners(&name);
                    }
                }
            }
        }
    }

    /// What stands on a table goes with it.
    fn drop_table(&mut self, table: &str) {
        self.tables.remove(table);
        self.gone.retain(|(of, _)| of != table);
        self.items.retain(|key, _| key.table != table);
    }

    /// The triggers that run a function go with it, when no other function has its name.
    fn forget_runners(&mut self, name: &str) {
        let is_left = self
            .items
            .keys()
            .any(|key| key.kind == Kind::Function && key.name.split('(').next() == Some(name));
        if !is_left {
            self.items.retain(|_, definition| definition.runs != name);
        }
    }

    fn drop_schema(&mut self, schema: &str) {
        let prefix = format!("{schema}.");
        let is_in = |name: &str| name.starts_with(&prefix);
        self.tables.retain(|table| !is_in(table));
        self.items.retain(|key, definition| {
            let points_in = definition.target.as_ref().is_some_and(|(to, _)| is_in(to));
            let is_of_it = key.table.is_empty() && is_in(&key.name) || is_in(&key.table);
            !(is_of_it || points_in || is_in(&definition.runs))
        });
    }

    fn forget(
        &mut self,
        code: &Code<'_>,
        kind: Kind,
        name: &str,
        after: usize,
        table: Option<&str>,
    ) {
        let last = name.rsplit('.').next().unwrap_or(name);
        let has_types = code.token(after) == Some(&Token::LParen);
        let written = if has_types && code.dialect == Dialect::Postgres {
            signature(code, name.to_owned(), after)
        } else {
            name.to_owned()
        };
        let is_named = |key: &Key| match key.kind {
            // `DROP ROUTINE` takes either kind, and with no types each one of the name.
            Kind::Function | Kind::Procedure => {
                let of_name = key.name.split('(').next().unwrap_or_default();
                if has_types {
                    key.name == written
                } else {
                    of_name == name
                }
            }
            Kind::Trigger | Kind::Policy | Kind::Rule | Kind::Index => {
                key.name == last && table.is_none_or(|table| key.table == table)
            }
            _ => key.name == name,
        };
        let is_routine = |kind| matches!(kind, Kind::Function | Kind::Procedure);
        self.items.retain(|key, _| {
            let is_kind = key.kind == kind || is_routine(kind) && is_routine(key.kind);
            !(is_kind && is_named(key))
        });
    }
}
