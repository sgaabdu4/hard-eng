//! What the rules need to know about the project around a changed schema file.

use super::appwrite::{self, LISTS};
use super::folders::{Kind, is_config, is_in, kind};
use super::{Dialect, Source, texts_at};
use crate::git::{self, Change};
use crate::plain::{self, Object};
use crate::work::{CheckError, has_modules_folder, io};
use serde_json::Value;
use sqlparser::tokenizer::{Token, Tokenizer};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// The text of a file of the project now, or at the base when it is gone.
fn now_or_at(
    root: &Path,
    at_base: &BTreeMap<String, String>,
    path: &str,
) -> Result<Option<String>, CheckError> {
    Ok(match git::read_project_file(root, path) {
        Some(bytes) => String::from_utf8(bytes).ok(),
        None => texts_at(root, at_base, std::iter::once(path.to_owned()))?
            .remove(path)
            .flatten(),
    })
}

fn journal(folder: &str) -> String {
    format!("{folder}/meta/_journal.json")
}

pub(super) fn has_journal(root: &Path, folder: &str, at_base: &BTreeMap<String, String>) -> bool {
    let path = journal(folder);
    git::is_project_file(root, &path) || at_base.contains_key(&path)
}

/// The names of the config files in a folder, which is empty or ends with `/`.
fn configs_in(root: &Path, folder: &str) -> Vec<String> {
    let entries = fs::read_dir(root.join(folder)).into_iter().flatten();
    entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| is_config(name))
        .collect()
}

/// The path in the project of each list that the config file at `path` takes from another file.
pub(super) fn includes(path: &str, text: &str) -> Vec<(&'static str, Result<String, String>)> {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let Ok(file) = plain::object(text) else {
        return Vec::new();
    };
    let Some(named) = file.get("includes").and_then(Value::as_object) else {
        return Vec::new();
    };
    LISTS
        .iter()
        .filter_map(|list| {
            let at = named.get(*list)?.as_str().unwrap_or_default();
            let is_inside = !at.is_empty() && plain::wrong_path("", at).is_none();
            let at = is_inside
                .then(|| joined(folder, at))
                .ok_or_else(|| format!("the include of {list} is no file of the project"));
            Some((*list, at))
        })
        .collect()
}

fn source(path: &str, text: String, mut read: impl FnMut(&str) -> Option<String>) -> Source {
    let included = includes(path, &text)
        .into_iter()
        .map(|(list, at)| {
            let part = at.and_then(|at| read(&at).ok_or_else(|| format!("{at} cannot be read")));
            (list, part)
        })
        .collect();
    Source { text, included }
}

pub(super) fn source_now(root: &Path, path: &str, text: String) -> Source {
    source(path, text, |at| git::project_text(root, at))
}

pub(super) fn source_at(
    root: &Path,
    at_base: &BTreeMap<String, String>,
    path: &str,
    text: String,
) -> Result<Source, CheckError> {
    let wanted = includes(path, &text)
        .into_iter()
        .filter_map(|(_, at)| at.ok());
    let mut texts = texts_at(root, at_base, wanted)?;
    Ok(source(path, text, |at| texts.get_mut(at)?.clone()))
}

/// The config files of the project that are there.
pub(super) fn configs_now(root: &Path) -> Result<Vec<Source>, CheckError> {
    let mut found = Vec::new();
    for path in git::tree_files(root, ".")? {
        if kind(&path) == Some(Kind::Appwrite)
            && let Ok(text) = String::from_utf8(fs::read(root.join(&path)).map_err(io)?)
        {
            found.push(source_now(root, &path, text));
        }
    }
    Ok(found)
}

/// Whether one of the `paths` is a config file on disk that holds a secret an app can read.
pub(super) fn may_show_secret(root: &Path, paths: &BTreeSet<String>) -> bool {
    let mut configs = paths
        .iter()
        .filter(|path| kind(path) == Some(Kind::Appwrite));
    configs.any(|path| {
        let text = git::project_text(root, path);
        text.is_some_and(|text| appwrite::may_show(&source_now(root, path, text)))
    })
}

