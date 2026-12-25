//! What stands in the database after the SQL files of one project ran, in their order.

use super::names::{self, Key, OPEN, invoker, past_conditions, written};
use super::policy::{self, Columns};
use super::{Code, Dialect, Lines, block, pieces};
use sqlparser::tokenizer::Token;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// The file and the line on which a thing got its present form.
pub(super) type Place = (String, u32);

pub(super) struct Table {
    pub(super) place: Place,
    /// Its first name, which tells a renamed table from a new one.
    pub(super) origin: Key,
    pub(super) has_rls: bool,
    /// The name of its primary key.
    pub(super) key: Option<String>,
    /// It takes its key from another table, or holds only what may be lost.
    pub(super) needs_no_key: bool,
    /// The change that took its row level security or its key away.
    pub(super) opened: Option<Place>,
    pub(super) unkeyed: Option<Place>,
}

pub(super) struct View {
    pub(super) place: Place,
    /// The words of the statement, so that the same view in a new file is no new one.
    pub(super) text: String,
    pub(super) has_invoker: bool,
}

/// A call that runs for each row, with the text of its clause.
#[derive(Clone)]
pub(super) struct Slow {
    pub(super) place: Place,
    pub(super) call: String,
    pub(super) text: String,
}

#[derive(Clone)]
pub(super) struct Policy {
    pub(super) place: Place,
    pub(super) using: Vec<Slow>,
    pub(super) check: Vec<Slow>,
}

pub(super) struct State {
    pub(super) dialect: Dialect,
    pub(super) tables: BTreeMap<Key, Table>,
    pub(super) views: BTreeMap<Key, View>,
    pub(super) policies: BTreeMap<Key, BTreeMap<String, Policy>>,
    /// Row level security taken from a table that no file makes.
    pub(super) opened_unknown: BTreeMap<Key, Place>,
    columns: Columns,
    schemas: BTreeSet<String>,
    /// The schemas in which a name with no schema is looked for.
    search: Vec<String>,
    /// The functions that turn row level security on, with their body.
    guards: BTreeMap<String, String>,
    /// The event triggers that run such a function for each new table.
    triggers: BTreeSet<String>,
}

fn is_shown(text: &str, words: &str) -> bool {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.to_lowercase().contains(words)
}

const ENABLES: &str = "enable row level security";
const CATALOGS: [&str; 4] = ["pg_tables", "pg_class", "information_schema", "pg_policies"];

impl State {
    pub(super) fn new(dialect: Dialect) -> State {
        State {
            dialect,
            tables: BTreeMap::new(),
            views: BTreeMap::new(),
            policies: BTreeMap::new(),
            opened_unknown: BTreeMap::new(),
            columns: BTreeMap::new(),
            schemas: BTreeSet::from(["public".to_owned()]),
            search: vec!["public".to_owned()],
            guards: BTreeMap::new(),
            triggers: BTreeSet::new(),
        }
    }

    /// Runs one file, and tells whether it was read to its end.
    pub(super) fn run(&mut self, path: &str, text: &str) -> bool {
        self.search = vec!["public".to_owned()];
        let sources = pieces::sources(text, self.dialect);
        let lines = Lines::of(&sources.text);
        for tokens in &sources.statements {
            let code = Code::new(&sources.text, &lines, tokens, sources.dialect, path, 0);
            self.statement(&code, path);
        }
        !sources.is_cut_off
    }

    pub(super) fn statement(&mut self, code: &Code<'_>, path: &str) {
        match code.word(0).as_str() {
            "SET" => self.set(code),
            "RESET" if code.word(1) == "SEARCH_PATH" => self.search = vec!["public".to_owned()],
            "SELECT" | "PERFORM" | "CALL" => self.call(code, path),
            "CREATE" => self.create(code, path),
            "ALTER" => self.alter(code, path),
            "DROP" => self.drop(code),
            "RENAME" if code.word(1) == "TABLE" => self.rename_tables(code, path),
            "DO" => block::run(self, code, path),
            _ => {}
        }
    }

    fn set(&mut self, code: &Code<'_>) {
        let at = code.after(code.after(1, &["LOCAL"]), &["SESSION"]);
        if code.word(at) == "SEARCH_PATH" {
            let named = code.list(at + 2..code.len());
            self.search = named
                .iter()
                .filter_map(|one| code.ident(one.start))
                .collect();
        }
    }

