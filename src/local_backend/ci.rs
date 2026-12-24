//! The commands of the CI jobs: GitHub workflows with their actions, and the GitLab pipeline.
use super::actions;
use super::commands::{Shell, Started};
use super::paths::{self, join};
use crate::git;
use std::path::Path;
use yaml_serde::Value;

const WORKFLOWS: &str = ".github/workflows/";
const ACTIONS: &str = ".github/actions/";
const PIPELINE: &str = ".gitlab-ci.yml";
/// Top keys of a pipeline that are not jobs.
const NOT_JOBS: [&str; 9] = [
    "after_script",
    "before_script",
    "cache",
    "default",
    "image",
    "include",
    "services",
    "stages",
    "variables",
];
/// How deep `extends`, `include` and `!reference` are followed.
const DEPTH: u32 = 10;

fn is_yaml(path: &str) -> bool {
    path.ends_with(".yml") || path.ends_with(".yaml")
}

pub(crate) fn is_ci_file(path: &str) -> bool {
    is_yaml(path) && (path.starts_with(WORKFLOWS) || path.starts_with(ACTIONS)) || path == PIPELINE
}

fn parsed(top: &Path, path: &str) -> Option<Value> {
    let bytes = git::read_project_file(top, path)?;
    let mut value: Value = yaml_serde::from_slice(&bytes).ok()?;
    value.apply_merge().ok()?;
    Some(value)
}

/// The folder that a step, job or workflow sets; none when it is built at run time.
fn folder(held: Option<&Value>, inherited: &Option<String>) -> Option<String> {
    match held.and_then(Value::as_str) {
        Some(text) => join("", &paths::expanded(text)),
        None => inherited.clone(),
    }
}

fn run_default(holder: &Value, inherited: &Option<String>) -> Option<String> {
    let run = holder.get("defaults").and_then(|held| held.get("run"));
    folder(run.and_then(|run| run.get("working-directory")), inherited)
}

pub(super) struct Reader<'a> {
    top: &'a Path,
    pub(super) shell: Shell<'a>,
}

