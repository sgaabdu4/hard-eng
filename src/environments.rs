//! The settings of each environment in `environments/<name>.json`: compared with each other, so that a setting that was forgotten for live stops the change.
//! No message holds a value of a setting, only its name.
mod compare;
mod deploys;
mod text;
mod tracker;
mod values;
mod worker;

pub(crate) use text::is_here;

use crate::git::{self, Change};
use crate::project;
use crate::work::CheckError;
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

pub(crate) const RULES: [&str; 7] = [MISSING, TYPE, VALUE, SHARED, FILE, SECRET, TRACKER];
const MISSING: &str = "settings-missing";
const TYPE: &str = "settings-type";
const VALUE: &str = "settings-value";
const SHARED: &str = "settings-shared";
const FILE: &str = "settings-file";
const SECRET: &str = "settings-secret";
const TRACKER: &str = "error-tracker";

const FOLDER: &str = "environments/";
const LOCAL: &str = "local";
const STAGING: &str = "staging";
const PRODUCTION: &str = "production";
/// A board has a list for the test site, so a project with this file has one.
const BOARD: &str = "trello.json";
const DEEPEST: usize = 64;
const SAMPLES: [&str; 4] = [".example", ".sample", ".template", ".dist"];
const COPIES: [&str; 9] = [
    "dev",
    "development",
    "live",
    "preview",
    "prod",
    "production",
    "stage",
    "staging",
    "test",
];

/// The settings of each environment by its name.
type Files = BTreeMap<String, Value>;

fn path_of(name: &str) -> String {
    format!("{FOLDER}{name}.json")
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Found {
    file: String,
    rule: &'static str,
    why: String,
    /// The setting, or nothing when the message is about the whole file.
    key: String,
    /// What makes it the same finding on the base. The file that deploys can change its name.
    same: String,
    /// The reason of this finding, when one of the base can have it under another name.
    cause: Option<String>,
    /// The reason that this finding tells of another file.
    covers: Option<String>,
}

impl Found {
    fn new(rule: &'static str, file: &str, why: &str, key: String) -> Found {
        Found {
            file: file.to_owned(),
            rule,
            why: why.to_owned(),
            same: format!("{file} {why}"),
            key,
            cause: None,
            covers: None,
        }
    }

    fn is_same(&self, other: &Found) -> bool {
        self.rule == other.rule
            && ((&self.same, &self.key) == (&other.same, &other.key)
                || self.cause.is_some() && self.cause == other.covers)
    }
}

fn no_tracker(name: &str) -> String {
    format!("{name} has no error tracker")
}

/// JSON in which no name stands twice in one object. A parser would keep only the last one.
struct Once(Value);

impl<'de> Deserialize<'de> for Once {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Once, D::Error> {
        from.deserialize_any(OnceVisitor).map(Once)
    }
}

struct OnceVisitor;

impl<'de> Visitor<'de> for OnceVisitor {
    type Value = Value;

    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("JSON")
    }

    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Value, A::Error> {
        let mut all = Vec::new();
        while let Some(Once(value)) = from.next_element()? {
            all.push(value);
        }
        Ok(Value::Array(all))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Value, A::Error> {
        let mut all = Map::new();
        while let Some(name) = from.next_key::<String>()? {
            let Once(value) = from.next_value()?;
            if all.insert(name, value).is_some() {
                return Err(A::Error::custom("one name stands twice in an object"));
            }
        }
        Ok(Value::Object(all))
    }
}

fn depth(value: &Value) -> usize {
    let deepest = match value {
        Value::Object(inner) => inner.values().map(depth).max(),
        Value::Array(items) => items.iter().map(depth).max(),
        _ => return 0,
    };
    1 + deepest.unwrap_or(0)
}

fn parsed(bytes: &[u8]) -> Result<Value, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "is not UTF-8".to_owned())?;
    // The parser says a place and a form, and never the text itself.
    let Once(value) = serde_json::from_str(text).map_err(|why| format!("is not JSON: {why}"))?;
    match &value {
        Value::Object(inner) if inner.is_empty() => Err("holds no setting".to_owned()),
        Value::Object(_) if depth(&value) > DEEPEST => {
            Err(format!("is deeper than {DEEPEST} levels"))
        }
        Value::Object(_) => Ok(value),
        _ => Err("holds no JSON object".to_owned()),
    }
}

/// The project in the folder, or at a commit.
struct Side<'a> {
    root: &'a Path,
    commit: Option<&'a str>,
    paths: Vec<String>,
}