    /// `set_config('search_path', …)`, or a function of the project that closes tables.
    fn call(&mut self, code: &Code<'_>, path: &str) {
        for at in (0..code.len()).filter(|at| code.token(at + 1) == Some(&Token::LParen)) {
            let name = code.ident(at).unwrap_or_default();
            if name == "set_config" && code.ident(at + 2).as_deref() == Some("search_path") {
                let said = code.ident(at + 4).unwrap_or_default();
                let parts = said
                    .split(',')
                    .map(|one| one.trim().trim_matches('"').to_owned());
                self.search = parts.filter(|one| !one.is_empty()).collect();
            } else if let Some(body) = self.guards.get(&name) {
                let body = body.clone();
                let mut said = block::strings(code);
                said.extend(block::strings_of(&body, self.dialect));
                self.guard(&said, &body, true, &(path.to_owned(), code.line(at)));
            }
        }
    }

    /// Row level security of tables whose names a loop or a call holds as strings.
    pub(super) fn guard(&mut self, said: &[String], body: &str, is_on: bool, place: &Place) {
        let body = body.to_lowercase();
        let is_of_all = CATALOGS.iter().any(|one| body.contains(one));
        let names: BTreeSet<&str> = said.iter().map(String::as_str).collect();
        let is_named = |key: &Key| {
            names.contains(key.1.as_str()) || names.contains(names::shown(key).as_str())
        };
        let any = self.tables.keys().any(&is_named);
        for (key, table) in &mut self.tables {
            let is_meant = is_named(key) || !any && is_of_all && names.contains(key.0.as_str());
            if is_meant && table.has_rls != is_on {
                table.has_rls = is_on;
                table.opened = (!is_on).then(|| place.clone());
            }
        }
    }

    fn current(&self) -> String {
        let found = self.search.iter().find(|one| self.schemas.contains(*one));
        found.cloned().unwrap_or_else(|| "public".into())
    }

    /// The key under which a new thing is made.
    fn new_key(&mut self, schema: Option<String>, name: String) -> Key {
        if self.dialect != Dialect::Postgres {
            return ("public".into(), name);
        }
        let schema = schema.unwrap_or_else(|| self.current());
        // A name with its schema shows that the schema is there, whoever made it.
        self.schemas.insert(schema.clone());
        (schema, name)
    }

    /// The key of a thing that is there, looked for in each schema of the search path.
    fn key_of(&self, schema: Option<String>, name: String) -> Key {
        if self.dialect != Dialect::Postgres {
            return ("public".into(), name);
        }
        if let Some(schema) = schema {
            return (schema, name);
        }
        for schema in &self.search {
            let key = (schema.clone(), name.clone());
            if self.tables.contains_key(&key) || self.views.contains_key(&key) {
                return key;
            }
        }
        (self.current(), name)
    }

    fn named(&self, code: &Code<'_>, at: usize) -> Option<(Key, usize)> {
        let (schema, name, after) = written(code, past_conditions(code, at))?;
        // A star behind the name takes the child tables too.
        let is_star = code.token(after) == Some(&Token::Mul);
        Some((self.key_of(schema, name), after + usize::from(is_star)))
    }

    fn create(&mut self, code: &Code<'_>, path: &str) {
        let mut at = code.after(1, &["OR", "REPLACE"]);
        let is_replaced = at > 1;
        let mut is_temporary = false;
        let mut is_unlogged = false;
        loop {
            match code.word(at).as_str() {
                "TEMP" | "TEMPORARY" => is_temporary = true,
                "UNLOGGED" => is_unlogged = true,
                "GLOBAL" | "LOCAL" | "RECURSIVE" => {}
                _ => break,
            }
            at += 1;
        }
        match code.word(at).as_str() {
            "SCHEMA" => {
                let name = code.ident(past_conditions(code, at + 1));
                self.schemas
                    .extend(name.filter(|name| name != "authorization"));
            }
            "TABLE" if !is_temporary => self.create_table(code, at + 1, is_unlogged, path),
            "VIEW" if !is_temporary => self.create_view(code, at + 1, is_replaced, path),
            "POLICY" => self.create_policy(code, at + 1, path),
            "FUNCTION" | "PROCEDURE" => self.create_function(code, at + 1),
            "EVENT" if code.word(at + 1) == "TRIGGER" => {
                let is_guard = (at..code.len())
                    .filter(|at| code.token(at + 1) == Some(&Token::LParen))
                    .filter_map(|at| code.ident(at))
                    .any(|name| self.guards.contains_key(&name));
                if is_guard {
                    self.triggers.extend(code.ident(at + 2));
                }
            }
            _ => {}
        }
    }

