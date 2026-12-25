//! What the test runs of one CI job need, what an upload of it gives, and the words for the gap.

use super::suites::Suite;
use std::collections::BTreeSet;

/// Where Playwright writes a trace below its output folder.
const TRACE: &str = "journey/trace.zip";

/// What one job misses.
#[derive(Default)]
pub(super) struct Gap {
    /// The folders of Playwright runs that nothing keeps.
    pub(super) folders: BTreeSet<String>,
    /// A run whose folder is not known has nothing that keeps output.
    pub(super) is_bare: bool,
    /// The files of Flutter runs that nothing keeps.
    pub(super) reports: BTreeSet<String>,
    /// A Flutter run writes no file.
    pub(super) is_silent: bool,
    /// The patterns that leave the traces out of a kept folder.
    pub(super) dropped: BTreeSet<(String, String)>,
}

/// Whether the traces in a folder or file are kept. `Err` holds the pattern that leaves them out.
fn traces(uploads: &dyn Uploads, place: &str, file: &str) -> Result<Option<bool>, String> {
    let kept = uploads.keeps(Some(place));
    match uploads.drops(file.trim_start_matches('/')) {
        Some(pattern) if kept == Some(true) => Err(pattern),
        _ => Ok(kept),
    }
}

fn below(folder: &str) -> String {
    format!("{folder}/{TRACE}")
}

pub(super) fn silent(job: &str) -> String {
    format!(
        "job {job} runs a Flutter journey that keeps no report or log. Add --file-reporter json:flutter-report.json, or write the output to a file, and keep that file when the job fails"
    )
}

/// An upload as the rules see it: whether it keeps a path when the test failed.
pub(super) trait Uploads {
    /// `Some(true)` when an upload keeps the path, `None` when only the run can tell.
    fn keeps(&self, path: Option<&str>) -> Option<bool>;

    /// The pattern that leaves this file out of a kept folder.
    fn drops(&self, _file: &str) -> Option<String> {
        None
    }
}

impl Gap {
    /// Returns false when only a run can tell whether the job keeps what this suite writes.
    pub(super) fn add(&mut self, suite: &Suite, uploads: &dyn Uploads) -> bool {
        match suite {
            Suite::Playwright {
                folders, reports, ..
            } if !reports.is_empty() => {
                let found = |one: &str| traces(uploads, one, &below(one));
                let outputs: Vec<_> = folders.iter().map(|one| (one, found(one))).collect();
                let sides: Vec<_> = reports
                    .iter()
                    .map(|(place, file)| (place, traces(uploads, place, file)))
                    .collect();
                let is_kept = |found: &Result<Option<bool>, String>| *found == Ok(Some(true));
                if sides.iter().any(|it| is_kept(&it.1))
                    || !outputs.is_empty() && outputs.iter().all(|it| is_kept(&it.1))
                {
                    return true;
                }
                let are_lost = outputs.is_empty()
                    || outputs.iter().any(|it| !is_kept(&it.1) && it.1 != Ok(None));
                if !are_lost || sides.iter().any(|it| it.1 == Ok(None)) {
                    return false;
                }
                let dropped: Vec<_> = sides
                    .iter()
                    .filter_map(|(place, side)| Some((side.clone().err()?, (*place).clone())))
                    .collect();
                let only_dropped = outputs.iter().all(|it| is_kept(&it.1) || it.1.is_err());
                if !dropped.is_empty() {
                    self.dropped.extend(dropped);
                } else if only_dropped && !outputs.is_empty() {
                    for (folder, found) in outputs {
                        if let Err(pattern) = found {
                            self.dropped.insert((pattern, folder.clone()));
                        }
                    }
                } else {
                    self.folders
                        .extend(reports.first().map(|report| report.0.clone()));
                }
                true
            }
            Suite::Playwright {
                folders,
                is_unknown,
                ..
            } => {
                let mut is_told = true;
                for folder in folders {
                    match traces(uploads, folder, &below(folder)) {
                        Ok(Some(true)) => {}
                        Ok(Some(false)) => {
                            self.folders.insert(folder.clone());
                        }
                        Ok(None) => is_told = false,
                        Err(pattern) => {
                            self.dropped.insert((pattern, folder.clone()));
                        }
                    }
                }
                if *is_unknown && folders.is_empty() {
                    match uploads.keeps(None) {
                        Some(true) => {}
                        Some(false) => self.is_bare = true,
                        None => is_told = false,
                    }
                }
                is_told
            }
            Suite::Flutter { kept, is_unknown } => {
                if kept.is_empty() {
                    self.is_silent = !is_unknown;
                    return !is_unknown;
                }
                let found: Vec<_> = kept.iter().map(|file| uploads.keeps(Some(file))).collect();
                if found.contains(&Some(true)) {
                    return true;
                }
                if found.contains(&None) {
                    return false;
                }
                self.reports.extend(kept.first().cloned());
                true
            }
        }
    }

    pub(super) fn has_browser_output(&self) -> bool {
        self.is_bare || !self.folders.is_empty()
    }

    pub(super) fn drop_browser_output(&mut self) {
        self.is_bare = false;
        self.folders.clear();
    }

    /// The paths that an added upload has to name, as one YAML value.
    pub(super) fn paths(&self) -> String {
        let mut all: Vec<&str> = self
            .folders
            .iter()
            .chain(&self.reports)
            .map(String::as_str)
            .collect();
        if self.is_bare {
            all.push("test-results");
        }
        match all.as_slice() {
            [one] => (*one).to_owned(),
            _ => format!("\"{}\"", all.join("\\n")),
        }
    }

    /// The missing things, or nothing. `add` gives the lines for the paths.
    pub(super) fn said(&self, job: &str, add: &str) -> Option<String> {
        let mut said = Vec::new();
        if self.has_browser_output() || !self.reports.is_empty() {
            said.push(format!("job {job} keeps no output of a failed test. {add}"));
        }
        if self.is_silent {
            said.push(silent(job));
        }
        (!said.is_empty()).then(|| said.join("; "))
    }
}
