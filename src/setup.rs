use crate::check::{self, Options};
use crate::git;
use crate::report::Outcome;
use crate::work::{CheckError, RunLedger, Summary, io};
use crate::{jobs, origin, tsc};
use jsonc_parser::cst::{CstInputValue, CstRootNode};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const MESSAGE: &str = "Hard Eng setup: format all files and set the type settings";
const NAMED: usize = 20;

type Places = BTreeSet<(String, String)>;

/// Formats every file and corrects the type settings in one commit, so that a first change is judged on its own work.
pub(crate) fn run(options: &Options) -> Result<Summary, CheckError> {
    let root = options.root.canonicalize().map_err(io)?;
    ready(&root)?;
    let before = types(options)?;
    let mut lines = Vec::new();
    for (file, keys) in wanted(&before) {
        let path = root.join(&file);
        let new = git::read_project_file(&root, &file)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| "it is no plain text file of the project".to_owned())
            .and_then(|text| with_settings(&text, &keys))
            .map_err(|why| CheckError(format!("{file} was not changed: {why}")))?;
        fs::write(&path, new).map_err(io)?;
        let keys: Vec<String> = keys
            .iter()
            .map(|(key, on)| format!("{key}: {on}"))
            .collect();
        lines.push(format!("{file}: {}", keys.join(", ")));
    }
    let formatted = check::format(options)?;
    let is_formatted = formatted.passed;
    lines.extend(formatted.lines);
    let changed = git::uncommitted(&root)?;
    if changed.is_empty() {
        lines.push("hard-eng setup: nothing to change, so there is no commit.".into());
    } else {
        git::commit_only(&root, MESSAGE, &changed).map_err(|error| {
            CheckError(format!(
                "the files are changed, but the commit failed: {error}. Next step: repair the cause, then commit these files yourself."
            ))
        })?;
        lines.push(format!(
            "hard-eng setup: {} files in one commit.",
            changed.len()
        ));
    }
    let left = types(options)?;
    let is_done = left.is_empty();
    if !is_done {
        let count = u64::try_from(left.len()).unwrap_or(u64::MAX);
        lines.push(format!(
            "{} of js-types {} left. Each one stops the first change in its package, so repair them first:",
            crate::whole::some(count, "finding"),
            if count == 1 { "is" } else { "are" }
        ));
        let named = left.iter().take(NAMED);
        lines.extend(named.map(|(place, why)| format!("{place} {why}")));
        if left.len() > NAMED {
            lines.push("Run hard-eng whole to see all of them.".into());
        }
    }
    Ok(Summary {
        passed: is_formatted && is_done,
        lines,
    })
}

fn ready(root: &Path) -> Result<(), CheckError> {
    if !git::uncommitted(root)?.is_empty() {
        return Err(CheckError(
            "the project has changes that are not in a commit. Next step: commit them, then run hard-eng setup again.".into(),
        ));
    }
    let on = git::branch(root)?;
    if on.is_some() && on == git::origin_default(root)? {
        return Err(CheckError(
            "this is the default branch, and setup makes a commit. Next step: make a branch, then run hard-eng setup again.".into(),
        ));
    }
    Ok(())
}

/// The findings of the types job for all files, as place and reason.
fn types(options: &Options) -> Result<Places, CheckError> {
    let mut ledger = RunLedger::default();
    check::run_checks(options, origin::current()?, None, &mut ledger)?;
    let told = ledger
        .outcomes
        .into_iter()
        .find(|(job, _)| *job == jobs::TYPES);
    match told {
        None => Err(CheckError(
            "the job js-types did not run, so setup changed nothing".into(),
        )),
        Some((_, Outcome::Invalid(why))) => Err(CheckError(format!("{}: {why}", jobs::TYPES))),
        Some((_, Outcome::Pass)) => Ok(Places::new()),
        Some((_, Outcome::Findings { locations, .. })) => Ok(locations
            .into_iter()
            .map(|at| {
                let place = at
                    .line
                    .map_or(at.file.clone(), |line| format!("{}:{line}", at.file));
                (place, at.rule.unwrap_or_default())
            })
            .collect()),
    }
}

fn wanted(found: &Places) -> BTreeMap<String, Vec<(&'static str, bool)>> {
    let mut wanted: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (file, why) in found {
        if let Some(repair) = tsc::repair(why) {
            wanted.entry(file.clone()).or_default().push(repair);
        }
    }
    wanted
}

/// The own value of a file wins over each file that it extends, so only this file changes.
fn with_settings(text: &str, keys: &[(&'static str, bool)]) -> Result<String, String> {
    let root = CstRootNode::parse(text, &Default::default()).map_err(|error| error.to_string())?;
    let object = root.object_value().ok_or("it holds no object")?;
    let compiler = object
        .object_value_or_create("compilerOptions")
        .ok_or("its compilerOptions is no object")?;
    for (key, on) in keys {
        match compiler.get(key) {
            Some(held) => held.set_value(CstInputValue::Bool(*on)),
            None => {
                compiler.append(key, CstInputValue::Bool(*on));
            }
        }
    }
    Ok(root.to_string())
}
