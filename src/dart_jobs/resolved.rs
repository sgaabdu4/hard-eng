//! Whether the resolved packages are still those that the manifests name.

use super::{OVERRIDES, PUBSPEC, Scope, name, read_manifest};
use crate::analyzer::{self, Sdk};
use crate::git::Change;
use crate::graph;
use crate::work::{self, CheckError, io};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;
use yaml_serde::Value;

const MANIFESTS: [&str; 3] = [PUBSPEC, OVERRIDES, "pubspec.lock"];
const HEAD: usize = 2;

pub(super) fn manifests(changes: &[Change]) -> BTreeSet<String> {
    let paths = changes.iter().map(|change| &change.path);
    paths
        .filter(|path| MANIFESTS.contains(&name(path)))
        .cloned()
        .collect()
}

fn written(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

fn is_member(root: &Path, dir: &str) -> Result<bool, CheckError> {
    let spec = read_manifest(root, dir)?;
    Ok(spec.get("resolution").and_then(Value::as_str) == Some("workspace"))
}

/// What pub says when the manifests do not fit the lock. It writes nothing and asks no server.
fn refusal(sdk: &Sdk, dir: &Path) -> Result<Option<String>, CheckError> {
    let mut command = work::tool_command(&sdk.dart(), dir);
    command.args(["--suppress-analytics", "pub", "get", "--offline"]);
    command.args(["--dry-run", "--enforce-lockfile", "--no-example"]);
    for name in ["PUB_CACHE", "PUB_HOSTED_URL"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let done = command.output().map_err(io)?;
    if done.status.success() {
        return Ok(None);
    }
    let said = crate::check::escaped_output(&done.stderr);
    let lines = said.lines().map(str::trim).filter(|line| !line.is_empty());
    let why = lines.take(HEAD).collect::<Vec<_>>().join(" ");
    Ok(Some(if why.is_empty() {
        "dart pub get names no reason.".to_owned()
    } else {
        why
    }))
}

impl Scope {
    /// Why the jobs would judge other packages than a clean copy of the project has, or none.
    pub(crate) fn stale(&self, root: &Path, sdk: &Sdk) -> Result<Option<String>, CheckError> {
        let mut places = BTreeSet::new();
        let mut asked = BTreeSet::new();
        for dir in &self.picked {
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
                true => refusal(sdk, &dir)?,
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
