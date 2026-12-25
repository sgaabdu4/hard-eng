//! Whether the Dart files that `slang` writes still fit the translation files. Git often ignores them, so nothing else shows an old one.

use super::packages::{List, yaml};
use super::{CONFIG, Sdk};
use crate::git;
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::work::{self, CheckError, TempFolder, io};
use crate::{booking, jobs};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use yaml_serde::Value;

pub(super) const SLANG: &str = "slang";
const SETTINGS: [&str; 2] = ["slang.yaml", "build.yaml"];
const PATTERN: &str = "input_file_pattern";
const USUAL_PATTERN: &str = ".i18n.json";
/// The line that changes in each run of the tool.
const TIME: &str = "/// Built on ";

/// Each written file by its path from the project.
type Files = BTreeMap<String, String>;

pub(super) enum Answer {
    Fits {
        is_hit: bool,
    },
    /// The first file that does not fit, and how many there are.
    Old {
        first: String,
        count: usize,
    },
    Unread(String),
    /// A translation file changed during the run.
    Moved,
}

/// The packages of the project that write their translations with `slang`.
pub(super) fn packages(project: &Path) -> Result<Vec<String>, CheckError> {
    let all = crate::dart_jobs::packages(project)?;
    let uses =
        |dir: &String| super::generated::names(&project.join(dir).join("pubspec.yaml"), SLANG);
    Ok(all.into_iter().filter(uses).collect())
}

fn setting<'a>(value: &'a Value, name: &str) -> Option<&'a str> {
    let map = value.as_mapping()?;
    let own = map.get(name).and_then(Value::as_str);
    own.or_else(|| map.values().find_map(|value| setting(value, name)))
}

/// The end of the names of the translation files. The first settings file that is there counts, as for the tool.
fn pattern(package: &Path) -> Result<String, String> {
    let Some(name) = SETTINGS.iter().find(|name| package.join(name).is_file()) else {
        return Ok(USUAL_PATTERN.to_owned());
    };
    let settings = yaml(&package.join(name)).map_err(|why| why.0)?;
    Ok(setting(&settings, PATTERN)
        .unwrap_or(USUAL_PATTERN)
        .to_owned())
}

fn lasting(text: &str) -> String {
    let lines = text.lines().filter(|line| !line.starts_with(TIME));
    lines.collect::<Vec<_>>().join("\n")
}

fn on_disk(project: &Path, file: &str) -> Option<String> {
    fs::read_to_string(project.join(file)).ok()
}

fn write(top: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<(), CheckError> {
    for (file, bytes) in files {
        let place = top.join(file);
        fs::create_dir_all(place.parent().unwrap_or(top)).map_err(io)?;
        fs::write(place, bytes).map_err(io)?;
    }
    Ok(())
}

/// The Dart files below `top`. Nothing but the tool wrote one there.
fn written(top: &Path) -> Result<Files, CheckError> {
    let mut found = Files::new();
    let mut pending = vec![top.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir).map_err(io)? {
            let entry = entry.map_err(io)?;
            let path = entry.path();
            if entry.file_type().map_err(io)?.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|end| end == "dart") {
                let file = path
                    .strip_prefix(top)
                    .map_err(|e| CheckError(e.to_string()))?;
                let text = fs::read_to_string(&path).map_err(io)?;
                found.insert(git::path_text(file)?.to_owned(), text);
            }
        }
    }
    Ok(found)
}

pub(super) struct Translations<'a> {
    pub(super) project: &'a Path,
    /// The folder of the package from the project.
    pub(super) folder: &'a str,
    pub(super) sdk: &'a Sdk,
    pub(super) store: Option<&'a Store>,
}

