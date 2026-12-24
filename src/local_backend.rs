//! The rules `no-local-backend` and `compose-fixed-name`. They read files and start nothing.
mod actions;
mod ci;
mod commands;
mod named;
mod paths;
mod runners;
mod scripts;
mod sources;

use crate::git::{self, Change};
use crate::stack::compose;
use crate::stack::find::{self, Backend, Kind};
use crate::work::CheckError;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MISSING: &str = "no-local-backend";
const SHARED: &str = "compose-fixed-name";
const FRAMEWORKS: [&str; 13] = [
    "@angular/core",
    "@remix-run/react",
    "@sveltejs/kit",
    "astro",
    "expo",
    "next",
    "nuxt",
    "react",
    "react-native",
    "solid-js",
    "svelte",
    "vite",
    "vue",
];
const APP_SCRIPTS: [&str; 3] = ["dev", "serve", "start"];
/// A script that only runs these starts a backend and not an app.
const BACKEND_PROGRAMS: [&str; 5] = [
    "appwrite",
    "docker",
    "docker-compose",
    "hard-eng",
    "supabase",
];

/// True for a change that no other rule reads and that these rules judge.
pub(crate) fn reads(changes: &[Change]) -> bool {
    changes.iter().any(|change| {
        let (folder, name) = find::split(&change.path);
        ci::is_ci_file(&change.path)
            || find::split(folder).1 == "supabase" && find::SUPABASE.contains(&name)
    })
}

fn is_started(backend: &Backend, started: &commands::Started) -> bool {
    match backend.kind {
        Kind::Supabase { .. } => started.supabase,
        Kind::Appwrite { .. } => started.appwrite,
    }
}

fn is_app_manifest(manifest: &Value) -> bool {
    let has_framework = ["dependencies", "devDependencies"].iter().any(|list| {
        let held = manifest.get(list).and_then(Value::as_object);
        held.is_some_and(|held| FRAMEWORKS.iter().any(|name| held.contains_key(*name)))
    });
    let serves = APP_SCRIPTS.iter().any(|name| {
        let script = manifest.get("scripts").and_then(|all| all.get(name));
        script.and_then(Value::as_str).is_some_and(|script| {
            crate::guard::programs(script).iter().any(|words| {
                let first = words.first().map_or("", String::as_str);
                let program = first.rsplit('/').next().unwrap_or(first);
                !BACKEND_PROGRAMS.contains(&program)
            })
        })
    });
    has_framework || serves
}

fn has_app(files: &[String], read: &dyn Fn(&str) -> Option<String>) -> bool {
    files
        .iter()
        .filter(|file| find::is_own(file))
        .any(|file| match find::split(file).1 {
            "package.json" => read(file)
                .and_then(|text| serde_json::from_str(&text).ok())
                .is_some_and(|manifest| is_app_manifest(&manifest)),
            "pubspec.yaml" => read(file)
                .and_then(|text| yaml_serde::from_str::<yaml_serde::Value>(&text).ok())
                .is_some_and(|spec| {
                    let needs = spec.get("dependencies");
                    needs.and_then(|needs| needs.get("flutter")).is_some()
                }),
            _ => false,
        })
}

struct Judging<'a> {
    changes: &'a [Change],
    read: &'a dyn Fn(&str) -> Option<String>,
    findings: &'a mut BTreeSet<(String, u32, String)>,
    notes: Vec<String>,
}