    fn create_function(&mut self, code: &Code<'_>, at: usize) {
        let Some((_, name, _)) = written(code, at) else {
            return;
        };
        let body = block::strings(code).into_iter().max_by_key(String::len);
        match body.filter(|body| is_shown(body, ENABLES)) {
            Some(body) => self.guards.insert(name, body),
            None => self.guards.remove(&name),
        };
    }

    fn create_table(&mut self, code: &Code<'_>, at: usize, is_unlogged: bool, path: &str) {
        let Some((schema, name, after)) = written(code, past_conditions(code, at)) else {
            return;
        };
        if name == OPEN || name.starts_with('#') {
            return;
        }
        let key = self.new_key(schema, name);
        if self.tables.contains_key(&key) {
            return;
        }
        let is_part = code.is(after, &["PARTITION", "OF"]);
        let mut table = Table {
            place: (path.to_owned(), code.line(0)),
            origin: key.clone(),
            has_rls: !self.triggers.is_empty(),
            key: None,
            needs_no_key: is_unlogged || is_part,
            opened: None,
            unkeyed: None,
        };
        let mut columns = Some(BTreeSet::new());
        let open = (after..code.len()).find(|at| code.token(*at) == Some(&Token::LParen));
        let is_list = open == Some(after) || code.word(after) == "OF";
        if let Some(open) = open.filter(|_| is_list) {
            let close = code.close(open);
            for part in code.list(open + 1..close) {
                self.column(code, part, &key, &mut table, &mut columns);
            }
            table.needs_no_key |= (close..code.len()).any(|at| code.word(at) == "INHERITS");
        } else {
            columns = None;
        }
        if let Some(columns) = columns.filter(|columns| !columns.is_empty()) {
            self.columns.insert(key.clone(), columns);
        }
        self.opened_unknown.remove(&key);
        self.tables.insert(key, table);
    }

    /// One part of the list of a table: a column, a constraint or `LIKE`.
    fn column(
        &self,
        code: &Code<'_>,
        part: Range<usize>,
        table: &Key,
        found: &mut Table,
        columns: &mut Option<BTreeSet<String>>,
    ) {
        if code.word(part.start) == "LIKE" {
            let takes = ["ALL", "INDEXES"];
            let is_with_key = takes
                .iter()
                .any(|one| names::has(code, part.clone(), &["INCLUDING", one]));
            found.needs_no_key |= is_with_key;
            *columns = None;
            return;
        }
        found.key = key_name(code, part.clone(), table).or(found.key.take());
        let is_constraint = [
            "CONSTRAINT",
            "PRIMARY",
            "UNIQUE",
            "CHECK",
            "FOREIGN",
            "EXCLUDE",
            "KEY",
            "INDEX",
        ]
        .contains(&code.word(part.start).as_str());
        if let (Some(columns), false) = (columns, is_constraint) {
            columns.extend(code.ident(part.start));
        }
    }

    fn create_view(&mut self, code: &Code<'_>, at: usize, is_replaced: bool, path: &str) {
        let Some((schema, name, mut after)) = written(code, past_conditions(code, at)) else {
            return;
        };
        if name == OPEN || self.dialect != Dialect::Postgres {
            return;
        }
        let key = if is_replaced {
            self.key_of(schema, name)
        } else {
            self.new_key(schema, name)
        };
        if code.token(after) == Some(&Token::LParen) {
            after = code.close(after) + 1;
        }
        let has_invoker = code.word(after) == "WITH" && invoker(code, after + 1) == Some(true);
        let view = View {
            place: (path.to_owned(), code.line(0)),
            text: flat(code, 0..code.len()),
            has_invoker,
        };
        self.views.insert(key, view);
    }

    /// The table of a policy, and the place after its name.
    fn policy_table(&self, code: &Code<'_>, at: usize) -> Option<(String, Key, usize)> {
        let at = code.after(at, &["IF", "EXISTS"]);
        let name = code.ident(at)?;
        if code.word(at + 1) != "ON" {
            return None;
        }
        let (schema, table, after) = written(code, at + 2)?;
        Some((name, self.key_of(schema, table), after))
    }

