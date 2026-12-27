//! Lints that a change takes away from the folders that already have them.

use super::OPTIONS;
use super::packages::list;
use crate::git::{self, Change};
use crate::graph;
use crate::graph::folder_of;
use crate::recordings::Finding;
use crate::unjudged;
use crate::work::{CheckError, has_dot_folder, has_modules_folder};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use yaml_serde::Value;

const STRICT: [&str; 3] = ["strict-casts", "strict-inference", "strict-raw-types"];
const RULES: &str = "the rules under linter";
const LOOSE: &str = "loose-dart-package";

/// The settings files of the base or of the change.
struct Side<'a> {
    root: &'a Path,
    base: Option<&'a str>,
    changed: &'a BTreeSet<&'a str>,
    known: RefCell<BTreeMap<String, Option<Value>>>,
}

fn has_rule(settings: &Value) -> bool {
    match settings.get("linter").and_then(|one| one.get("rules")) {
        Some(Value::Sequence(rules)) => !rules.is_empty(),
        Some(Value::Mapping(rules)) => rules.values().any(|on| on.as_bool() != Some(false)),
        _ => false,
    }
}

impl Side<'_> {
    /// A file that is no YAML holds no settings, as for Dart.
    fn settings(&self, file: &str) -> Result<Option<Value>, CheckError> {
        if let Some(known) = self.known.borrow().get(file) {
            return Ok(known.clone());
        }
        let bytes = match self.base.filter(|_| self.changed.contains(file)) {
            Some(base) => git::file_at(self.root, base, file)?,
            None => git::read_project_file(self.root, file),
        };
        let settings = bytes.map(|bytes| yaml_serde::from_slice(&bytes).unwrap_or_default());
        let mut known = self.known.borrow_mut();
        known.insert(file.to_owned(), settings.clone());
        Ok(settings)
    }

    /// What the settings that count in a folder ask for.
    fn asked(&self, dir: &str) -> Result<BTreeSet<String>, CheckError> {
        let mut found = BTreeSet::new();
        let mut pending = Vec::new();
        for above in Path::new(dir).ancestors().filter_map(Path::to_str) {
            let file = graph::join(above, OPTIONS);
            if self.settings(&file)?.is_some() {
                pending.push(file);
                break;
            }
        }
        let mut seen = BTreeSet::new();
        while let Some(file) = pending.pop() {
            if !seen.insert(file.clone()) {
                continue;
            }
            let Some(settings) = self.settings(&file)? else {
                found.insert(file);
                continue;
            };
            let language = settings.get("analyzer").and_then(|one| one.get("language"));
            let is_on = |name: &&str| {
                language.and_then(|language| language.get(name)) == Some(&Value::Bool(true))
            };
            found.extend(
                STRICT
                    .iter()
                    .filter(|name| is_on(name))
                    .map(|&name| name.to_owned()),
            );
            if has_rule(&settings) {
                found.insert(RULES.to_owned());
            }
            for uri in list(settings.get("include"))
                .iter()
                .filter_map(Value::as_str)
            {
                match graph::local(Path::new(folder_of(&file)), uri) {
                    Some(path) if !uri.starts_with("package:") => pending.push(path),
                    _ => {
                        found.insert(uri.to_owned());
                    }
                }
            }
        }
        Ok(found)
    }
}

