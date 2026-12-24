use crate::booking::{self, Booking};
use crate::git;
use crate::graph;
use crate::jobs;
use crate::prepared::Prepared;
use crate::regression::{BaseFacts, CommitFacts, Run, Runs, State, prove};
use crate::report::{self, CaseEnd, GroupedCase};
use crate::test_calls::{self, Calls};
use crate::verify::is_test_file;
use crate::work::{self, CheckError, Tool, has_modules_folder};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// For each test name, the files that hold a test of it.
type Holders = BTreeMap<String, BTreeSet<String>>;

struct Commit {
    id: String,
    parents: Vec<String>,
    changes: BTreeSet<String>,
    holders: Holders,
}

/// The commits from the base to the head, with the files that hold each named test.
pub(crate) struct History {
    base: String,
    before: Holders,
    commits: Vec<Commit>,
}

impl History {
    pub(crate) fn read(
        root: &Path,
        base: &str,
        head: &str,
        names: &BTreeSet<&str>,
    ) -> Result<History, CheckError> {
        let before = holders_at(root, base, names)?;
        let mut commits: Vec<Commit> = Vec::new();
        for (id, parents) in git::history(root, base, head)? {
            let (changes, holders) = match parents.first() {
                None => (
                    plain(git::files_at(root, &id, ".")?),
                    holders_at(root, &id, names)?,
                ),
                Some(parent) => {
                    let changes = changed(root, parent, &id)?;
                    let known = if parent == base {
                        Some(&before)
                    } else {
                        let is_parent = |commit: &&Commit| commit.id == *parent;
                        commits.iter().rev().find(is_parent).map(|c| &c.holders)
                    };
                    let holders = match known {
                        Some(known) => holders_after(root, &id, names, known, &changes)?,
                        None => holders_at(root, &id, names)?,
                    };
                    (changes, holders)
                }
            };
            commits.push(Commit {
                id,
                parents,
                changes,
                holders,
            });
        }
        Ok(History {
            base: base.to_owned(),
            before,
            commits,
        })
    }

    /// The line of commits that the test came along. At a merge it goes on with the first parent that holds the
    /// test, so each step is a commit and one of its real parents. A parent that the base holds counts as the base.
    pub(crate) fn of(
        &self,
        root: &Path,
        name: &str,
    ) -> Result<(BaseFacts, Vec<CommitFacts>), CheckError> {
        let held = |holders: &Holders| holders.get(name).cloned().unwrap_or_default();
        let known: BTreeMap<&str, &Commit> =
            self.commits.iter().map(|c| (c.id.as_str(), c)).collect();
        let holds = |parent: &&String| match known.get(parent.as_str()) {
            Some(commit) => !held(&commit.holders).is_empty(),
            None => **parent == self.base && !held(&self.before).is_empty(),
        };
        let mut line = Vec::new();
        let mut next = self.commits.last();
        while let Some(commit) = next {
            let first = commit.parents.first();
            let parent = commit.parents.iter().find(holds).or(first);
            next = parent.and_then(|parent| known.get(parent.as_str()).copied());
            let changes = match parent {
                Some(parent) if Some(parent) != first => changed(root, parent, &commit.id)?,
                _ => commit.changes.clone(),
            };
            let before = next.map_or(&self.base, |commit| &commit.id);
            line.push(CommitFacts {
                id: commit.id.clone(),
                parents: parent.map(|_| before.clone()).into_iter().collect(),
                changes,
                holders: held(&commit.holders),
            });
        }
        line.reverse();
        let base = BaseFacts {
            id: self.base.clone(),
            holders: held(&self.before),
        };
        Ok((base, line))
    }
}

/// The paths under `root` that differ between two commits.
pub(crate) fn changed(root: &Path, from: &str, to: &str) -> Result<BTreeSet<String>, CheckError> {
    let under = match git::plain_path(git::prefix(root)?.trim_end_matches('/').as_bytes()) {
        folder if folder.is_empty() => folder,
        folder => format!("{folder}/"),
    };
    Ok(git::paths_between(root, from, to)?
        .iter()
        .filter_map(|path| path.strip_prefix(&under).map(str::to_owned))
        .collect())
}

