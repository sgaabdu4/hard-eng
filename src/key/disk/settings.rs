use super::super::ends_in_a_file;
use super::{Entry, Repair, Unnamed, join, sha256_hex, unnamed};
use crate::plain::Object;
use crate::tsc::{self, INSTALLED_VALUES, Place};
use crate::work::has_modules_folder;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub(crate) type Verdicts = BTreeMap<String, Option<Unnamed>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Installed,
    Jsconfig,
    OtherSettings,
    OtherManifest,
    Main,
}

const TESTS_RUN_AGAIN: [(Kind, &str); 4] = [
    (Kind::Installed, "the compiler opens no installed settings"),
    (Kind::Jsconfig, "the type job starts at tsconfig.json"),
    (
        Kind::OtherSettings,
        "the type job starts at the root of a picked package",
    ),
    (
        Kind::OtherManifest,
        "the type job uses it as the compiler reads it, and the key holds it",
    ),
];

pub(crate) struct Packages<'a> {
    pub picked: &'a BTreeSet<String>,
    pub closure: &'a BTreeSet<String>,
}

fn kind(file: Option<&str>, path: &str, packages: &Packages<'_>) -> Kind {
    let (dir, name) = file.map_or((None, path.rsplit('/').next().unwrap_or(path)), |file| {
        let (dir, name) = file.rsplit_once('/').unwrap_or(("", file));
        (Some(dir), name)
    });
    let is_in = |found: &BTreeSet<String>| dir.is_some_and(|dir| found.contains(dir));
    match name {
        _ if has_modules_folder(path) => Kind::Installed,
        "jsconfig.json" => Kind::Jsconfig,
        "tsconfig.json" if !is_in(packages.picked) => Kind::OtherSettings,
        "package.json" if dir != Some("") && !is_in(packages.closure) => Kind::OtherManifest,
        _ => Kind::Main,
    }
}

fn in_project<'a>(prefix: &str, path: &'a str) -> Option<&'a str> {
    if prefix.is_empty() {
        return Some(path);
    }
    path.strip_prefix(prefix)?.strip_prefix('/')
}

pub(crate) fn refuses_all(prefix: &str, path: &str, packages: &Packages<'_>) -> bool {
    let kind = kind(in_project(prefix, path), path, packages);
    !TESTS_RUN_AGAIN.iter().any(|(only, _)| *only == kind)
}

struct Files<'a> {
    top: &'a Path,
    entries: &'a [Entry],
    read: BTreeMap<String, Result<Object, Unnamed>>,
}

impl Files<'_> {
    fn digest(&self, path: &str) -> Option<&str> {
        let at = self
            .entries
            .binary_search_by(|entry| entry.path.as_str().cmp(path))
            .ok()?;
        let entry = self.entries.get(at)?;
        entry.stat.as_ref().map(|_| entry.value.as_str())
    }

    fn object(&mut self, path: &str, shown: &str) -> Result<Object, Unnamed> {
        if let Some(known) = self.read.get(path) {
            return known.clone();
        }
        let file = self.top.join(path);
        let bytes =
            fs::read(&file).map_err(|error| unnamed(format!("{shown} cannot be read: {error}")))?;
        let real = file
            .canonicalize()
            .ok()
            .and_then(|real| Some(real.strip_prefix(self.top).ok()?.to_str()?.to_owned()));
        if real.and_then(|real| self.digest(&real).map(|known| known == sha256_hex(&bytes)))
            != Some(true)
        {
            return Err(Repair::Changed.refuse(format!("{shown} changed while reading")));
        }
        let found = tsc::layer(shown, bytes);
        self.read.insert(path.to_owned(), found.clone());
        found
    }
}

/// The verdict of each settings file, and every file that one of them reads.
pub(super) fn verdicts(
    top: &Path,
    prefix: &str,
    entries: &[Entry],
) -> Result<(Verdicts, BTreeSet<String>), Unnamed> {
    let mut files = Files {
        top,
        entries,
        read: BTreeMap::new(),
    };
    let project = top.join(prefix);
    let mut found = Verdicts::new();
    for entry in entries {
        let path = entry.path.as_str();
        let name = path.rsplit('/').next().unwrap_or(path);
        let is_manifest = name == "package.json";
        let is_installed = has_modules_folder(path);
        if !is_manifest && name != "tsconfig.json" && name != "jsconfig.json"
            || is_installed && (is_manifest || entry.value == "folder")
        {
            continue;
        }
        let (root, before, file) = match in_project(prefix, path) {
            Some(file) => (project.as_path(), prefix, file),
            None => (top, "", path),
        };
        let place = Place {
            root,
            prefix: before,
        };
        let verdict = if is_installed {
            files.object(path, file).and_then(|config| {
                tsc::judge_paths(before, &[(file.to_owned(), config)], |name| {
                    INSTALLED_VALUES.contains(&name)
                })
            })
        } else if is_manifest {
            if ends_in_a_file(root, file) {
                files.object(path, file).map(drop)
            } else {
                Err(super::super::not_regular(file))
            }
        } else {
            let mut read = |file: &str| files.object(&join(before, file), file);
            tsc::chain(&place, file, ends_in_a_file, &mut read).map(drop)
        };
        match verdict {
            Err(cause) if cause.1 == Repair::Changed => return Err(cause),
            verdict => found.insert(path.to_owned(), verdict.err().map(Unnamed::in_settings)),
        };
    }
    Ok((found, files.read.into_keys().collect()))
}
