use super::super::ends_in_a_file;
use super::{Entry, Repair, Unnamed, join, sha256_hex, unnamed};
use crate::plain::Object;
use crate::tsc::{self, INSTALLED_VALUES, Place};
use crate::work::has_modules_folder;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub(crate) type Verdicts = BTreeMap<String, Option<Unnamed>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Installed,
    Jsconfig,
    Root,
    Loose,
    Package,
    Manifest,
}

const ONLY_TESTS_READ: [(Kind, &str); 4] = [
    (Kind::Installed, "the compiler opens no installed settings"),
    (Kind::Jsconfig, "the type job starts at tsconfig.json"),
    (Kind::Root, "the type job starts in a package"),
    (Kind::Loose, "the type job starts at the root of a package"),
];

fn kind(prefix: &str, path: &str, has: impl Fn(&str) -> bool) -> Kind {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    match name.to_ascii_lowercase().as_str() {
        _ if has_modules_folder(path) => Kind::Installed,
        "package.json" => Kind::Manifest,
        "jsconfig.json" => Kind::Jsconfig,
        _ if dir == prefix => Kind::Root,
        _ if !has(&join(dir, "package.json")) => Kind::Loose,
        _ => Kind::Package,
    }
}

pub(crate) fn type_job_reads(prefix: &str, path: &str, verdicts: &Verdicts) -> bool {
    let kind = kind(prefix, path, |file| verdicts.contains_key(file));
    !ONLY_TESTS_READ.iter().any(|(only, _)| *only == kind)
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

pub(super) fn verdicts(top: &Path, prefix: &str, entries: &[Entry]) -> Result<Verdicts, Unnamed> {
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
        let is = |wanted: &str| name.eq_ignore_ascii_case(wanted);
        let is_manifest = is("package.json");
        let is_installed = has_modules_folder(path);
        if !(is_manifest || is("tsconfig.json") || is("jsconfig.json"))
            || is_installed && (is_manifest || entry.value == "folder")
        {
            continue;
        }
        let own = if prefix.is_empty() {
            Some(path)
        } else {
            path.strip_prefix(prefix)
                .and_then(|rest| rest.strip_prefix('/'))
        };
        let (root, before, file) = match own {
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
    Ok(found)
}
