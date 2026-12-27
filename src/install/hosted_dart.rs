//! The steps that give the hosted machine the Dart or Flutter SDK and the packages of each Dart package.

use super::pin::Step;
use super::{InstallError, failed};
use crate::covered::project_path;
use crate::dart_jobs::{self, SECTIONS, is_below, read_manifest};
use crate::flutter_version::{self, Stated};
use crate::git::{self, shell_word};
use crate::graph;
use crate::project::{self, Project, is_release};
use std::collections::BTreeSet;
use std::path::Path;
use yaml_serde::Value;

const LOCK: &str = "pubspec.lock";
const GET: &str = "Get the Dart packages of the project";
/// The place outlives the job on a machine of the owner that keeps the tool cache of the runner.
const FLUTTER: &str = r#"releases=https://storage.googleapis.com/flutter_infra_release/releases
place="${RUNNER_TOOL_CACHE:-$RUNNER_TEMP}/hard-eng-flutter-@VERSION@"
new="$place.new-${RUNNER_NAME:-one}"
if [ ! -x "$place/flutter/bin/flutter" ]; then
  curl -fsSL --retry 3 -o "$RUNNER_TEMP/flutter-releases.json" "$releases/releases_linux.json"
  found=$(jq -r 'first(.releases[] | select(.version == "@VERSION@" and .channel == "stable" and (.dart_sdk_arch // "x64") == "x64")) | .sha256 + " " + .archive' "$RUNNER_TEMP/flutter-releases.json")
  if [ -z "$found" ]; then echo "Flutter @VERSION@ is no stable x64 release in $releases/releases_linux.json" >&2; exit 1; fi
  read -r sum archive <<<"$found"
  curl -fsSL --retry 3 -o "$RUNNER_TEMP/flutter.tar.xz" "$releases/$archive"
  echo "$sum  $RUNNER_TEMP/flutter.tar.xz" | sha256sum -c -
  rm -rf "$new"
  mkdir -p "$new"
  tar --no-same-owner -xf "$RUNNER_TEMP/flutter.tar.xz" -C "$new"
  rm "$RUNNER_TEMP/flutter.tar.xz"
  # Another runner of this machine can have been first.
  if [ -x "$place/flutter/bin/flutter" ]; then rm -rf "$new"; else rm -rf "$place" && mv "$new" "$place"; fi
fi
echo "$place/flutter/bin" >>"$GITHUB_PATH"
"$place/flutter/bin/flutter" --disable-analytics"#;
const FLUTTER_MAC: &str = r#"releases=https://storage.googleapis.com/flutter_infra_release/releases
place="${RUNNER_TOOL_CACHE:-$RUNNER_TEMP}/hard-eng-flutter-@VERSION@"
case "$(uname -m)" in arm64) arch=arm64 ;; *) arch=x64 ;; esac
# The image of a machine can hold it where the action subosito/flutter-action keeps it.
held="${RUNNER_TOOL_CACHE:-$RUNNER_TEMP}/flutter/stable-@VERSION@-$arch"
if [ ! -x "$place/flutter/bin/flutter" ] && [ -x "$held/flutter/bin/flutter" ]; then place="$held"; fi
new="$place.new-${RUNNER_NAME:-one}"
if [ ! -x "$place/flutter/bin/flutter" ]; then
  curl -fsSL --retry 3 -o "$RUNNER_TEMP/flutter-releases.json" "$releases/releases_macos.json"
  found=$(jq -r --arg arch "$arch" 'first(.releases[] | select(.version == "@VERSION@" and .channel == "stable" and (.dart_sdk_arch // "x64") == $arch)) | .sha256 + " " + .archive' "$RUNNER_TEMP/flutter-releases.json")
  if [ -z "$found" ]; then echo "Flutter @VERSION@ is no stable $arch release in $releases/releases_macos.json" >&2; exit 1; fi
  read -r sum archive <<<"$found"
  curl -fsSL --retry 3 -o "$RUNNER_TEMP/flutter.zip" "$releases/$archive"
  echo "$sum  $RUNNER_TEMP/flutter.zip" | shasum -a 256 -c -
  rm -rf "$new"
  mkdir -p "$new"
  unzip -q "$RUNNER_TEMP/flutter.zip" -d "$new"
  rm "$RUNNER_TEMP/flutter.zip"
  # Another runner of this machine can have been first.
  if [ -x "$place/flutter/bin/flutter" ]; then rm -rf "$new"; else rm -rf "$place" && mv "$new" "$place"; fi
