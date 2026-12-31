use crate::analyzer;
use crate::db_calls;
use crate::git;
use crate::jobs;
use crate::key::{self, Disk};
use crate::origin;
use crate::owed;
use crate::record::Outcome;
use crate::store::{self, Store};
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::unjudged;
use crate::work::{self, Branch, KEPT_ENV};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const KEPT: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// One small file of the data folder, when the folder is known.
pub(super) struct Slot(Option<PathBuf>);

impl Slot {
    fn of(folder: &str, owner: &[u8]) -> Slot {
        let data = data_dir_from_env().ok().filter(|_| !owner.is_empty());
        Slot(data.map(|data| data.join(folder).join(sha256_hex(owner))))
    }

    /// The state of the last block of one session.
    pub(super) fn block(session: &str) -> Slot {
        Slot::of("turn-ends", session.as_bytes())
    }

    /// The owed tests that one session was told of.
    pub(super) fn owed(session: &str) -> Slot {
        Slot::of("turn-owed", session.as_bytes())
    }

    /// Whether one session was told that its checkout holds no change.
    pub(super) fn unchanged(session: &str) -> Slot {
        Slot::of("turn-unchanged", session.as_bytes())
    }

    /// What no job judges, as far as one session was told of it.
    fn unjudged(session: &str) -> Slot {
        Slot::of("turn-unjudged", session.as_bytes())
    }

    /// Whether one session was told that commits from before it are not judged.
    pub(super) fn narrowed(session: &str) -> Slot {
        Slot::of("turn-narrowed", session.as_bytes())
    }

    /// Whether one session was told that the default branch names another base branch.
    pub(super) fn other_base(session: &str) -> Slot {
        Slot::of("turn-other-base", session.as_bytes())
    }

    /// The tree at the start of one session, and the commit after a space. `RESUMED` stands for the tree of a session that went on.
    pub(super) fn start(session: &str) -> Slot {
        Slot::of("turn-starts", session.as_bytes())
    }

    /// The states of the turn ends of one session that were held because a check ran out of time, one on each line.
    pub(super) fn held_out_of_time(session: &str) -> Slot {
        Slot::of("turn-out-of-time", session.as_bytes())
    }

    /// Whether one session was asked for the issue of a fault of Hard Eng that it told of.
    pub(super) fn own_fault(session: &str) -> Slot {
        Slot::of("turn-own-fault", session.as_bytes())
    }

    /// The newest version of Hard Eng that one session was told of.
    pub(super) fn newest(session: &str) -> Slot {
        Slot::of("turn-newest", session.as_bytes())
    }

    /// What the last start of one session said.
    pub(super) fn greeted(session: &str) -> Slot {
        Slot::of("turn-greeted", session.as_bytes())
    }

    /// The last turn end of one session. It stays while the session runs, when its start is long gone.
    pub(super) fn turned(session: &str) -> Slot {
        Slot::of("turn-turned", session.as_bytes())
    }

    /// How many words the last message of one session had, when it was too long.
    pub(super) fn said(session: &str) -> Slot {
        Slot::of("turn-said", session.as_bytes())
    }

    pub(super) fn long(session: &str) -> Slot {
        Slot::of("turn-long", session.as_bytes())
    }

    /// What the last turn end of one session left open and the agent did not hear.
    pub(super) fn open(session: &str) -> Slot {
        Slot::of("turn-open", session.as_bytes())
    }

    /// The last failure that the agent heard of beside the person's words.
    pub(super) fn told_failed(session: &str) -> Slot {
        Slot::of("turn-told-failed", session.as_bytes())
    }

    /// The same for tests that did not run.
    pub(super) fn told_owed(session: &str) -> Slot {
        Slot::of("turn-told-owed", session.as_bytes())
    }

    /// Whether one session of Codex was told that no hook runs in it.
    pub(super) fn unhooked(session: &str) -> Slot {
        Slot::of("turn-unhooked", session.as_bytes())
    }

    /// Whether one session, or one helper of it, changed a file of a repository.
    pub(super) fn edits(who: &str) -> Slot {
        Slot::of("turn-edits", who.as_bytes())
    }

    /// The session that was last at work in one project, and the process of its client.
    pub(super) fn at_work(root: &Path) -> Slot {
        Slot::of("turn-at-work", root.as_os_str().as_encoded_bytes())
    }

    /// Who of one session started the last command that hands in an answer.
    pub(super) fn hands_in(session: &str) -> Slot {
        Slot::of("turn-hands-in", session.as_bytes())
    }

