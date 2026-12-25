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
const FROM: &str = "input_directory";
const HIDDEN_NAMES: &str = "obfuscation";
/// The tool writes this into the first lines of its main file.
const MARK: &str = "run: `dart run slang`";
/// The tool does not look for texts in these folders.
const UNREAD: [&str; 5] = ["build", ".dart_tool", ".fvm", ".flutter.git", ".symlinks"];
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
    /// The tool writes other names in each run, so no comparison tells anything.
    Random,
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

fn setting<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    let map = value.as_mapping()?;
    let own = map.get(name);
    own.or_else(|| map.values().find_map(|value| setting(value, name)))
}

struct Settings {
    /// The end of the names of the translation files.
    pattern: String,
    /// A folder for the translation files is named. It can lie outside the package.
    names_folder: bool,
    is_random: bool,
}

/// The first settings file that is there counts, as for the tool.
fn settings(package: &Path) -> Result<Settings, String> {
    let name = SETTINGS.iter().find(|name| package.join(name).is_file());
    let read = name.map(|name| yaml(&package.join(name)).map_err(|why| why.0));
    let all = read.transpose()?.unwrap_or(Value::Null);
    let pattern = setting(&all, PATTERN).and_then(Value::as_str);
    let hidden = setting(&all, HIDDEN_NAMES);
    let of = |name: &str| hidden.and_then(|one| one.as_mapping()?.get(name));
    Ok(Settings {
        pattern: pattern.unwrap_or(USUAL_PATTERN).to_owned(),
        names_folder: setting(&all, FROM).is_some_and(|value| *value != Value::Null),
        is_random: of("enabled") == Some(&Value::Bool(true))
            && of("secret").is_none_or(|secret| *secret == Value::Null),
    })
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

/// A package list for the folder, so that the formatter takes the language version of the package.
fn write_list(folder: &Path, language: Option<&str>) -> Result<(), CheckError> {
    let Some(language) = language else {
        return Ok(());
    };
    let own = serde_json::json!({ "name": "own", "rootUri": "../", "languageVersion": language });
    let list = serde_json::json!({ "configVersion": 2, "packages": [own] });
    let bytes = list.to_string().into_bytes();
    write(folder, &BTreeMap::from([(CONFIG.to_owned(), bytes)]))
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
        let mut files = git::tree_paths(self.project, ".")?;
        let is_searched = |file: &String| !file.split('/').any(|part| UNREAD.contains(&part));
        let ignored = git::ignored_paths(self.project, &format!("*{pattern}"))?;
        files.extend(ignored.into_iter().filter(is_searched));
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

    /// The language version of the package, which decides how the formatter reads its files.
    fn language(&self, list: &List) -> Option<String> {
        let manifest = yaml(&self.package().join("pubspec.yaml")).ok()?;
        let name = manifest.as_mapping()?.get("name")?.as_str()?;
        let config = fs::read(list.holder().join(CONFIG)).ok()?;
        let config: serde_json::Value = serde_json::from_slice(&config).ok()?;
        let mut all = config["packages"].as_array()?.iter();
        let own = all.find(|one| one["name"] == name)?;
        own["languageVersion"].as_str().map(str::to_owned)
    }

    /// A project can format these files too, so the format does not count.
    fn formatted(
        &self,
        top: &Path,
        files: &Files,
        language: Option<&str>,
    ) -> Result<Option<Files>, CheckError> {
        let bytes = |(file, text): (&String, &String)| (file.clone(), lasting(text).into_bytes());
        write(top, &files.iter().map(bytes).collect())?;
        write_list(top, language)?;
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

    /// Whether a text lies in this package and in none below it, or the settings name the folder of the texts.
    fn has_texts(
        &self,
        settings: &Settings,
        inputs: &BTreeMap<String, Vec<u8>>,
    ) -> Result<bool, CheckError> {
        let packages = crate::dart_jobs::packages(self.project)?;
        let is_own = |file: &String| {
            settings.names_folder
                || crate::graph::owner(packages.iter(), file)
                    .is_some_and(|owner| owner == self.folder)
        };
        let mut texts = inputs
            .keys()
            .filter(|file| file.ends_with(&settings.pattern));
        Ok(texts.any(is_own))
    }

    /// The files that the tool wrote into this package at another place, as with older settings.
    fn left_behind(&self) -> Result<Vec<String>, CheckError> {
        let mut files = git::tree_paths(self.project, ".")?;
        files.extend(git::ignored_paths(self.project, "*.dart")?);
        let packages = crate::dart_jobs::packages(self.project)?;
        let is_own = |file: &String| {
            file.ends_with(".dart")
                && !file.split('/').any(|part| UNREAD.contains(&part))
                && crate::graph::owner(packages.iter(), file)
                    .is_some_and(|owner| owner == self.folder)
                && on_disk(self.project, file)
                    .is_some_and(|text| text.lines().take(10).any(|line| line.contains(MARK)))
        };
        Ok(files.into_iter().filter(is_own).collect())
    }

    pub(super) fn answer(&self) -> Result<Answer, CheckError> {
        let package = self.package();
        let settings = match settings(&package) {
            Ok(settings) => settings,
            Err(why) => return Ok(Answer::Unread(why)),
        };
        let pattern = &settings.pattern;
        let inputs = self.inputs(pattern)?;
        if !self.has_texts(&settings, &inputs)? {
            return Ok(Answer::Fits { is_hit: true });
        }
        if settings.is_random {
            return Ok(Answer::Random);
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
        let language = self.language(&list);
        let language = language.as_deref();
        // With `format` in its settings the tool formats what it writes.
        write_list(&start, language)?;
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
        if self.inputs(pattern)? != inputs {
            return Ok(Answer::Moved);
        }
        let now: Files = fresh
            .keys()
            .filter_map(|file| Some((file.clone(), on_disk(self.project, file)?)))
            .collect();
        if now.is_empty() {
            // The analyzer names a file that was never written, but not one that an older setting wrote elsewhere.
            let left = self.left_behind()?;
            return Ok(match left.first() {
                Some(first) => Answer::Old {
                    first: first.clone(),
                    count: left.len(),
                },
                None => Answer::Fits { is_hit: false },
            });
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
            && let Some(fresh) = self.formatted(&private.path().join("fresh"), &fresh, language)?
            && let Some(now) = self.formatted(&private.path().join("now"), &now, language)?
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
