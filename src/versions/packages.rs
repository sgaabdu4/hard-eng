//! The packages of `package.json` and `bun.lock`, and what the registry says about one.
use super::rule::{Known, order};
use super::tree::{Found, From, Held, Kind, Tree};
use crate::packages::{tool, unix_seconds};
use crate::plain::{self, Object};
use crate::registry;
use crate::version_only::bun_lock::{Entered, direct, disagrees, entered};
use crate::version_only::{above, joined, split};
use crate::work::{has_modules_folder, os};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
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
                found
                    .unread
                    .insert(format!("{file}: no {LOCK} holds its packages"));
            }
        }
    }
    for (lock, manifests) in projects {
        if let Err(why) = project(tree, &lock, &manifests, found) {
            found.unread.insert(format!("{lock}: it {why}"));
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
                found.unread.insert(format!("{file}: it {why}"));
            }
            Ok(manifest) => match disagrees(&held, folder, &manifest) {
                Some(why) => {
                    found
                        .unread
                        .insert(format!("{file}: {lock} {why}. {REPAIR}"));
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
            Some(entry) => add(entry, &one.name, file, top, found),
            None => {
                let name = &one.name;
                found
                    .unread
                    .insert(format!("{file}: {lock} holds no version of {name}"));
            }
        }
    }
    if !known.contains_key("") {
        return Ok(());
    }
    let overrides = held.get("overrides").and_then(Value::as_object);
    for (name, value) in overrides.into_iter().flatten() {
        if !value.is_string() {
            found.unread.insert(format!(
                "{root}: the override {name} holds other overrides, and they are not read"
            ));
            continue;
        }
        for entry in entered(&held, name)? {
            add(entry, name, &root, top, found);
        }
    }
    Ok(())
}

fn add(entry: Entered, name: &str, file: &str, folder: &str, found: &mut Found) {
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
            version: source,
            from: From::Bun {
                folder: folder.to_owned(),
                elsewhere: registry::elsewhere(&address),
            },
        });
        return;
    }
    let is_own = ["workspace:", "root:", "link:"]
        .iter()
        .any(|start| source.starts_with(start));
    if !is_own {
        found.unread.insert(format!(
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
    bun: &Path,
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
    let run = tool(bun, folder, &os(&question(name)))
        .output()
        .map_err(|error| format!("Bun cannot start: {}", error.kind()))?;
    if !run.status.success() {
        let said = String::from_utf8(run.stderr).unwrap_or_default();
        return Err(format!("the registry gave no answer: {}", cause(&said)));
    }
    answer(name, &String::from_utf8(run.stdout).unwrap_or_default())
}

/// The first words of Bun without an address, because that can hold a password.
fn cause(said: &str) -> &str {
    let line = said.lines().map(str::trim).find(|line| !line.is_empty());
    let words = line.unwrap_or("Bun said nothing");
    let words = words.split_once("http").map_or(words, |(words, _)| words);
    words.trim_end_matches([' ', ':', '"', '\''])
}