impl Judging<'_> {
    fn is_changed(&self, path: &str) -> bool {
        let is_it = |change: &Change| !change.deleted && change.path == path;
        self.changes.iter().any(is_it)
    }

    fn shared_names(&mut self, compose: &[String]) {
        if !compose.iter().any(|file| self.is_changed(file)) {
            return;
        }
        let files: Vec<(String, String)> = compose
            .iter()
            .filter_map(|file| Some((file.clone(), (self.read)(file)?)))
            .collect();
        let found = match compose::faults(&files) {
            Ok(found) => found,
            Err(why) => {
                self.notes.push(format!("{SHARED} is not judged: {why}"));
                return;
            }
        };
        self.notes.extend(found.not_judged);
        // The job prints a few notes only, so each kind of name gets one, with its first place.
        let mut kinds: BTreeMap<(String, String), (String, usize)> = BTreeMap::new();
        for fault in found.faults {
            if !self.is_changed(&fault.file) {
                continue;
            }
            let line = u32::try_from(fault.line).unwrap_or(u32::MAX);
            let kind = fault.found.split([':', '=']).next().unwrap_or_default();
            let first = || {
                let place = format!("{}:{line}: {}: {}", fault.file, fault.found, fault.wanted);
                (place, 0)
            };
            let key = (fault.file.clone(), kind.to_owned());
            kinds.entry(key).or_insert_with(first).1 += 1;
            self.findings.insert((fault.file, line, SHARED.to_owned()));
        }
        for ((_, kind), (first, count)) in kinds {
            let others = match count - 1 {
                0 => String::new(),
                more => format!(" ({more} more {kind} in this file, each at its finding)"),
            };
            self.notes.push(format!("{first}{others}"));
        }
    }

    fn missing(
        &mut self,
        backend: &Backend,
        started: &commands::Started,
        has_app: bool,
        unreached: &dyn Fn() -> Option<String>,
    ) {
        let file = backend.file().to_owned();
        if is_started(backend, started) {
            return;
        }
        let is_touched = self.changes.iter().any(|change| {
            ci::is_ci_file(&change.path)
                || started.pipeline.contains(&change.path)
                || find::split(&change.path).1 == "package.json"
                || backend.files().contains(&&*change.path)
        });
        if !has_app {
            self.notes.push(format!(
                "{file}: there is no app in this project, so no CI job is asked to start this local backend"
            ));
        } else if let Some(unread) = started.unknown.first() {
            self.notes.push(format!(
                "{file}: whether a CI job starts this local backend is not judged, because {unread} can start it and is not read"
            ));
        } else if let Some(why) = unreached() {
            self.notes.push(format!(
                "{file}: whether a CI job starts this local backend is not judged, because {why}"
            ));
        } else if is_touched {
            self.findings.insert((file, 1, MISSING.to_owned()));
        } else {
            self.notes.push(format!(
                "{file}: no CI job starts this local backend; a change of this file, a CI file or package.json has to add one"
            ));
        }
    }
}

/// Adds the findings of both rules, and puts what they only name before the other notes.
pub(crate) fn judge(
    root: &Path,
    changes: &[Change],
    findings: &mut BTreeSet<(String, u32, String)>,
    notes: &mut Vec<String>,
) -> Result<(), CheckError> {
    if !find::may_have_backend(root) {
        return Ok(());
    }
    let failed = |error: git::GitError| CheckError(error.0);
    let files = git::tree_files(root, ".").map_err(failed)?;
    let read = |path: &str| {
        let bytes = git::read_project_file(root, path)?;
        String::from_utf8(bytes).ok()
    };
    let found = find::find(&files, &read);
    let mut judging = Judging {
        changes,
        read: &read,
        findings,
        notes: Vec::new(),
    };
    for path in &found.unread {
        if judging.is_changed(path) {
            judging.notes.push(format!(
                "{path} names an Appwrite image and cannot be read, so its names are not judged"
            ));
        }
    }
    // By the two files that make a self-hosted Appwrite, a config alone can be the hosted service.
    let local: Vec<&Backend> = found
        .backends
        .iter()
        .filter(|backend| match &backend.kind {
            Kind::Supabase { .. } => true,
            Kind::Appwrite { configs, compose } => !configs.is_empty() && !compose.is_empty(),
        })
        .collect();
    if !local.is_empty() {
        let top = git::repository(root).map_err(failed)?;
        let top_files = git::tree_files(&top, ".").map_err(failed)?;
        let started = ci::started(&top, &top_files);
        let has_app = has_app(&files, &read);
        for backend in local {
            if let Kind::Appwrite { compose, .. } = &backend.kind {
                judging.shared_names(compose);
            }
            let unreached = || named::unreached(&top, &top_files, &started, &backend.kind);
            judging.missing(backend, &started, has_app, &unreached);
        }
    }
    notes.splice(0..0, judging.notes);
    Ok(())
}