/// Whether the base form of a changed file can hold tables: it is a JSON file that is gone, or one
/// that names an id now. Another one, such as a lock file, is not read for it.
pub(super) fn may_hold_tables(root: &Path, path: &str) -> bool {
    let named = || git::project_text(root, path).is_some_and(|text| text.contains("\"$id\""));
    path.ends_with(".json") && (!root.join(path).exists() || named())
}

/// A changed file as the base held it. An included file that the change leaves alone has on disk
/// the text that it has at the base.
pub(super) fn source_moved(
    root: &Path,
    at_base: &BTreeMap<String, String>,
    changes: &[Change],
    texts: &BTreeMap<String, Option<String>>,
    path: &str,
) -> Option<Source> {
    let text = texts.get(path)?.clone()?;
    Some(source(path, text, |at| {
        if changes.iter().any(|change| change.path == at) {
            texts.get(at)?.clone()
        } else {
            at_base.get(at)?;
            git::project_text(root, at)
        }
    }))
}

/// The config files that take a list from a changed file. An include stays in the folder of its
/// config file, so only the folders above the changed file are asked, and Git is not.
pub(super) fn including(root: &Path, changes: &[Change]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for change in changes {
        let path = change.path.as_str();
        if !path.ends_with(".json") || has_modules_folder(path) {
            continue;
        }
        let folders = path.match_indices('/').map(|(end, _)| path.get(..=end));
        for folder in folders.flatten().chain([""]) {
            for name in configs_in(root, folder) {
                let config = format!("{folder}{name}");
                let text = git::project_text(root, &config);
                let takes = text.is_some_and(|text| {
                    let mut parts = includes(&config, &text).into_iter();
                    parts.any(|(_, at)| at.is_ok_and(|at| at == path))
                });
                if takes {
                    found.insert(config);
                }
            }
        }
    }
    found
}

/// The migration folders that a D1 binding of a `wrangler` file names.
pub(super) fn d1_folders(root: &Path) -> Result<BTreeSet<String>, CheckError> {
    let mut found = BTreeSet::new();
    for path in git::tree_files(root, ".")? {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
        let is_wrangler = matches!(name, "wrangler.toml" | "wrangler.json" | "wrangler.jsonc");
        if !is_wrangler || has_modules_folder(&path) {
            continue;
        }
        let Ok(text) = String::from_utf8(fs::read(root.join(&path)).map_err(io)?) else {
            continue;
        };
        if let Ok(settings) = settings(name, &text) {
            found.extend(
                named_folders(&settings)
                    .iter()
                    .map(|one| joined(folder, one)),
            );
        }
    }
    Ok(found)
}

pub(super) fn settings(name: &str, text: &str) -> Result<Object, String> {
    if name.ends_with(".toml") {
        let table: toml::Table =
            toml::from_str(text).map_err(|error| error.message().to_owned())?;
        match serde_json::to_value(table).map_err(|error| error.to_string())? {
            Value::Object(object) => Ok(object),
            _ => Ok(Object::new()),
        }
    } else {
        plain::object(text)
    }
}

/// The `migrations_dir` of each D1 binding, at the top and in each environment.
fn named_folders(settings: &Object) -> Vec<String> {
    let environments = settings.get("env").and_then(Value::as_object);
    let environments = environments.into_iter().flat_map(Object::values);
    let tables = environments.filter_map(Value::as_object).chain([settings]);
    tables
        .filter_map(|table| table.get("d1_databases")?.as_array())
        .flatten()
        .map(|binding| {
            let named = binding.get("migrations_dir").and_then(Value::as_str);
            named.unwrap_or("migrations").to_owned()
        })
        .collect()
}

pub(super) fn joined(folder: &str, named: &str) -> String {
    let parts = folder.split('/').chain(named.split('/'));
    let mut kept: Vec<&str> = Vec::new();
    for part in parts {
        match part {
            "" | "." => {}
            ".." => {
                kept.pop();
            }
            name => kept.push(name),
        }
    }
    kept.join("/")
}