    fn slow(
        &self,
        code: &Code<'_>,
        from: usize,
        table: &Key,
        path: &str,
    ) -> [Option<Vec<Slow>>; 2] {
        let clauses = [
            policy::clause(code, from, &["USING"]),
            policy::clause(code, from, &["WITH", "CHECK"]),
        ];
        let all: Vec<Range<usize>> = clauses.iter().flatten().cloned().collect();
        let own = self.columns.get(table);
        clauses.map(|clause| {
            let clause = clause?;
            let found = policy::slow(code, clause.clone(), &all, own, &self.columns);
            let text = if found.is_empty() {
                String::new()
            } else {
                flat(code, clause)
            };
            let slow = found.into_iter().map(|(line, call)| Slow {
                place: (path.to_owned(), line),
                call,
                text: text.clone(),
            });
            Some(slow.collect())
        })
    }

    fn create_policy(&mut self, code: &Code<'_>, at: usize, path: &str) {
        let Some((name, table, after)) = self.policy_table(code, at) else {
            return;
        };
        let [using, check] = self.slow(code, after, &table, path);
        let policy = Policy {
            place: (path.to_owned(), code.line(0)),
            using: using.unwrap_or_default(),
            check: check.unwrap_or_default(),
        };
        self.policies.entry(table).or_default().insert(name, policy);
    }

    fn alter(&mut self, code: &Code<'_>, path: &str) {
        let is_view = code.word(1) == "VIEW";
        match code.word(1).as_str() {
            "TABLE" | "VIEW" => {
                let Some((key, after)) = self.named(code, 2) else {
                    return;
                };
                if self.views.contains_key(&key) || is_view {
                    self.alter_view(code, key, after, path);
                } else {
                    self.alter_table(code, key, after, path);
                }
            }
            "POLICY" => self.alter_policy(code, path),
            "SCHEMA" => {
                if let (Some(from), Some(to), true) =
                    (code.ident(2), code.ident(5), code.is(3, &["RENAME", "TO"]))
                {
                    self.rename_schema(&from, &to, &(path.to_owned(), code.line(0)));
                }
            }
            "EVENT" if code.word(4) == "DISABLE" => {
                if let Some(name) = code.ident(3) {
                    self.triggers.remove(&name);
                }
            }
            _ => {}
        }
    }

    fn alter_policy(&mut self, code: &Code<'_>, path: &str) {
        let Some((name, table, after)) = self.policy_table(code, 2) else {
            return;
        };
        let [using, check] = self.slow(code, after, &table, path);
        let policies = self.policies.entry(table).or_default();
        let old = policies.remove(&name);
        let mut policy = old.unwrap_or_else(|| Policy {
            place: (path.to_owned(), code.line(0)),
            using: Vec::new(),
            check: Vec::new(),
        });
        policy.using = using.unwrap_or(policy.using);
        policy.check = check.unwrap_or(policy.check);
        let renamed = code.is(after, &["RENAME", "TO"]);
        let name = renamed
            .then(|| code.ident(after + 2))
            .flatten()
            .unwrap_or(name);
        policies.insert(name, policy);
    }

    fn alter_view(&mut self, code: &Code<'_>, key: Key, at: usize, path: &str) {
        let place = (path.to_owned(), code.line(0));
        match code.word(at).as_str() {
            "RENAME" if code.word(at + 1) == "TO" => {
                if let Some(name) = code.ident(at + 2) {
                    self.move_view(&key, (key.0.clone(), name), None);
                }
            }
            "SET" if code.word(at + 1) == "SCHEMA" => {
                if let Some(schema) = code.ident(at + 2) {
                    self.schemas.insert(schema.clone());
                    self.move_view(&key, (schema, key.1.clone()), Some(&place));
                }
            }
            "SET" | "RESET" => {
                let is_set = code.word(at) == "SET";
                if let (Some(said), Some(view)) = (invoker(code, at + 1), self.views.get_mut(&key))
                {
                    let has_invoker = is_set && said;
                    if view.has_invoker && !has_invoker {
                        view.place = place;
                    }
                    view.has_invoker = has_invoker;
                }
            }
            _ => {}
        }
    }

