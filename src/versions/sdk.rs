//! The Flutter or Dart SDK that `hard-eng.json` names, and what the list of its releases says.
use super::dart::get;
use super::rule::Known;
use super::tree::{Forced, Found, From, Held, Kind, Tree};
use crate::packages::unix_seconds;
use crate::plain;
use crate::project::{FILE, is_release};
use crate::stack::find::split;
use crate::version_only::sdk::{NAMES, version};
use crate::work::has_modules_folder;
use serde::Deserialize;
use std::collections::BTreeMap;
use url::form_urlencoded::byte_serialize;

const HOST: &str = "https://storage.googleapis.com";
const FLUTTER: &str = "flutter_infra_release/releases/releases_linux.json";
const DART: &str = "dart-archive/channels/stable/release";
const DART_LIST: &str = "storage/v1/b/dart-archive/o?prefix=channels/stable/release/&matchGlob=channels/stable/release/*/VERSION&fields=items(name,timeCreated),nextPageToken&maxResults=1000";
/// A list that never ends is stopped here. All releases of 2026 are on three.
const PAGES: usize = 50;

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
                    forced: Forced::default(),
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

pub(super) fn ask(name: &str) -> Result<Known, String> {
    if name == "flutter" { flutter() } else { dart() }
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
struct Page {
    #[serde(default)]
    items: Vec<Stored>,
    #[serde(rename = "nextPageToken")]
    next: Option<String>,
}

#[derive(Deserialize)]
struct Stored {
    name: String,
    #[serde(rename = "timeCreated")]
    created: String,
}

#[derive(Deserialize)]
struct Latest {
    version: String,
}

/// The day of a release is the one on which its file came. The `date` in the file is that of the build, days before.
fn dart() -> Result<Known, String> {
    let latest: Latest = asked(&format!("{DART}/latest/VERSION"))?;
    let mut releases = BTreeMap::new();
    let mut next = String::new();
    for _ in 0..PAGES {
        let page: Page = asked(&format!("{DART_LIST}{next}"))?;
        for one in page.items {
            let folder = one.name.strip_suffix("/VERSION").unwrap_or_default();
            let version = split(folder).1;
            if is_release(version) {
                releases.insert(version.to_owned(), second(&one.created));
            }
        }
        let Some(token) = page.next else {
            return Ok(Known {
                latest: Some(latest.version),
                releases,
                ..Known::default()
            });
        };
        let token: String = byte_serialize(token.as_bytes()).collect();
        next = format!("&pageToken={token}");
    }
    Err(format!("the list of releases has more than {PAGES} pages"))
}