    /// The result of the last turn end of one project, in any session.
    fn result(root: &Path) -> Slot {
        Slot::of("turn-results", root.as_os_str().as_encoded_bytes())
    }

    /// The last check of one project that was out of time, in any session.
    fn stopped(root: &Path) -> Slot {
        Slot::of("turn-stopped", root.as_os_str().as_encoded_bytes())
    }

    pub(super) fn read(&self) -> Option<String> {
        fs::read_to_string(self.0.as_ref()?).ok()
    }

    /// When it was written, in seconds since 1970.
    pub(super) fn written(&self) -> Option<u64> {
        let at = fs::metadata(self.0.as_ref()?).ok()?.modified().ok()?;
        Some(at.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs())
    }

    pub(super) fn keep(&self, state: &str) -> bool {
        let Some(path) = &self.0 else {
            return false;
        };
        if let Some(folder) = path.parent() {
            remove_old(folder);
        }
        Store::save_stats(path, state.as_bytes()).is_ok()
    }

    pub(super) fn forget(&self) {
        if let Some(path) = &self.0 {
            fs::remove_file(path).ok();
        }
    }
}

/// The lines on what no job judges, when a language or a package joins that the session did not hear of.
pub(super) fn unheard(session: &str, lines: &[String]) -> Vec<String> {
    let told = Slot::unjudged(session);
    let mut known = told.read().unwrap_or_default();
    let mut new = Vec::new();
    for line in lines
        .iter()
        .filter(|line| line.starts_with(unjudged::START))
    {
        let cause = line.split(',').next().unwrap_or_default();
        if !known.lines().any(|one| one == cause) {
            known.push_str(&format!("{cause}\n"));
            new.push(line.clone());
        }
    }
    if !new.is_empty() {
        told.keep(&known);
    }
    new
}

fn remove_old(folder: &Path) {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    for entry in entries {
        let changed = entry.metadata().and_then(|found| found.modified());
        if changed.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > KEPT)) {
            fs::remove_file(entry.path()).ok();
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct Last {
    key: String,
    passed: bool,
    pub tree: String,
    pub base: String,
    pub findings: usize,
    pub lines: Vec<String>,
}

impl Last {
    fn of(root: &Path) -> Option<Last> {
        serde_json::from_str(&Slot::result(root).read()?).ok()
    }

    pub(super) fn failure(root: &Path, tree: &str) -> Option<Last> {
        Last::of(root).filter(|last| !last.passed && last.tree == tree)
    }
}

#[derive(Serialize, Deserialize)]
struct Stopped {
    key: String,
    finished: Option<SystemTime>,
    found: Vec<String>,
}

/// A check with inputs that can all be named.
#[derive(Clone)]
pub(super) struct Run {
    root: PathBuf,
    tree: String,
    key: String,
}

impl Run {
    /// When a run of these files last wrote a record, such as a check by hand.
    fn finished(&self) -> Option<SystemTime> {
        let records = work::own_records(&data_dir_from_env().ok()?, &self.root).join(&self.tree);
        let written = JOBS.iter().filter_map(|job| {
            let record = fs::metadata(records.join(format!("{job}.json"))).ok()?;
            record.modified().ok()
        });
        written.max()
    }

    pub(super) fn keep_stopped(&self, found: &[String]) {
        let stopped = Stopped {
            key: self.key.clone(),
            finished: self.finished(),
            found: found.to_vec(),
        };
        if let Ok(text) = serde_json::to_string(&stopped) {
            Slot::stopped(&self.root).keep(&text);
        }
    }

    /// The findings of an earlier check of these inputs that was out of time, with no run finished since.
    pub(super) fn stopped(&self) -> Option<Vec<String>> {
        let text = Slot::stopped(&self.root).read()?;
        let stopped: Stopped = serde_json::from_str(&text).ok()?;
        let is_same = stopped.key == self.key && stopped.finished == self.finished();
        is_same.then_some(stopped.found)
    }
}

/// The Dart packages whose inputs are read at the same time.
const TOGETHER: usize = 4;

/// What a check of one project reads.
pub(super) struct Subject<'a> {
    pub root: &'a Path,
    pub base: &'a str,
    /// The base of the whole branch, which the push judges.
    pub whole: &'a str,
    pub tree: &'a str,
}

