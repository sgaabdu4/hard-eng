//! The Flutter or Dart SDK that `hard-eng.json` names, and what the list of its releases says.
use super::dart::get;
use super::rule::{Known, order};
use super::tree::{Found, From, Held, Kind, Tree};
use crate::packages::unix_seconds;
use crate::plain;
use crate::project::{FILE, is_release};
use crate::stack::find::split;
use crate::version_only::sdk::{NAMES, version};
use crate::work::has_modules_folder;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const HOST: &str = "https://storage.googleapis.com";
const FLUTTER: &str = "flutter_infra_release/releases/releases_linux.json";
const DART: &str = "dart-archive/channels/stable/release";
const DART_LIST: &str =
    "storage/v1/b/dart-archive/o?prefix=channels/stable/release/&delimiter=/&fields=prefixes";
/// The newest releases of Dart whose day is asked for, each with a request of its own.
const DATED: usize = 10;

pub(super) fn read(tree: &Tree<'_>, found: &mut Found) {
    let files = tree
        .files
        .iter()
        .filter(|file| split(file).1 == FILE && !has_modules_folder(file));
    for file in files {
        let settings = tree
            .text(file)
            .and_then(|text| plain::object(&text).map_err(|why| format!("cannot be read: {why}")));
        let settings = match settings {
            Ok(settings) => settings,
            Err(why) => {
                found.leave(format!("{file}: it {why}"));
                continue;
            }
        };
        for name in NAMES {
            if let Some(version) = version(&settings, name) {
                found.held.insert(Held {
                    kind: Kind::Sdk,
                    name: name.to_owned(),
                    file: file.clone(),
                    line: None,
                    version: version.to_owned(),
                    from: From::Sdk,
                    needs: BTreeSet::new(),
                });
            }
        }
    }
}

fn host() -> String {
    #[cfg(debug_assertions)]
    if let Ok(given) = std::env::var("HARD_ENG_TEST_SDKS") {
        return given;
    }
    HOST.to_owned()
}

fn asked<T: for<'de> Deserialize<'de>>(path: &str) -> Result<T, String> {
    let body = get(&format!("{}/{path}", host()), "the list of releases")?;
    serde_json::from_slice(&body)
        .map_err(|_| "the list of releases has a form that the program does not know".to_owned())
}

pub(super) fn ask(name: &str, held: &[&Held]) -> Result<Known, String> {
    if name == "flutter" {
        flutter()
    } else {
        dart(held)
    }
}

#[derive(Deserialize)]
struct Flutter {
    current_release: BTreeMap<String, String>,
    releases: Vec<Release>,
}

#[derive(Deserialize)]
struct Release {
    hash: String,
    channel: String,
    version: String,
    dart_sdk_arch: Option<String>,
    release_date: String,
}

fn second(date: &str) -> Option<u64> {
    u64::try_from(unix_seconds(date)?).ok()
}

/// The same releases that the workflow of install can take.
fn flutter() -> Result<Known, String> {
    let list: Flutter = asked(FLUTTER)?;
    let newest = list.current_release.get("stable");
    let stable = list.releases.iter().filter(|one| {
        let arch = one.dart_sdk_arch.as_deref();
        one.channel == "stable" && arch.is_none_or(|arch| arch == "x64") && is_release(&one.version)
    });
    let mut known = Known::default();
    for one in stable {
        if Some(&one.hash) == newest {
            known.latest = Some(one.version.clone());
        }
        let day = second(&one.release_date);
        known.releases.insert(one.version.clone(), day);
    }
    Ok(known)
}

#[derive(Deserialize)]
struct Folders {
    prefixes: Vec<String>,
}

#[derive(Deserialize)]
struct Dated {
    date: String,
    version: String,
}

fn dart(held: &[&Held]) -> Result<Known, String> {
    let latest: Dated = asked(&format!("{DART}/latest/VERSION"))?;
    let lowest = held.iter().filter_map(|one| order(&one.version)).min();
    let folders: Folders = asked(DART_LIST)?;
    let mut newer: Vec<_> = folders
        .prefixes
        .iter()
        .filter_map(|folder| folder.trim_end_matches('/').rsplit('/').next())
        .filter(|version| is_release(version))
        .filter_map(|version| Some((order(version)?, version)))
        .filter(|(version, _)| Some(version) > lowest.as_ref())
        .collect();
    newer.sort();
    let mut releases = BTreeMap::new();
    for (_, version) in newer.iter().rev().take(DATED) {
        let one: Dated = asked(&format!("{DART}/{version}/VERSION"))?;
        let day = second(&format!("{}T00:00:00Z", one.date));
        releases.insert((*version).to_owned(), day);
    }
    Ok(Known {
        latest: Some(latest.version),
        releases,
        ..Known::default()
    })
}