fi
echo "$place/flutter/bin" >>"$GITHUB_PATH"
"$place/flutter/bin/flutter" --disable-analytics"#;
const DART: &str = r#"release=https://storage.googleapis.com/dart-archive/channels/stable/release/@VERSION@/sdk
zip=dartsdk-linux-x64-release.zip
place="${RUNNER_TOOL_CACHE:-$RUNNER_TEMP}/hard-eng-dart-@VERSION@"
new="$place.new-${RUNNER_NAME:-one}"
if [ ! -x "$place/dart-sdk/bin/dart" ]; then
  curl -fsSL --retry 3 -o "$RUNNER_TEMP/$zip" "$release/$zip"
  curl -fsSL --retry 3 -o "$RUNNER_TEMP/$zip.sha256sum" "$release/$zip.sha256sum"
  (cd "$RUNNER_TEMP" && sha256sum -c "$zip.sha256sum")
  rm -rf "$new"
  mkdir -p "$new"
  unzip -q "$RUNNER_TEMP/$zip" -d "$new"
  rm "$RUNNER_TEMP/$zip"
  # Another runner of this machine can have been first.
  if [ -x "$place/dart-sdk/bin/dart" ]; then rm -rf "$new"; else rm -rf "$place" && mv "$new" "$place"; fi
fi
echo "$place/dart-sdk/bin" >>"$GITHUB_PATH"
"$place/dart-sdk/bin/dart" --disable-analytics"#;

/// The steps for the machine of `check` and `verify`, and those for a Mac.
#[derive(Default)]
pub(super) struct Steps {
    pub(super) linux: Vec<Step>,
    pub(super) mac: Vec<Step>,
}

/// Nothing for a project with no Dart package, or why the steps cannot be written.
pub(super) fn steps(
    root: &Path,
    project: Option<&Project>,
) -> Result<Result<Steps, String>, InstallError> {
    let files: BTreeSet<String> = git::tree_files(root, ".")
        .map_err(failed)?
        .into_iter()
        .collect();
    let own = files
        .iter()
        .filter(|file| !file.split('/').any(|part| part == "build"));
    let (mut packages, mut data) = dart_jobs::folders(own);
    dart_jobs::keep_used(root, &mut packages, &mut data);
    let mut gets = Vec::new();
    let mut has_flutter = false;
    let outer: BTreeSet<&String> = dart_jobs::outermost(&packages).collect();
    for dir in with_own_list(root, &packages, &outer) {
        if dir.contains("${{") || dir.contains(char::is_control) {
            return Ok(Err(format!(
                "the folder {dir:?} of a Dart package cannot be written into a workflow. Next step: rename it"
            )));
        }
        let is_flutter = match needs_flutter(root, &packages, dir) {
            Ok(needs) => needs,
            Err(why) => return Ok(Err(why)),
        };
        has_flutter |= is_flutter;
        let tool = if is_flutter { "flutter" } else { "dart" };
        let place = shell_word(Path::new(if dir.is_empty() { "." } else { dir }));
        let is_locked = files.contains(&graph::join(dir, LOCK));
        let enforce = if is_locked { " --enforce-lockfile" } else { "" };
        let get = format!("(cd -- {place} && {tool} pub get{enforce})");
        // A package copied into an app can need what was not copied along. The Dart jobs stop a change there by themselves.
        gets.push(if outer.contains(dir) {
            get
        } else {
            format!("{get} || echo {place}': its packages cannot be fetched, so the Dart jobs stop a change there'")
        });
    }
    if gets.is_empty() {
        return Ok(Ok(Steps::default()));
    }
    let (name, text, version) = match chosen(root, &files, project, has_flutter) {
        Ok(chosen) => chosen,
        Err(why) => return Ok(Err(why)),
    };
    let install = |text: &str| {
        let lines = text.lines().map(|line| line.replace("@VERSION@", &version));
        Step::new(format!("Install {name} {version}"), lines)
    };
    let get = Step::new(GET.to_owned(), gets.into_iter());
    // A project with Dart packages alone has no app for a Mac.
    let mac = if has_flutter {
        vec![install(FLUTTER_MAC), get.clone()]
    } else {
        Vec::new()
    };
    let linux = vec![install(text), get];
    Ok(Ok(Steps { linux, mac }))
}

/// The folders whose `pub get` no other one does. That of a workspace gets the packages of its members, and that of a package those of its `example` folder.
fn with_own_list<'a>(
    root: &Path,
    packages: &'a BTreeSet<String>,
    outer: &BTreeSet<&String>,
) -> Vec<&'a String> {
    let is_example = |dir: &str| {
        let above = dir
            .strip_suffix("example")
            .map(|dir| dir.trim_end_matches('/'));
        above.is_some_and(|above| graph::join(above, "example") == dir && packages.contains(above))
    };
    let is_member =
        |spec: &Value| spec.get("resolution").and_then(Value::as_str) == Some("workspace");
    let is_own = |dir: &str| read_manifest(root, dir).is_ok_and(|spec| !is_member(&spec));
    packages
        .iter()
        .filter(|dir| outer.contains(dir) || !is_example(dir) && is_own(dir))
        .collect()
}

