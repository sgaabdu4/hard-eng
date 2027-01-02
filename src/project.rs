use crate::git;
use crate::graph::{self, ONE_PACKAGE, Pick};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

pub(crate) const FILE: &str = "hard-eng.json";
const ROOT: &str = ".";
const SCREENS: &str = "screens";
const START: &str = "--start";
const GIVEN: [&str; 3] = ["--from", "--root", "--app"];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub schema_version: u32,
    #[serde(default)]
    pub base_branch: Option<String>,
    #[serde(default, deserialize_with = "screens")]
    pub screens: Option<Screens>,
    /// Commands that the hosted machine runs after it installed the packages, such as a code generator.
    #[serde(default)]
    pub prepare: Vec<String>,
    /// Repository variables, never secrets, that each command of `prepare` gets.
    #[serde(default)]
    pub prepare_variables: Vec<String>,
    /// The environments of the project, with `local` as one of them. Each has `environments/<name>.json`.
    #[serde(default)]
    pub environments: Vec<String>,
    /// The one SDK version that the hosted machine installs for the Dart packages.
    #[serde(default, deserialize_with = "flutter")]
    pub flutter: Option<String>,
    #[serde(default, deserialize_with = "dart")]
    pub dart: Option<String>,
    /// Build settings that each `xcodebuild` of the hosted Mac gets, such as `CODE_SIGNING_ALLOWED=NO`.
    #[serde(default, deserialize_with = "xcode_settings")]
    pub xcode_settings: Vec<String>,
    /// Commands that say which commit is live, started by `delivered`.
    #[serde(default)]
    pub delivery: Vec<Delivery>,
    /// The longest that a job of CI may run before `decide` refuses the merge.
    #[serde(default)]
    pub ci_seconds: Option<u64>,
    /// The fingerprints of keys of the Git history that are revoked, as `whole` prints them.
    #[serde(default)]
    pub revoked_keys: Vec<String>,
    /// The files, and folders that end in `/`, that alone read environment variables.
    #[serde(default)]
    pub settings_owners: Vec<String>,
    /// What the settings and the code of a backend function do not tell.
    #[serde(default)]
    pub functions: Vec<BackendFunction>,
    /// Folders with their own package.json and bun.lock, in a project with no `workspaces`.
    #[serde(default, deserialize_with = "packages")]
    pub packages: Vec<String>,
    pub deploy_units: Vec<DeployUnit>,
    /// The minutes that the hosted job `verify` may run, when 30 are too few.
    #[serde(default)]
    pub verify_minutes: Option<u16>,
}

/// What one backend function listens to and writes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackendFunction {
    pub folder: String,
    /// The events that its settings in another repository name.
    #[serde(default)]
    pub events: Vec<String>,
    /// The tables and buckets that it writes, where the code does not show them.
    #[serde(default)]
    pub writes: Vec<String>,
}

impl BackendFunction {
    fn is_whole(&self) -> bool {
        let is_place = |name: &String| {
            let words: Vec<&str> = name.split('.').collect();
            let is_known = matches!(
                words.as_slice(),
                ["databases" | "tablesdb", _, "tables" | "collections", _] | ["buckets", _]
            );
            is_known && words.iter().all(|word| !word.is_empty() && *word != "*")
        };
        let folder = self.folder.strip_prefix("./").unwrap_or(&self.folder);
        !is_outside(folder.strip_suffix('/').unwrap_or(folder))
            && !(self.events.is_empty() && self.writes.is_empty())
            && self.writes.iter().all(is_place)
    }
}

/// A command of the project that looks at the live version after a merge.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delivery {
    pub name: String,
    /// The program and its words.
    pub command: Vec<String>,
    /// The branch whose merges it looks at. Without it, `base_branch`.
    #[serde(default)]
    pub branch: Option<String>,
}

impl Delivery {
    fn is_whole(&self) -> bool {
        let is_told = |text: &String| !text.trim().is_empty() && !text.contains(char::is_control);
        is_told(&self.name)
            && self.command.first().is_some_and(is_told)
            && self.branch.as_deref().is_none_or(is_branch)
    }
}

