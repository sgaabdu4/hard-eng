use crate::git::Change;
use crate::own_format::Split;
use crate::report::Outcome;
use crate::whole::some;
use crate::work::{self, CheckError};
use crate::{covered, docs, foreign, git, graph, jobs, languages, own_rules, schema_step};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const NO_ANSWER: &str = "with no answer of the types job";
const NO_PACKAGE: &str = "with no types job, no package owns it";
const REFUSED: &str = "with no types job, the type settings of its package are refused";
const TOOL: &str = "with no types job, a setting that a tool reads";
const NO_ANALYZER: &str = "with no analyzer, no Dart package owns it";
const NOT_ANALYZED: &str = "with no analyzer, the analyzer did not run";
const NO_FORMAT: &str = "with no format, written by a tool or marked";
const NO_LINT: &str = "with no lint, written by a tool";
const ONLY_SECRETS: &str = "read only by the secret scan";
const NO_JOB: &str = "read by no job";
const FOREIGN: &str = "installed for agents and left to their tool";

/// The files of the project that no job read or only the secret scan, and those that a job left out, by the reason.
#[derive(Default)]
pub(crate) struct Unread {
    pub(crate) by_no_job: Vec<String>,
    pub(crate) by_secrets_only: Vec<String>,
    pub(crate) in_part: BTreeMap<&'static str, BTreeSet<String>>,
}

impl Unread {
    pub(crate) fn of(
        root: &Path,
        base: &str,
        changes: &[Change],
        ran: &[(&'static str, Outcome)],
    ) -> Result<Unread, CheckError> {
        let told = |job: &str| {
            ran.iter()
                .find(|(name, _)| *name == job)
                .map(|(_, told)| told)
        };
        let types = told(jobs::TYPES).filter(|told| !matches!(told, Outcome::Invalid(_)));
        let packages = graph::packages(root);
        let dart = crate::dart_jobs::packages(root)?;
        let refused = refused_packages(types, &packages);
        let sources = work::lintable(root, changes);
        let has_skill = changes.iter().any(|one| foreign::is_in_skills(&one.path));
        let base_files = if has_skill {
            git::files_at(root, base, ".")?
        } else {
            Vec::new()
        };
        let mut found = Unread::default();
        let split = Split::of(root, base, &sources)?;
        if told(jobs::FORMAT).is_some() {
            for file in &split.left {
                found.leave(NO_FORMAT, file);
            }
        }
        if told(jobs::LINT).is_some() {
            for file in &split.by_tool.written {
                found.leave(NO_LINT, file);
            }
        }
        let sources: BTreeSet<String> = sources.into_iter().collect();
        let answered =
            |job: &str| matches!(told(job), Some(Outcome::Pass | Outcome::Findings { .. }));
        let present = changes.iter().filter(|one| !one.deleted);
        let paths = present.map(|one| &one.path);
        let named = schema_step::in_named_folders(root, paths.clone())?;
        for path in paths {
            if foreign::is_foreign(root, path)
                && !docs::is_judged_skill_page(root, changes, &base_files, path)
            {
                found.leave(FOREIGN, path);
                continue;
            }
            let is_ruled = told(jobs::OWN_RULES).is_some()
                && (own_rules::is_ruled(root, path)
                    || docs::is_document(path)
                    || named.contains(path.as_str()));
            let is_dart = path.ends_with(".dart");
            let has_analyzer = told(jobs::ANALYZE).is_some();
            let is_script = sources.contains(path);
            let has_script_job = [jobs::FORMAT, jobs::LINT, jobs::TYPES]
                .iter()
                .any(|job| told(job).is_some());
            let is_owned = is_dart && crate::dart_jobs::is_owned(&dart, path);
            let is_other = languages::is_read(root, path, |job| told(job).is_some());
            if !is_other
                && !is_ruled
                && !(is_owned && has_analyzer)
                && !(is_script && has_script_job)
            {
                if crate::supply::is_any_lock(path) && answered(jobs::PACKAGES) {
                } else if answered(jobs::SECRETS) && git::is_project_file(root, path) {
                    found.by_secrets_only.push(path.clone());
                } else {
                    found.by_no_job.push(path.clone());
                }
                continue;
            }
            if is_dart && !is_owned {
                found.leave(NO_ANALYZER, path);
            } else if is_dart && !has_analyzer {
                found.leave(NOT_ANALYZED, path);
            }
            if is_script {
                let why = match (types, graph::owner(packages.iter(), path)) {
                    (None, _) => Some(NO_ANSWER),
                    (_, None) => Some(NO_PACKAGE),
                    (_, Some(package)) if refused.contains(package) => Some(REFUSED),
                    (_, Some(package)) => covered::is_tool_config(package, path).then_some(TOOL),
                };
                if let Some(why) = why {
                    found.leave(why, path);
                }
            }
        }
        Ok(found)
    }

    fn leave(&mut self, why: &'static str, file: &str) {
        self.in_part.entry(why).or_default().insert(file.to_owned());
    }

    pub(crate) fn notes(&self) -> Vec<String> {
        let parts = self.in_part.iter().filter_map(|(why, files)| {
            let first = files.first()?;
            Some(format!(
                "{} {why}: {}",
                counted(files.len()),
                named(first, files.len())
            ))
        });
        let none = by_ending(&self.by_secrets_only, ONLY_SECRETS)
            .chain(by_ending(&self.by_no_job, NO_JOB));
        parts.chain(none).collect()
    }
}

fn by_ending(files: &[String], who: &'static str) -> impl Iterator<Item = String> {
    let mut endings: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for path in files {
        endings.entry(ending(path)).or_default().push(path);
    }
    endings.into_iter().filter_map(move |(ending, files)| {
        let first = files.first()?;
        Some(format!(
            "{} {who}: {ending}, {}",
            counted(files.len()),
            named(first, files.len())
        ))
    })
}

fn counted(files: usize) -> String {
    some(u64::try_from(files).unwrap_or(u64::MAX), "file")
}

fn named(first: &str, count: usize) -> String {
    let others = if count == 1 { "" } else { " and others" };
    format!("{first}{others}")
}

fn ending(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .map_or_else(|| "no ending".to_owned(), |(_, end)| format!(".{end}"))
}

/// A finding on a settings file has no line. The compiler then did not judge the package.
fn refused_packages<'a>(
    types: Option<&Outcome>,
    packages: &'a BTreeSet<String>,
) -> BTreeSet<&'a String> {
    let Some(Outcome::Findings { locations, .. }) = types else {
        return BTreeSet::new();
    };
    locations
        .iter()
        .filter(|place| place.line.is_none() && place.file.ends_with(".json"))
        .filter_map(|place| graph::owner(packages.iter(), &place.file))
        .collect()
}
