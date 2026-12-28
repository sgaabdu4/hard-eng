//! The hosted packages of `pubspec.lock`, and what their registry says about one.
use super::rule::{Known, order};
use super::tree::{Found, From, Held, Kind, Tree};
use super::unread::NAMED;
use crate::analyzer::CONFIG;
use crate::packages::unix_seconds;
use crate::plain::{Object, first_of};
use crate::stack::find::split;
use crate::tools::named_roots;
use crate::version_only::number::Version;
use crate::version_only::{above, is_member, joined, yaml};
use crate::work::has_modules_folder;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;
use ureq::tls::TlsConfig;
use url::Url;

const MANIFEST: &str = "pubspec.yaml";
const LOCK: &str = "pubspec.lock";
const HERE: &str = "http://127.0.0.1:";
const CALL_TIME: Duration = Duration::from_secs(30);
const MOST_BYTES: u64 = 64 * 1024 * 1024;

/// The registry of a package, and the folder of the lock when other packages can keep it back.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Hosted {
    pub(super) registry: String,
    folder: Option<String>,
}

pub(super) fn read(tree: &Tree<'_>, found: &mut Found) {
    let is_lock = |file: &str| tree.files.iter().any(|one| one == file);
    let of_name = |name: &'static str| {
        let files = tree.files.iter().map(String::as_str);
        files.filter(move |file| split(file).1 == name && !has_modules_folder(file))
    };
    let has_lock = |file: &str| {
        is_lock(&joined(split(file).0, LOCK))
            || above(file, LOCK, is_lock).is_some()
                && tree.text(file).is_ok_and(|text| is_member(text.as_bytes()))
    };
    let open: Vec<&str> = of_name(MANIFEST).filter(|file| !has_lock(file)).collect();
    if !open.is_empty() {
        found.leave(format!(
            "{}: no {LOCK} holds its packages",
            first_of(&open, NAMED)
        ));
    }
    for lock in of_name(LOCK) {
        if let Err(why) = locked(tree, lock, found) {
            found.leave(format!("{lock}: it {why}"));
        }
    }
}

fn locked(tree: &Tree<'_>, lock: &str, found: &mut Found) -> Result<(), String> {
    let (held, _) = yaml::read(&tree.text(lock)?)?;
    let packages = held.get("packages").and_then(Value::as_object);
    for (name, entry) in packages.ok_or("holds no table of packages")? {
        let text = |field: &str| entry.get(field).and_then(Value::as_str);
        let Some(kind) = text("dependency").filter(|kind| kind.starts_with("direct")) else {
            continue;
        };
        let source = text("source").unwrap_or_default();
        if matches!(source, "sdk" | "path") {
            continue;
        }
        let described = entry.get("description").and_then(Value::as_object);
        let of_registry = |described: &Object| {
            let field = |name: &str| Some(described.get(name)?.as_str()?.to_owned());
            Some((field("name")?, field("url")?))
        };
        let hosted = described.and_then(of_registry).zip(text("version"));
        let Some(((real, registry), version)) = hosted.filter(|_| source == "hosted") else {
            found.leave(format!(
                "{lock}: {name} comes from {source}, and no registry orders its versions"
            ));
            continue;
        };
        // The project itself takes an overridden package in place of what the others ask for.
        let is_free = kind.contains("overridden");
        found.held.insert(Held {
            kind: Kind::Dart,
            name: real,
            file: lock.to_owned(),
            line: None,
            version: version.to_owned(),
            from: From::Pub(Hosted {
                registry,
                folder: (!is_free).then(|| split(lock).0.to_owned()),
            }),
            needs: BTreeSet::new(),
        });
    }
    Ok(())
}

#[derive(Deserialize)]
struct Info {
    name: String,
    latest: Release,
    versions: Vec<Release>,
}

#[derive(Deserialize)]
struct Release {
    version: String,
    published: Option<String>,
    #[serde(default)]
    retracted: bool,
}

fn answer(name: &str, body: &[u8]) -> Result<Known, String> {
    let info: Info = serde_json::from_slice(body)
        .map_err(|_| "the answer of the registry has a form that the program does not know")?;
    if info.name != name {
        return Err("the registry answered for another name".into());
    }
    let is_release = |text: &str| order(text).is_some_and(|version| version.is_release());
    let releases = info
        .versions
        .into_iter()
        .filter(|one| !one.retracted && is_release(&one.version));
    let date = |text: &str| u64::try_from(unix_seconds(text)?).ok();
    Ok(Known {
        latest: Some(info.latest.version),
        releases: releases
            .map(|one| (one.version, one.published.as_deref().and_then(date)))
            .collect(),
        ..Known::default()
    })
}