/// How `verify` starts `hard-eng screen` for one app.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenApp {
    pub app: String,
    /// The words of `hard-eng screen` after `--from`, `--root` and `--app`.
    #[serde(default)]
    pub words: Vec<String>,
    /// Why no screen check runs for this app, in place of the words.
    #[serde(default)]
    pub none: Option<String>,
}

impl ScreenApp {
    /// The word after each of these flags.
    pub(crate) fn after(&self, flag: &str, place: usize) -> impl Iterator<Item = &str> {
        let places = self.words.iter().enumerate();
        places
            .filter(move |(_, word)| *word == flag)
            .filter_map(move |(at, _)| self.words.get(at + place))
            .map(String::as_str)
    }

    /// The command that builds the app, and the one that starts it.
    pub(crate) fn commands(&self) -> [Option<&str>; 2] {
        ["--build", START].map(|flag| self.after(flag, 1).next())
    }

    /// The words that build and start the app.
    pub(crate) fn starts(&self) -> Vec<&str> {
        let given = self.commands().into_iter().flatten();
        given.flat_map(str::split_whitespace).collect()
    }

    fn fault(&self) -> Option<String> {
        if is_outside(&self.app) {
            return Some("needs an app folder inside the project, as apps/web or .".into());
        }
        if let Some(reason) = &self.none {
            let is_reason = reason.split_whitespace().count() >= 3;
            return if !self.words.is_empty() {
                Some("holds none and words, and only one of them can count".into())
            } else {
                (!is_reason).then(|| "needs a reason of three words or more in none".into())
            };
        }
        if let Some(word) = self
            .words
            .iter()
            .find(|word| GIVEN.contains(&word.as_str()))
        {
            return Some(format!("holds {word}, which verify gives by itself"));
        }
        let has_start = self.after(START, 1).next().is_some();
        (!has_start).then(|| format!("needs {START} and the command that starts the app in words"))
    }
}

/// The folders that hold the pages of the apps and the shared design library, and the apps that `verify` starts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screens {
    #[serde(default)]
    pub pages: Vec<String>,
    #[serde(default)]
    pub library: Vec<String>,
    #[serde(default)]
    pub apps: Vec<ScreenApp>,
    /// Files of pages that share no template or frame with others, each with the reason.
    #[serde(default)]
    pub alone: BTreeMap<String, String>,
}

/// A reason of one or two words says nothing to a person.
fn alone(listed: BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
    let mut all = listed.iter();
    match all.find(|(_, reason)| reason.split_whitespace().count() < 3) {
        Some((file, _)) => Err(format!(
            "screens.alone: {file:?} needs a reason of three words or more, such as \"the sign-in has no menu\""
        )),
        None => Ok(listed),
    }
}

fn packages<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<String>, D::Error> {
    let listed = Vec::<String>::deserialize(from)?;
    for (at, folder) in listed.iter().enumerate() {
        // A plain word goes into the written jobs of GitHub, GitLab and the Mac as it is.
        let is_part = |part: &str| {
            !matches!(part, "" | "." | ".." | "node_modules")
                && part.chars().all(|c| {
                    c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '@' | '+')
                })
        };
        let is_taken = listed.iter().take(at).any(|other| {
            graph::within(other, folder).is_some() || graph::within(folder, other).is_some()
        });
        if !folder.split('/').all(is_part) || is_taken {
            return Err(serde::de::Error::custom(format!(
                "packages holds {folder:?}, and each entry is a folder inside the project, such as web, named in letters, digits, spaces and - _ . @ +, once and in no other entry"
            )));
        }
    }
    Ok(listed)
}