impl Subject<'_> {
    /// The key of the inputs, or none when they cannot all be named. `is_strict` also judges the settings and the sources.
    fn key(&self, dart: &[String], is_strict: bool) -> Option<String> {
        let data = data_dir_from_env().ok()?;
        let store = Store::new(store::results(&data));
        // Before the first check there is no earlier result to find, and that check reads the files beside its jobs.
        let top = crate::git::repository(self.root).ok()?;
        if !is_strict && Disk::is_first(&top, &store) {
            return None;
        }
        let records = work::own_records(&data, self.root).join(self.tree);
        let disk = Disk::read(self.root, false, Some(&store), &[records]).ok()?;
        if is_strict {
            let loaded = work::load(self.root, self.base).ok()?;
            if key::judge(self.root, &loaded.pick, &disk).is_err() {
                return None;
            }
        }
        self.named(disk.digest(), dart)
    }

    /// What the analyzer reads for each Dart package, or none when it cannot all be named or in CI.
    fn dart(&self, is_strict: bool) -> Option<Vec<String>> {
        if origin::in_ci(&origin::current().ok()?, std::env::var_os("CI")) {
            return None;
        }
        let data = data_dir_from_env().ok()?;
        let store = Store::new(store::results(&data));
        let records = work::own_records(&data, self.root).join(self.tree);
        let (base, tree) = (self.base, self.tree);
        let key = |dir: &String| {
            let root = if dir.is_empty() {
                self.root.to_owned()
            } else {
                self.root.join(dir)
            };
            analyzer::failure_key(self.root, &root, base, tree, &store, &records, is_strict)
        };
        let roots = crate::dart_jobs::roots(self.root).ok()?;
        // Each key only reads, so a few packages take their turn side by side.
        let mut keys = Vec::new();
        for roots in roots.chunks(TOGETHER) {
            let some: Option<Vec<_>> = std::thread::scope(|scope| {
                let started: Vec<_> = roots.iter().map(|dir| scope.spawn(|| key(dir))).collect();
                started
                    .into_iter()
                    .map(|package| package.join().ok()?)
                    .collect()
            });
            keys.extend(some?);
        }
        Some(keys)
    }

    fn named(&self, digest: &str, dart: &[String]) -> Option<String> {
        let kept = KEPT_ENV.map(std::env::var_os);
        let build = env!("PROGRAM_BUILD");
        let list = crate::supply::list_word();
        // Two branches can end in one tree, and the secrets job reads how they came there.
        let passed = git::passed(self.root, self.base, true).ok()?;
        let parts = (
            (build, self.base, self.tree, digest),
            (kept, list, dart, passed),
        );
        Some(sha256_hex(format!("{parts:?}").as_bytes()))
    }

    /// The whole branch from this base commit, of which this check judges a later part.
    pub(super) fn branch(&self, whole: &str) -> Option<Branch> {
        let records = work::own_records(&data_dir_from_env().ok()?, self.root).join(self.tree);
        Some(Branch::find(self.root, records, whole))
    }

    /// The names of the jobs that no turn end starts and that have no passed record for these files, for this base or the whole branch, and the line for the person.
    pub(super) fn owed(&self, lines: &[String]) -> Option<(String, String)> {
        let (_, owed) = lines.last()?.split_once(" owed: ")?;
        let records =
            data_dir_from_env().map(|data| work::own_records(&data, self.root).join(self.tree));
        let is_passed = |job: &str| {
            let is_of_these = |base: &str| [self.base, self.whole].contains(&base);
            let record = work::record_over(records.as_ref().ok()?, job, is_of_these)?.ok()?;
            Some(is_of_these(&record.subject.base) && record.result == Outcome::Success)
        };
        let jobs: Vec<&str> = [
            jobs::REACT,
            jobs::DART_DEAD_CODE,
            jobs::DART_LINT,
            jobs::TEST,
            jobs::COVERED,
            jobs::TEST_RULES,
            jobs::DART_TEST,
            jobs::DART_COVERED,
            jobs::PY_TEST,
            jobs::PY_COVERED,
            jobs::DATABASE_CALLS,
        ]
        .into_iter()
        .filter(|job| owed.contains(&format!("{job} (")) && is_passed(job) != Some(true))
        .collect();
        let mut commands: Vec<String> = jobs
            .iter()
            .filter_map(|job| owed::command(job, self.whole, Some(self.root), None))
            .map(|command| format!("`{command}`"))
            .collect();
        commands.dedup();
        let (jobs, commands) = (jobs.join(", "), commands.join(", then "));
        let line = format!("hard-eng check passes. Still owed: {jobs}. Next step: run {commands}.");
        (!jobs.is_empty()).then_some((jobs, line))
    }

    /// The places that `verify` could not judge in these files.
    pub(super) fn unproved(&self) -> Vec<String> {
        let records =
            data_dir_from_env().map(|data| work::own_records(&data, self.root).join(self.tree));
        let evidence = records
            .ok()
            .and_then(|dir| fs::read_to_string(dir.join(db_calls::EVIDENCE)).ok());
        let lines = evidence.iter().flat_map(|text| text.lines());
        lines
            .filter(|line| line.starts_with(unjudged::START))
            .map(str::to_owned)
            .collect()
    }

    /// The result of the last turn end when its inputs were the same, and else that of `check`.
    pub(super) fn judged<E>(
        &self,
        check: impl FnOnce(Option<Run>) -> Result<work::Summary, E>,
    ) -> Result<work::Summary, E> {
        // Read before the jobs, also on a first run: a tool that changes later answers for no result of this one.
        let dart = self.dart(false);
        let key = dart.as_ref().and_then(|dart| self.key(dart, false));
        if let Some(last) = Last::of(self.root)
            && key.as_ref() == Some(&last.key)
        {
            return Ok(work::Summary {
                passed: last.passed,
                lines: last.lines,
            });
        }
        let run = key.clone().map(|key| Run {
            root: self.root.to_owned(),
            tree: self.tree.to_owned(),
            key,
        });
        let summary = check(run)?;
        let first = || self.named(Disk::first_digest(self.root)?, dart.as_ref()?);
        let key = key.or_else(first);
        let after = || self.key(&self.dart(true)?, true);
        let findings = if summary.passed {
            Some(0)
        } else {
            count(&summary.lines)
        };
        let slot = Slot::result(self.root);
        if let (Some(key), Some(findings)) = (key, findings)
            && after().as_ref() == Some(&key)
            && let Ok(text) = serde_json::to_string(&Last {
                key,
                passed: summary.passed,
                tree: self.tree.to_owned(),
                base: self.base.to_owned(),
                findings,
                lines: summary.lines.clone(),
            })
        {
            slot.keep(&text);
        } else if findings.is_some() {
            slot.forget();
        }
        Ok(summary)
    }
}

