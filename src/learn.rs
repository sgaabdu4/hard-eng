//! A failure that comes again: the causes that a report names, when one counts, and what is asked. No input or output.

use crate::jobs;
use crate::tools::sha256_hex;
use crate::unjudged;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const FORMAT: u32 = 1;
const MOST_CAUSES: usize = 200;
/// The largest record, without the digest that seals it.
const MOST_BYTES: usize = 64 * 1024 - 256;
const LONGEST_RULE: usize = 100;
/// Of a longer file name, the question shows the end.
const LONGEST_NAME: usize = 200;
/// Of more causes, the refusal of an unknown id names these and counts the others.
const MOST_NAMED: usize = 10;
/// The lines after one of these are no lines of the report.
const ENDS: [&str; 3] = ["Next step: ", "hard-eng check: ", "hard-eng: "];
const MOVED: &str = ": a file changed during the run, so no record was written";

/// One cause of a report: its job or rule and its file.
pub(crate) struct Cause {
    key: String,
    rule: Option<String>,
    file: Option<String>,
    count: u32,
}

/// The report of one project.
pub(crate) struct Report<'a> {
    pub lines: &'a [String],
    /// The project folder, by its path from the top of the repository.
    pub project: &'a str,
    pub root: &'a str,
}

impl Report<'_> {
    /// `clean` names a line of an unknown form without the parts that vary from run to run.
    pub(crate) fn causes(&self, clean: impl Fn(&str) -> String) -> Vec<Cause> {
        let mut found: Vec<Cause> = Vec::new();
        if self.lines.iter().any(|line| line.ends_with(MOVED)) {
            return found;
        }
        let lines = self
            .lines
            .iter()
            .take_while(|line| !ENDS.iter().any(|end| line.starts_with(end)))
            .filter(|line| !unjudged::is_line(line) && !is_about_a_job(line));
        for line in lines {
            let cause = self.cause(line, &clean);
            match found.iter_mut().find(|one| one.key == cause.key) {
                Some(one) => one.count = one.count.saturating_add(1),
                None => found.push(cause),
            }
        }
        found
    }

    fn cause(&self, line: &str, clean: impl Fn(&str) -> String) -> Cause {
        let Some((job, place)) = located(line) else {
            return Cause {
                key: sha256_hex(format!("{}\0{}", self.project, clean(line)).as_bytes()),
                rule: None,
                file: None,
                count: 1,
            };
        };
        let (file, said) = split_place(place);
        let rule = rule_of(said).unwrap_or(job);
        let file = self.relative(file);
        Cause {
            key: sha256_hex(format!("{}\0{rule}\0{file}", self.project).as_bytes()),
            rule: Some(rule.to_owned()),
            file: Some(file),
            count: 1,
        }
    }

    /// A path outside the project is one of this machine, so only its last part is kept.
    fn relative(&self, file: &str) -> String {
        let path = file
            .strip_prefix("file:")
            .map_or(file, |rest| rest.strip_prefix("//").unwrap_or(rest));
        let inside = if path.starts_with('/') {
            let below = path.strip_prefix(self.root);
            below.and_then(|rest| rest.strip_prefix('/'))
        } else {
            // A file address with a host names another machine.
            (path == file || !file.starts_with("file://")).then_some(path)
        };
        inside
            .and_then(resolved)
            .unwrap_or_else(|| path.rsplit('/').next().unwrap_or_default().to_owned())
    }
}

