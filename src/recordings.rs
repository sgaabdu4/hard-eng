//! Rule `no-failure-recording`: a failed end-to-end job leaves something to read.

mod artifacts;
mod config;
mod expr;
mod github;
mod gitlab;
mod idle;
mod left_out;
mod module;
mod need;
mod suites;
mod upload;
mod value;
mod variables;

use crate::covered::project_path;
use crate::git::{self, Change};
use crate::report::Location;
use crate::work::has_modules_folder;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) const RULE: &str = "no-failure-recording";

pub(crate) struct Finding {
    pub(crate) file: String,
    pub(crate) line: u32,
    pub(crate) rule: &'static str,
    pub(crate) message: String,
}

/// What the rules of the own job found in settings and CI files.
#[derive(Default)]
pub(crate) struct Found {
    pub(crate) findings: Vec<Finding>,
    pub(crate) old: usize,
    pub(crate) notes: Vec<String>,
}

pub(crate) struct Project<'a> {
    root: &'a Path,
    files: BTreeSet<String>,
    /// The base, and the files that have their text of that time.
    old: Option<(&'a str, BTreeSet<&'a str>)>,
}

impl Project<'_> {
    fn text(&self, path: &str) -> Option<String> {
        if let Some((base, changed)) = &self.old
            && changed.contains(path)
        {
            let text = git::file_at(self.root, base, path).ok()??;
            return String::from_utf8(text).ok();
        }
        if !self.files.contains(path) {
            return None;
        }
        crate::git::project_text(self.root, path)
    }

    fn has(&self, path: &str) -> bool {
        self.files.contains(path)
    }

    /// The files with this name, out of installed folders.
    fn named<'f>(&'f self, is: impl Fn(&str) -> bool + 'f) -> impl Iterator<Item = &'f str> {
        let files = self.files.iter().map(String::as_str);
        files.filter(move |path| {
            !has_modules_folder(path) && is(path.rsplit('/').next().unwrap_or(path))
        })
    }

    /// Only such a project is told about a part of its CI that cannot be read.
    fn has_suite(&self) -> bool {
        self.named(config::is_settings).next().is_some()
            || self
                .files
                .iter()
                .any(|path| path.split('/').any(|part| part == "integration_test"))
    }
}

/// A finding of a CI job blocks only when the change holds a file that states the job.
struct CiFinding {
    finding: Finding,
    sources: BTreeSet<String>,
}

#[derive(Default)]
struct Ci {
    findings: Vec<CiFinding>,
    notes: BTreeSet<String>,
}

impl Ci {
    fn add(&mut self, file: &str, line: u32, message: String, sources: &BTreeSet<String>) {
        let finding = Finding {
            file: file.to_owned(),
            line,
            rule: RULE,
            message,
        };
        let sources = sources.clone();
        self.findings.push(CiFinding { finding, sources });
    }
}

/// `tree` is listed only for a change that holds a settings file or a CI file.
pub(crate) fn judge(
    root: &Path,
    base: &str,
    tree: &str,
    changes: &[Change],
) -> Result<Found, git::GitError> {
    let changed: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    let mut found = Found::default();
    let settings: Vec<&&str> = changed
        .iter()
        .filter(|path| !has_modules_folder(path))
        .filter(|path| config::is_settings(path.rsplit('/').next().unwrap_or(path)))
        .collect();
    let is_pipeline = |path: &&str| path.ends_with(".yml") || path.ends_with(".yaml");
    let has_pipeline = changed.iter().any(is_pipeline);
    found.findings = idle::findings(root, base, changes)?;
    if settings.is_empty() && !has_pipeline {
        return Ok(found);
    }
    let project = Project {
        root,
        files: git::files_at(root, tree, ".")?.into_iter().collect(),
        old: None,
    };
    if !settings.is_empty() {
        let before = Project {
            root,
            files: git::files_at(root, base, ".")?.into_iter().collect(),
            old: Some((base, changed.clone())),
        };
        found
            .findings
            .extend(left_out::findings(&before, &project, &settings));
    }
    for path in settings {
        let Some(read) = config::read(&project, path) else {
            continue;
        };
        found
            .findings
            .extend(read.problems.into_iter().map(|(line, message)| Finding {
                file: (*path).to_owned(),
                line,
                rule: RULE,
                message,
            }));
        found.notes.extend(read.notes);
    }
    if has_pipeline {
        let mut ci = Ci::default();
        github::judge(&project, &mut ci);
        gitlab::judge(&project, &mut ci);
        for one in ci.findings {
            if one
                .sources
                .iter()
                .any(|file| changed.contains(file.as_str()))
            {
                found.findings.push(one.finding);
            } else {
                found.old += 1;
            }
        }
        found.notes.extend(ci.notes);
    }
    Ok(found)
}

/// `workflow-secret-upload` counts each `$` name of a GitLab job; both rules read a job the same way.
pub(crate) fn drop_open_uploads(
    root: &Path,
    tree: &str,
    found: &mut Vec<Location>,
) -> Result<(), git::GitError> {
    let is_named = |place: &Location| {
        place.rule.as_deref() == Some("workflow-secret-upload") && place.file == gitlab::ROOT
    };
    if !found.iter().any(is_named) {
        return Ok(());
    }
    let open = gitlab::open_lines(&Project {
        root,
        files: git::files_at(root, tree, ".")?.into_iter().collect(),
        old: None,
    });
    found.retain(|place| !is_named(place) || !place.line.is_some_and(|at| open.contains(&at)));
    Ok(())
}

/// A path with no `.` or `..` part. `/@root` stands for the folder of the repository.
fn joined(folder: &str, path: &str) -> Option<String> {
    let (folder, path) = match path.strip_prefix("/@root") {
        Some(rest) => ("", rest.trim_start_matches('/')),
        None => (folder, path),
    };
    if path.starts_with('~') || path.contains(crate::guard::RUN_TIME) {
        return None;
    }
    project_path(folder, path)
}

/// The line of a key in a YAML file, below the key `section` when one is given.
fn line_of_key(text: &str, section: Option<&str>, key: &str) -> u32 {
    let is_key = |line: &str, key: &str| {
        let line = line.trim_start();
        ["", "\"", "'"].iter().any(|quote| {
            let rest = line.strip_prefix(quote).and_then(|it| it.strip_prefix(key));
            rest.and_then(|it| it.strip_prefix(quote))
                .is_some_and(|it| it.starts_with(':'))
        })
    };
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut inside = section.is_none();
    let mut depth = section.is_none().then_some(0);
    for (at, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if !inside {
            inside = indent(line) == 0 && section.is_some_and(|name| is_key(line, name));
            continue;
        }
        let depth = *depth.get_or_insert(indent(line));
        if indent(line) == depth && is_key(line, key) {
            return u32::try_from(at + 1).unwrap_or(u32::MAX);
        }
    }
    1
}
