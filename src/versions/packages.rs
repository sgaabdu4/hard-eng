//! The packages of `package.json` and `bun.lock`, and what the registry says about one.
use super::bun::{self, QUESTION};
use super::manifest::plain_version;
use super::rule::{Known, order};
use super::tree::{Forced, Found, From, Held, Kind, Tree};
use crate::packages::{tool, unix_seconds};
use crate::plain::{self, Object};
use crate::registry;
use crate::stack::find::split;
use crate::version_only::bun_lock::{Entered, Need, direct, disagrees, entered, takers};
use crate::version_only::number::{SIGNS, fits, split as split_range};
use crate::version_only::overrides::{package, resolved};
use crate::version_only::{above, joined};
use crate::work::{has_modules_folder, os};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MANIFEST: &str = "package.json";
const LOCK: &str = "bun.lock";
const REPAIR: &str = "Next step: bun install";

pub(super) fn read(tree: &Tree<'_>, found: &mut Found) {
    let is_lock = |file: &str| tree.files.iter().any(|one| one == file);
    let mut projects: BTreeMap<String, Vec<(&str, &str)>> = BTreeMap::new();
    let manifests = tree
        .files
        .iter()
        .filter(|file| split(file).1 == MANIFEST && !has_modules_folder(file));
    for file in manifests {
        match above(file, LOCK, is_lock) {
            Some((lock, folder)) => projects.entry(lock).or_default().push((file, folder)),
            None => {
                found.leave(format!("{file}: no {LOCK} holds its packages"));
            }
        }
    }
    for (lock, manifests) in projects {
        if let Err(why) = project(tree, &lock, &manifests, found) {
            found.leave(format!("{lock}: it {why}"));
        }
    }
}

fn object(tree: &Tree<'_>, file: &str) -> Result<Object, String> {
    plain::object(&tree.text(file)?).map_err(|why| format!("cannot be read: {why}"))
}

fn project(
    tree: &Tree<'_>,
    lock: &str,
    manifests: &[(&str, &str)],
    found: &mut Found,
) -> Result<(), String> {
    let held = object(tree, lock)?;
    let top = split(lock).0;
    let mut known: BTreeMap<&str, &str> = BTreeMap::new();
    for (file, folder) in manifests {
        match object(tree, file) {
            Err(why) => {
                found.leave(format!("{file}: it {why}"));
            }
            Ok(manifest) => match disagrees(&held, folder, &manifest) {
                Some(why) => {
                    found.leave(format!("{file}: {lock} {why}. {REPAIR}"));
                }
                None => {
                    known.insert(folder, file);
                }
            },
        }
    }
    let root = joined(top, MANIFEST);
    for one in direct(&held)? {
        let Some(file) = known.get(one.folder.as_str()) else {
            continue;
        };
        let file = if one.range.starts_with("catalog:") {
            &root
        } else {
            *file
        };
        match one.held {
            Some(entry) => add(entry, (&one.name, Forced::default()), (file, top), found),
            None => {
                let name = &one.name;
                found.leave(format!("{file}: {lock} holds no version of {name}"));
            }
        }
    }
    if !known.contains_key("") {
        return Ok(());
    }
    let manifest = object(tree, &root).ok();
    let overrides = held.get("overrides").and_then(Value::as_object);
    for (key, value) in overrides.into_iter().flatten() {
        if value
            .as_object()
            .is_none_or(|own| own.keys().any(|key| key != "."))
            && !value.is_string()
        {
            found.leave(format!(
                "{root}: the override {key} holds other overrides, and they are not read"
            ));
        }
        // The lock holds an override for some versions as an object with this one key.
        let Some(value) = value.as_str().or_else(|| value.get(".")?.as_str()) else {
            continue;
        };
        let Some((name, is_whole)) = package(key) else {
            found.leave(format!(
                "{root}: the override {key} has a form that is not read"
            ));
            continue;
        };
        let mut entries = entered(&held, name)?;
        // The lock writes both forms of an override as an object, so the package file is asked.
        let is_text = manifest.as_ref().is_some_and(|file| {
            ["overrides", "resolutions"].iter().any(|table| {
                let own = file.get(*table).and_then(|table| table.get(key));
                own.is_some_and(Value::is_string)
            })
        });
        let mut can_move = true;
        if !is_whole {
            let value = resolved(&held, name, value);
            let (real, range) = match value.strip_prefix("npm:") {
                Some(alias) => {
                    let parts = alias.rsplit_once('@').filter(|(real, _)| !real.is_empty());
                    parts.unwrap_or((alias, ""))
                }
                None => (name, value),
            };
            entries.retain(|entry| entry.name == real);
            let takes = |entry: &Entered| fits(range, &order(&entry.source)?);
            if entries.iter().any(|entry| takes(entry).is_none()) {
                found.leave(format!(
                    "{root}: the override {key} gives {value}, and which entry of {lock} that is, is not read"
                ));
                continue;
            }
            entries.retain(|entry| takes(entry) == Some(true));
            can_move = is_text && plain_version(range).is_some();
        }
        if entries.is_empty() {
            found.note(format!(
                "override {key} in {root}: {lock} holds no package that it gives a version, so it changes nothing. Next step: remove it"
            ));
        } else if !can_move {
            found.leave(format!(
                "{root}: the override {key} gives {value} in a form that no move can write"
            ));
            continue;
        }
        for entry in entries {
            // The key and the users name versions of another package than an alias gives.
            let takers = takers(&held, name, &entry.source)?;
            for need in takers
                .needs
                .iter()
                .filter(|need| entry.name == name && asks_higher(need, &entry))
            {
                found.note(format!(
                    "override {key} in {root}: it gives {} the version {}, and that package asks for {}",
                    need.owner, entry.source, need.range
                ));
            }
            let needs = if takers.is_own {
                BTreeSet::new()
            } else {
                takers.needs
            };
            let forced = if entry.name == name {
                let versions = key.get(name.len() + 1..).unwrap_or_default().to_owned();
                Forced { needs, versions }
            } else {
                Forced::default()
            };
            add(entry, (name, forced), (&root, top), found);
        }
    }
    Ok(())
}

