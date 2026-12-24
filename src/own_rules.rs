use crate::git::{Added, Change};
use crate::jobs;
use crate::report::{self, Format, JsonPlaces, JsonSpec, JsonType};
use crate::rules::{self, Engine};
use crate::work::{CheckError, Job, has_modules_folder, identity, io};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const EVIDENCE: &str = "own-rules.evidence.json";
const NOT_READ: [&str; 6] = [
    "ui-atomic-layers",
    "ui-base-elements-in-library",
    "ui-disclosure-part",
    "ui-loading-states",
    "ui-screen-styling",
    "ui-typed-values",
];
const NOT_READ_WHY: &str = "the project names no screen folders";

pub(crate) struct Run<'a> {
    pub(crate) root: &'a Path,
    pub(crate) dir: &'a Path,
    pub(crate) changes: &'a [Change],
    pub(crate) added: &'a Added,
}

fn ruled(changes: &[Change]) -> impl Iterator<Item = &str> {
    changes
        .iter()
        .filter(|change| !change.deleted && !has_modules_folder(&change.path))
        .map(|change| change.path.as_str())
        .filter(|path| rules::reading(path).is_some())
}

pub(crate) fn reads(changes: &[Change]) -> bool {
    ruled(changes).next().is_some()
}

pub(crate) fn job(run: &Run<'_>) -> Result<(Job, Vec<String>), CheckError> {
    let engine = Engine::embedded().map_err(CheckError)?;
    let mut sources = BTreeMap::new();
    for path in ruled(run.changes) {
        if let Some(text) = source(run.root, path)? {
            sources.insert(path, text);
        }
    }
    let (found, _) = engine
        .scan(sources.iter().map(|(path, text)| (*path, text.as_str())))
        .map_err(CheckError)?
        .into_parts();
    let added: BTreeSet<(&str, u32)> = run
        .added
        .lines
        .iter()
        .map(|line| (line.path.as_str(), line.line))
        .collect();
    let unknown: BTreeSet<&str> = run.added.unknown.iter().map(String::as_str).collect();
    let mut findings = Vec::new();
    let mut old = 0;
    for place in found {
        let line = place.line.unwrap_or(1);
        if unknown.contains(place.file.as_str()) || added.contains(&(place.file.as_str(), line)) {
            findings.push(json!({ "file": place.file, "line": line, "rule": place.rule }));
        } else {
            old += 1;
        }
    }
    let notes = match old {
        0 => Vec::new(),
        1 => vec!["own-rules: 1 old finding on lines that this change does not touch".to_owned()],
        _ => vec![format!(
            "own-rules: {old} old findings on lines that this change does not touch"
        )],
    };
    let body = json!({
        "scanned": sources.len(),
        "old": old,
        "findings": findings,
        "rules_not_read": NOT_READ.map(|rule| json!({ "rule": rule, "why": NOT_READ_WHY })),
    });
    Ok((judged(run, &body)?, notes))
}

fn source(root: &Path, path: &str) -> Result<Option<String>, CheckError> {
    if !crate::git::is_project_file(root, path) {
        return Ok(None);
    }
    let bytes = fs::read(root.join(path)).map_err(io)?;
    Ok(String::from_utf8(bytes).ok())
}

fn judged(run: &Run<'_>, body: &Value) -> Result<Job, CheckError> {
    let evidence = run.dir.join(EVIDENCE);
    let text = body.to_string();
    fs::write(&evidence, &text).map_err(io)?;
    let spec = Format::Json(JsonSpec {
        required: vec![
            ("scanned".into(), JsonType::Number),
            ("old".into(), JsonType::Number),
        ],
        findings: "findings".into(),
        places: Some(JsonPlaces {
            file: "file".into(),
            line: "line".into(),
            rule: Some("rule".into()),
        }),
    });
    Ok(Job {
        name: jobs::OWN_RULES,
        outcome: report::read(&spec, Some(0), &evidence),
        skipped: false,
        inputs: identity(run.root, jobs::OWN_RULES, &[text], &[]),
        evidence,
    })
}