/// SQL Server writes its own SQL, which the parser does not read in full.
fn names_dbo(text: &str) -> bool {
    let dialect = sqlparser::dialect::MsSqlDialect {};
    let tokens = Tokenizer::new(&dialect, text)
        .tokenize()
        .unwrap_or_default();
    tokens.windows(2).any(|two| {
        matches!(two, [Token::Word(word), Token::Period]
            if word.quote_style == Some('[') && word.value.eq_ignore_ascii_case("dbo"))
    })
}

/// The grammar of the migrations of one folder, or `None` for SQL Server.
pub(super) fn dialect(
    root: &Path,
    folder: &str,
    changed: &[&str],
    d1: &BTreeSet<String>,
    at_base: &BTreeMap<String, String>,
) -> Result<Option<Dialect>, CheckError> {
    let lock = now_or_at(root, at_base, &format!("{folder}/migration_lock.toml"))?;
    let lock = lock.and_then(|text| toml::from_str::<toml::Table>(&text).ok());
    let provider = lock
        .as_ref()
        .and_then(|lock| lock.get("provider")?.as_str());
    let has_dbo = changed.iter().any(|path| {
        let bytes = git::read_project_file(root, path);
        bytes.is_some_and(|bytes| std::str::from_utf8(&bytes).is_ok_and(names_dbo))
    });
    if provider == Some("sqlserver") || has_dbo {
        return Ok(None);
    }
    let journal = now_or_at(root, at_base, &journal(folder))?;
    let journal = journal.and_then(|text| plain::object(&text).ok());
    let said = journal
        .as_ref()
        .and_then(|journal| journal.get("dialect")?.as_str());
    let is_d1 = d1
        .iter()
        .any(|folder| changed.iter().any(|path| is_in(path, folder)));
    Ok(Some(match said.or(provider) {
        Some("sqlite" | "turso") => Dialect::Sqlite,
        Some("mysql" | "singlestore") => Dialect::MySql,
        _ if is_d1 => Dialect::Sqlite,
        _ => Dialect::Postgres,
    }))
}

#[cfg(test)]
mod tests {
    use super::{includes, joined, named_folders, settings};

    #[test]
    fn an_include_is_a_file_in_the_folder_of_the_config_file() {
        let read = |named: &str| {
            let text =
                format!("{{\"includes\":{{\"functions\":\"f.json\",\"tables\":\"{named}\"}}}}");
            includes("shop/appwrite.json", &text)
        };
        assert_eq!(read("./a/t.json"), [("tables", Ok("shop/a/t.json".into()))]);
        for outside in ["../t.json", "/t.json", "https://x/t.json", ""] {
            assert!(read(outside).iter().all(|(_, at)| at.is_err()), "{outside}");
        }
        assert_eq!(includes("appwrite.json", "{"), []);
    }

    #[test]
    fn a_d1_binding_names_its_folder_and_another_binding_names_none() {
        let folders =
            |name: &str, text: &str| settings(name, text).ok().map(|one| named_folders(&one));
        let toml = "[[d1_databases]]\nbinding = \"DB\"\n[[env.live.d1_databases]]\nbinding = \"DB\"\nmigrations_dir = \"sql\"\n";
        let mut found = folders("wrangler.toml", toml).unwrap_or_default();
        found.sort();
        assert_eq!(found, ["migrations", "sql"]);
        let json = "{ // one\n \"d1_databases\": [{ \"migrations_dir\": \"./db\" }] }";
        assert_eq!(folders("wrangler.jsonc", json), Some(vec!["./db".into()]));
        assert_eq!(folders("wrangler.toml", "name = \"x\"\n"), Some(Vec::new()));
        assert_eq!(joined("apps/api", "../sql/./d1"), "apps/sql/d1");
        assert_eq!(joined("", "migrations"), "migrations");
    }
}