impl Reader<'_> {
    fn unknown(&mut self, what: &str) {
        self.shell.started.unknown.insert(what.to_owned());
    }

    fn steps(&mut self, steps: Option<&Value>, inherited: &Option<String>, file: &str, depth: u32) {
        for step in steps.and_then(Value::as_sequence).into_iter().flatten() {
            if let Some(run) = step.get("run").and_then(Value::as_str) {
                let dir = folder(step.get("working-directory"), inherited);
                let shell = step.get("shell").and_then(Value::as_str);
                if shell.is_none_or(actions::is_posix) {
                    self.shell.run(run, dir, file, 0);
                } else {
                    actions::other_language(&mut self.shell, run, file);
                }
            }
            let Some(uses) = step.get("uses").and_then(Value::as_str) else {
                continue;
            };
            match uses.strip_prefix("./") {
                Some(action) => self.action(action.trim_end_matches('/'), depth + 1),
                None => actions::external(&mut self.shell, uses, step.get("with"), inherited, file),
            }
        }
    }

    fn action(&mut self, folder: &str, depth: u32) {
        if depth > DEPTH {
            return self.unknown(folder);
        }
        for name in ["action.yml", "action.yaml"] {
            let path = format!("{folder}/{name}");
            if git::read_project_file(self.top, &path).is_none() {
                continue;
            }
            let Some(action) = parsed(self.top, &path) else {
                return self.unknown(&path);
            };
            let runs = action.get("runs");
            let using = runs.and_then(|runs| runs.get("using")?.as_str());
            if using != Some("composite") {
                return self.unknown(&path);
            }
            let steps = runs.and_then(|runs| runs.get("steps"));
            return self.steps(steps, &Some(String::new()), &path, depth);
        }
    }

    fn workflow(&mut self, path: &str) {
        let Some(workflow) = parsed(self.top, path) else {
            return self.unknown(path);
        };
        let shared = run_default(&workflow, &Some(String::new()));
        let jobs = workflow.get("jobs").and_then(Value::as_mapping);
        for (name, job) in jobs.into_iter().flatten() {
            self.shell.begin_job();
            let called = job.get("uses").and_then(Value::as_str);
            // A workflow of this repository is read as a file of its own.
            if called.is_some_and(|called| !called.starts_with("./")) {
                self.unknown(path);
            }
            let dir = run_default(job, &shared);
            self.steps(job.get("steps"), &dir, path, 0);
            self.shell.end_job(name.as_str().unwrap_or_default(), path);
        }
    }

    /// The pipeline file with each local file that it includes; the file itself wins.
    fn included(&mut self, path: &str, depth: u32, all: &mut yaml_serde::Mapping) {
        let Some(file) = parsed(self.top, path) else {
            return self.unknown(path);
        };
        self.shell.started.pipeline.insert(path.to_owned());
        let include = file.get("include").cloned();
        let entries = match include {
            Some(Value::Sequence(entries)) => entries,
            Some(one) => vec![one],
            None => Vec::new(),
        };
        for entry in entries {
            let local = entry
                .as_str()
                .or_else(|| entry.get("local").and_then(Value::as_str));
            match local {
                Some(local) if !local.contains(['*', '$', ':']) && depth < DEPTH => {
                    self.included(local.trim_start_matches('/'), depth + 1, all);
                }
                // A template of GitLab itself starts no backend of a project.
                None if entry.get("template").is_some() => {}
                _ => self.unknown(path),
            }
        }
        for (key, value) in file.as_mapping().into_iter().flatten() {
            match (all.get_mut(key), value) {
                (Some(Value::Mapping(held)), Value::Mapping(new)) => {
                    held.extend(new.iter().map(|(key, value)| (key.clone(), value.clone())));
                }
                _ => {
                    all.insert(key.clone(), value.clone());
                }
            }
        }
    }

    /// The keys of a job with the ones that it takes with `extends`.
    fn extended(&mut self, all: &Value, name: &str, depth: u32) -> yaml_serde::Mapping {
        let mut keys = yaml_serde::Mapping::new();
        let Some(job) = all.get(name).and_then(Value::as_mapping) else {
            self.unknown(PIPELINE);
            return keys;
        };
        let parents = match job.get("extends") {
            Some(Value::String(one)) => vec![one.clone()],
            Some(Value::Sequence(many)) => many
                .iter()
                .filter_map(|one| one.as_str().map(str::to_owned))
                .collect(),
            _ => Vec::new(),
        };
        for parent in parents {
            if depth < DEPTH {
                keys.extend(self.extended(all, &parent, depth + 1));
            }
        }
        keys.extend(job.iter().map(|(key, value)| (key.clone(), value.clone())));
        keys
    }

    /// The lines of a script, with each `!reference` in them filled in.
    fn lines(&mut self, all: &Value, value: &Value, depth: u32, lines: &mut Vec<String>) {
        if depth > DEPTH {
            return self.unknown(PIPELINE);
        }
        match value {
            Value::String(line) => lines.push(line.clone()),
            Value::Sequence(many) => {
                for one in many {
                    self.lines(all, one, depth + 1, lines);
                }
            }
            Value::Tagged(tagged) if tagged.tag == "reference" => {
                let path = tagged.value.as_sequence().into_iter().flatten();
                let held = path
                    .map(Value::as_str)
                    .try_fold(all, |at, key| at.get(key?));
                match held {
                    Some(held) => self.lines(all, held, depth + 1, lines),
                    None => self.unknown(PIPELINE),
                }
            }
            _ => {}
        }
    }

    fn pipeline(&mut self) {
        let mut all = yaml_serde::Mapping::new();
        self.included(PIPELINE, 0, &mut all);
        let all = Value::Mapping(all);
        let names: Vec<String> = all
            .as_mapping()
            .into_iter()
            .flatten()
            .filter_map(|(key, value)| value.is_mapping().then(|| key.as_str())?)
            .filter(|name| !name.starts_with('.') && !NOT_JOBS.contains(name))
            .map(str::to_owned)
            .collect();
        for name in names {
            let job = self.extended(&all, &name, 0);
            // A child or a downstream pipeline, which is not read.
            if job.contains_key("trigger") {
                self.unknown(PIPELINE);
            }
            let Some(script) = job.get("script") else {
                continue;
            };
            let before = job
                .get("before_script")
                .or_else(|| all.get("default")?.get("before_script"))
                .or_else(|| all.get("before_script"));
            let mut lines = Vec::new();
            for part in before.into_iter().chain([script]) {
                self.lines(&all, part, 0, &mut lines);
            }
            self.shell.begin_job();
            self.shell
                .run(&lines.join("\n"), Some(String::new()), PIPELINE, 0);
            self.shell.end_job(&name, PIPELINE);
        }
    }
}

/// What the jobs of the repository start. `files` are its files.
pub(crate) fn started(top: &Path, files: &[String]) -> Started {
    let mut reader = Reader {
        top,
        shell: Shell::new(top, files),
    };
    let workflows = files.iter().filter(|path| {
        path.strip_prefix(WORKFLOWS)
            .is_some_and(|name| !name.contains('/') && is_yaml(name))
    });
    for path in workflows {
        reader.workflow(path);
    }
    if files.iter().any(|path| path == PIPELINE) {
        reader.pipeline();
    }
    reader.shell.started.read = reader.shell.sources;
    reader.shell.started
}
