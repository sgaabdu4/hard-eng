use crate::foreign;
use crate::git::{self, Change};
use crate::own_rules::Judged;
use crate::work::{CheckError, io};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

mod access;
mod appwrite;
mod definitions;
mod dumps;
mod escapes;
mod files;
mod folders;
mod migration;
mod pieces;
mod tool_types;
mod uses;

pub(crate) use access::is_supabase_config;
use folders::{Kind, is_rollback, is_sql, kind, kind_in, run_order};
pub(crate) use folders::{is_schema, may_read};
use pieces::Dialect;

const REMOVES: &str = "schema-removes-data";
const TYPE: &str = "schema-changes-type";
const BREAKS: &str = "schema-breaks-old-code";
const UNREAD: &str = "schema-unread";
const OPEN_TABLE: &str = "database-open-table";
const OPEN_BUCKET: &str = "storage-open-bucket";
const CHANGED: &str = "migration-changed";
const KEEP: &str = "add the new shape beside the old one, under a name that does not hold the old name, and move the code and the data; a later change may remove the old one when no file names it";
const STAYS: &str = "no approval lets this pass, so keep it";

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Finding {
    pub(crate) line: u32,
    pub(crate) rule: &'static str,
    pub(crate) message: String,
    /// Set when the finding is a removal that passes if no file names the thing.
    removal: Option<uses::Removal>,
}

/// A part of a schema file that no rule judged.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) line: u32,
    pub(crate) why: String,
}

#[derive(Debug, Default)]
pub(crate) struct Told {
    pub(crate) findings: Vec<Finding>,
    pub(crate) unread: Vec<Part>,
    /// The names that a config file still holds after the change.
    staying: Vec<String>,
}

impl Told {
    fn find(&mut self, line: u32, rule: &'static str, message: String) {
        self.findings.push(Finding {
            line,
            rule,
            message,
            removal: None,
        });
    }

    fn lose(&mut self, line: u32, rule: &'static str, what: String) {
        let next = if rule == REMOVES { STAYS } else { KEEP };
        self.find(line, rule, format!("{what}; {next}"));
    }

    /// A removal of a named thing, which `uses` judges.
    fn gone(&mut self, line: u32, what: String, removal: uses::Removal) {
        self.findings.push(Finding {
            line,
            rule: REMOVES,
            message: what,
            removal: Some(removal),
        });
    }

    fn skip(&mut self, line: u32, why: impl std::fmt::Display) {
        self.name(line, format!("not read, {why}"));
    }

    fn name(&mut self, line: u32, why: String) {
        self.unread.push(Part { line, why });
    }
}

/// The text of a schema file, and of each list that a config file takes from another file.
#[derive(Default)]
pub(crate) struct Source {
    text: String,
    /// The name of the list, and its text or why there is none.
    included: Vec<(&'static str, Result<String, String>)>,
}

/// What the files of one change share: what its earlier migrations made, and the config files that stay
/// or were at the base.
#[derive(Default)]
pub(crate) struct Seen {
    tables: migration::Tables,
    held: Vec<Source>,
    held_at_base: Vec<Source>,
    removals: Vec<uses::Held>,
    /// What the migrations of each folder with a removal define.
    definitions: BTreeMap<String, definitions::Definitions>,
    /// The names of the columns, tables and buckets that are there after the change.
    staying: BTreeSet<String>,
}

/// One schema file at the base and now, where `None` stands for no file.
pub(crate) fn step(
    path: &str,
    base: Option<&Source>,
    head: Option<&Source>,
    seen: &mut Seen,
) -> Told {
    let mut told = Told::default();
    match kind(path) {
        Some(Kind::Appwrite) => {
            appwrite::step(base, head, &seen.held, &seen.held_at_base, &mut told);
        }
        // Each other schema file is SQL, also one that only a `wrangler` file makes known.
        _ => match base {
            Some(before) if head.is_none_or(|head| head.text != before.text) => {
                let next = if head.is_some() {
                    "undo the edit and put the change into a new migration"
                } else {
                    "restore the file and put the change into a new migration"
                };
                told.find(
                    1,
                    CHANGED,
                    format!("a database that ran this migration never runs it again; {next}"),
                );
            }
            Some(_) => {}
            None => {
                if let Some(head) = head {
                    seen.tables.run(&head.text, &mut told);
                }
            }
        },
    }
    told
}

/// The base text of each path in `wanted`. `None` stands for a text that is not UTF-8.
fn texts_at(
    root: &Path,
    ids: &BTreeMap<String, String>,
    wanted: impl Iterator<Item = String>,
) -> Result<BTreeMap<String, Option<String>>, CheckError> {
    let held: Vec<(String, &str)> = wanted
        .filter_map(|path| {
            let id = ids.get(&path)?.as_str();
            Some((path, id))
        })
        .collect();
    let asked: Vec<&str> = held.iter().map(|(_, id)| *id).collect();
    let blobs = git::blobs(root, &asked)?;
    Ok(held
        .into_iter()
        .zip(blobs)
        .map(|((path, _), blob)| (path, String::from_utf8(blob).ok()))
        .collect())
}

/// The text of a file of the change. `Err` says why a file that is there cannot be read.
fn now(root: &Path, path: &str) -> Result<Option<Result<String, &'static str>>, CheckError> {
    if fs::symlink_metadata(root.join(path)).is_err() {
        return Ok(None);
    }
    if !git::is_project_file(root, path) {
        return Ok(Some(Err("it is no regular file")));
    }
    let bytes = fs::read(root.join(path)).map_err(io)?;
    Ok(Some(
        String::from_utf8(bytes).map_err(|_| "it is not UTF-8 text"),
    ))
}

