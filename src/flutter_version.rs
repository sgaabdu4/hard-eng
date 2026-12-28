//! The Flutter version that a project states, and the installed one that fits it.

use crate::git;
use crate::work::{CheckError, io};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use yaml_serde::Value;

const WORKFLOWS: &str = ".github/workflows";

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Stated {
    /// Its parts, of which the last can be left open: `3.47` and `3.47.x` take each patch.
    pub(crate) version: String,
    pub(crate) file: String,
}

/// The numbers of an exact version, or none for a channel, a range or an expression.
fn exact(text: &str) -> Option<String> {
    let text = text.trim();
    let text = text.split_once('@').map_or(text, |(version, _)| version);
    let text = text.strip_suffix("-stable").unwrap_or(text);
    let text = text.strip_suffix(".x").unwrap_or(text);
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let (numbers, rest) = text.split_at_checked(text.find('-').unwrap_or(text.len()))?;
    let parts: Vec<&str> = numbers.split('.').collect();
    let is_version = (2..=3).contains(&parts.len()) && parts.iter().all(|part| is_number(part));
    (is_version && (rest.is_empty() || parts.len() == 3)).then(|| text.to_owned())
}

impl Stated {
    pub(crate) fn fits(&self, installed: &str) -> bool {
        installed == self.version
            || self.version.split('.').count() == 2
                && installed
                    .strip_prefix(&self.version)
                    .is_some_and(|rest| rest.starts_with('.'))
    }

    /// The version that a file for tools or the manifest names, from the project up to the top of the repository, or else the only one that the workflows name.
    pub(crate) fn read(root: &Path) -> Result<Option<Self>, CheckError> {
        let top = git::repository(root)?;
        for dir in root.ancestors().take_while(|dir| dir.starts_with(&top)) {
            let manifest = ("pubspec.yaml", manifest_version as Reader);
            for (name, version) in MANAGERS.into_iter().chain([manifest]) {
                let path = dir.join(name);
                let Some(text) = text(&path)? else {
                    continue;
                };
                let found = version(&text).map_err(|why| {
                    CheckError(format!("{} cannot be read: {why}", git::shown(&path)))
                })?;
                if let Some(version) = found.as_deref().and_then(exact) {
                    return Ok(Some(Self {
                        version,
                        file: place(&path, &top),
                    }));
                }
            }
        }
        in_workflows(&top)
    }
}

type Reader = fn(&str) -> Result<Option<String>, String>;

/// The files of the version managers fvm, asdf and mise.
const MANAGERS: [(&str, Reader); 3] = [
    (".fvmrc", json_version),
    (".fvm/fvm_config.json", json_version),
    (".tool-versions", tool_version),
];

/// The names of these files.
pub(crate) const MANAGER_FILES: [&str; 3] = [MANAGERS[0].0, MANAGERS[1].0, MANAGERS[2].0];

/// What each of these files names as the version of Flutter, as written. `Stated::read` refuses a broken one.
pub(crate) fn managers_name(text: impl Fn(&str) -> Option<String>) -> Vec<(&'static str, String)> {
    let named = MANAGERS
        .into_iter()
        .filter_map(|(name, version)| Some((name, version(&text(name)?).ok()??)));
    named.collect()
}

fn place(path: &Path, top: &Path) -> String {
    git::shown(path.strip_prefix(top).unwrap_or(path))
}

fn text(path: &Path) -> Result<Option<String>, CheckError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotADirectory => Ok(None),
        Err(error) => Err(CheckError(format!(
            "{} cannot be read: {error}",
            git::shown(path)
        ))),
    }
}

fn json_version(text: &str) -> Result<Option<String>, String> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let version = value.get("flutter").or(value.get("flutterSdkVersion"));
    Ok(version.and_then(|one| one.as_str()).map(str::to_owned))
}

fn tool_version(text: &str) -> Result<Option<String>, String> {
    let mut lines = text.lines().map(str::split_whitespace);
    Ok(lines
        .find_map(|mut words| (words.next() == Some("flutter")).then(|| words.next())?)
        .map(str::to_owned))
}

fn manifest_version(text: &str) -> Result<Option<String>, String> {
    let value: Value = yaml_serde::from_str(text).map_err(|error| error.to_string())?;
    let version = value.get("environment").and_then(|one| one.get("flutter"));
    Ok(version.and_then(Value::as_str).map(str::to_owned))
}

/// The value of `${{ env.NAME }}` in the nearest `env` around it, when that is plain text.
fn filled<'a>(value: &'a str, around: &[&'a Value]) -> &'a str {
    let inner = value.trim().strip_prefix("${{");
    let inner = inner.and_then(|rest| rest.strip_suffix("}}"));
    let Some(name) = inner.and_then(|inner| inner.trim().strip_prefix("env.")) else {
        return value;
    };
    let mut nearest = around.iter().rev();
    let found = nearest.find_map(|env| env.get(name));
    found.and_then(Value::as_str).unwrap_or(value)
}

/// Each value of a key `flutter-version`, at any depth. `around` holds each `env` above it.
fn collect<'a>(
    value: &'a Value,
    around: &mut Vec<&'a Value>,
    found: &mut BTreeSet<Option<String>>,
) {
    if let Some(entries) = value.as_mapping() {
        let env = value.get("env");
        around.extend(env);
        for (key, value) in entries {
            if key.as_str() == Some("flutter-version") {
                let stated = value.as_str().map(|value| filled(value, around));
                found.insert(stated.and_then(exact));
            } else {
                collect(value, around, found);
            }
        }
        if env.is_some() {
            around.pop();
        }
    }
    for item in value.as_sequence().into_iter().flatten() {
        collect(item, around, found);
    }
}

