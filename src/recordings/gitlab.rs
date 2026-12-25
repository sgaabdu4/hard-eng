//! The jobs of a GitLab pipeline, with the included files of the repository, and what each keeps.

mod secret;

use super::artifacts::judged;
use super::suites::{At, Walk};
use super::upload;
use super::variables::Variables;
use super::{Ci, Project, joined, line_of_key};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::{Mapping, Value};

pub(super) const ROOT: &str = ".gitlab-ci.yml";
const RESERVED: [&str; 10] = [
    "stages",
    "variables",
    "default",
    "include",
    "workflow",
    "image",
    "services",
    "before_script",
    "after_script",
    "cache",
];
const DEPTH: usize = 11;

#[derive(Default)]
struct Pipeline {
    keys: Mapping,
    /// The file and the line that state each key last.
    stated: BTreeMap<String, (String, u32)>,
    sources: BTreeMap<String, BTreeSet<String>>,
    seen: BTreeSet<String>,
    /// An included file is not in the repository.
    is_partial: bool,
    children: Vec<String>,
}

fn merge(under: &mut Value, over: Value) {
    match (under, over) {
        (Value::Mapping(under), Value::Mapping(over)) => {
            for (key, value) in over {
                match under.get_mut(&key) {
                    Some(found) => merge(found, value),
                    None => {
                        under.insert(key, value);
                    }
                }
            }
        }
        (under, over) => *under = over,
    }
}

fn document(text: &str) -> Option<Mapping> {
    let mut last = None;
    for part in yaml_serde::Deserializer::from_str(text) {
        let mut value = Value::deserialize(part).ok()?;
        value.apply_merge().ok()?;
        last = Some(value);
    }
    match last? {
        Value::Mapping(map) => Some(map),
        _ => None,
    }
}

fn list(value: &Value) -> Vec<&Value> {
    match value {
        Value::Sequence(items) => items.iter().collect(),
        Value::Null => Vec::new(),
        other => vec![other],
    }
}

/// The files of the repository that an include names, and whether it names any other file.
fn included(project: &Project<'_>, include: &Value) -> (Vec<String>, bool) {
    let mut files = Vec::new();
    let mut is_partial = false;
    for item in list(include) {
        let local = item.as_str().filter(|path| !path.contains("://"));
        let local = local.or_else(|| item.get("local")?.as_str());
        let Some(path) = local.and_then(|path| joined("", path.trim_start_matches('/'))) else {
            is_partial = true;
            continue;
        };
        let found: Vec<String> = project
            .files
            .iter()
            .filter(|file| **file == path || path.contains('*') && upload::like(&path, file))
            .cloned()
            .collect();
        is_partial |= found.is_empty();
        files.extend(found);
    }
    (files, is_partial)
}

impl Pipeline {
    fn load(&mut self, project: &Project<'_>, path: &str) {
        if !self.seen.insert(path.to_owned()) {
            return;
        }
        let text = project.text(path);
        let Some((text, map)) = text.and_then(|text| {
            let map = document(&text)?;
            Some((text, map))
        }) else {
            self.is_partial = true;
            return;
        };
        if let Some(include) = map.get("include") {
            let (files, is_partial) = included(project, include);
            self.is_partial |= is_partial;
            for file in files {
                self.load(project, &file);
            }
        }
        for (key, value) in map {
            let Some(name) = key.as_str().map(str::to_owned) else {
                continue;
            };
            if name == "include" {
                continue;
            }
            let line = line_of_key(&text, None, &name);
            self.stated.insert(name.clone(), (path.to_owned(), line));
            self.sources
                .entry(name)
                .or_default()
                .insert(path.to_owned());
            match self.keys.get_mut(&key) {
                Some(under) => merge(under, value),
                None => {
                    self.keys.insert(key, value);
                }
            }
        }
    }

    /// The job with all that it extends. False when a parent is not there.
    fn extended(&self, name: &str, files: &mut BTreeSet<String>, depth: usize) -> (Value, bool) {
        let Some(job) = self.keys.get(name) else {
            return (Value::Null, false);
        };
        files.extend(self.sources.get(name).into_iter().flatten().cloned());
        let parents = job.get("extends").map(list).unwrap_or_default();
        let mut value = Value::Mapping(Mapping::new());
        let mut is_whole = true;
        for parent in parents.iter().filter_map(|parent| parent.as_str()) {
            if depth >= DEPTH {
                return (job.clone(), false);
            }
            let (found, whole) = self.extended(parent, files, depth + 1);
            is_whole &= whole;
            if !found.is_null() {
                merge(&mut value, found);
            }
        }
        merge(&mut value, job.clone());
        (value, is_whole)
    }