impl<'a> Side<'a> {
    fn new(root: &'a Path, commit: Option<&'a str>) -> Result<Side<'a>, CheckError> {
        let paths = match commit {
            Some(commit) => git::files_at(root, commit, "."),
            None => git::tree_paths(root, "."),
        };
        let is_read = |path: &String| {
            path.starts_with(FOLDER)
                || deploys::is_sign(path)
                || [project::FILE, BOARD].contains(&path.as_str())
        };
        let mut paths = paths.map_err(|error| CheckError(error.0))?;
        paths.retain(is_read);
        Ok(Side {
            root,
            commit,
            paths,
        })
    }

    fn has(&self, path: &str) -> bool {
        self.paths.iter().any(|one| one == path)
    }

    fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        match self.commit {
            Some(commit) => git::file_at(self.root, commit, path).ok().flatten(),
            None => git::read_project_file(self.root, path),
        }
    }

    fn text(&self, path: &str) -> Option<String> {
        String::from_utf8(self.bytes(path)?).ok()
    }

    /// The names that `environments` of `hard-eng.json` lists.
    fn declared(&self) -> Option<Vec<String>> {
        let text = self.text(project::FILE)?;
        let names = project::Project::partial(&text).ok()?.environments;
        (!names.is_empty()).then_some(names)
    }
}

fn is_schema(path: &str) -> bool {
    let name = path.to_lowercase();
    name.ends_with(".schema.json") || name.ends_with("/schema.json")
}

/// The name of the environment when the path is a settings file.
fn environment(path: &str) -> Option<&str> {
    let name = path.strip_prefix(FOLDER)?.strip_suffix(".json")?;
    (!name.contains('/') && !is_schema(path)).then_some(name)
}

fn judged(side: &Side<'_>) -> Vec<Found> {
    let mut found = Vec::new();
    for path in side.paths.iter().filter(|path| deploys::is_sign(path)) {
        if let Some(text) = side.text(path) {
            worker::judge(path, &text, &mut found);
        }
    }
    let mut add = |file: &str, why: &str| {
        found.push(Found::new(FILE, file, why, String::new()));
    };
    let declared = side.declared();
    let is_used = declared.is_some() || side.paths.iter().any(|path| environment(path).is_some());
    let read = |path: &str| side.text(path);
    let deployed = deploys::of(&side.paths, &read);
    if !is_used && deployed.is_empty() {
        return found;
    }
    let mut there = BTreeSet::new();
    let mut files = Files::new();
    let inside = side.paths.iter().filter(|path| path.starts_with(FOLDER));
    for path in inside.filter(|path| !is_schema(path)) {
        let Some(name) = environment(path) else {
            if is_used {
                add(
                    path,
                    "is no `environments/<name>.json`, and this folder holds only such files",
                );
            }
            continue;
        };
        if !project::is_environment(name) {
            add(
                path,
                "has a name with other signs than small letters, digits and `-`",
            );
            continue;
        }
        there.insert(name);
        let bytes = side.bytes(path);
        let value = bytes
            .ok_or_else(|| "is a link or cannot be read, and it has to be a plain file".to_owned());
        match value.and_then(|bytes| parsed(&bytes)) {
            Ok(value) => drop(files.insert(name.to_owned(), value)),
            Err(why) => add(path, &why),
        }
    }
    let mut wanted: BTreeSet<&str> = [LOCAL].into();
    match &declared {
        Some(names) => wanted.extend(names.iter().map(String::as_str)),
        None => drop(wanted.insert(PRODUCTION)),
    }
    if side.has(BOARD) {
        wanted.insert(STAGING);
    }
    wanted.extend(deployed.keys());
    for name in wanted.iter().filter(|name| !there.contains(*name)) {
        let more = if declared.is_none() && *name == PRODUCTION && !deployed.contains_key(name) {
            ". A project without this environment names its own in `environments` of hard-eng.json"
        } else {
            ""
        };
        let holds = if *name == LOCAL {
            "It names each open setting for this machine, with null for a service that has none here".to_owned()
        } else {
            format!(
                "It holds the open settings of {name}, with the address of an error tracker (a Sentry DSN) and `environment` set to \"{name}\" beside it{more}"
            )
        };
        add(
            &path_of(name),
            &format!("is missing, and the project has this environment. {holds}"),
        );
    }
    if let Some(names) = &declared {
        for name in there
            .iter()
            .filter(|name| !names.iter().any(|it| it == *name))
        {
            add(
                &path_of(name),
                "is not in the list `environments` of hard-eng.json",
            );
        }
    }
    for (name, top) in &files {
        values::judge(name, &path_of(name), top, &mut found);
    }
    compare::names(&files, &mut found);
    compare::shared(&files, &mut found);
    tracker::judge(&files, &mut found);
    for (name, (file, job)) in &deployed {
        if files
            .get(*name)
            .is_some_and(|top| tracker::is_set(name, top))
        {
            continue;
        }
        // A tracker with a fault is one that a later change can still take away.
        let has_none = files
            .get(*name)
            .map_or(!there.contains(name), tracker::has_none);
        let job = job.as_ref().map(|job| format!("the job `{job}` "));
        let why = format!(
            "{}deploys to {name}, so {} needs the address of an error tracker (a Sentry DSN) and `environment` set to \"{name}\" beside it",
            job.unwrap_or_default(),
            path_of(name)
        );
        found.push(Found {
            same: format!("deploys to {name}"),
            covers: has_none.then(|| no_tracker(name)),
            ..Found::new(TRACKER, file, &why, String::new())
        });
    }
    found
}