/// What each changed file is judged with.
struct Judging<'a> {
    root: &'a Path,
    /// The object of each file of the base.
    ids: &'a BTreeMap<String, String>,
    /// The text at the base of each changed file that the base holds.
    befores: BTreeMap<String, Option<String>>,
    /// The migration folders that a `wrangler` file names.
    d1: BTreeSet<String>,
    /// The new paths of a folder that moved whole, with their text.
    arrived: BTreeMap<String, String>,
    /// Against the empty tree every file is old history, so only the unread parts count.
    is_history: bool,
}

impl Judging<'_> {
    /// The base and the present form of one file, with what a config file takes from other files.
    fn sources(&self, path: &str, head: Option<String>) -> Result<[Option<Source>; 2], CheckError> {
        let before = self.befores.get(path);
        let before = before.map(|text| text.as_deref().unwrap_or_default().to_owned());
        if kind(path) != Some(Kind::Appwrite) {
            let alone = |text| Source {
                text,
                included: Vec::new(),
            };
            return Ok([before.map(alone), head.map(alone)]);
        }
        let before = before
            .map(|text| files::source_at(self.root, self.ids, path, text))
            .transpose()?;
        Ok([
            before,
            head.map(|text| files::source_now(self.root, path, text)),
        ])
    }

    fn file(&self, path: &str, seen: &mut Seen, judged: &mut Judged) -> Result<(), CheckError> {
        let head = match now(self.root, path)? {
            Some(Err(why)) => {
                if !self.is_history {
                    let said = format!("{why}, so what it removes is not known; save it as text");
                    judged.report(path, 1, UNREAD, said);
                }
                judged.named(path, 1, &format!("not read, {why}"));
                return Ok(());
            }
            text => text.and_then(Result::ok),
        };
        if self.befores.get(path) == Some(&None) {
            judged.named(path, 1, "not read, the base version is not UTF-8 text");
        }
        let [before, head] = self.sources(path, head)?;
        let told = step(path, before.as_ref(), head.as_ref(), seen);
        seen.staying.extend(told.staying);
        for part in told.unread {
            judged.named(path, part.line, &part.why);
        }
        for mut finding in told.findings.into_iter().filter(|_| !self.is_history) {
            let Some(removal) = finding.removal.take() else {
                judged.report(path, finding.line, finding.rule, finding.message);
                continue;
            };
            let folder = match kind_in(path, &self.d1) {
                Some(Kind::Sql { root, .. }) => root,
                _ => path,
            };
            seen.removals.push(uses::Held {
                path: path.to_owned(),
                folder: folder.to_owned(),
                finding,
                removal,
                is_remade: false,
            });
        }
        Ok(())
    }

    /// The paths of the base that are migrations.
    fn old_migrations(&self) -> impl Iterator<Item = (&str, &str)> {
        self.ids
            .keys()
            .filter_map(|path| match kind_in(path, &self.d1) {
                Some(Kind::Sql { root, .. }) => Some((root, path.as_str())),
                _ => None,
            })
    }

    /// Tells `seen` what the migrations of the folder that ran before this change made, and gives
    /// their text.
    fn learn(&self, folder: &str, seen: &mut Seen) -> Result<Vec<(String, String)>, CheckError> {
        let held = self
            .old_migrations()
            .filter(|(root, path)| *root == folder && !is_rollback(path))
            .map(|(_, path)| path.to_owned());
        let mut texts: BTreeMap<String, Option<String>> = texts_at(self.root, self.ids, held)?;
        let under = format!("{folder}/");
        for (path, text) in &self.arrived {
            if path.starts_with(&under) && !is_rollback(path) {
                texts.insert(path.clone(), Some(text.clone()));
            }
        }
        let mut texts: Vec<(String, Option<String>)> = texts.into_iter().collect();
        texts.sort_by(|a, b| run_order(&a.0, &b.0));
        let texts: Vec<(String, String)> = texts
            .into_iter()
            .filter_map(|(path, text)| Some((path, text?)))
            .collect();
        for (_, text) in &texts {
            seen.tables.learn(text);
        }
        Ok(texts)
    }

    /// What the migrations of the folder define, of the base and of the change, in run order.
    fn definitions(
        &self,
        dialect: pieces::Dialect,
        old: &[(String, String)],
        changed: &[&str],
    ) -> Result<definitions::Definitions, CheckError> {
        let mut texts: Vec<(String, String, bool)> = old
            .iter()
            .map(|(path, text)| (path.clone(), text.clone(), false))
            .collect();
        for path in changed
            .iter()
            .filter(|path| !self.befores.contains_key(**path))
        {
            if let Some(Ok(text)) = now(self.root, path)? {
                texts.push(((*path).to_owned(), text, true));
            }
        }
        texts.sort_by(|a, b| run_order(&a.0, &b.0));
        let mut found = definitions::Definitions::new(dialect);
        found.is_mysql |= texts
            .iter()
            .any(|(_, text, _)| definitions::shows_mysql(text, dialect));
        for (path, text, is_new) in texts {
            found.run(&path, &text, is_new);
        }
        Ok(found)
    }

    /// The migrations of one folder, in the order in which they run.
    fn migrations(
        &self,
        folder: &str,
        mut changed: Vec<&str>,
        seen: &mut Seen,
        judged: &mut Judged,
    ) -> Result<(), CheckError> {
        changed.sort_by(|a, b| run_order(a, b));
        let dialect = files::dialect(self.root, folder, &changed, &self.d1, self.ids)?;
        let Some(dialect) = dialect else {
            for path in changed {
                if self.befores.contains_key(path) {
                    self.file(path, seen, judged)?;
                } else {
                    judged.named(path, 1, "not judged, SQL Server migrations are not read");
                }
            }
            return Ok(());
        };
        seen.tables = migration::Tables::new(dialect);
        let mut old = Vec::new();
        if changed.iter().any(|path| !self.befores.contains_key(*path)) {
            old = self.learn(folder, seen)?;
        }
        let first = seen.removals.len();
        // What a rollback file adds or drops is not in the schema after the push.
        let (back, forward): (Vec<&str>, Vec<&str>) =
            changed.into_iter().partition(|path| is_rollback(path));
        for path in &forward {
            self.file(path, seen, judged)?;
        }
        seen.staying.extend(seen.tables.names());
        for held in seen.removals.iter_mut().skip(first) {
            held.is_remade = match &held.removal.of {
                uses::Of::Table(table) => seen.tables.holds_now(table, None),
                uses::Of::Column(table) => {
                    let column = held.removal.names.first().map(String::as_str);
                    seen.tables.holds_now(table, column)
                }
                uses::Of::Bucket => false,
            };
        }
        for path in back {
            self.file(path, seen, judged)?;
        }
        if seen.removals.len() > first {
            let found = self.definitions(dialect, &old, &forward)?;
            seen.definitions.insert(folder.to_owned(), found);
        }
        Ok(())
    }

    /// Takes a folder that moved whole out of `paths`, and keeps its text as history.
    fn skip_moved(&mut self, paths: &mut BTreeSet<String>) -> Result<(), CheckError> {
        let is_there = |path: &str| fs::symlink_metadata(self.root.join(path)).is_ok();
        let mut old: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (folder, path) in self.old_migrations() {
            old.entry(folder).or_default().push(path);
        }
        let gone: BTreeMap<&str, &str> = paths
            .iter()
            .filter(|path| !is_there(path))
            .filter_map(|path| Some((path.as_str(), self.befores.get(path)?.as_deref()?)))
            .collect();
        if gone.is_empty() {
            return Ok(());
        }
        let mut added = BTreeMap::new();
        for path in paths.iter().filter(|path| !self.ids.contains_key(*path)) {
            if is_sql(path)
                && let Some(Ok(text)) = now(self.root, path)?
            {
                added.insert(path.as_str(), text);
            }
        }
        let (left, arrived) = folders::moved(&old, &gone, &added);
        paths.retain(|path| !left.contains(path) && !arrived.contains_key(path));
        self.arrived = arrived;
        Ok(())
    }
}