fn folders(name: &str, listed: Vec<String>) -> Result<Vec<String>, String> {
    let mut found: Vec<String> = Vec::new();
    for folder in listed {
        let plain = folder.strip_suffix('/').unwrap_or(&folder).to_owned();
        let is_part = |part: &str| !matches!(part, "" | "." | "..") && !part.contains('\\');
        if !plain.split('/').all(is_part) || found.contains(&plain) {
            return Err(format!(
                "screens.{name}: {folder:?} is not a folder inside the project that is named once, such as src/components"
            ));
        }
        found.push(plain);
    }
    Ok(found)
}

fn screens<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Screens>, D::Error> {
    use serde::de::Error;
    let value = serde_json::Value::deserialize(from)?;
    let fault = |why: String| D::Error::custom(format!("screens: {why}"));
    if !value.is_object() {
        return Err(fault(
            "it is an object with `pages`, `library`, `alone` and `apps`".into(),
        ));
    }
    let read = Screens::deserialize(value).map_err(|why| fault(why.to_string()))?;
    Ok(Some(Screens {
        pages: folders("pages", read.pages).map_err(D::Error::custom)?,
        library: folders("library", read.library).map_err(D::Error::custom)?,
        apps: read.apps,
        alone: alone(read.alone).map_err(D::Error::custom)?,
    }))
}

/// A name such as `staging` or `qa-2`.
pub(crate) fn is_environment(name: &str) -> bool {
    name.starts_with(|sign: char| sign.is_ascii_lowercase())
        && name
            .chars()
            .all(|sign| sign.is_ascii_lowercase() || sign.is_ascii_digit() || sign == '-')
}

/// `x.y.z` and nothing else, as the archives of an SDK name a stable version.
pub(crate) fn is_release(text: &str) -> bool {
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    text.split('.').count() == 3 && text.split('.').all(is_number)
}

fn release<'de, D: serde::Deserializer<'de>>(
    name: &str,
    from: D,
) -> Result<Option<String>, D::Error> {
    match serde_json::Value::deserialize(from)? {
        serde_json::Value::String(text) if is_release(&text) => Ok(Some(text)),
        other => Err(serde::de::Error::custom(format!(
            "{name} is {other}, and it takes one exact stable version as text, such as \"3.47.9\""
        ))),
    }
}

fn flutter<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    release("flutter", from)
}

fn dart<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    release("dart", from)
}

/// The build settings for signing. Another one can take a check of the program away, such as the list of files that Xcode leaves out.
fn is_signing(name: &str) -> bool {
    let starts = [
        "CODE_SIGN",
        "DEVELOPMENT_TEAM",
        "PROVISIONING_PROFILE",
        "PRODUCT_BUNDLE_IDENTIFIER",
    ];
    starts.iter().any(|start| name.starts_with(start)) || name.ends_with("_ENTITLEMENTS")
}

fn xcode_settings<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<String>, D::Error> {
    let given = Vec::<String>::deserialize(from)?;
    let is_name = |name: &str| {
        is_signing(name)
            && name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    };
    let is_setting = |text: &String| {
        text.split_once('=')
            .is_some_and(|(name, value)| is_name(name) && !value.chars().any(char::is_control))
    };
    match given.iter().find(|text| !is_setting(text)) {
        Some(bad) => Err(serde::de::Error::custom(format!(
            "xcode_settings holds {bad:?}, and each one is NAME=VALUE for signing: CODE_SIGN…, DEVELOPMENT_TEAM, PROVISIONING_PROFILE…, PRODUCT_BUNDLE_IDENTIFIER or …_ENTITLEMENTS"
        ))),
        None => Ok(given),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeployUnit {
    pub name: String,
    pub path: String,
}

impl DeployUnit {
    fn package<'a>(&self, known: &'a BTreeSet<String>) -> Option<&'a String> {
        if self.path == ROOT {
            known.get(ONE_PACKAGE)
        } else {
            graph::owner(known.iter(), &self.path)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectError(String);

/// The minutes of the hosted job `verify` that the workflow gives without `verify_minutes`.
pub(crate) const VERIFY_MINUTES: u16 = 30;
const MOST_MINUTES: u16 = 360;
/// No job of a host ends sooner, so a smaller `ci_seconds` would stop each merge.
const LEAST_CI_SECONDS: u64 = 60;

impl fmt::Display for ProjectError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "hard-eng.json is not valid: {}", self.0)
    }
}