    /// The value with each `!reference` in the place of its target.
    fn expanded(&self, value: &Value, files: &mut BTreeSet<String>, depth: usize) -> Value {
        if depth >= DEPTH {
            return Value::Null;
        }
        match value {
            Value::Tagged(tagged) if tagged.tag == "reference" => {
                let mut path = list(&tagged.value).into_iter().filter_map(Value::as_str);
                let Some(name) = path.next() else {
                    return Value::Null;
                };
                let (mut found, _) = self.extended(name, files, depth);
                for key in path {
                    found = found.get(key).cloned().unwrap_or(Value::Null);
                }
                self.expanded(&found, files, depth + 1)
            }
            Value::Sequence(items) => Value::Sequence(
                items
                    .iter()
                    .map(|item| self.expanded(item, files, depth + 1))
                    .collect(),
            ),
            Value::Mapping(map) => Value::Mapping(
                map.iter()
                    .map(|(key, item)| (key.clone(), self.expanded(item, files, depth + 1)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// The commands of a job: those before and of the script, and those after it.
    fn scripts(&self, job: &Value, files: &mut BTreeSet<String>) -> [Vec<String>; 2] {
        let parts: [&[&str]; 2] = [&["before_script", "script"], &["after_script"]];
        parts.map(|keys| {
            let mut script = Vec::new();
            for key in keys {
                if let Some(value) = self.inherited(job, key, files) {
                    lines(&value, &mut script);
                }
            }
            script
        })
    }

    /// The value of a key that a job takes from `default` or from the top when it has none.
    fn inherited(&self, job: &Value, key: &str, files: &mut BTreeSet<String>) -> Option<Value> {
        if let Some(own) = job.get(key) {
            return Some(self.expanded(own, files, 0));
        }
        let takes = job
            .get("inherit")
            .and_then(|inherit| inherit.get("default"));
        if takes.and_then(Value::as_bool) == Some(false) {
            return None;
        }
        let (name, value) = match self.keys.get("default").and_then(|found| found.get(key)) {
            Some(value) => ("default", value),
            None if RESERVED.contains(&key) => (key, self.keys.get(key)?),
            None => return None,
        };
        files.extend(self.sources.get(name).into_iter().flatten().cloned());
        Some(self.expanded(value, files, 0))
    }
}

pub(super) fn judge(project: &Project<'_>, ci: &mut Ci) {
    let mut todo = vec![ROOT.to_owned()];
    let mut done = BTreeSet::new();
    while let Some(root) = todo.pop() {
        if !project.has(&root) || !done.insert(root.clone()) {
            continue;
        }
        let mut pipeline = Pipeline::default();
        pipeline.load(project, &root);
        if pipeline.is_partial && project.has_suite() {
            ci.notes.insert(format!(
                "{root} includes a file that cannot be read here, or is no YAML map, so not all jobs are judged"
            ));
        }
        let names: Vec<String> = pipeline.stated.keys().cloned().collect();
        for name in names {
            if !name.starts_with('.') && !RESERVED.contains(&name.as_str()) {
                judge_job(project, ci, &mut pipeline, &name);
            }
        }
        todo.append(&mut pipeline.children);
    }
}

/// The lines of the pipeline file that state a job which reads no value that can be secret.
pub(super) fn open_lines(project: &Project<'_>) -> BTreeSet<u32> {
    let mut pipeline = Pipeline::default();
    pipeline.load(project, ROOT);
    // What an include gives a job is unknown when it cannot be read, so no job is open.
    if pipeline.is_partial {
        return BTreeSet::new();
    }
    let stated = pipeline.stated.iter();
    let found = stated.filter(|(name, (file, _))| {
        let mut files = BTreeSet::new();
        let (job, is_whole) = pipeline.extended(name, &mut files, 0);
        file == ROOT && is_whole && {
            let parts = pipeline.scripts(&job, &mut files);
            let walk = walked(project, &parts);
            pipeline.secret(&job, &parts, &walk).is_none()
        }
    });
    found.map(|(_, (_, line))| *line).collect()
}

/// The test runs that the commands of a job start.
fn walked<'a>(project: &'a Project<'a>, parts: &[Vec<String>]) -> Walk<'a> {
    let mut walk = Walk::new(project);
    for script in parts {
        let text = script
            .join("\n")
            .replace("$CI_PROJECT_DIR", "/@root")
            .replace("${CI_PROJECT_DIR}", "/@root");
        let at = At {
            folder: Some(String::new()),
            outputs: Vec::new(),
        };
        walk.run(&text, &at, 0);
    }
    walk
}

/// All commands of a script value, also from nested lists.
pub(super) fn lines(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(line) => into.push(line.clone()),
        Value::Sequence(items) => items.iter().for_each(|item| lines(item, into)),
        _ => {}
    }
}

fn judge_job(project: &Project<'_>, ci: &mut Ci, pipeline: &mut Pipeline, name: &str) {
    let mut files = BTreeSet::new();
    let (job, is_whole) = pipeline.extended(name, &mut files, 0);
    if let Some(child) = job
        .get("trigger")
        .and_then(|trigger| trigger.get("include"))
    {
        let (children, is_partial) = included(project, child);
        if is_partial && project.has_suite() {
            let file = pipeline.stated.get(name).map_or("", |(file, _)| file);
            ci.notes.insert(format!(
                "{file} job {name} starts a child pipeline from a file that cannot be read here, so the jobs of that file are not judged"
            ));
        }
        pipeline.children.extend(children);
    }
    if job.get("script").is_none() {
        return;
    }
    let parts = pipeline.scripts(&job, &mut files);
    let mut walk = walked(project, &parts);
    let (file, line) = pipeline.stated.get(name).cloned().unwrap_or_default();
    let notes = std::mem::take(&mut walk.notes);
    ci.notes.extend(
        notes
            .into_iter()
            .map(|note| format!("{file} job {name}: {note}")),
    );
    if walk.found.is_empty() {
        return;
    }
    if pipeline.is_partial {
        ci.notes.insert(format!(
            "{file} job {name}: an included file of the pipeline cannot be read here and can change this job, so its recording is not judged"
        ));
        return;
    }
    if !is_whole {
        ci.notes.insert(format!(
            "{file} job {name} extends a job that cannot be read, so its recording is not judged"
        ));
        return;
    }
    let artifacts = pipeline.inherited(&job, "artifacts", &mut files);
    let secret = pipeline.secret(&job, &parts, &walk);
    let artifacts = artifacts.as_ref();
    let Some(said) = judged(ci, &file, name, secret.as_deref(), artifacts, &walk.found) else {
        return;
    };
    files.extend(walk.used);
    ci.add(&file, line, said, &files);
}
