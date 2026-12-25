//! Tables and views that strangers can read or change, access rules that run once for each row, and
//! tables with no primary key.
//!
//! The SQL files of a project run in their order, once as they were at the base and once as they are
//! now. Only what the change brings is a finding.

use super::definitions::read::{Code, Lines};
use super::folders::{is_in, is_rollback, is_schema, is_sql, natural};
use super::pieces::{self, Dialect};
use super::{Judged, UNREAD, dumps, files, foreign, texts_at};
use crate::git::{self, Change};
use crate::work::CheckError;
use names::{Key, shown};
pub(crate) use project::is_supabase_config;
use sqlparser::tokenizer::{Token, Tokenizer};
use state::{Place, State};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod block;
mod names;
mod policy;
mod project;
mod state;

const OPEN_TABLE: &str = "database-open-table";
const OPEN_VIEW: &str = "database-open-view";
const IDLE_POLICY: &str = "database-idle-policy";
const SLOW_POLICY: &str = "database-slow-policy";
const NO_KEY: &str = "database-no-key";

struct Finding {
    /// What makes it the same finding at the base.
    id: (&'static str, String),
    place: Place,
    said: String,
}

/// Everything that is wrong in the database. `exposed` is `None` when it is not one of Supabase.
fn findings(state: &State, exposed: Option<&BTreeSet<String>>) -> Vec<Finding> {
    let mut found = Vec::new();
    let is_exposed = |key: &Key| exposed.is_some_and(|all| all.contains(&key.0));
    let mut find = |rule, id: String, place: &Place, said: String| {
        found.push(Finding {
            id: (rule, id),
            place: place.clone(),
            said,
        });
    };
    let turn_on = |name: &str| {
        format!(
            "add `alter table {name} enable row level security;` and a policy for each access that is meant"
        )
    };
    for (key, table) in &state.tables {
        let name = shown(key);
        if is_exposed(key) && !table.has_rls {
            let place = table.opened.as_ref().unwrap_or(&table.place);
            let said = format!(
                "the table {name} has no row level security, so everybody with the public key of the app can read and change it; {}",
                turn_on(&name)
            );
            find(OPEN_TABLE, shown(&table.origin), place, said);
        }
        if state.dialect != Dialect::Sqlite && table.key.is_none() && !table.needs_no_key {
            let place = table.unkeyed.as_ref().unwrap_or(&table.place);
            let said = format!(
                "the table {name} has no primary key, so no row of it can be named, changed or copied safely; give it one, for example `id bigint generated always as identity primary key`"
            );
            find(NO_KEY, shown(&table.origin), place, said);
        }
    }
    for (key, place) in &state.opened_unknown {
        if is_exposed(key) {
            let name = shown(key);
            let said = format!(
                "row level security of {name} is turned off, so everybody with the public key of the app can read and change it; {}",
                turn_on(&name)
            );
            find(OPEN_TABLE, name, place, said);
        }
    }
    for (key, view) in &state.views {
        if exposed.is_some() && !view.has_invoker {
            let name = shown(key);
            let said = format!(
                "the view {name} reads with the rights of its owner, so it passes by the row level security of its tables; write `create view {name} with (security_invoker = true) as …` or add `alter view {name} set (security_invoker = true);`"
            );
            find(OPEN_VIEW, view.text.clone(), &view.place, said);
        }
    }
    for (key, policies) in &state.policies {
        let table = state.tables.get(key);
        let origin = table.map_or_else(|| shown(key), |table| shown(&table.origin));
        let is_off = table.map_or_else(
            || state.opened_unknown.contains_key(key),
            |table| !table.has_rls,
        );
        let name = shown(key);
        for (title, policy) in policies {
            // The open table itself is the finding when strangers can reach it.
            if is_off && !is_exposed(key) {
                let said = format!(
                    "the policy {title} on {name} does nothing, because row level security of the table is off; add `alter table {name} enable row level security;`"
                );
                find(
                    IDLE_POLICY,
                    format!("{origin} {title}"),
                    &policy.place,
                    said,
                );
            }
            for slow in policy.using.iter().chain(&policy.check) {
                let call = &slow.call;
                let said = format!(
                    "the policy {title} on {name} runs {call} again for each row, which gets slow with the table; write `(select {call})`, in a select that uses no column of the row"
                );
                let id = format!("{origin} {title} {call} {}", slow.text);
                find(SLOW_POLICY, id, &slow.place, said);
            }
        }
    }
    found
}

/// The texts of the files at one time, the base or now.
type Texts = BTreeMap<String, String>;

/// The files that a tool runs in their order come first, and what stands beside them after.
fn order(paths: &mut [&str], scope: &str) {
    let migrations = files::joined(scope, "migrations");
    paths.sort_by(|a, b| {
        let is_beside = |path: &str| !is_in(path, &migrations);
        is_beside(a).cmp(&is_beside(b)).then_with(|| natural(a, b))
    });
}

/// What the files of one scope leave wrong, and the files that were not read to their end.
fn replay(
    scope: &str,
    texts: &Texts,
    dialect: Dialect,
    exposed: Option<&BTreeSet<String>>,
) -> (Vec<Finding>, Vec<String>) {
    let mut paths: Vec<&str> = texts.keys().map(String::as_str).collect();
    order(&mut paths, scope);
    let migrations = files::joined(scope, "migrations");
    let mut state = State::new(dialect);
    let mut unread = Vec::new();
    let mut found = Vec::new();
    let mut is_before = false;
    for path in paths {
        // A database gets its migrations alone, so a file beside them repairs none of them.
        if is_before && !is_in(path, &migrations) {
            found = findings(&state, exposed);
        }
        is_before = is_in(path, &migrations);
        if let Some(text) = texts.get(path)
            && !state.run(path, text)
        {
            unread.push(path.to_owned());
        }
    }
    let ids: BTreeSet<(&str, String)> = found.iter().map(|one| one.id.clone()).collect();
    let after = findings(&state, exposed);
    found.extend(after.into_iter().filter(|one| !ids.contains(&one.id)));
    (found, unread)
}

/// The project at the base and now.
struct Sides<'a> {
    root: &'a Path,
    ids: &'a BTreeMap<String, String>,
    changed: BTreeSet<&'a str>,
}

