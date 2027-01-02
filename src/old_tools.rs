//! Tools that a project still carries and that nothing in it starts: `pin move` takes them out, and the checks
//! know the same removal again, byte for byte, as one that this program wrote.

mod judge;
mod lock;

use crate::git::{self, Edit};
use crate::install;
use crate::old;
use crate::review_run::written_by_install;
use crate::work::CheckError;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// One tool. A new one is one row. A name of a config file that ends in `*` is the start of a name.
pub(crate) struct Row {
    pub name: &'static str,
    pub commands: &'static [&'static str],
    pub configs: &'static [&'static str],
    /// The packages by their whole names, and the starts of names.
    pub packages: &'static [&'static str],
    pub starts: &'static [&'static str],
}

pub(crate) const TABLE: [Row; 9] = [
    Row {
        name: "Biome",
        commands: &["biome"],
        configs: &["biome.json", "biome.jsonc"],
        packages: &["@biomejs/biome"],
        starts: &["@biomejs/"],
    },
    Row {
        name: "ESLint",
        commands: &["eslint"],
        configs: &[
            ".eslintrc",
            ".eslintrc.*",
            "eslint.config.*",
            ".eslintignore",
        ],
        packages: &["eslint", "typescript-eslint"],
        starts: &["eslint-", "@eslint/", "@typescript-eslint/"],
    },
    Row {
        name: "Prettier",
        commands: &["prettier"],
        configs: &[
            ".prettierrc",
            ".prettierrc.*",
            "prettier.config.*",
            ".prettierignore",
        ],
        packages: &["prettier"],
        starts: &["prettier-plugin-", "@prettier/"],
    },
    Row {
        name: "oxlint",
        commands: &["oxlint"],
        configs: &[".oxlintrc.json", "oxlintrc.json"],
        packages: &["oxlint"],
        starts: &["@oxlint/", "oxlint-"],
    },
    Row {
        name: "oxfmt",
        commands: &["oxfmt"],
        configs: &[".oxfmtrc.json", ".oxfmtrc.jsonc"],
        packages: &["oxfmt"],
        starts: &["@oxfmt/"],
    },
    Row {
        name: "TSLint",
        commands: &["tslint"],
        configs: &["tslint.json"],
        packages: &["tslint"],
        starts: &["tslint-"],
    },
    Row {
        name: "Knip",
        commands: &["knip"],
        configs: &[
            "knip.json",
            "knip.jsonc",
            ".knip.json",
            ".knip.jsonc",
            "knip.ts",
            "knip.js",
            "knip.config.ts",
            "knip.config.js",
        ],
        packages: &["knip"],
        starts: &[],
    },
    Row {
        name: "ts-prune",
        commands: &["ts-prune"],
        configs: &[".ts-prunerc"],
        packages: &["ts-prune"],
        starts: &[],
    },
    Row {
        name: "depcheck",
        commands: &["depcheck"],
        configs: &[
            ".depcheckrc",
            ".depcheckrc.json",
            ".depcheckrc.yaml",
            ".depcheckrc.yml",
            ".depcheckrc.js",
        ],
        packages: &["depcheck"],
        starts: &[],
    },
];

fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl Row {
    pub(crate) fn is_config(&self, path: &str) -> bool {
        let name = base_name(path);
        self.configs.iter().any(|one| match one.strip_suffix('*') {
            Some(start) => name.starts_with(start),
            None => name == *one,
        })
    }

    /// A scoped plugin or shared setting names its tool after the slash.
    pub(crate) fn is_package(&self, name: &str) -> bool {
        let own = name.split_once('/').filter(|_| name.starts_with('@'));
        let of_scope = own.is_some_and(|(_, own)| {
            self.commands.iter().any(|command| {
                own.starts_with(&format!("{command}-plugin"))
                    || own.starts_with(&format!("{command}-config"))
            })
        });
        self.packages.contains(&name)
            || self.starts.iter().any(|start| name.starts_with(start))
            || of_scope
    }
}

/// A file that a removal can delete, by its name.
fn is_named_by_table(path: &str) -> bool {
    TABLE.iter().any(|row| row.is_config(path))
        || crate::layers::is_settings(path)
        || crate::dart_layers::is_settings(path)
}

/// What taking out the old tools of one commit writes. Each path starts at the top of the repository.
#[derive(Debug, Default)]
pub(crate) struct Removal {
    pub deleted: BTreeSet<String>,
    pub written: BTreeMap<String, String>,
    /// One line for each tool that goes.
    pub gone: Vec<String>,
    /// What stays and should be known: leftovers, and rules that no check runs.
    pub left: Vec<String>,
    /// Tools that stay, and why.
    pub kept: Vec<String>,
}