/// The migration folders that a `wrangler` file names, when `paths` can need them.
fn named_folders<'a>(
    root: &Path,
    mut paths: impl Iterator<Item = &'a String>,
) -> Result<BTreeSet<String>, CheckError> {
    if paths.any(|path| is_sql(path)) {
        files::d1_folders(root)
    } else {
        Ok(BTreeSet::new())
    }
}

/// Each of `paths` that stands in a migration folder that a `wrangler` file names.
pub(crate) fn in_named_folders<'a>(
    root: &Path,
    paths: impl Iterator<Item = &'a String> + Clone,
) -> Result<BTreeSet<&'a str>, CheckError> {
    let d1 = named_folders(root, paths.clone())?;
    Ok(paths
        .filter(|path| kind_in(path, &d1).is_some())
        .map(String::as_str)
        .collect())
}

/// Each config file of the base, when the change holds one, so that `paths` are read in one call.
fn configs_at_base(
    root: &Path,
    ids: &BTreeMap<String, String>,
    paths: &BTreeSet<String>,
) -> BTreeSet<String> {
    let is_config = |path: &String| kind(path) == Some(Kind::Appwrite);
    if !paths.iter().any(is_config) {
        return BTreeSet::new();
    }
    ids.keys()
        .filter(|path| is_config(path) && may_read(path) && !foreign::is_foreign(root, path))
        .cloned()
        .collect()
}