impl Sides<'_> {
    fn paths(&self, is_wanted: impl Fn(&str) -> bool) -> BTreeSet<&str> {
        let all = self.ids.keys().map(String::as_str);
        all.chain(self.changed.iter().copied())
            .filter(|path| is_wanted(path))
            .collect()
    }

    /// The texts of `paths` at the base and now. A file that did not change is read once.
    fn texts(&self, paths: &BTreeSet<&str>) -> Result<[Texts; 2], CheckError> {
        let wanted = paths.iter().map(|path| (*path).to_owned());
        let mut before = Texts::new();
        let mut now = Texts::new();
        for (path, text) in texts_at(self.root, self.ids, wanted)? {
            let Some(text) = text else { continue };
            if !self.changed.contains(path.as_str()) {
                now.insert(path.clone(), text.clone());
            }
            before.insert(path, text);
        }
        for path in paths.iter().filter(|path| self.changed.contains(*path)) {
            let bytes = git::read_project_file(self.root, path);
            if let Some(text) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) {
                now.insert((*path).to_owned(), text);
            }
        }
        Ok([before, now])
    }

    /// The database of the files of one scope, or `None` for one whose SQL is not read.
    fn dialect(&self, scope: &str, now: &Texts) -> Result<Option<Dialect>, CheckError> {
        let paths: Vec<&str> = now.keys().map(String::as_str).collect();
        let changed: Vec<&str> = paths
            .iter()
            .copied()
            .filter(|path| self.changed.contains(path))
            .collect();
        let d1 = files::d1_folders(self.root)?;
        let said = files::dialect(self.root, scope, &changed, &d1, self.ids)?;
        if said != Some(Dialect::Postgres) {
            return Ok(said);
        }
        let mut is_light = None;
        for text in now.values() {
            let grammar = sqlparser::dialect::PostgreSqlDialect {};
            let mut tokens = Vec::new();
            // The words in front of an error are enough to tell.
            let _ = Tokenizer::new(&grammar, text).tokenize_with_location_into_buf(&mut tokens);
            let words = tokens.iter().filter_map(|one| match &one.token {
                Token::Word(word) if word.quote_style.is_none() || word.value == "pg_catalog" => {
                    Some(word.value.as_str())
                }
                _ => None,
            });
            match project::is_sqlite_by_words(words) {
                Some(false) => return Ok(said),
                other => is_light = is_light.or(other),
            }
        }
        for path in project::settings_of(scope) {
            let text = git::read_project_file(self.root, &path);
            let text = text.and_then(|bytes| String::from_utf8(bytes).ok());
            if let Some(told) = text.and_then(|text| project::is_sqlite(&path, &text, scope)) {
                return Ok(if told { Some(Dialect::Sqlite) } else { said });
            }
        }
        let is_named = paths
            .iter()
            .any(|path| path.to_lowercase().contains("sqlite"));
        Ok(if is_named || is_light == Some(true) {
            Some(Dialect::Sqlite)
        } else {
            said
        })
    }
}

