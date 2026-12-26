//! Whether the resolved packages are still those that the manifests name.

use super::{OVERRIDES, PUBSPEC, Scope, read_manifest};
use crate::analyzer::{self, Sdk};
use crate::git::Change;
use crate::graph;
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::work::base_name;
use crate::work::{self, CheckError, io};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use yaml_serde::Value;

const MANIFESTS: [&str; 3] = [PUBSPEC, OVERRIDES, "pubspec.lock"];
const HEAD: usize = 2;
pub(crate) const PUB_VARIABLES: [&str; 2] = ["PUB_CACHE", "PUB_HOSTED_URL"];

pub(super) fn manifests(changes: &[Change]) -> BTreeSet<String> {
    let paths = changes.iter().map(|change| &change.path);
    paths
        .filter(|path| MANIFESTS.contains(&base_name(path)))
        .cloned()
        .collect()
}

fn written(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

pub(crate) fn is_member(root: &Path, dir: &str) -> Result<bool, CheckError> {
    let spec = read_manifest(root, dir)?;
    Ok(spec.get("resolution").and_then(Value::as_str) == Some("workspace"))
}

/// What pub says when the manifests do not fit the lock. It writes nothing and asks no server.
fn refusal(sdk: &Sdk, dir: &Path) -> Result<Option<String>, CheckError> {
    let mut command = work::tool_command(&sdk.dart(), dir);
    command.args(["--suppress-analytics", "pub", "get", "--offline"]);
    command.args(["--dry-run", "--enforce-lockfile", "--no-example"]);
    for name in PUB_VARIABLES {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let done = crate::booking::output(&mut command, std::process::Stdio::null()).map_err(io)?;
    if done.status.success() {
        return Ok(None);
    }
    Ok(Some(first_lines(&done.stderr)))
}

/// The start of what pub says.
pub(crate) fn first_lines(stderr: &[u8]) -> String {
    let said = crate::git::escaped(stderr);
    let lines = said.lines().map(str::trim).filter(|line| !line.is_empty());
    let why = lines.take(HEAD).collect::<Vec<_>>().join(" ");
    if why.is_empty() {
        "dart pub get names no reason.".to_owned()
    } else {
        why
    }
}

impl Scope {
    /// Pub takes up to a second, so its yes is kept for the same manifests and the same resolved packages.
    fn refusal(
        &self,
        root: &Path,
        place: &str,
        sdk: &Sdk,
        store: Option<&Store>,
    ) -> Result<Option<String>, CheckError> {
        let own = MANIFESTS.into_iter().chain([analyzer::CONFIG]);
        let files = self.packages.iter().map(String::as_str).chain([place]);
        let files = files.flat_map(|dir| own.clone().map(move |name| root.join(dir).join(name)));
        let read = |file: PathBuf| fs::read(file).ok().map(|bytes| sha256_hex(&bytes));
        let outside = analyzer::outside_packages(&root.join(place)).into_iter();
        let outside = outside.map(|(_, folder)| folder.join(PUBSPEC));
        let parts: Vec<Option<String>> = files.chain(outside).map(read).collect();
        let folder = root.join(place);
        let named = PUB_VARIABLES.map(std::env::var_os);
        let version = sdk.version()?;
        let build = env!("PROGRAM_BUILD");
        let key = format!("pub 1 {build} {version} {folder:?} {named:?} {parts:?}");
        let key = sha256_hex(key.as_bytes());
        if store.is_some_and(|store| matches!(store.lookup(&key), Lookup::Report(_))) {
            return Ok(None);
        }
        let refusal = refusal(sdk, &folder)?;
        if let (Some(store), None) = (store, &refusal) {
            let _ = store.save_report(&key, b"fits");
        }
        Ok(refusal)
    }

    /// Why the jobs would judge other packages than a clean copy of the project has, or none.
    pub(crate) fn stale(
        &self,
        root: &Path,
        sdk: &Sdk,
        store: Option<&Store>,
    ) -> Result<Option<String>, CheckError> {
        let mut places = BTreeSet::new();
        let mut asked = BTreeSet::new();
        for dir in self.started() {
            let mut above = Path::new(dir).ancestors().filter_map(Path::to_str);
            let list = |dir: &str| root.join(dir).join(analyzer::CONFIG);
            let Some(holder) = above.find(|dir| list(dir).is_file()) else {
                continue;
            };
            let place = if is_member(root, dir)? { holder } else { dir };
            places.insert(place);
            let own = [dir, place].map(|dir| MANIFESTS.map(|name| graph::join(dir, name)));
            let own = own.as_flattened();
            let resolved = written(&list(holder));
            if own.iter().any(|file| self.manifests.contains(file))
                || own
                    .iter()
                    .chain(&self.manifests)
                    .any(|file| written(&root.join(file)) > resolved)
            {
                asked.insert(place);
            }
        }
        for place in places {
            let dir = root.join(place);
            let why = match asked.contains(place) {
                true => self.refusal(root, place, sdk, store)?,
                false => None,
            };
            if let Some(why) = why.or_else(|| analyzer::unlike_lock(&dir)) {
                return Ok(Some(format!(
                    "the resolved packages of {} do not fit its {PUBSPEC}: {why} Next step: run dart pub get or flutter pub get there.",
                    graph::shown(place)
                )));
            }
        }
        Ok(None)
    }
}