    fn move_view(&mut self, from: &Key, to: Key, place: Option<&Place>) {
        if let Some(mut view) = self.views.remove(from) {
            if let Some(place) = place {
                view.place = place.clone();
            }
            self.views.insert(to, view);
        }
    }

    fn move_table(&mut self, from: &Key, to: &Key, place: Option<&Place>) {
        if let Some(mut table) = self.tables.remove(from) {
            if let Some(place) = place {
                table.opened = Some(place.clone());
            }
            self.tables.insert(to.clone(), table);
        }
        if let Some(columns) = self.columns.remove(from) {
            self.columns.insert(to.clone(), columns);
        }
        if let Some(policies) = self.policies.remove(from) {
            self.policies.insert(to.clone(), policies);
        }
        if let Some(place) = self.opened_unknown.remove(from) {
            self.opened_unknown.insert(to.clone(), place);
        }
    }

    fn rename_schema(&mut self, from: &str, to: &str, place: &Place) {
        self.schemas.remove(from);
        self.schemas.insert(to.to_owned());
        for key in self.keys_in(from) {
            let next = (to.to_owned(), key.1.clone());
            self.move_table(&key, &next, Some(place));
            self.move_view(&key, next, Some(place));
        }
    }

    /// Each table, view and policy of a schema.
    fn keys_in(&self, schema: &str) -> BTreeSet<Key> {
        let tables = self.tables.keys().chain(self.policies.keys());
        let keys = tables
            .chain(self.views.keys())
            .chain(self.opened_unknown.keys());
        keys.filter(|key| key.0 == schema).cloned().collect()
    }

    fn rename_tables(&mut self, code: &Code<'_>, path: &str) {
        let place = (path.to_owned(), code.line(0));
        for part in code.list(2..code.len()) {
            if let Some((from, after)) = self.named(code, part.start)
                && code.word(after) == "TO"
                && let Some((schema, name, _)) = written(code, after + 1)
            {
                let to = self.new_key(schema, name);
                self.move_table(&from, &to, Some(&place));
            }
        }
    }

    fn row_security(&mut self, key: &Key, is_on: bool, place: Place) {
        if let Some(table) = self.tables.get_mut(key) {
            table.opened = (!is_on).then_some(place);
            table.has_rls = is_on;
        } else if is_on {
            self.opened_unknown.remove(key);
        } else {
            self.opened_unknown.insert(key.clone(), place);
        }
    }

    fn alter_table(&mut self, code: &Code<'_>, mut key: Key, at: usize, path: &str) {
        for part in code.list(at..code.len()) {
            let at = part.start;
            let place = (path.to_owned(), code.line(at));
            let second = code.word(at + 1);
            match code.word(at).as_str() {
                "ENABLE" if second == "ROW" => self.row_security(&key, true, place),
                "DISABLE" if second == "ROW" => self.row_security(&key, false, place),
                "RENAME" => key = self.rename(code, key, at + 1),
                "SET" if second == "SCHEMA" => {
                    if let Some(schema) = code.ident(at + 2) {
                        self.schemas.insert(schema.clone());
                        let next = (schema, key.1.clone());
                        self.move_table(&key, &next, Some(&place));
                        key = next;
                    }
                }
                "ATTACH" if second == "PARTITION" => {
                    if let Some((child, _)) = self.named(code, at + 2)
                        && let Some(child) = self.tables.get_mut(&child)
                    {
                        child.needs_no_key = true;
                    }
                }
                "ADD" => self.add(code, part, &key),
                "DROP" => self.drop_part(code, &key, at + 1, place),
                _ => {}
            }
        }
    }

    fn rename(&mut self, code: &Code<'_>, key: Key, at: usize) -> Key {
        let is_mysql_as = self.dialect == Dialect::MySql && code.word(at) == "AS";
        if code.word(at) == "TO" || is_mysql_as {
            let Some(name) = written(code, at + 1).map(|(_, name, _)| name) else {
                return key;
            };
            let next = (key.0.clone(), name);
            self.move_table(&key, &next, None);
            return next;
        }
        let is_constraint = code.word(at) == "CONSTRAINT";
        let at = code.after(code.after(at, &["CONSTRAINT"]), &["COLUMN"]);
        let (Some(from), true, Some(to)) = (
            code.ident(at),
            code.word(at + 1) == "TO",
            code.ident(at + 2),
        ) else {
            return key;
        };
        if is_constraint {
            if let Some(table) = self.tables.get_mut(&key)
                && table.key.as_ref() == Some(&from)
            {
                table.key = Some(to);
            }
        } else if let Some(columns) = self.columns.get_mut(&key)
            && columns.remove(&from)
        {
            columns.insert(to);
        }
        key
    }