impl Translations<'_> {
    fn package(&self) -> PathBuf {
        self.project.join(self.folder)
    }

    /// The settings and the translation files, from the project, because a package can read those of another folder.
    fn inputs(&self, pattern: &str) -> Result<BTreeMap<String, Vec<u8>>, CheckError> {
        let settings = SETTINGS.map(|name| crate::graph::join(self.folder, name));
        let files = git::tree_paths(self.project, ".")?;
        let read = |file: String| Some((git::read_project_file(self.project, &file)?, file));
        Ok(files
            .into_iter()
            .filter(|file| file.ends_with(pattern) || settings.contains(file))
            .filter_map(read)
            .map(|(bytes, file)| (file, bytes))
            .collect())
    }

    fn key(&self, list: &List, inputs: &BTreeMap<String, Vec<u8>>) -> Result<String, CheckError> {
        let digests: Vec<(&String, String)> = inputs
            .iter()
            .map(|(file, bytes)| (file, sha256_hex(bytes)))
            .collect();
        let packages = fs::read(list.holder().join(CONFIG)).map_err(io)?;
        let parts = (
            (env!("PROGRAM_BUILD"), "translations"),
            (self.project, self.folder, self.sdk.version()?),
            (sha256_hex(&packages), digests),
        );
        Ok(sha256_hex(format!("{parts:?}").as_bytes()))
    }

    /// The files of the last run that fitted, when each one is still the same on the disk.
    fn is_known(&self, store: &Store, key: &str) -> bool {
        let Lookup::Report(bytes) = store.lookup(key) else {
            return false;
        };
        let known: Files = serde_json::from_slice(&bytes).unwrap_or_default();
        let is_same = |(file, digest): (&String, &String)| {
            on_disk(self.project, file)
                .is_some_and(|text| sha256_hex(lasting(&text).as_bytes()) == *digest)
        };
        !known.is_empty() && known.iter().all(is_same)
    }

    /// A project can format these files too, so the format does not count.
    fn formatted(&self, top: &Path, files: &Files) -> Result<Option<Files>, CheckError> {
        let bytes = |(file, text): (&String, &String)| (file.clone(), lasting(text).into_bytes());
        write(top, &files.iter().map(bytes).collect())?;
        let output = booking::run(self.project, jobs::DART_FORMAT, [self.folder], |lease| {
            let mut command = work::tool_command(&self.sdk.dart(), top);
            command.args(["--suppress-analytics", "format", "--"]);
            command.args(files.keys());
            lease.output(command).map_err(io)
        })?;
        if !output.status.success() {
            return Ok(None);
        }
        written(top).map(Some)
    }

    pub(super) fn answer(&self) -> Result<Answer, CheckError> {
        let package = self.package();
        let pattern = match pattern(&package) {
            Ok(pattern) => pattern,
            Err(why) => return Ok(Answer::Unread(why)),
        };
        let inputs = self.inputs(&pattern)?;
        if !inputs.keys().any(|file| file.ends_with(&pattern)) {
            return Ok(Answer::Fits { is_hit: true });
        }
        let list = match List::read(&package, &git::repository(&package)?) {
            Ok(list) => list,
            Err(why) => return Ok(Answer::Unread(why)),
        };
        let Some(tool) = list.folder(SLANG) else {
            let why = format!("the resolved packages do not hold {SLANG}. Run `dart pub get`");
            return Ok(Answer::Unread(why));
        };
        let key = self.key(&list, &inputs)?;
        if self.store.is_some_and(|store| self.is_known(store, &key)) {
            return Ok(Answer::Fits { is_hit: true });
        }
        let private = TempFolder::create("translations")?;
        let copy = private.path().join("copy");
        write(&copy, &inputs)?;
        let start = copy.join(self.folder);
        fs::create_dir_all(&start).map_err(io)?;
        let output = booking::run(self.project, jobs::ANALYZE, [self.folder, SLANG], |lease| {
            let mut command = work::tool_command(&self.sdk.dart(), &start);
            command
                .arg(format!(
                    "--packages={}",
                    git::path_text(&list.holder().join(CONFIG))?
                ))
                .arg(tool.join("bin/slang.dart"));
            lease.output(command).map_err(io)
        })?;
        if !output.status.success() {
            let said = [output.stderr, output.stdout].concat();
            let said = crate::check::escaped_output(&said);
            let lines = said.lines().map(str::trim);
            let lines: Vec<&str> = lines.filter(|line| !line.is_empty()).take(4).collect();
            return Ok(Answer::Unread(lines.join(" ")));
        }
        let fresh = written(&copy)?;
        if fresh.is_empty() {
            return Ok(Answer::Unread("it wrote no Dart file".to_owned()));
        }
        if self.inputs(&pattern)? != inputs {
            return Ok(Answer::Moved);
        }
        let now: Files = fresh
            .keys()
            .filter_map(|file| Some((file.clone(), on_disk(self.project, file)?)))
            .collect();
        if now.is_empty() {
            // The analyzer names a file that was never written.
            return Ok(Answer::Fits { is_hit: false });
        }
        let differs = |left: &Files, right: &Files| -> Vec<String> {
            let is_same = |file: &String, text: &String| {
                right
                    .get(file)
                    .is_some_and(|other| lasting(other) == lasting(text))
            };
            let files = left.iter().filter(|(file, text)| !is_same(file, text));
            files.map(|(file, _)| file.clone()).collect()
        };
        let mut old = differs(&fresh, &now);
        if !old.is_empty()
            && let Some(fresh) = self.formatted(&private.path().join("fresh"), &fresh)?
            && let Some(now) = self.formatted(&private.path().join("now"), &now)?
        {
            old = differs(&fresh, &now);
        }
        if let Some(first) = old.first() {
            return Ok(Answer::Old {
                first: first.clone(),
                count: old.len(),
            });
        }
        if let Some(store) = self.store {
            let digest = |(file, text): (&String, &String)| {
                (file.clone(), sha256_hex(lasting(text).as_bytes()))
            };
            let known: Files = now.iter().map(digest).collect();
            let bytes = serde_json::to_vec(&known).map_err(|e| CheckError(e.to_string()))?;
            store.save_report(&key, &bytes)?;
        }
        Ok(Answer::Fits { is_hit: false })
    }
}