impl std::error::Error for ProjectError {}

fn text(root: &Path) -> Result<String, ProjectError> {
    let bytes = git::read_project_file(root, FILE).ok_or_else(|| {
        ProjectError(format!(
            "{FILE} is missing, is not a regular file, or cannot be read"
        ))
    })?;
    String::from_utf8(bytes).map_err(|_| ProjectError(format!("{FILE} is not valid UTF-8")))
}

/// The base branch that this text of the project file names, when the file is valid.
pub(crate) fn named_base(text: &str) -> Option<String> {
    Project::partial(text).ok()?.base_branch
}

fn is_outside(path: &str) -> bool {
    path != ROOT
        && path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
}

/// The rules of `git check-ref-format` for a branch.
fn is_branch(name: &str) -> bool {
    let part = |part: &str| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock");
    !name.starts_with("-")
        && !name.starts_with("refs/")
        && !name.starts_with("origin/")
        && !matches!(name, "HEAD" | "@")
        && !name.ends_with('.')
        && !name.contains("..")
        && !name.contains("@{")
        && !name.contains(|c: char| c.is_control() || " ~^:?*[\\".contains(c))
        && name.split('/').all(part)
}

impl Project {
    pub fn read(root: &Path) -> Result<Project, ProjectError> {
        Project::from_json(&text(root)?)
    }

    /// Whether `verify` opens an app of this project in a browser.
    pub(crate) fn has_screened_app(&self) -> bool {
        let screens = self.screens.as_ref();
        screens.is_some_and(|screens| screens.apps.iter().any(|app| app.none.is_none()))
    }

    /// The `base_branch` field. The file is optional, and here its deploy map is too.
    pub fn base_branch(root: &Path) -> Result<Option<String>, ProjectError> {
        Ok(Project::optional(root)?.and_then(|project| project.base_branch))
    }

    /// The `screens` field, read as `base_branch` is.
    pub fn screens(root: &Path) -> Result<Option<Screens>, ProjectError> {
        Ok(Project::optional(root)?.and_then(|project| project.screens))
    }

    /// The list `apps` of `screens`. A file that does not name `screens` is not judged here, because no other part of it matters for a check.
    pub(crate) fn screen_apps(root: &Path) -> Result<Vec<ScreenApp>, ProjectError> {
        let names_it = crate::git::read_project_file(root, FILE)
            .is_some_and(|bytes| crate::git::escaped(&bytes).contains(SCREENS));
        if !names_it {
            return Ok(Vec::new());
        }
        Ok(Project::screens(root)?.unwrap_or_default().apps)
    }