fn asks_higher(need: &Need, entry: &Entered) -> bool {
    let lowest = order(split_range(&need.range, &SIGNS).1);
    lowest.is_some_and(|lowest| order(&entry.source).is_some_and(|given| given < lowest))
}

fn add(
    entry: Entered,
    (name, forced): (&str, Forced),
    (file, folder): (&str, &str),
    found: &mut Found,
) {
    let Entered {
        name: real,
        source,
        address,
    } = entry;
    if let Some(address) = address {
        found.held.insert(Held {
            kind: Kind::Package,
            name: real,
            file: file.to_owned(),
            line: None,
            version: source,
            from: From::Bun {
                folder: folder.to_owned(),
                elsewhere: registry::elsewhere(&address),
            },
            forced,
        });
        return;
    }
    let is_own = ["workspace:", "root:", "link:"]
        .iter()
        .any(|start| source.starts_with(start));
    if !is_own {
        found.leave(format!(
            "{file}: {name} comes from {source}, and no registry orders its versions"
        ));
    }
}

#[derive(Deserialize)]
struct Info {
    name: String,
    versions: Vec<String>,
    #[serde(rename = "dist-tags")]
    tags: BTreeMap<String, String>,
    #[serde(default)]
    time: BTreeMap<String, Value>,
}

/// The arguments of the pinned Bun. A cached answer can hide a new release.
fn question(name: &str) -> [&str; 4] {
    ["info", name, "--json", "--no-cache"]
}

/// `report` is what the pinned Bun prints for `question`.
fn answer(name: &str, report: &str) -> Result<Known, String> {
    let info: Info = serde_json::from_str(report)
        .map_err(|_| "the answer of the registry has a form that the program does not know")?;
    if info.name != name {
        return Err("the registry answered for another name".into());
    }
    let date = |version: &str| {
        let at = unix_seconds(info.time.get(version)?.as_str()?)?;
        u64::try_from(at).ok()
    };
    let releases = info
        .versions
        .iter()
        .filter(|version| order(version).is_some_and(|version| version.is_release()));
    Ok(Known {
        latest: info.tags.get("latest").cloned(),
        releases: releases
            .map(|version| (version.clone(), date(version)))
            .collect(),
        ..Known::default()
    })
}

/// `registry` is the one that Bun asks. The public one does not get the name of a package that
/// the lock takes from another place.
pub(super) fn ask(
    program: &Path,
    folder: &Path,
    (name, elsewhere): (&str, Option<&str>),
    registry: &Result<String, String>,
) -> Result<Known, String> {
    let registry = registry.as_ref().map_err(Clone::clone)?;
    if let Some(host) = elsewhere
        && registry::is_public(registry)
    {
        return Err(format!(
            "{LOCK} takes it from {host}, and the Bun settings here name no registry for it, so its name would go to {}. Next step: name its registry in .npmrc or bunfig.toml",
            registry::PUBLIC
        ));
    }
    if name.starts_with('-') {
        return Err("its name starts like a flag".into());
    }
    let run = bun::run(tool(program, folder, &os(&question(name))), QUESTION)?;
    if !run.status.success() {
        let said = String::from_utf8(run.stderr).unwrap_or_default();
        return Err(format!("the registry gave no answer: {}", cause(&said)));
    }
    answer(name, &String::from_utf8(run.stdout).unwrap_or_default())
}

/// The first line of Bun that is no warning. The caller takes the login out of an address.
fn cause(said: &str) -> &str {
    let mut lines = said.lines().map(str::trim).filter(|line| !line.is_empty());
    let first = lines.clone().find(|line| !line.starts_with("warn"));
    first
        .or_else(|| lines.next_back())
        .unwrap_or("Bun said nothing")
}