/// The environment whose settings a file such as `.env.staging` or `.env.local` holds outside of the folder.
fn outside(path: &str, names: &BTreeSet<String>) -> Option<&'static str> {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let name = name.to_lowercase();
    let is_other = folders.split('/').any(|part| {
        [
            "node_modules",
            "vendor",
            ".agents",
            ".claude",
            ".codex",
            ".hooks",
        ]
        .contains(&part)
    });
    if is_other || SAMPLES.iter().any(|end| name.ends_with(end)) {
        return None;
    }
    if name == ".env" || name.starts_with(".env.") && name.ends_with(".local") {
        return Some(
            "holds the settings of one machine. Take it out of Git and name it in .gitignore",
        );
    }
    let end = name.strip_prefix(".env.")?;
    (COPIES.contains(&end) || names.contains(end)).then_some(
        "holds settings beside environments/. Move the open ones into the file of that environment and each secret into the CI or .env.local",
    )
}

fn is_dotenv(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .is_some_and(|name| name.to_lowercase().starts_with(".env"))
}

pub(crate) fn is_read(path: &str) -> bool {
    path.starts_with(FOLDER)
        || deploys::is_sign(path)
        || is_dotenv(path)
        || [project::FILE, BOARD].contains(&path)
}

pub(crate) fn reads(changes: &[Change]) -> bool {
    changes.iter().any(|change| is_read(&change.path))
}

#[derive(Default)]
pub(crate) struct Weighed {
    new: Vec<Found>,
    pub(crate) old: usize,
}

pub(crate) fn weigh(root: &Path, base: &str, changes: &[Change]) -> Result<Weighed, CheckError> {
    if !reads(changes) {
        return Ok(Weighed::default());
    }
    let side = Side::new(root, None)?;
    let mut found = judged(&side);
    let names: BTreeSet<String> = side
        .paths
        .iter()
        .filter_map(|path| environment(path))
        .filter(|name| *name != LOCAL)
        .map(str::to_owned)
        .collect();
    if !names.is_empty() || side.declared().is_some() {
        for change in changes.iter().filter(|change| !change.deleted) {
            if let Some(why) = outside(&change.path, &names) {
                found.push(Found::new(FILE, &change.path, why, String::new()));
            }
        }
    }
    if found.is_empty() {
        return Ok(Weighed::default());
    }
    let side = Side::new(root, Some(base))?;
    let mut before = judged(&side);
    for path in changes
        .iter()
        .map(|change| &change.path)
        .filter(|path| is_dotenv(path))
    {
        if let Some(why) = outside(path, &names)
            && git::file_at(root, base, path)
                .map_err(|error| CheckError(error.0))?
                .is_some()
        {
            before.push(Found::new(FILE, path, why, String::new()));
        }
    }
    let is_old = |one: &Found| before.iter().any(|other| one.is_same(other));
    let (old, new) = found.into_iter().partition::<Vec<_>, _>(is_old);
    Ok(Weighed {
        new,
        old: old.len(),
    })
}

impl Weighed {
    /// The file and the rule of each finding. A setting that is missing has no line, so all stand at the first one.
    pub(crate) fn places(&self) -> BTreeSet<(&str, &'static str)> {
        self.new
            .iter()
            .map(|one| (one.file.as_str(), one.rule))
            .collect()
    }

    /// One line for each file and cause, with the names of all settings.
    pub(crate) fn notes(&self) -> Vec<String> {
        let mut all: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
        for one in &self.new {
            let keys = all.entry((&one.file, &one.why)).or_default();
            keys.extend((!one.key.is_empty()).then_some(one.key.as_str()));
        }
        all.into_iter()
            .map(|((file, why), keys)| {
                let keys: Vec<&str> = keys.into_iter().collect();
                let end = if keys.is_empty() { "" } else { ": " };
                format!("{file}: {why}{end}{}", keys.join(", "))
            })
            .collect()
    }
}