/// One line for each set of lints that folders with Dart files had at the base and lose in the change.
pub(crate) fn lost_lints(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Vec<String>, CheckError> {
    let changed: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    let is_hidden = |file: &str| has_dot_folder("", file) || has_modules_folder(file);
    if !changed
        .iter()
        .any(|file| file.ends_with(".yaml") && !is_hidden(file))
    {
        return Ok(Vec::new());
    }
    let side = |base| Side {
        root,
        base,
        changed: &changed,
        known: RefCell::default(),
    };
    let (before, now) = (side(Some(base)), side(None));
    let listed = git::tree_paths(root, ".")?;
    let all = listed
        .iter()
        .map(String::as_str)
        .chain(changed.iter().copied());
    let is_settings = |file: &&str| file.rsplit('/').next() == Some(OPTIONS) && !is_hidden(file);
    let mut found: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for file in all.filter(is_settings).collect::<BTreeSet<_>>() {
        let dir = folder_of(file);
        let has_dart = listed.iter().any(|file| {
            file.ends_with(".dart") && (dir.is_empty() || file.starts_with(&format!("{dir}/")))
        });
        if !has_dart {
            continue;
        }
        let now = now.asked(dir)?;
        let lost: Vec<String> = before.asked(dir)?.difference(&now).cloned().collect();
        if !lost.is_empty() {
            found.entry(lost.join(", ")).or_default().insert(file);
        }
    }
    let lines = found
        .iter()
        .filter_map(|(lost, files)| unjudged::lost_lints(lost, files));
    Ok(lines.collect())
}

/// Whether the settings that a package gives switch on the strict types, `None` when they cannot be read.
fn is_strict_in(root: &Path, dir: &str, uri: &str) -> Option<bool> {
    let mut pending = vec![uri.to_owned()];
    let mut seen = BTreeSet::new();
    while let Some(uri) = pending.pop() {
        let (package, inside) = uri.strip_prefix("package:")?.split_once('/')?;
        // These two of the Dart team hold rules alone.
        if ["lints", "flutter_lints"].contains(&package) || !seen.insert(uri.clone()) {
            continue;
        }
        let bytes = std::fs::read(package_folder(root, dir, package)?.join(inside)).ok()?;
        let settings: Value = yaml_serde::from_slice(&bytes).ok()?;
        let language = settings.get("analyzer").and_then(|one| one.get("language"));
        if language.and_then(|one| one.get(STRICT[0])) == Some(&Value::Bool(true)) {
            return Some(true);
        }
        for next in list(settings.get("include")) {
            let next = next.as_str()?;
            pending.push(if next.starts_with("package:") {
                next.to_owned()
            } else {
                let next = graph::local(Path::new(folder_of(inside)), next)?;
                format!("package:{package}/{next}")
            });
        }
    }
    Some(false)
}

/// The folder `lib` of a package, by the list that pub writes, or by the project's own manifests.
fn package_folder(root: &Path, dir: &str, package: &str) -> Option<PathBuf> {
    let listed = |above: &Path| {
        let place = root.join(above).join(super::CONFIG);
        let config: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&place).ok()?).ok()?;
        let packages = config.get("packages")?.as_array()?;
        let one = packages
            .iter()
            .find(|one| one.get("name").and_then(serde_json::Value::as_str) == Some(package))?;
        let text = |key| one.get(key).and_then(serde_json::Value::as_str);
        let folder = text("rootUri")?;
        let folder = match folder.strip_prefix("file://") {
            Some(folder) => PathBuf::from(folder),
            None => place.parent()?.join(folder),
        };
        Some(folder.join(text("packageUri").unwrap_or("lib/")))
    };
    let own = || {
        let manifests = git::tree_paths(root, ".").ok()?;
        let mut manifests = manifests
            .iter()
            .filter(|path| crate::work::base_name(path) == "pubspec.yaml");
        let manifest = manifests.find(|path| {
            let bytes = git::read_project_file(root, path);
            let manifest: Option<Value> =
                bytes.and_then(|bytes| yaml_serde::from_slice(&bytes).ok());
            manifest.is_some_and(|one| one.get("name").and_then(Value::as_str) == Some(package))
        })?;
        Some(root.join(folder_of(manifest)).join("lib"))
    };
    Path::new(dir).ancestors().find_map(listed).or_else(own)
}

/// The Dart packages that the change adds and that no settings hold to a strict type or to a set of rules.
pub(crate) fn loose_packages(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Vec<Finding>, CheckError> {
    let mut found = Vec::new();
    let is_one = |change: &&Change| crate::work::base_name(&change.path) == "pubspec.yaml";
    // A run over a whole commit has no new package.
    if base == git::EMPTY_TREE {
        return Ok(found);
    }
    let name_in = |bytes: &[u8]| {
        let manifest: Value = yaml_serde::from_slice(bytes).ok()?;
        manifest.get("name")?.as_str().map(str::to_owned)
    };
    let mut moved = BTreeSet::new();
    for gone in changes
        .iter()
        .filter(is_one)
        .filter(|change| change.deleted)
    {
        moved.extend(git::file_at(root, base, &gone.path)?.and_then(|bytes| name_in(&bytes)));
    }
    let changed: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    for path in changes.iter().filter(is_one).map(|change| &change.path) {
        let dir = folder_of(path);
        let is_own = crate::rules::production(path)
            && !has_dot_folder("", path)
            && !has_modules_folder(path)
            && !crate::foreign::is_foreign(root, path);
        // A moved package is as old as it was.
        let is_moved = || {
            let name = git::read_project_file(root, path).and_then(|bytes| name_in(&bytes));
            name.is_some_and(|name| moved.contains(&name))
        };
        if !is_own
            || is_moved()
            || git::file_at(root, base, path)?.is_some()
            || !git::tree_paths(root, dir)?
                .iter()
                .any(|file| file.ends_with(".dart"))
        {
            continue;
        }
        let side = Side {
            root,
            base: None,
            changed: &changed,
            known: RefCell::default(),
        };
        let asked = side.asked(dir)?;
        let has_rules = asked
            .iter()
            .any(|one| one == RULES || one.starts_with("package:"));
        let mut lacks = Vec::new();
        let is_strict = || {
            let mut packages = asked.iter().filter(|one| one.starts_with("package:"));
            packages.any(|uri| is_strict_in(root, dir, uri).unwrap_or(true))
        };
        if !asked.contains(STRICT[0]) && !is_strict() {
            lacks.push(format!("`{}: true` below `analyzer: language:`", STRICT[0]));
        }
        if !has_rules {
            lacks.push(
                "an `include:` of a set of rules, such as `package:lints/recommended.yaml`"
                    .to_owned(),
            );
        }
        if !lacks.is_empty() {
            found.push(Finding {
                file: path.clone(),
                line: 1,
                rule: LOOSE,
                message: format!(
                    "this new package lets a value of an unknown type pass as any other. Put into its {OPTIONS}: {}",
                    lacks.join(", and ")
                ),
            });
        }
    }
    Ok(found)
}