pub(crate) fn plain(paths: Vec<String>) -> BTreeSet<String> {
    paths
        .iter()
        .map(|path| git::plain_path(path.as_bytes()))
        .collect()
}

fn words<'a>(names: &BTreeSet<&'a str>) -> impl Iterator<Item = &'a str> {
    names.iter().map(|name| test_calls::own_title(name))
}

fn holders_at(root: &Path, rev: &str, names: &BTreeSet<&str>) -> Result<Holders, CheckError> {
    let mut holders = Holders::new();
    if names.is_empty() {
        return Ok(holders);
    }
    for file in git::files_holding(root, rev, words(names))? {
        add_holder(root, rev, names, &file, &mut holders)?;
    }
    Ok(holders)
}

fn holders_after(
    root: &Path,
    rev: &str,
    names: &BTreeSet<&str>,
    before: &Holders,
    changes: &BTreeSet<String>,
) -> Result<Holders, CheckError> {
    let mut holders = before.clone();
    for files in holders.values_mut() {
        files.retain(|file| !changes.contains(file));
    }
    let tests: Vec<String> = changes
        .iter()
        .filter(|path| is_test_file(path))
        .filter_map(|path| git::name_of(path))
        .collect();
    if tests.is_empty() || names.is_empty() {
        return Ok(holders);
    }
    let held: BTreeSet<String> = git::files_holding(root, rev, words(names))?
        .into_iter()
        .collect();
    for file in tests.iter().filter(|file| held.contains(*file)) {
        add_holder(root, rev, names, file, &mut holders)?;
    }
    Ok(holders)
}

