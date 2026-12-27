//! One Python test file in a checkout of another commit, with the installed packages of the project.

use super::{Tests, io, nearest, projects, python, said, takes_from_root};
use crate::booking::Booking;
use crate::git;
use crate::languages::python::is_source;
use crate::languages::python_types::installed;
use crate::prepared::Prepared;
use crate::regression_run::{Seen, Stop};
use crate::report::{CaseEnd, Ended};
use crate::short_folder::ShortFolder;
use crate::work::{CheckError, TempFolder};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

#[derive(Deserialize)]
struct Told {
    failed: Vec<serde_json::Value>,
    ends: Vec<Function>,
}

/// One test function with the ends of all its cases.
#[derive(Deserialize)]
struct Function {
    groups: Vec<String>,
    name: String,
    ends: BTreeSet<String>,
}

impl Function {
    /// The worst end of a case stands for all of them. A case that is left out counts when no other one ran.
    fn ended(self) -> Ended {
        let has = |end: &str| self.ends.contains(end);
        let failed = |kind: &str| CaseEnd::Failed(Some(kind.to_owned()));
        let end = if has("error") {
            CaseEnd::Failed(None)
        } else if has("time") {
            failed("TimeoutError")
        } else if has("check") {
            failed("AssertionError")
        } else if has("passed") {
            CaseEnd::Passed
        } else {
            CaseEnd::Skipped
        };
        Ended {
            file: None,
            groups: self.groups,
            suite: String::new(),
            said: None,
            name: self.name,
            line: None,
            end,
        }
    }
}

/// `root` is the project on the disk, whose environment runs the test.
pub(crate) fn run_file(
    root: &Path,
    prepared: &Prepared,
    commit: &str,
    file: &str,
    lease: &Booking<'_>,
) -> Result<Seen, CheckError> {
    let name = git::name_of(file).unwrap_or_default();
    let place = fs::canonicalize(prepared.root()).map_err(io)?;
    let sources: Vec<String> = git::files_at(root, commit, ".")?
        .into_iter()
        .filter(|path| is_source(path) && super::is_own(path))
        .collect();
    let found = projects(&place, &sources);
    let folders: Vec<&str> = found.keys().map(String::as_str).collect();
    let folder = nearest(&folders, &name).unwrap_or_default();
    let python = match python(root, folder) {
        Ok(python) => python,
        Err(why) => return Ok(Err(Stop::NotRun(why))),
    };
    let out = TempFolder::create("hard-eng-replay")?;
    // What a test leaves in the temporary folder does not reach the next run.
    let own = ShortFolder::create(out.path()).map_err(io)?;
    let mut tests = Tests::new(&place, out.path().join("run"), folder, python)?;
    let inside = place.join(folder);
    tests.first = vec![inside.join("src"), inside];
    let files = found.get(folder).map_or(&[][..], Vec::as_slice);
    if takes_from_root(&place, folder, files) {
        tests.first.push(place.clone());
    }
    // The environment links other packages of the project to their present code.
    let linked = installed(root, folder).map_or_else(Vec::new, |one| one.linked);
    let real = fs::canonicalize(root).map_err(io)?;
    let linked = linked
        .iter()
        .filter_map(|folder| folder.strip_prefix(&real).ok());
    tests.first.extend(linked.map(|folder| place.join(folder)));
    let report = out.path().join("report.json");
    let mut command = tests.start(&[name], &report);
    command.env("TMPDIR", own.path());
    let output = lease.output(command).map_err(io)?;
    let Ok(text) = fs::read(&report) else {
        // The settings can start a plug-in that the environment lacks. Then no commit has a result.
        let why = said(&output);
        return Ok(Err(if why.contains("unrecognized arguments") {
            Stop::NotRun(format!("pytest does not start: {why}"))
        } else {
            Stop::NoReport
        }));
    };
    let Ok(told) = serde_json::from_slice::<Told>(&text) else {
        return Ok(Err(Stop::NoReport));
    };
    let mut ended: Vec<Ended> = told.ends.into_iter().map(Function::ended).collect();
    if ended.is_empty() && !told.failed.is_empty() {
        return Ok(Err(Stop::NoReport));
    }
    ended.sort_by(|one, two| (&one.groups, &one.name).cmp(&(&two.groups, &two.name)));
    Ok(Ok(ended))
}