/// Adds the findings and the unread parts of each changed schema file.
pub(crate) fn judge(
    root: &Path,
    base: &str,
    changes: &[Change],
    judged: &mut Judged,
) -> Result<(), CheckError> {
    access::judge(root, base, changes, judged)?;
    let mut paths: BTreeSet<String> = changes.iter().map(|change| change.path.clone()).collect();
    paths.retain(|path| may_read(path) && !foreign::is_foreign(root, path));
    paths.extend(files::including(root, changes));
    let d1 = named_folders(root, paths.iter())?;
    paths.retain(|path| kind_in(path, &d1).is_some());
    if paths.is_empty() {
        return Ok(());
    }
    let ids = git::blob_ids(root, base)?;
    let others = configs_at_base(root, &ids, &paths);
    let befores = texts_at(root, &ids, paths.union(&others).cloned())?;
    let held_at_base = others
        .iter()
        .filter_map(|path| befores.get(path)?.clone())
        .map(|text| Source {
            text,
            included: Vec::new(),
        })
        .collect();
    let mut judging = Judging {
        root,
        ids: &ids,
        befores,
        d1: d1.clone(),
        arrived: BTreeMap::new(),
        is_history: base == git::EMPTY_TREE || base == crate::packages::EMPTY_TREE_SHA256,
    };
    judging.skip_moved(&mut paths)?;
    let mut folders: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut configs = Vec::new();
    for path in &paths {
        let path = path.as_str();
        match kind_in(path, &d1) {
            Some(Kind::Sql {
                root: folder,
                needs_journal,
            }) => {
                if needs_journal && !files::has_journal(root, folder, &ids) {
                    judged.named(path, 1, "not judged, there is no meta/_journal.json");
                } else {
                    folders.entry(folder).or_default().push(path);
                }
            }
            _ => configs.push(path),
        }
    }
    let mut seen = Seen {
        held_at_base,
        ..Seen::default()
    };
    if configs.iter().any(|path| !root.join(path).exists()) {
        seen.held = files::configs_now(root)?;
    }
    for path in configs {
        judging.file(path, &mut seen, judged)?;
    }
    for (folder, changed) in folders {
        judging.migrations(folder, changed, &mut seen, judged)?;
    }
    uses::settle(
        root,
        base,
        seen.removals,
        &seen.staying,
        &seen.definitions,
        judged,
    )
}

#[cfg(test)]
mod tests {
    use super::{Seen, Source, step};

    #[test]
    fn a_migration_of_the_base_may_not_change_and_a_new_one_is_judged_by_its_statements() {
        let found = |base: Option<&str>, head: Option<&str>| {
            let alone = |text: &str| Source {
                text: text.to_owned(),
                included: Vec::new(),
            };
            let (base, head) = (base.map(alone), head.map(alone));
            let told = step(
                "migrations/1.sql",
                base.as_ref(),
                head.as_ref(),
                &mut Seen::default(),
            );
            told.findings.iter().map(|one| one.rule).collect::<Vec<_>>()
        };
        let drop = "DROP TABLE a;";
        assert_eq!(found(Some(drop), Some("SELECT 1;")), ["migration-changed"]);
        assert_eq!(found(Some(drop), None), ["migration-changed"]);
        assert_eq!(found(Some(drop), Some(drop)), [""; 0]);
        assert_eq!(found(None, Some(drop)), ["schema-removes-data"]);
        assert_eq!(found(None, Some("SELECT 1;")), [""; 0]);
    }
}