const JOBS: [&str; 6] = [
    jobs::FORMAT,
    jobs::LINT,
    jobs::SWITCH_OFFS,
    jobs::TYPES,
    jobs::ANALYZE,
    jobs::DART_FORMAT,
];

/// The count of the findings, or none when a line says something else, such as a report that cannot be trusted.
fn count(lines: &[String]) -> Option<usize> {
    if lines.first()?.starts_with("hard-eng check: fail, ") {
        return None;
    }
    let ends = ["Next step: ", "hard-eng check: "];
    lines
        .iter()
        .take_while(|line| !ends.iter().any(|end| line.starts_with(end)))
        .filter(|line| !unjudged::is_line(line))
        .map(|line| {
            let own = JOBS.iter().find_map(|job| {
                let rest = line.strip_prefix(job)?.strip_prefix(": ")?;
                Some(rest.split_once(" more findings with no place, see "))
            });
            match own {
                Some(more) => more?.0.parse().ok(),
                None => JOBS
                    .iter()
                    .any(|job| line.ends_with(&format!(" ({job})")))
                    .then_some(1),
            }
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::count;

    #[test]
    fn only_lines_that_are_all_findings_are_counted() {
        let of =
            |lines: &[&str]| count(&lines.iter().map(|line| (*line).into()).collect::<Vec<_>>());
        let end = "Next step: fix the findings above.";
        assert_eq!(
            of(&["a.ts:1 TS1 (js-types)", "b.ts format (js-format)", end]),
            Some(2)
        );
        let more = "js-types: 3 more findings with no place, see /records/a";
        assert_eq!(of(&["a.ts:1 TS1 (js-types)", more, end]), Some(4));
        let untrusted = "js-types: the result cannot be trusted: no report (js-types)";
        assert_eq!(of(&["a.ts format (js-format)", untrusted, end]), None);
        let moved = "js-lint: a file changed during the run, so no record was written: a.ts";
        assert_eq!(of(&[moved, end]), None);
        assert_eq!(of(&["hard-eng: no space left"]), None);
        let named = "not judged by any job: Go, 1 changed file, first a.go";
        assert_eq!(of(&["b.ts format (js-format)", named, end]), Some(1));
        let unsettled = "hard-eng check: fail, the jobs ran and found nothing";
        assert_eq!(of(&[unsettled, named]), None);
    }
}