/// The path without `.` and `..`, when it stays in the folder that it starts in.
fn resolved(path: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// A line that jobs write about their own run, such as one that they did not run.
fn is_about_a_job(line: &str) -> bool {
    line.split_once(": ")
        .is_some_and(|(names, _)| names.split(", ").all(|job| jobs::host_job(job).is_some()))
}

/// The job of a finding line and what stands before it.
fn located(line: &str) -> Option<(&str, &str)> {
    let (place, job) = line.strip_suffix(')')?.rsplit_once(" (")?;
    jobs::host_job(job)?;
    Some((job, place))
}

/// The file of a finding, and the rule and message after it and after its line number.
fn split_place(place: &str) -> (&str, &str) {
    let numbered = place.match_indices(':').find_map(|(at, _)| {
        let (file, rest) = (place.get(..at)?, place.get(at + 1..)?);
        let said = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let is_number = said.len() < rest.len() && (said.is_empty() || said.starts_with(' '));
        (is_number && is_a_file(file)).then(|| (file, said.trim_start()))
    });
    if let Some(found) = numbered {
        return found;
    }
    if let Some((file, _)) = place.split_once(" format: ") {
        return (file, "format");
    }
    place.split_once(' ').unwrap_or((place, ""))
}

/// Words before a number can also be a message. A file name with a space ends in an ending with none.
fn is_a_file(text: &str) -> bool {
    let has_ending = || {
        text.rsplit_once('.')
            .is_some_and(|(_, end)| !end.contains(' '))
    };
    !text.contains(": ") && (!text.contains(' ') || has_ending())
}

/// The rule, when what stands there is one. A message is free text and is no part of a cause.
fn rule_of(said: &str) -> Option<&str> {
    let head = match said.split_once(": ") {
        Some((head, _)) => head,
        // The cut of a long line took a part of this word, so it is another one at another line.
        None if said.ends_with("...") => return None,
        None => said,
    };
    let is_word = !head.is_empty()
        && head.chars().count() <= LONGEST_RULE
        && !head.contains(char::is_whitespace);
    is_word.then(|| head.trim_end_matches(':'))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Answer {
    pub at: u64,
    /// The sightings since the last pass when the answer was given.
    pub open: u32,
    /// A turn end passed after the answer.
    pub passed: bool,
    pub assumed: String,
    pub seen: String,
    pub result: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Seen {
    project: String,
    rule: Option<String>,
    file: Option<String>,
    /// Sightings since the last pass.
    open: u32,
    total: u32,
    first: u64,
    last: u64,
    tree: String,
    count: u32,
    answer: Option<Answer>,
}

impl Seen {
    pub(crate) fn what(&self) -> String {
        match (&self.rule, &self.file) {
            (Some(rule), Some(file)) => format!("{rule} in {file}"),
            _ => "a line of the report with no file".to_owned(),
        }
    }

    /// As the question names it: the file name quoted, so that no part of it is read as a part of the line.
    fn asked_as(&self) -> String {
        let (Some(rule), Some(file)) = (&self.rule, &self.file) else {
            return self.what();
        };
        let cut = file.char_indices().rev().nth(LONGEST_NAME - 1);
        let end = cut.and_then(|(at, _)| file.get(at..)).unwrap_or(file);
        let dots = if end.len() < file.len() { "..." } else { "" };
        format!("{rule} in {dots}{end:?}")
    }

    fn asks(&self) -> bool {
        let answered = self.answer.as_ref().map_or(0, |answer| answer.open);
        self.open.saturating_sub(answered) >= 2
    }

    fn a_pass_changes(&self) -> bool {
        self.open > 0 || self.answer.as_ref().is_some_and(|answer| !answer.passed)
    }
}

/// A fault that reached the base branch.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Escaped {
    pub at: u64,
    pub project: String,
    pub rule: String,
    pub file: String,
    pub job: String,
    pub now_by: String,
}

/// What is stored for one branch.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    format: u32,
    branch: String,
    causes: BTreeMap<String, Seen>,
    escaped: Vec<Escaped>,
    /// The id that was answered now, whose causes are the last to be trimmed.
    #[serde(skip)]
    answered: Option<String>,
}

/// The question on the cause that was seen most often.
pub(crate) struct Ask {
    pub times: u32,
    what: String,
    id: String,
    assumed: Option<String>,
    others: usize,
}

impl Ask {
    pub(crate) fn line(&self) -> String {
        let Ask {
            times,
            what,
            id,
            assumed,
            others,
        } = self;
        let more = match others {
            0 => String::new(),
            others => format!(" and {others} more"),
        };
        let (again, shared) = match times {
            2 => ("again after an edit".to_owned(), "Both fixes"),
            _ => (format!("{times} times now after edits"), "The fixes"),
        };
        let asked = match assumed {
            Some(assumed) => format!(
                "The answer given before was not enough (assumed {assumed:?}). Name another assumption, test it"
            ),
            None => format!("{shared} shared an assumption. Name it, test it"),
        };
        format!(
            "The same failure {again}: {what}{more}. {asked}, then run: hard-eng learn --cause {id} --assumed <text> --seen <text> --result <text>"
        )
    }
}

pub(crate) fn id(key: &str) -> &str {
    key.get(..8).unwrap_or(key)
}

impl Record {
    pub(crate) fn new(branch: &str) -> Record {
        Record {
            format: FORMAT,
            branch: branch.to_owned(),
            causes: BTreeMap::new(),
            escaped: Vec::new(),
            answered: None,
        }
    }

    pub(crate) fn is_of(&self, branch: &str) -> bool {
        self.format == FORMAT && self.branch == branch
    }

    /// A cause counts when the files changed since its last sighting and it did not get fewer findings.
    /// The first value says whether the record changed.
    pub(crate) fn sight(
        &mut self,
        found: Vec<Cause>,
        project: &str,
        tree: &str,
        now: u64,
    ) -> (bool, Option<Ask>) {
        let mut asked = Vec::new();
        let mut changed = self.zero_absent(&found, project);
        for cause in found {
            let Some(seen) = self.causes.get_mut(&cause.key) else {
                let seen = Seen {
                    project: project.to_owned(),
                    rule: cause.rule,
                    file: cause.file,
                    open: 1,
                    total: 1,
                    first: now,
                    last: now,
                    tree: tree.to_owned(),
                    count: cause.count,
                    answer: None,
                };
                self.causes.insert(cause.key, seen);
                changed = true;
                continue;
            };
            if seen.tree == tree {
                continue;
            }
            changed = true;
            let is_fewer = cause.count < seen.count;
            tree.clone_into(&mut seen.tree);
            seen.count = cause.count;
            if is_fewer {
                continue;
            }
            seen.open = seen.open.saturating_add(1);
            seen.total = seen.total.saturating_add(1);
            seen.last = now;
            if seen.asks() {
                asked.push(cause.key);
            }
        }
        (changed, self.ask(&asked))
    }

    /// A cause of the project that the report does not name has no finding now.
    fn zero_absent(&mut self, found: &[Cause], project: &str) -> bool {
        let mut changed = false;
        let of_project = self.causes.iter_mut().filter(|(key, seen)| {
            seen.project == project && !found.iter().any(|cause| cause.key == **key)
        });
        for (_, seen) in of_project.filter(|(_, seen)| seen.count > 0) {
            seen.count = 0;
            changed = true;
        }
        changed
    }

    fn ask(&self, asked: &[String]) -> Option<Ask> {
        let others = asked.len().checked_sub(1)?;
        let (key, seen) = asked
            .iter()
            .rev()
            .filter_map(|key| Some((key, self.causes.get(key)?)))
            .max_by_key(|(_, seen)| seen.open)?;
        Some(Ask {
            times: seen.open,
            what: seen.asked_as(),
            id: id(key).to_owned(),
            assumed: (seen.answer.as_ref())
                .filter(|answer| !answer.passed)
                .map(|answer| answer.assumed.clone()),
            others,
        })
    }

    /// Whether the pass changed a cause of this project. The history stays.
    pub(crate) fn pass(&mut self, project: &str) -> bool {
        let mut changed = false;
        let all = self.causes.values_mut();
        for seen in all.filter(|seen| seen.project == project && seen.a_pass_changes()) {
            seen.open = 0;
            seen.count = 0;
            if let Some(answer) = &mut seen.answer {
                answer.open = 0;
                answer.passed = true;
            }
            changed = true;
        }
        changed
    }

    /// The causes with this id took the answer. None when no cause has it.
    pub(crate) fn answer(&mut self, wanted: &str, mut answer: Answer) -> Option<String> {
        let mut what = None;
        for (_, seen) in self.causes.iter_mut().filter(|(key, _)| id(key) == wanted) {
            answer.open = seen.open;
            seen.answer = Some(answer.clone());
            what = Some(seen.what());
        }
        self.answered = Some(wanted.to_owned());
        what
    }

    pub(crate) fn known(&self) -> String {
        let names = self.causes.iter().take(MOST_NAMED);
        let names: Vec<_> = names
            .map(|(key, seen)| format!("{} ({})", id(key), seen.what()))
            .collect();
        match self.causes.len().saturating_sub(MOST_NAMED) {
            _ if names.is_empty() => "none".to_owned(),
            0 => names.join(", "),
            more => format!("{} and {more} more", names.join(", ")),
        }
    }

    /// False when the same fault is stored.
    pub(crate) fn escape(&mut self, fault: Escaped) -> bool {
        let parts = |one: &Escaped| {
            let project = one.project.clone();
            (
                project,
                one.rule.clone(),
                one.file.clone(),
                one.job.clone(),
                one.now_by.clone(),
            )
        };
        let is_new = !self.escaped.iter().any(|one| parts(one) == parts(&fault));
        if is_new {
            self.escaped.push(fault);
        }
        is_new
    }

    pub(crate) fn a_pass_changes(&self) -> bool {
        self.causes.values().any(Seen::a_pass_changes)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.causes.is_empty() && self.escaped.is_empty()
    }

    /// Whether a cause was seen twice and has no answer, or the turn end asks about it.
    pub(crate) fn is_open(&self) -> bool {
        let mut causes = self.causes.values();
        causes.any(|seen| seen.asks() || seen.total >= 2 && seen.answer.is_none())
    }

    pub(crate) fn told(&self, date: impl Fn(u64) -> String) -> Vec<String> {
        let folder = |project: &str| match project {
            "" => String::new(),
            project => format!(" of the project {project}"),
        };
        let mut causes: Vec<_> = self.causes.iter().collect();
        causes.sort_by(|(_, a), (_, b)| {
            (b.total, &a.file, &a.rule).cmp(&(a.total, &b.file, &b.rule))
        });
        let causes = causes.into_iter().map(|(key, seen)| {
            let word = if seen.total == 1 {
                "sighting"
            } else {
                "sightings"
            };
            let answer = seen.answer.as_ref().map_or_else(
                || "no answer".to_owned(),
                |answer| {
                    format!(
                        "answer of {}: assumed {:?}, seen {:?}, result {:?}",
                        date(answer.at),
                        answer.assumed,
                        answer.seen,
                        answer.result
                    )
                },
            );
            let back = if seen.answer.is_some() && seen.asks() {
                ", the question is back"
            } else {
                ""
            };
            format!(
                "{} {}{}: {} {word}, {} since the last pass, first {}, last {}, {answer}{back}",
                id(key),
                seen.what(),
                folder(&seen.project),
                seen.total,
                seen.open,
                date(seen.first),
                date(seen.last)
            )
        });
        let escaped = self.escaped.iter().map(|fault| {
            format!(
                "escaped {}: {} in {}{}, missed by {}, found now by {}",
                date(fault.at),
                fault.rule,
                fault.file,
                folder(&fault.project),
                fault.job,
                fault.now_by
            )
        });
        causes.chain(escaped).collect()
    }

    /// The oldest entries go until the record is inside its bounds; of causes of one age, the least seen ones. The answered one goes last.
    pub(crate) fn trim(&mut self) {
        let size = |value: Result<Vec<u8>, serde_json::Error>| value.map_or(0, |bytes| bytes.len());
        let mut bytes = size(serde_json::to_vec(self));
        let is_answered = |key: &str| self.answered.as_deref() == Some(id(key));
        let mut oldest: Vec<(bool, u64, u32, String)> = self
            .causes
            .iter()
            .map(|(key, seen)| (is_answered(key), seen.last, seen.total, key.clone()))
            .collect();
        oldest.sort();
        let mut oldest = oldest.into_iter();
        while self.causes.len() > MOST_CAUSES || bytes > MOST_BYTES {
            let next = oldest.as_slice().first();
            let cause = next.filter(|(last, ..)| !last).map(|(_, at, ..)| *at);
            let fault = self.escaped.first().map(|fault| fault.at);
            let is_fault = self.causes.len() <= MOST_CAUSES
                && fault.is_some_and(|fault| cause.is_none_or(|cause| fault < cause));
            if is_fault {
                let fault = self.escaped.remove(0);
                bytes = bytes.saturating_sub(size(serde_json::to_vec(&fault)) + 1);
            } else if let Some((.., key)) = oldest.next()
                && let Some(seen) = self.causes.remove(&key)
            {
                bytes = bytes.saturating_sub(size(serde_json::to_vec(&seen)) + key.len() + 4);
            } else {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Report;

    #[test]
    fn a_cause_is_a_job_or_rule_and_a_file_of_the_project() {
        let lines = [
            "a b.ts:3 TS1: a free: message (js-types)",
            "a b.ts:13 TS1: another message (js-types)",
            "list.ts format: not in the standard format (js-format)",
            "src/a.ts:2 an unknown message with no code (js-lint)",
            "/p/app/lib/a.dart:1 unused_import (dart-analyze)",
            "/tmp/base-1/lib/a.dart:1 dead_code: x (dart-analyze)",
            "tsconfig.json the reference x leaves the package (js-types)",
            "bun.lock:4 pad@1.0.0: GHSA-1 (high) (packages)",
            "deep/lib/b.dart:9 dead_co... (dart-analyze)",
            "package.json cannot be read at 3:14 of it (js-types)",
            "js-types: 3 more findings with no place, see /records/x",
            "own-rules: 2 old findings on lines that this change does not touch",
            "not judged by any job: Go, 1 changed file, first a.go",
            "a line of another form 12ms",
            "Next step: fix the findings above",
            "c.ts:1 TS2: after the end (js-types)",
        ]
        .map(str::to_owned);
        let report = Report {
            lines: &lines,
            project: "",
            root: "/p/app",
        };
        let found: Vec<_> = report
            .causes(|line| line.replace("12ms", "ms"))
            .into_iter()
            .map(|cause| {
                let name = |one: Option<String>| one.unwrap_or_else(|| "-".into());
                format!("{} {} {}", name(cause.rule), name(cause.file), cause.count)
            })
            .collect();
        assert_eq!(
            found,
            [
                "TS1 a b.ts 2",
                "format list.ts 1",
                "js-lint src/a.ts 1",
                "unused_import lib/a.dart 1",
                "dead_code a.dart 1",
                "js-types tsconfig.json 1",
                "pad@1.0.0 bun.lock 1",
                "dart-analyze deep/lib/b.dart 1",
                "js-types package.json 1",
                "- - 1",
            ]
        );
    }

    #[test]
    fn a_report_of_files_that_moved_during_the_run_names_no_cause() {
        let lines = [
            "a.ts:3 TS1: x (js-types)",
            "js-lint: a file changed during the run, so no record was written",
        ]
        .map(str::to_owned);
        let report = Report {
            lines: &lines,
            project: "",
            root: "/p",
        };
        assert!(report.causes(str::to_owned).is_empty());
    }
}