/// The SDK, the script that installs it and the one version that the project names.
fn chosen(
    root: &Path,
    files: &BTreeSet<String>,
    project: Option<&Project>,
    has_flutter: bool,
) -> Result<(&'static str, &'static str, String), String> {
    let example = if has_flutter {
        r#""flutter": "3.47.9""#
    } else {
        r#""dart": "3.13.1""#
    };
    let name_it = format!("name the version in {}: {example}", project::FILE);
    let flutter = project.and_then(|project| project.flutter.clone());
    let dart = project.and_then(|project| project.dart.clone());
    if let (None, Some(version)) = (&flutter, dart) {
        if has_flutter {
            return Err(format!(
                "a Dart package of the project needs the Flutter SDK, and {} names only dart. Next step: {name_it}, in place of dart",
                project::FILE
            ));
        }
        return Ok(("Dart", DART, version));
    }
    let version = match flutter.map_or_else(|| stated_exactly(root, files), Ok) {
        Ok(version) => version,
        Err(other) => {
            return Err(format!(
                "no exact version of the SDK is named for its Dart packages{other}. Next step: {name_it}"
            ));
        }
    };
    // The Dart jobs take no Flutter of another version than the one that the project states elsewhere.
    match Stated::read(root).map_err(|error| error.0)? {
        Some(stated) if !stated.fits(&version) => Err(format!(
            "{} states Flutter {}, and the workflow would install {version}, so no Dart job would run there. Next step: name one version in both",
            stated.file, stated.version
        )),
        _ => Ok(("Flutter", FLUTTER, version)),
    }
}

/// An exact stable version of Flutter in a file of a version manager, else in the manifest of the top
/// folder. Else what the first such file names, to tell it.
fn stated_exactly(root: &Path, files: &BTreeSet<String>) -> Result<String, String> {
    let bytes = |name: &str| git::read_project_file(root, name);
    // No clone gets a file that Git ignores, such as the `.fvm` folder of fvm.
    let named = flutter_version::managers_name(|name| {
        let held = files.contains(name).then(|| bytes(name)).flatten();
        held.and_then(|held| String::from_utf8(held).ok())
    });
    let manifest = bytes("pubspec.yaml")
        .and_then(|bytes| yaml_serde::from_slice::<Value>(&bytes).ok())
        .and_then(|spec| {
            let stated = spec.get("environment")?.get("flutter")?;
            stated.as_str().map(str::to_owned)
        });
    let stable = |entry: &String| {
        let channel = entry.strip_suffix("@stable");
        let channel = channel.or_else(|| entry.strip_suffix("-stable"));
        channel.unwrap_or(entry).to_owned()
    };
    let entries = named.iter().map(|(_, entry)| stable(entry)).chain(manifest);
    let exact = entries.into_iter().find(|version| is_release(version));
    exact.ok_or_else(|| {
        let first = named.first();
        first.map_or_else(String::new, |(file, entry)| {
            format!(" ({file} names {entry})")
        })
    })
}

/// Whether `pub get` in this folder needs the Flutter SDK: by its lock file, or by a manifest of its own,
/// of a package below it, such as a member of its workspace, or of one that it takes by a path.
fn needs_flutter(root: &Path, packages: &BTreeSet<String>, start: &str) -> Result<bool, String> {
    let yaml = |dir: &str, name: &str| {
        git::read_project_file(root, &graph::join(dir, name))
            .and_then(|bytes| yaml_serde::from_slice::<Value>(&bytes).ok())
    };
    let is_locked_to_it = yaml(start, LOCK).is_some_and(|lock| {
        let sdks = lock.get("sdks");
        sdks.and_then(|sdks| sdks.get("flutter")).is_some()
    });
    read_manifest(root, start).map_err(|error| error.0.trim_end_matches('.').to_owned())?;
    let below = packages.iter().filter(|dir| is_below(start, dir));
    let mut pending: Vec<String> = below.cloned().collect();
    let mut seen = BTreeSet::new();
    let mut found = is_locked_to_it;
    while let Some(dir) = pending.pop() {
        if !seen.insert(dir.clone()) {
            continue;
        }
        let specs = [
            read_manifest(root, &dir).ok(),
            yaml(&dir, "pubspec_overrides.yaml"),
        ];
        for spec in specs.iter().flatten() {
            let environment = spec.get("environment");
            found |= environment.and_then(|one| one.get("flutter")).is_some();
            let sections = SECTIONS.iter().filter_map(|name| spec.get(name));
            for need in sections
                .filter_map(Value::as_mapping)
                .flat_map(|all| all.values())
            {
                found |= need.get("sdk").and_then(Value::as_str) == Some("flutter");
                let path = need.get("path").and_then(Value::as_str);
                pending.extend(path.and_then(|path| project_path(&dir, path)));
            }
        }
    }
    Ok(found)
}