impl Removal {
    pub(crate) fn is_empty(&self) -> bool {
        self.deleted.is_empty() && self.written.is_empty()
    }

    pub(crate) fn paths(&self) -> BTreeSet<String> {
        let all = self.deleted.iter().chain(self.written.keys());
        all.cloned().collect()
    }

    /// The lock that the removal writes.
    pub(crate) fn locks(&self) -> impl Iterator<Item = &String> {
        let all = self.written.keys();
        all.filter(|path| base_name(path) == lock::NAME)
    }
}

type Place = (PathBuf, String, String);

fn kept<K: Ord, V: Clone>(
    of: &'static OnceLock<Mutex<BTreeMap<K, V>>>,
    key: K,
    make: impl FnOnce() -> Result<V, CheckError>,
) -> Result<V, CheckError> {
    let map = of.get_or_init(Mutex::default);
    if let Some(found) = map.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return Ok(found.clone());
    }
    let made = make()?;
    let mut map = map.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(map.entry(key).or_insert(made).clone())
}

/// The removal for the project in `folder` of the repository `top`, as `start` holds it. It reads only that
/// commit and the table, and it is worked out once in a process.
pub(crate) fn removal(top: &Path, folder: &str, start: &str) -> Result<Arc<Removal>, CheckError> {
    static MADE: OnceLock<Mutex<BTreeMap<Place, Arc<Removal>>>> = OnceLock::new();
    let key = (top.to_owned(), folder.to_owned(), start.to_owned());
    kept(&MADE, key, || {
        judge::removal(top, folder, start).map(Arc::new)
    })
}

/// Whether `head` holds each file as the removal writes it.
fn is_held(top: &Path, head: &str, removal: &Removal) -> Result<bool, CheckError> {
    let paths: Vec<String> = removal.paths().into_iter().collect();
    let held: BTreeMap<String, Vec<u8>> = git::texts_at(top, head, &paths)?.into_iter().collect();
    Ok(removal.deleted.iter().all(|path| !held.contains_key(path))
        && removal
            .written
            .iter()
            .all(|(path, text)| held.get(path).is_some_and(|now| now == text.as_bytes())))
}

/// The removal that the change from `start` to `head` is, beside what this program writes in it: the same files,
/// each byte and mode as the program writes them. Anything else gives none. It is looked for only when the
/// change deletes a file that the table names.
pub(crate) fn exact(
    root: &Path,
    (start, head): (&str, &str),
    edits: &[Edit],
) -> Result<Option<Arc<Removal>>, CheckError> {
    let is_deleted = |edit: &&Edit| {
        !edit.is_edit
            && edit.lines.is_some_and(|(added, _)| added == 0)
            && is_named_by_table(&edit.path)
    };
    if !edits.iter().any(|edit| is_deleted(&edit)) {
        return Ok(None);
    }
    let top = git::repository(root)?;
    let folder = git::prefix(root)?;
    let removal = removal(&top, &folder, start)?;
    if removal.is_empty() {
        return Ok(None);
    }
    let plain = |path: &String| git::plain_path(path.as_bytes());
    let paths: BTreeSet<String> = removal.paths().iter().map(plain).collect();
    let written = written_by_install(&top, root, (start, head))?;
    let own = git::plain_path(folder.as_bytes());
    let is_own = |edit: &Edit| {
        let name = edit.path.strip_prefix(&own);
        written.contains(&edit.path)
            || name.is_some_and(|name| name == old::FILE || install::pin::FILES.contains(&name))
    };
    let rest: Vec<&Edit> = edits.iter().filter(|edit| !is_own(edit)).collect();
    let named: BTreeSet<String> = rest.iter().map(|edit| edit.path.clone()).collect();
    let deleted: BTreeSet<String> = removal.deleted.iter().map(plain).collect();
    let are_plain = rest
        .iter()
        .all(|edit| edit.is_plain && (deleted.contains(&edit.path) || edit.is_edit));
    if named != paths || !are_plain {
        return Ok(None);
    }
    static HELD: OnceLock<Mutex<BTreeMap<(Place, String), bool>>> = OnceLock::new();
    let key = ((top.clone(), folder, start.to_owned()), head.to_owned());
    let is_held = kept(&HELD, key, || is_held(&top, head, &removal))?;
    Ok(is_held.then_some(removal))
}

/// The same for the files between two commits or trees, when a name of them shows that one can be deleted.
pub(crate) fn exact_between<'a>(
    root: &Path,
    (start, head): (&str, &str),
    names: impl IntoIterator<Item = &'a String>,
) -> Result<Option<Arc<Removal>>, CheckError> {
    if !names.into_iter().any(|name| is_named_by_table(name)) {
        return Ok(None);
    }
    let edits = git::edits_between(root, start, head)?;
    exact(root, (start, head), &edits)
}