    /// The list `apps` of `screens` at a commit. A file that cannot be read there names none.
    pub(crate) fn screen_apps_at(root: &Path, rev: &str) -> Result<Vec<ScreenApp>, ProjectError> {
        let bytes = crate::git::file_at(root, rev, FILE).map_err(|error| ProjectError(error.0))?;
        let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok());
        let project = text.and_then(|text| Project::partial(&text).ok());
        let screens = project.and_then(|project| project.screens);
        Ok(screens.unwrap_or_default().apps)
    }

    /// The whole file, read as `base_branch` is.
    pub(crate) fn optional(root: &Path) -> Result<Option<Project>, ProjectError> {
        if std::fs::symlink_metadata(root.join(FILE))
            .is_err_and(|e| e.kind() == ErrorKind::NotFound)
        {
            return Ok(None);
        }
        Project::partial(&text(root)?).map(Some)
    }

    /// The branch that the file of a commit names. A file that cannot be read there names none.
    pub(crate) fn base_branch_at(root: &Path, commit: &str) -> Option<String> {
        Project::partial(&text_at(root, commit)?).ok()?.base_branch
    }

    /// The settings files that the file of a commit names. A file that cannot be read there names none.
    pub(crate) fn settings_owners_at(root: &Path, commit: &str) -> Vec<String> {
        let read = text_at(root, commit).and_then(|text| Project::partial(&text).ok());
        read.map(|one| one.settings_owners).unwrap_or_default()
    }

    /// A file that may leave out its deploy map.
    pub(crate) fn partial(text: &str) -> Result<Project, ProjectError> {
        let mut value: serde_json::Value =
            serde_json::from_str(text).map_err(|error| ProjectError(error.to_string()))?;
        if let Some(fields) = value.as_object_mut() {
            fields
                .entry("deploy_units")
                .or_insert_with(|| serde_json::json!([]));
        }
        Project::from_json(&value.to_string())
    }

    fn check_variables(&self) -> Result<(), ProjectError> {
        let is_name = |name: &str| {
            let mut bytes = name.bytes();
            bytes.next().is_some_and(|first| first.is_ascii_uppercase())
                && bytes.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                && !name.starts_with("GITHUB_")
                && !name.starts_with("RUNNER_")
                && !["BASE_SHA", "COMMAND"].contains(&name)
        };
        let mut seen = BTreeSet::new();
        let mut names = self.prepare_variables.iter();
        if let Some(name) = names.find(|name| !is_name(name) || !seen.insert(*name)) {
            return Err(ProjectError(format!(
                "prepare_variables holds {name:?}, and each entry is the name of a repository variable, once, such as API_URL: capital letters, digits and _, with no GITHUB_ or RUNNER_ at its start, and not BASE_SHA or COMMAND"
            )));
        }
        Ok(())
    }

    pub fn from_json(text: &str) -> Result<Project, ProjectError> {
        let project: Project =
            serde_json::from_str(text).map_err(|error| ProjectError(error.to_string()))?;
        if project.schema_version != 1 {
            return Err(ProjectError(format!(
                "schema_version {} is not supported",
                project.schema_version
            )));
        }
        if let Some(branch) = &project.base_branch
            && !is_branch(branch)
        {
            return Err(ProjectError(format!(
                "base_branch {branch:?} is not the short name of a branch, such as main"
            )));
        }
        let is_plain = |line: &str| {
            !line.trim().is_empty() && !line.contains("${{") && !line.contains(char::is_control)
        };
        if let Some(line) = project.prepare.iter().find(|line| !is_plain(line)) {
            return Err(ProjectError(format!(
                "prepare holds {line:?}, and each entry is one command on one line with no GitHub expression"
            )));
        }
        project.check_variables()?;
        let is_fingerprint = |key: &str| {
            key.len() == 16 && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        };
        // A wrong entry can be the key itself, so it is not quoted.
        if let Some(at) = project
            .revoked_keys
            .iter()
            .position(|key| !is_fingerprint(key))
        {
            return Err(ProjectError(format!(
                "entry {} of revoked_keys is not the 16 characters, 0-9 and a-f, that `hard-eng whole` prints after \"key\"",
                at + 1
            )));
        }
        let is_owner = |one: &&String| {
            let path = one.strip_suffix('/').unwrap_or(one);
            path == ROOT || is_outside(path) || path.contains(['*', '\\'])
        };
        if let Some(one) = project.settings_owners.iter().find(is_owner) {
            return Err(ProjectError(format!(
                "settings_owners holds {one:?}, and each entry is a file inside the project, such as src/settings.ts, or a folder that ends in /, with no *"
            )));
        }
        if let Some(minutes) = project.verify_minutes
            && !(VERIFY_MINUTES..=MOST_MINUTES).contains(&minutes)
        {
            return Err(ProjectError(format!(
                "verify_minutes is {minutes}, and it is a whole number from {VERIFY_MINUTES} to {MOST_MINUTES}, the most that a hosted machine of GitHub runs a job"
            )));
        }
        if let Some(seconds) = project.ci_seconds
            && seconds < LEAST_CI_SECONDS
        {
            return Err(ProjectError(format!(
                "ci_seconds is {seconds}, and it is a whole number from {LEAST_CI_SECONDS} up"
            )));
        }
        let mut seen = BTreeSet::new();
        if let Some(name) = project
            .environments
            .iter()
            .find(|name| !is_environment(name) || !seen.insert(name.as_str()))
        {
            return Err(ProjectError(format!(
                "environments holds {name:?}, and each entry is one name, once, of small letters, digits and `-`"
            )));
        }
        if !project.environments.is_empty() && !seen.contains("local") {
            return Err(ProjectError(
                "environments needs `local`, the settings of a developer's machine".into(),
            ));
        }
        if let Some(step) = project.delivery.iter().find(|step| !step.is_whole()) {
            return Err(ProjectError(format!(
                "the entry {:?} of delivery needs a name, a command as a list of words, and a branch by its short name when it has one",
                step.name
            )));
        }
        if let Some(one) = project.functions.iter().find(|one| !one.is_whole()) {
            return Err(ProjectError(format!(
                "the entry {:?} of functions needs a folder inside the project, or ., and its events or the tables that it writes, each like databases.main.tables.log or buckets.media",
                one.folder
            )));
        }
        if project.flutter.is_some() && project.dart.is_some() {
            return Err(ProjectError(
                "it names both flutter and dart, and a Flutter SDK holds its own Dart, so name one"
                    .into(),
            ));
        }
        let mut names = BTreeSet::new();
        let mut paths = BTreeSet::new();
        for unit in &project.deploy_units {
            if unit.name.is_empty() || is_outside(&unit.path) {
                return Err(ProjectError(format!(
                    "deploy unit {:?} needs a name and a path inside the project",
                    unit.name
                )));
            }
            if !names.insert(unit.name.as_str()) || !paths.insert(unit.path.as_str()) {
                return Err(ProjectError(format!(
                    "deploy unit {:?} repeats a name or a path",
                    unit.name
                )));
            }
        }
        let mut apps = BTreeSet::new();
        for entry in project.screens.iter().flat_map(|all| &all.apps) {
            let fault = entry.fault().or_else(|| {
                (!apps.insert(entry.app.as_str())).then(|| "is there twice".to_owned())
            });
            if let Some(fault) = fault {
                return Err(ProjectError(format!(
                    "the entry {:?} of {SCREENS}.apps {fault}",
                    entry.app
                )));
            }
        }
        Ok(project)
    }

    /// `known` holds the package folders of the base and the head. A unit in a package goes with it, and a unit in none is always reached.
    pub fn units_for(&self, pick: &Pick, known: &BTreeSet<String>) -> Vec<&DeployUnit> {
        match pick {
            Pick::All { .. } => self.deploy_units.iter().collect(),
            Pick::Some { entries, removed } => self
                .deploy_units
                .iter()
                .filter(|unit| {
                    unit.package(known).is_none_or(|package| {
                        entries.contains(package) || removed.contains(package)
                    })
                })
                .collect(),
        }
    }
}

/// The file of a commit, read from Git once for each project and commit id, as the commits check and the check of settings reads both ask for the base's.
fn text_at(root: &Path, commit: &str) -> Option<String> {
    type Read = ((PathBuf, String), Option<String>);
    let read_now = || {
        let bytes = git::blob_at(root, commit, FILE).ok();
        bytes.and_then(|bytes| String::from_utf8(bytes).ok())
    };
    // A name such as a branch can move, so only a whole commit id is kept.
    if commit.len() != 40 || !commit.bytes().all(|sign| sign.is_ascii_hexdigit()) {
        return read_now();
    }
    static READ: Mutex<Vec<Read>> = Mutex::new(Vec::new());
    let key = (root.to_path_buf(), commit.to_owned());
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, text)) = read.iter().find(|(one, _)| *one == key) {
        return text.clone();
    }
    let text = read_now();
    read.push((key, text.clone()));
    text
}