/// The registry of the lock file gave this package, so it knows the name already.
pub(super) fn ask(root: &Path, name: &str, all: &[&Held]) -> Result<Known, String> {
    let hosted = || {
        all.iter().filter_map(|one| match &one.from {
            From::Pub(hosted) => Some(hosted),
            From::Bun { .. } | From::Host { .. } | From::Tool(_) | From::Sdk => None,
        })
    };
    let registry = &hosted().next().ok_or("its registry is not known")?.registry;
    if hosted().any(|one| one.registry != *registry) {
        return Err("two lock files take it from two registries".into());
    }
    let mut known = answer(name, &fetched(registry, name)?)?;
    let mut limits = Vec::new();
    for folder in hosted().filter_map(|one| one.folder.as_deref()) {
        limits.extend(limits_of(root, folder, name));
    }
    known.releases.retain(|version, _| {
        order(version).is_some_and(|version| limits.iter().all(|limit| allows(limit, &version)))
    });
    let is_there = |latest: &String| known.releases.contains_key(latest);
    if !known.latest.as_ref().is_some_and(is_there) {
        let most = known.latest.as_deref().and_then(order);
        let below = known.releases.keys().filter_map(|text| {
            let version = order(text)?;
            most.as_ref()
                .is_some_and(|most| version <= *most)
                .then_some((version, text))
        });
        let highest = below.max_by(|(one, _), (other, _)| one.cmp(other));
        known.latest = highest.map(|(_, text)| text.clone()).or(known.latest);
    }
    Ok(known)
}

fn fetched(registry: &str, name: &str) -> Result<Vec<u8>, String> {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    if name.is_empty() || !name.bytes().all(is_plain) {
        return Err("its name has a character that the program does not send".into());
    }
    let is_here = registry.starts_with(HERE);
    let plain = Url::parse(registry).ok().filter(|url| {
        (url.scheme() == "https" || is_here)
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
    });
    let Some(url) = plain else {
        return Err(format!(
            "{LOCK} takes it from {registry}, and the program asks only a plain https address"
        ));
    };
    let address = format!("{}/api/packages/{name}", url.as_str().trim_end_matches('/'));
    get(&address, "the registry")
}

/// The answer of an address, which is a plain https one or on this machine. `who` is for the words of a failure.
pub(super) fn get(address: &str, who: &str) -> Result<Vec<u8>, String> {
    let is_here = address.starts_with(HERE);
    let mut config = ureq::Agent::config_builder()
        .https_only(!is_here)
        .http_status_as_error(false)
        .timeout_global(Some(CALL_TIME))
        .user_agent(concat!("hard-eng/", env!("CARGO_PKG_VERSION")));
    if is_here {
        config = config.proxy(None);
    }
    if let Some((_, roots)) = named_roots().map_err(|error| error.to_string())? {
        config = config.tls_config(TlsConfig::builder().root_certs(roots).build());
    }
    let agent: ureq::Agent = config.build().into();
    let failed = |error: ureq::Error| format!("{who} gave no answer: {error}");
    let mut response = agent.get(address).call().map_err(failed)?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(format!("{who} answered {status}"));
    }
    let body = response.body_mut().with_config().limit(MOST_BYTES);
    body.read_to_vec().map_err(failed)
}

/// What the other resolved packages ask of this one. Dart takes one version of a package for the
/// whole project, and the Flutter SDK names some of them exactly. The files of the project itself
/// ask for nothing here, because the project can change them.
fn limits_of(root: &Path, folder: &str, name: &str) -> Vec<String> {
    let list = root.join(folder).join(CONFIG);
    let Some(config) = std::fs::read(&list)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    else {
        return Vec::new();
    };
    let base = Url::from_file_path(&list).ok();
    let place = |entry: &Value| -> Option<PathBuf> {
        let uri = base.as_ref()?.join(entry.get("rootUri")?.as_str()?).ok()?;
        let place = uri.to_file_path().ok()?.canonicalize().ok()?;
        (!place.starts_with(root)).then_some(place)
    };
    let packages = config.get("packages").and_then(Value::as_array);
    let places = packages.into_iter().flatten().filter_map(place);
    let limit = |place: PathBuf| -> Option<String> {
        let text = std::fs::read_to_string(place.join(MANIFEST)).ok()?;
        let (spec, _) = yaml::read(&text).ok()?;
        let asked = spec.get("dependencies")?.get(name)?;
        let range = asked.as_str().or_else(|| asked.get("version")?.as_str());
        range.map(str::to_owned)
    };
    places.filter_map(limit).collect()
}

/// If the range of a `pubspec.yaml` holds the version. One that is not understood keeps nothing back.
fn allows(range: &str, version: &Version) -> bool {
    let mut rest = range.trim();
    if rest == "any" {
        return true;
    }
    while !rest.is_empty() {
        let signs = [">=", "<=", ">", "<", "^"];
        let sign = signs.into_iter().find(|sign| rest.starts_with(sign));
        let after = rest.get(sign.map_or(0, str::len)..).unwrap_or_default();
        let after = after.trim_start();
        let end = after
            .find(|c: char| c.is_whitespace() || "<>^".contains(c))
            .unwrap_or(after.len());
        let text = after.get(..end).unwrap_or_default();
        rest = after.get(end..).unwrap_or_default().trim_start();
        let Some(bound) = order(text) else {
            return true;
        };
        let is_in = match sign {
            Some(">=") => *version >= bound,
            Some("<=") => *version <= bound,
            Some(">") => *version > bound,
            Some("<") => *version < bound,
            Some(_) => *version >= bound && version.stays_in_caret() == bound.stays_in_caret(),
            None => *version == bound,
        };
        if !is_in {
            return false;
        }
    }
    true
}