    fn add(&mut self, code: &Code<'_>, part: Range<usize>, key: &Key) {
        let from = code.after(part.start + 1, &["COLUMN"]);
        let from = code.after(from, &["IF", "NOT", "EXISTS"]);
        let named = key_name(code, from..part.end, key);
        if let Some(table) = self.tables.get_mut(key)
            && named.is_some()
        {
            table.key = named;
            table.unkeyed = None;
        }
        let is_constraint = [
            "CONSTRAINT",
            "PRIMARY",
            "UNIQUE",
            "CHECK",
            "FOREIGN",
            "EXCLUDE",
        ]
        .contains(&code.word(from).as_str());
        if let Some(columns) = self.columns.get_mut(key).filter(|_| !is_constraint) {
            columns.extend(code.ident(from));
        }
    }

    fn drop_part(&mut self, code: &Code<'_>, key: &Key, at: usize, place: Place) {
        let is_constraint = code.word(at) == "CONSTRAINT";
        let is_mysql = code.is(at, &["PRIMARY", "KEY"]);
        let at = code.after(code.after(at, &["CONSTRAINT"]), &["COLUMN"]);
        let name = code.ident(code.after(at, &["IF", "EXISTS"]));
        if is_constraint || is_mysql {
            if let Some(table) = self.tables.get_mut(key)
                && table.key.is_some()
                && (is_mysql || table.key == name)
            {
                table.key = None;
                table.unkeyed = Some(place);
            }
        } else if let (Some(columns), Some(name)) = (self.columns.get_mut(key), name) {
            columns.remove(&name);
        }
    }

    fn drop(&mut self, code: &Code<'_>) {
        match code.word(1).as_str() {
            kind @ ("TABLE" | "VIEW") => {
                let from = past_conditions(code, 2);
                for part in code.list(from..code.len()) {
                    let Some((key, _)) = self.named(code, part.start) else {
                        continue;
                    };
                    if kind == "TABLE" {
                        self.forget(&key);
                    } else {
                        self.views.remove(&key);
                    }
                }
            }
            "SCHEMA" => {
                let from = past_conditions(code, 2);
                for part in code.list(from..code.len()) {
                    let Some(schema) = code.ident(part.start) else {
                        continue;
                    };
                    for key in self.keys_in(&schema) {
                        self.forget(&key);
                        self.views.remove(&key);
                    }
                    self.schemas.remove(&schema);
                }
            }
            "POLICY" => {
                if let Some((name, table, _)) = self.policy_table(code, 2)
                    && let Some(policies) = self.policies.get_mut(&table)
                {
                    policies.remove(&name);
                }
            }
            "EVENT" => {
                if let Some(name) = code.ident(past_conditions(code, 3)) {
                    self.triggers.remove(&name);
                }
            }
            _ => {}
        }
    }

    fn forget(&mut self, key: &Key) {
        self.tables.remove(key);
        self.columns.remove(key);
        self.policies.remove(key);
        self.opened_unknown.remove(key);
    }
}

/// The name of the primary key that `part` makes.
fn key_name(code: &Code<'_>, part: Range<usize>, table: &Key) -> Option<String> {
    let at = code.find(part.clone(), &["PRIMARY", "KEY"])?;
    let index = code.find(at..part.end, &["USING", "INDEX"]);
    let index = index.and_then(|at| code.ident(at + 2));
    let before = at.checked_sub(2).filter(|at| *at >= part.start);
    let named = before
        .filter(|at| code.word(*at) == "CONSTRAINT")
        .and_then(|at| code.ident(at + 1));
    Some(
        named
            .or(index)
            .unwrap_or_else(|| format!("{}_pkey", table.1)),
    )
}

/// The words of `range` with one blank between two, so that a new line changes nothing.
fn flat(code: &Code<'_>, range: Range<usize>) -> String {
    let tokens = range.filter_map(|at| code.token(at));
    let words: Vec<String> = tokens.map(ToString::to_string).collect();
    words.join(" ").to_lowercase()
}