/// The schemas that each folder of Supabase opens.
type Exposed = BTreeMap<String, BTreeSet<String>>;

fn exposed(texts: &Texts) -> (Exposed, BTreeMap<String, String>) {
    let mut found = Exposed::new();
    let mut unread = BTreeMap::new();
    for (path, text) in texts {
        let schemas = project::exposed(path, text).unwrap_or_else(|why| {
            unread.insert(path.clone(), why);
            BTreeSet::from(["public".to_owned()])
        });
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        found.entry(folder.to_owned()).or_default().extend(schemas);
    }
    (found, unread)
}

fn of_scope<'a>(exposed: &'a Exposed, scope: &str) -> Option<&'a BTreeSet<String>> {
    let mut found = exposed.iter();
    found
        .find(|(folder, _)| scope == *folder || is_in(scope, folder))
        .map(|(_, schemas)| schemas)
}

pub(super) fn judge(
    root: &Path,
    base: &str,
    changes: &[Change],
    judged: &mut Judged,
) -> Result<(), CheckError> {
    let is_empty = base == git::EMPTY_TREE || base == crate::packages::EMPTY_TREE_SHA256;
    let changed: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    let is_sql = |path: &str| is_sql(path) && !is_rollback(path) && !project::is_test(path);
    let has_config = changed.iter().any(|path| is_supabase_config(path));
    if is_empty || !has_config && !changed.iter().any(|path| is_sql(path)) {
        return Ok(());
    }
    let ids = git::blob_ids(root, base)?;
    let sides = Sides {
        root,
        ids: &ids,
        changed,
    };
    let [before, now] = sides.texts(&sides.paths(is_supabase_config))?;
    let (exposed_before, unread_before) = exposed(&before);
    let (exposed_now, unread_now) = exposed(&now);
    for (path, why) in unread_now {
        if !unread_before.contains_key(&path) {
            let said = format!(
                "this file cannot be read, so the schemas that strangers can reach are not known: {why}; repair it"
            );
            judged.report(&path, 1, UNREAD, said);
        }
    }
    let all = sides.paths(|path| is_sql(path) && !foreign::is_foreign(root, path));
    let mut scopes: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for path in all {
        scopes.entry(project::scope(path)).or_default().insert(path);
    }
    // What a file leaves behind can stand in another folder now.
    let mut moved = BTreeSet::new();
    let mut found = Vec::new();
    for (scope, paths) in scopes {
        let schemas = of_scope(&exposed_now, scope);
        let old_schemas = of_scope(&exposed_before, scope);
        let is_touched = paths.iter().any(|path| sides.changed.contains(path));
        if !is_touched && schemas == old_schemas {
            continue;
        }
        let [mut before, mut now] = sides.texts(&paths)?;
        for texts in [&mut before, &mut now] {
            texts.retain(|path, text| !dumps::is_dump(path, text.as_bytes()));
        }
        let dialect = if schemas.is_some() {
            Some(Dialect::Postgres)
        } else {
            sides.dialect(scope, if now.is_empty() { &before } else { &now })?
        };
        let Some(dialect) = dialect.filter(|one| *one != Dialect::Sqlite) else {
            continue;
        };
        let (left, unread) = replay(scope, &now, dialect, schemas);
        for path in unread {
            // A migration that is not read to its end is a finding already.
            if sides.changed.contains(path.as_str()) && !is_schema(&path) {
                judged.named(
                    &path,
                    1,
                    "not read to its end, so its tables are not judged",
                );
            }
        }
        let is_smaller = before.keys().any(|path| !now.contains_key(path));
        if !is_smaller && left.is_empty() {
            continue;
        }
        let (old, _) = replay(scope, &before, dialect, old_schemas);
        let old: BTreeSet<_> = old.into_iter().map(|one| one.id).collect();
        found.extend(left.into_iter().filter(|one| !old.contains(&one.id)));
        if is_smaller {
            moved.extend(old);
        }
    }
    for one in found.into_iter().filter(|one| !moved.contains(&one.id)) {
        judged.report(&one.place.0, one.place.1, one.id.0, one.said);
    }
    Ok(())
}