fn in_workflows(top: &Path) -> Result<Option<Stated>, CheckError> {
    let folder = top.join(WORKFLOWS);
    let Ok(entries) = fs::read_dir(&folder) else {
        return Ok(None);
    };
    let mut paths: Vec<PathBuf> = entries
        .map(|entry| entry.map(|entry| entry.path()).map_err(io))
        .collect::<Result<_, _>>()?;
    paths.sort();
    let mut versions = BTreeSet::new();
    let mut first = None;
    for path in paths {
        let is_yaml = path
            .extension()
            .is_some_and(|end| end == "yml" || end == "yaml");
        if !is_yaml {
            continue;
        }
        let Some(value) = text(&path)?.and_then(|text| yaml_serde::from_str(&text).ok()) else {
            continue;
        };
        collect(&value, &mut Vec::new(), &mut versions);
        if first.is_none() && !versions.is_empty() {
            first = Some(place(&path, top));
        }
    }
    let (Some(Some(version)), 1) = (versions.pop_first(), versions.len() + 1) else {
        return Ok(None);
    };
    Ok(first.map(|file| Stated { version, file }))
}

/// The version of the Flutter whose program is `binary`.
pub(crate) fn installed(binary: &Path) -> Option<String> {
    let root = binary.canonicalize().ok()?;
    let root = root.parent()?.parent()?;
    let new = fs::read_to_string(root.join("bin/cache/flutter.version.json"));
    if let Ok(text) = new {
        let value: serde_json::Value = serde_json::from_str(&text).ok()?;
        return value.get("frameworkVersion")?.as_str().map(str::to_owned);
    }
    let old = fs::read_to_string(root.join("version")).ok()?;
    Some(old.trim().to_owned())
}

/// Each Flutter program that the version manager fvm keeps, the newest version first.
fn managed() -> Vec<PathBuf> {
    let Some(kept) = kept() else {
        return Vec::new();
    };
    let entries = fs::read_dir(kept).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = entries
        .map(|entry| entry.path().join("bin/flutter"))
        .collect();
    let numbers = |binary: &PathBuf| -> Vec<u32> {
        let version = installed(binary).unwrap_or_default();
        let parts = version.split(['.', '-']).map(str::parse);
        parts.filter_map(Result::ok).collect()
    };
    found.sort_by_cached_key(|binary| std::cmp::Reverse(numbers(binary)));
    found
}

fn kept() -> Option<PathBuf> {
    let kept = match std::env::var_os("FVM_CACHE_PATH") {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(std::env::var_os("HOME")?).join("fvm"),
    };
    Some(kept.join("versions"))
}

/// The Flutter program to use: the one on PATH, unless the project states another version.
pub(crate) fn choose(root: &Path, on_path: Option<PathBuf>) -> Result<Option<PathBuf>, CheckError> {
    let Some(stated) = Stated::read(root)? else {
        return Ok(on_path);
    };
    let fits = |binary: &PathBuf| installed(binary).is_some_and(|version| stated.fits(&version));
    if let Some(binary) = on_path.iter().cloned().chain(managed()).find(fits) {
        return Ok(Some(binary));
    }
    let Some(binary) = on_path else {
        return Ok(None);
    };
    let Stated { version, file } = &stated;
    let other = installed(&binary).unwrap_or_else(|| "of an unknown version".to_owned());
    Err(CheckError(format!(
        "{file} states Flutter {version}, but flutter on PATH is {other}, and another version gives other findings. Next step: run fvm install {version}, put Flutter {version} on PATH, or state the version of this project in .fvmrc"
    )))
}

#[cfg(test)]
mod tests {
    use super::{Stated, exact};

    #[test]
    fn only_an_exact_version_is_a_statement() {
        for (text, want) in [
            ("3.47.9", Some("3.47.9")),
            ("3.47.x", Some("3.47")),
            ("3.47", Some("3.47")),
            ("3.47.9-stable", Some("3.47.9")),
            ("3.47.9@stable", Some("3.47.9")),
            ("3.51.0-0.2.pre", Some("3.51.0-0.2.pre")),
            ("stable", None),
            ("3", None),
            ("3.x", None),
            ("^3.47.9", None),
            (">=3.47.0 <4.0.0", None),
            ("${{ env.FLUTTER }}", None),
            ("", None),
        ] {
            assert_eq!(exact(text).as_deref(), want, "{text}");
        }
    }

    #[test]
    fn an_open_patch_takes_each_patch_and_no_other_minor_version() {
        let stated = |version: &str| Stated {
            version: version.to_owned(),
            file: String::new(),
        };
        assert!(stated("3.47").fits("3.47.9"));
        assert!(!stated("3.4").fits("3.47.9"));
        assert!(stated("3.47.9").fits("3.47.9"));
        assert!(!stated("3.47.9").fits("3.47.90"));
    }
}