/// A file that does not parse holds no test, because no runner can start one from it.
fn add_holder(
    root: &Path,
    rev: &str,
    names: &BTreeSet<&str>,
    file: &str,
    holders: &mut Holders,
) -> Result<(), CheckError> {
    if !is_test_file(file) || has_modules_folder(file) {
        return Ok(());
    }
    let path = git::plain_path(file.as_bytes());
    let Ok(source) = String::from_utf8(git::blob_at(root, rev, file)?) else {
        return Ok(());
    };
    for name in names {
        let calls = test_calls::named(file, &source, name).unwrap_or(Calls::None);
        if calls != Calls::None {
            let files = holders.entry((*name).to_owned()).or_default();
            files.insert(path.clone());
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ask {
    pub(crate) commit: String,
    pub(crate) name: String,
    pub(crate) replay_file: String,
    pub(crate) head_file: String,
}

/// `cause` says why a run gave no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Answer {
    pub(crate) state: State,
    pub(crate) causes: Vec<String>,
    /// The ignored files that both runs got as a copy.
    pub(crate) copies: Vec<String>,
}

type Seen = Result<Vec<GroupedCase>, Stop>;

#[derive(Clone)]
enum Stop {
    NoReport,
    NotRun(String),
}

/// Runs each named test on the old code and on the head, each in a clean checkout, in the memory of one test booking.
/// A test that did not start on one side can need a generated file that Git ignores. It runs again on both sides
/// with a copy of the ignored source files, so the two runs still have the same ground.
pub(crate) fn run(
    root: &Path,
    head: &str,
    bun: &Tool,
    asks: &[Ask],
) -> Result<Vec<Answer>, CheckError> {
    let mut answers = attempt(root, head, bun, asks, &[])?;
    let stopped: Vec<usize> = (0..answers.len())
        .filter(|at| answers.get(*at).is_some_and(did_not_start))
        .collect();
    if stopped.is_empty() {
        return Ok(answers);
    }
    let copies = ignored_sources(root)?;
    if copies.is_empty() {
        return Ok(answers);
    }
    let again: Vec<Ask> = stopped
        .iter()
        .filter_map(|at| asks.get(*at).cloned())
        .collect();
    for (at, answer) in stopped
        .into_iter()
        .zip(attempt(root, head, bun, &again, &copies)?)
    {
        if let Some(slot) = answers.get_mut(at) {
            *slot = answer;
        }
    }
    Ok(answers)
}

fn did_not_start(answer: &Answer) -> bool {
    matches!(&answer.state, State::Failed(wrong) if wrong.iter().any(|(_, run)| *run == Run::DidNotStart))
}

const SOURCES: [&str; 10] = [
    "cjs", "cts", "dart", "js", "json", "jsx", "mjs", "mts", "ts", "tsx",
];

/// More files than this are a build or a cache, and not the input of a test.
const MOST_COPIES: usize = 2_000;

fn ignored_sources(root: &Path) -> Result<Vec<String>, CheckError> {
    let mut found = git::ignored_files(root)?;
    found.retain(|file| {
        let is_source = file
            .rsplit_once('.')
            .is_some_and(|(_, end)| SOURCES.contains(&end));
        let is_hidden = file.split('/').any(|part| part.starts_with('.'));
        is_source && !is_hidden && !has_modules_folder(file) && git::is_project_file(root, file)
    });
    found.sort();
    if found.len() > MOST_COPIES {
        found.clear();
    }
    Ok(found)
}

/// A file of the commit stays as it is.
fn copy_into(root: &Path, checkout: &Path, files: &[String]) -> Result<(), CheckError> {
    for file in files {
        let place = checkout.join(file);
        if fs::symlink_metadata(&place).is_ok() {
            continue;
        }
        if let Some(folder) = place.parent() {
            fs::create_dir_all(folder).map_err(work::io)?;
        }
        fs::copy(root.join(file), place).map_err(work::io)?;
    }
    Ok(())
}

fn attempt(
    root: &Path,
    head: &str,
    bun: &Tool,
    asks: &[Ask],
    copies: &[String],
) -> Result<Vec<Answer>, CheckError> {
    let units: BTreeSet<&str> = asks.iter().map(|ask| ask.head_file.as_str()).collect();
    booking::run(root, jobs::TEST, units.iter(), |lease| {
        lease.partial();
        let mut wanted: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for ask in asks {
            for (commit, file) in [
                (ask.commit.as_str(), &ask.replay_file),
                (head, &ask.head_file),
            ] {
                wanted.entry(commit).or_default().insert(file);
            }
        }
        let mut runs = BTreeMap::new();
        for (commit, files) in wanted {
            let program = bun.fresh_path()?;
            let start = |command| lease.output(command);
            let seen = match Prepared::new(root, commit, &program, start) {
                Ok(prepared) => {
                    copy_into(root, prepared.root(), copies)?;
                    run_files(prepared.root(), commit, bun, lease, &files)?
                }
                Err(error) => files
                    .iter()
                    .map(|file| (*file, Err(Stop::NotRun(error.0.clone()))))
                    .collect(),
            };
            runs.insert(commit, seen);
        }
        Ok(asks
            .iter()
            .map(|ask| {
                let seen = |commit: &str, file: &str| runs.get(commit)?.get(file);
                let mut answer = answer(
                    &ask.name,
                    seen(&ask.commit, &ask.replay_file),
                    seen(head, &ask.head_file),
                );
                answer.copies = copies.to_vec();
                answer
            })
            .collect())
    })
}

fn answer(name: &str, replay: Option<&Seen>, head: Option<&Seen>) -> Answer {
    let mut causes = Vec::new();
    let mut read = |seen: Option<&Seen>| match seen {
        None => Run::NotRun,
        Some(Err(Stop::NoReport)) => Run::DidNotStart,
        Some(Err(Stop::NotRun(cause))) => {
            causes.push(cause.clone());
            Run::NotRun
        }
        Some(Ok(cases)) => run_of(name, cases).unwrap_or_else(|cause| {
            causes.push(cause);
            Run::NotRun
        }),
    };
    let state = prove(Runs {
        replay: read(replay),
        head: read(head),
    });
    Answer {
        state,
        causes,
        copies: Vec::new(),
    }
}

fn run_of(name: &str, cases: &[GroupedCase]) -> Result<Run, String> {
    let ends_of = |is_named: &dyn Fn(&GroupedCase) -> bool| -> Vec<&CaseEnd> {
        let named = cases.iter().filter(|case| is_named(case));
        named.map(|case| &case.end).collect()
    };
    let mut ends = ends_of(&|case| case.title == name);
    if ends.is_empty() {
        ends = ends_of(&|case| test_calls::in_groups(&case.groups, &case.title) == name);
    }
    let failed = |end: &CaseEnd| matches!(end, CaseEnd::Failed(_));
    match ends.as_slice() {
        [] if cases.iter().any(|case| failed(&case.end)) => Ok(Run::DidNotStart),
        [] => Ok(Run::NotListed),
        [CaseEnd::Passed] => Ok(Run::Passed),
        [CaseEnd::Skipped] => Ok(Run::Skipped),
        [CaseEnd::Failed(kind)] => Ok(match kind.as_deref() {
            Some("AssertionError") => Run::FailedByTest,
            Some("TimeoutError") => Run::TimedOut,
            _ => Run::DidNotStart,
        }),
        several => Err(format!(
            "the test report names this test {} times, so its result is not known. Next step: give each test of the file a name of its own.",
            several.len()
        )),
    }
}

fn run_files<'a>(
    root: &Path,
    commit: &str,
    bun: &Tool,
    lease: &Booking<'_>,
    files: &BTreeSet<&'a str>,
) -> Result<BTreeMap<&'a str, Seen>, CheckError> {
    let loaded = match work::load(root, commit) {
        Ok(loaded) => loaded,
        Err(error) => {
            let stop = |file: &&'a str| {
                let cause = format!("the commit {commit} cannot be tested: {}", error.0);
                (*file, Err(Stop::NotRun(cause)))
            };
            return Ok(files.iter().map(stop).collect());
        }
    };
    let mut seen = BTreeMap::new();
    for file in files {
        let name = git::name_of(file).ok_or_else(|| {
            CheckError(format!("{file} is not a file name that the program wrote"))
        })?;
        let own_settings = graph::owner(loaded.head_packages.iter(), &name)
            .filter(|package| loaded.bunfigs.contains(&format!("{package}/bunfig.toml")));
        let (folder, inner) = match own_settings {
            Some(package) => (
                loaded.root.join(package),
                name.strip_prefix(&format!("{package}/")).unwrap_or(&name),
            ),
            None => (loaded.root.clone(), name.as_str()),
        };
        let package = own_settings.map_or("", String::as_str);
        let settings = |place| work::test_settings_file(&loaded, package, place);
        seen.insert(*file, run_file(&folder, inner, bun, lease, settings)?);
    }
    Ok(seen)
}

fn run_file(
    folder: &Path,
    file: &str,
    bun: &Tool,
    lease: &Booking<'_>,
    settings: impl FnOnce(PathBuf) -> Result<Option<PathBuf>, CheckError>,
) -> Result<Seen, CheckError> {
    let out = work::TempFolder::create("hard-eng-replay")?;
    let report = out.path().join("junit.xml");
    let settings = match settings(out.path().join("bunfig.json"))? {
        Some(file) => Some(format!("--config={}", git::path_text(&file)?)),
        None => None,
    };
    let mut command = work::tool_command(&bun.fresh_path()?, folder);
    command
        .envs(work::TEST_ENV)
        .args(["test", "--no-install", "--reporter=junit"])
        .arg(format!("--reporter-outfile={}", git::path_text(&report)?))
        .args(settings)
        .args(work::path_args(&[format!("./{file}")]));
    lease.output(command).map_err(work::bun_error)?;
    let text = match fs::read_to_string(&report) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Err(Stop::NoReport));
        }
        Err(error) => return Err(work::io(error)),
    };
    Ok(report::grouped_cases(&text).map_err(|_| Stop::NoReport))
}
