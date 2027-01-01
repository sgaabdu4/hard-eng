use crate::analyzer::{self, Sdk};
use crate::booking::{self, Booking};
use crate::built;
use crate::dart_replay;
use crate::git;
use crate::graph;
use crate::jobs;
use crate::languages::{self, python_replay};
use crate::prepared::{Copies, Digests, Prepared};
use crate::regression::{
    self, BaseFacts, Choice, CommitFacts, Facts, Run, Runs, Side, State, TestFacts, prove,
};
use crate::report::{self, CaseEnd, Ended};
use crate::short_folder::ShortFolder;
use crate::test_calls::{self, Calls, Runner, is_test_file};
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
        for (id, parents) in git::commits(root, Some(base), head)? {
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

    /// The oldest commit after the base in which this file holds the test. None when the base holds it too.
    pub(crate) fn first_with(&self, name: &str, file: &str) -> Option<String> {
        let holds = |holders: &Holders| holders.get(name).is_some_and(|files| files.contains(file));
        let mut commits = self.commits.iter().filter(|_| !holds(&self.before));
        let first = commits.find(|commit| holds(&commit.holders))?;
        Some(first.id.clone())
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

/// The commit before the first fix, for a test that no commit before its fix holds with its text of the head.
pub(crate) fn start_with_test_of_head(
    root: &Path,
    head: &str,
    row: &Facts,
    choice: &Choice,
) -> Result<Option<String>, CheckError> {
    let commit = match choice {
        Choice::Replay {
            commit,
            replay_file,
            ..
        } if !has_same_text(root, &row.test, head, (commit, replay_file))? => {
            regression::before_fix(row)
        }
        _ => regression::late_start(row, choice),
    };
    Ok(commit.map(str::to_owned))
}

/// Whether the test has the same text on the head as then, in the file that held it.
pub(crate) fn has_same_text(
    root: &Path,
    test: &TestFacts,
    head: &str,
    then: (&str, &str),
) -> Result<bool, CheckError> {
    let source = |(commit, file): (&str, &str)| -> Result<String, CheckError> {
        let name = git::name_of(file).unwrap_or_default();
        Ok(String::from_utf8(git::blob_at(root, commit, &name)?).unwrap_or_default())
    };
    let now = source((head, &test.file))?;
    let Ok(Calls::One(now)) = test_calls::named(&test.file, &now, &test.name) else {
        return Ok(true);
    };
    let old = source(then)?;
    Ok(test_calls::named(then.1, &old, &test.name) == Ok(Calls::One(now)))
}

fn words<'a>(names: &BTreeSet<&'a str>) -> impl Iterator<Item = &'a str> {
    names.iter().map(|name| test_calls::own_title(name))
}

fn holders_at(root: &Path, rev: &str, names: &BTreeSet<&str>) -> Result<Holders, CheckError> {
    let mut holders = Holders::new();
    if names.is_empty() {
        return Ok(holders);
    }
    for file in git::files_holding(root, rev, words(names), ".")? {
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
    let held: BTreeSet<String> = git::files_holding(root, rev, words(names), ".")?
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
    /// The fix files, when no commit before the fix holds the test as it is now. The old code then gets the test file of
    /// the head, and the test must also fail on the head with these files as at the base.
    pub(crate) unfixed: Option<Unfixed>,
    /// The old code is known to have the fault, and gets the test file of the head.
    pub(crate) is_known_old: bool,
    /// The name of the test on the head.
    pub(crate) head_name: String,
    /// The old code runs whole, with the test as it was then under `name`; the head without the fix runs the test of
    /// the head under `head_name`.
    pub(crate) is_then: bool,
}

/// The base, not the commit before the fix: a merge can bring a repair that the base already has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unfixed {
    pub(crate) commit: String,
    pub(crate) files: BTreeSet<String>,
}

/// `cause` says why a run gave no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Answer {
    pub(crate) state: State,
    pub(crate) causes: Vec<String>,
    /// The ignored files that both runs got as a copy.
    pub(crate) copies: Digests,
    /// The packages whose script `build` ran before the test.
    pub(crate) built: BTreeSet<String>,
    /// The copies that a generator made again for the old code.
    pub(crate) made_again: BTreeSet<String>,
}

impl Answer {
    pub(crate) fn passes_before(&self) -> bool {
        matches!(&self.state, State::Failed(wrong) if wrong.contains(&(Side::Replay, Run::Passed)))
    }

    /// The old code gave no verdict of the test's own check.
    pub(crate) fn stops_before(&self) -> bool {
        let stops = [Run::DidNotStart, Run::Skipped, Run::TimedOut];
        matches!(&self.state, State::Failed(wrong) if wrong.iter().any(|(side, run)| *side == Side::Replay && stops.contains(run)))
    }
}

/// The files of a commit, with some of another one laid over them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tree<'a> {
    Plain(&'a str),
    WithTestOfHead(&'a str),
    /// The head, with the fix files of this commit.
    Unfixed(&'a str, &'a BTreeSet<String>),
}

impl Ask {
    pub(crate) fn has_test_of_head(&self) -> bool {
        self.is_known_old || self.unfixed.is_some()
    }

    fn old(&self) -> Tree<'_> {
        if self.has_test_of_head() && !self.is_then {
            Tree::WithTestOfHead(&self.commit)
        } else {
            Tree::Plain(&self.commit)
        }
    }

    fn unfixed(&self) -> Option<Tree<'_>> {
        let unfixed = self.unfixed.as_ref()?;
        Some(Tree::Unfixed(&unfixed.commit, &unfixed.files))
    }

    /// The file and the name of the test that runs on the head without the fix.
    fn unfixed_test(&self) -> (&str, &str) {
        if self.is_then {
            (&self.head_file, &self.head_name)
        } else {
            (&self.replay_file, &self.name)
        }
    }

    pub(crate) fn needs_bun(&self) -> bool {
        self.needs(Runner::Bun)
    }

    fn needs(&self, runner: Runner) -> bool {
        [&self.replay_file, &self.head_file]
            .iter()
            .any(|file| test_calls::runner(file) == Some(runner))
    }
}

/// What starts the tests of each language that an ask names.
struct Runners<'a> {
    /// The project on the disk.
    root: &'a Path,
    bun: Option<&'a Tool>,
    dart: Option<Sdk>,
}

impl Runners<'_> {
    /// `refused` says why a Dart file has no packages.
    fn start<'a>(
        &self,
        prepared: &Prepared,
        commit: &str,
        lease: &Booking<'_>,
        files: &BTreeSet<&'a str>,
        refused: &BTreeMap<&str, String>,
    ) -> Result<BTreeMap<&'a str, Seen>, CheckError> {
        let root = prepared.root();
        let (denos, scripts): (BTreeSet<&str>, BTreeSet<&str>) = of_runner(files, Runner::Bun)
            .into_iter()
            .partition(|file| languages::is_of_deno(self.root, file));
        let mut seen = match self.bun {
            Some(bun) if !scripts.is_empty() => run_files(root, commit, bun, lease, &scripts)?,
            _ => BTreeMap::new(),
        };
        for file in denos {
            let end = languages::deno_replay(self.root, root, commit, file, lease)?;
            seen.insert(file, end);
        }
        for file in of_runner(files, Runner::Pytest) {
            let end = python_replay::run_file(self.root, prepared, commit, file, lease)?;
            seen.insert(file, end);
        }
        let Some(sdk) = &self.dart else {
            return Ok(seen);
        };
        for file in of_runner(files, Runner::Dart) {
            let end = match refused.get(file) {
                Some(why) => Err(Stop::NotRun(format!(
                    "the commit {commit} cannot be tested: {why}"
                ))),
                None => dart_replay::run_file(root, file, sdk, lease)?,
            };
            seen.insert(file, end);
        }
        Ok(seen)
    }
}

fn of_runner<'a>(files: &BTreeSet<&'a str>, runner: Runner) -> BTreeSet<&'a str> {
    let files = files.iter().copied();
    files
        .filter(|file| test_calls::runner(file) == Some(runner))
        .collect()
}

pub(crate) type Seen = Result<Vec<Ended>, Stop>;

#[derive(Clone)]
pub(crate) enum Stop {
    NoReport,
    NotRun(String),
}

/// Runs each named test on the old code and on the head, each in a clean checkout, in the memory of one test booking.
/// A test that did not start on one side can need a generated file that Git ignores. It runs again on both sides
/// with a copy of the ignored source files, so the two runs still have the same ground. A package that is used through
/// a build is built from its own source on each side, because a copy holds the new code on both sides.
pub(crate) fn run(
    root: &Path,
    head: &str,
    bun: Option<&Tool>,
    asks: &[Ask],
) -> Result<Vec<Answer>, CheckError> {
    let dart = if asks.iter().any(|ask| ask.needs(Runner::Dart)) {
        Some(analyzer::dart_sdk(root, None)?)
    } else {
        None
    };
    let runners = Runners { root, bun, dart };
    if asks.iter().all(|ask| ask.needs(Runner::Dart)) {
        let copies = copies_for(root, head, asks)?;
        let needs_part = |ask: &Ask| {
            let folder = dart_replay::folder_of(root, &ask.head_file);
            folder.is_some_and(|folder| copies.has_part_in(&folder))
        };
        // Each run without the part would only tell that the file does not compile.
        if !asks.is_empty() && asks.iter().all(needs_part) {
            let (answers, _) = attempt(root, head, &runners, asks, Some((&copies, false)))?;
            return remade(root, head, &runners, asks, (answers, &copies));
        }
    }
    let (mut answers, unbuilt) = attempt(root, head, &runners, asks, None)?;
    let stopped: Vec<usize> = (0..answers.len())
        .filter(|at| answers.get(*at).is_some_and(did_not_start))
        .collect();
    if stopped.is_empty() {
        return Ok(answers);
    }
    let again: Vec<Ask> = stopped
        .iter()
        .filter_map(|at| asks.get(*at).cloned())
        .collect();
    let copies = copies_for(root, head, &again)?;
    if let Some(why) = &copies.none_because {
        for at in &stopped {
            if let Some(answer) = answers.get_mut(*at) {
                answer.causes.push(why.clone());
            }
        }
    }
    if copies.is_empty() && unbuilt.is_empty() {
        return Ok(answers);
    }
    let (second, _) = attempt(root, head, &runners, &again, Some((&copies, false)))?;
    let second = remade(root, head, &runners, &again, (second, &copies))?;
    for (at, answer) in stopped.into_iter().zip(second) {
        if let Some(slot) = answers.get_mut(at) {
            *slot = answer;
        }
    }
    Ok(answers)
}

/// A copy of a made Dart file holds what the new code asks for, so the old code does not compile with it or passes. Then
/// its generator makes it again on each side whose source is another one. That takes up to a minute, so it comes last.
fn remade(
    root: &Path,
    head: &str,
    runners: &Runners<'_>,
    asks: &[Ask],
    (mut answers, copies): (Vec<Answer>, &Copies),
) -> Result<Vec<Answer>, CheckError> {
    let mut stale: BTreeMap<&str, bool> = BTreeMap::new();
    let mut again = Vec::new();
    for (at, ask) in asks.iter().enumerate() {
        let is_open = |answer: &Answer| did_not_start(answer) || answer.passes_before();
        if !ask.needs(Runner::Dart) || !answers.get(at).is_some_and(is_open) {
            continue;
        }
        let is_stale = match stale.get(ask.commit.as_str()) {
            Some(is_stale) => *is_stale,
            None => {
                let found = dart_replay::stale(root, head, copies, |source| {
                    Ok(git::file_at(root, &ask.commit, source)?)
                })?;
                *stale.entry(&ask.commit).or_insert(!found.is_empty())
            }
        };
        if is_stale {
            again.push((at, ask.clone()));
        }
    }
    if again.is_empty() {
        return Ok(answers);
    }
    let (places, again): (Vec<usize>, Vec<Ask>) = again.into_iter().unzip();
    let (last, _) = attempt(root, head, runners, &again, Some((copies, true)))?;
    for (at, answer) in places.into_iter().zip(last) {
        if let Some(slot) = answers.get_mut(at) {
            *slot = answer;
        }
    }
    Ok(answers)
}

fn copies_for(root: &Path, head: &str, asks: &[Ask]) -> Result<Copies, CheckError> {
    let commits = asks.iter().map(|ask| ask.commit.as_str()).chain([head]);
    Copies::read(root, &commits.collect())
}

fn has_failed(seen: &Seen) -> bool {
    let is_failed = |case: &Ended| matches!(case.end, CaseEnd::Failed(_));
    seen.as_ref().is_ok_and(|cases| cases.iter().any(is_failed))
}

fn did_not_start(answer: &Answer) -> bool {
    matches!(&answer.state, State::Failed(wrong) if wrong.iter().any(|(_, run)| *run == Run::DidNotStart))
}

/// Each file with its bytes at the commit, or with none when the commit lacks it.
type Laid = Vec<(String, Option<Vec<u8>>)>;

fn texts_at<T: AsRef<str>>(
    root: &Path,
    commit: &str,
    files: &BTreeSet<T>,
) -> Result<Laid, CheckError> {
    let text = |file: &T| {
        let name = git::name_of(file.as_ref()).unwrap_or_default();
        let bytes = git::file_at(root, commit, &name)?;
        Ok((name, bytes))
    };
    files.iter().map(text).collect()
}

/// The head's settings of Deno for each file that Deno runs, laid on old code so it runs as the head would.
fn deno_of(root: &Path, files: &BTreeSet<&str>) -> BTreeSet<String> {
    let settings = files
        .iter()
        .flat_map(|file| languages::deno_settings(root, file));
    settings.collect()
}

/// Writes the files into the checkout, and nothing through a link that its commit holds.
fn lay(checkout: &Path, files: &Laid) -> Result<(), CheckError> {
    for (file, bytes) in files {
        let place = checkout.join(file);
        let mut above = place.ancestors().take_while(|one| *one != checkout);
        if place.is_dir() || above.any(Path::is_symlink) {
            return Err(CheckError(format!(
                "a link or a folder stands at {file} or above it on one side, so the test cannot run there. Next step: commit the test before the fix."
            )));
        }
        let Some(bytes) = bytes else {
            work::remove(&place)?;
            continue;
        };
        if let Some(folder) = place.parent() {
            fs::create_dir_all(folder).map_err(work::io)?;
        }
        fs::write(place, bytes).map_err(work::io)?;
    }
    Ok(())
}

/// Gives also the packages that need a build. Only the second attempt makes it. `second` holds the copies, and whether
/// the made Dart files among them are made again.
fn attempt(
    root: &Path,
    head: &str,
    runners: &Runners<'_>,
    asks: &[Ask],
    second: Option<(&Copies, bool)>,
) -> Result<(Vec<Answer>, BTreeSet<String>), CheckError> {
    let units: BTreeSet<&str> = asks.iter().map(|ask| ask.head_file.as_str()).collect();
    booking::run(root, jobs::TEST, units.iter(), |lease| {
        lease.partial();
        let mut wanted: BTreeMap<Tree<'_>, BTreeSet<&str>> = BTreeMap::new();
        for ask in asks {
            wanted
                .entry(ask.old())
                .or_default()
                .insert(&ask.replay_file);
            if let Some(side) = ask.unfixed() {
                wanted.entry(side).or_default().insert(ask.unfixed_test().0);
            }
            let head = wanted.entry(Tree::Plain(head)).or_default();
            head.insert(&ask.head_file);
        }
        let mut runs = BTreeMap::new();
        let mut unbuilt = BTreeSet::new();
        let mut faults = Vec::new();
        let mut made_again = BTreeSet::new();
        // The old code runs first, so no order of the commit IDs decides what the head finds.
        let mut wanted: Vec<_> = wanted.into_iter().collect();
        wanted.sort_by_key(|(side, _)| *side == Tree::Plain(head));
        let mut again = BTreeMap::new();
        for (side, files) in wanted {
            let (commit, laid) = match side {
                Tree::Plain(commit) if commit == head => (commit, Vec::new()),
                Tree::Plain(commit) => (commit, texts_at(root, head, &deno_of(root, &files))?),
                Tree::WithTestOfHead(commit) => {
                    let mut laid = deno_of(root, &files);
                    laid.extend(files.iter().map(|file| (*file).to_owned()));
                    (commit, texts_at(root, head, &laid)?)
                }
                Tree::Unfixed(commit, fixes) => (head, texts_at(root, commit, fixes)?),
            };
            let program = runners.bun.map(Tool::fresh_path).transpose()?;
            let start = |command| lease.output(command);
            let prepared = match &program {
                Some(bun) => Prepared::new(root, commit, bun, start),
                None => Prepared::without_packages(root, commit),
            };
            let prepared = prepared.and_then(|one| lay(one.root(), &laid).map(|()| one));
            let seen = match prepared {
                Ok(prepared) => {
                    let scripts = of_runner(&files, Runner::Bun);
                    let missing = built::missing(prepared.root(), &scripts);
                    let darts = of_runner(&files, Runner::Dart);
                    let refused = match &runners.dart {
                        Some(sdk) => dart_replay::resolve(root, &prepared, sdk, lease, &darts)?,
                        None => BTreeMap::new(),
                    };
                    let run = |files: &_| runners.start(&prepared, commit, lease, files, &refused);
                    if let Some((copies, _)) = second {
                        copies.write(prepared.root())?;
                        let start = |command| lease.output(command);
                        if let Some(bun) = &program
                            && !missing.is_empty()
                            && !built::build(prepared.root(), bun, &missing, start)?
                        {
                            faults.push(built::fault(&missing, commit));
                        }
                    }
                    if let Some((copies, true)) = second
                        && let Some(sdk) = &runners.dart
                    {
                        let place = (root, &prepared, head);
                        let (told, made) = dart_replay::make_again(place, sdk, lease, copies)?;
                        faults.extend(told);
                        made_again.extend(made);
                    }
                    unbuilt.extend(missing);
                    let untracked = prepared.checkout().untracked()?;
                    let seen = run(&files)?;
                    let failed: BTreeSet<&str> = seen
                        .iter()
                        .filter(|(_, seen)| side != Tree::Plain(head) && has_failed(seen))
                        .map(|(file, _)| *file)
                        .collect();
                    if !failed.is_empty() {
                        prepared.checkout().restore(&untracked)?;
                        lay(prepared.root(), &laid)?;
                        let seen = run(&failed)?;
                        again.insert(side, seen);
                    }
                    seen
                }
                Err(error) => files
                    .iter()
                    .map(|file| (*file, Err(Stop::NotRun(error.0.clone()))))
                    .collect(),
            };
            runs.insert(side, seen);
        }
        let answers = asks
            .iter()
            .map(|ask| {
                let seen = |side, file: &str| runs.get(&side)?.get(file);
                let is_steady = |side, (file, name): (&str, &str)| {
                    let seen = again
                        .get(&side)
                        .and_then(|seen: &BTreeMap<_, _>| seen.get(file));
                    matches!(seen, Some(Ok(cases)) if run_of(name, cases) == Ok(Run::FailedByTest))
                };
                let head = (&*ask.head_name, seen(Tree::Plain(head), &ask.head_file));
                let old = (ask.replay_file.as_str(), ask.name.as_str());
                let sides = [
                    (Side::Replay, Some(ask.old()), old),
                    (Side::Unfixed, ask.unfixed(), ask.unfixed_test()),
                ];
                let mut answer = answer((&ask.name, seen(ask.old(), &ask.replay_file)), head);
                for (side, tree, test) in sides {
                    let Some(tree) = tree.filter(|_| answer.state == State::Proved) else {
                        continue;
                    };
                    let (file, name) = test;
                    let one = self::answer((name, seen(tree, file)), head);
                    answer.causes.extend(one.causes);
                    answer.state = match one.state {
                        State::Proved if !is_steady(tree, test) => {
                            State::Failed(vec![(side, Run::NotSteady)])
                        }
                        State::Proved => State::Proved,
                        State::Failed(wrong) => {
                            State::Failed(wrong.into_iter().map(|(_, run)| (side, run)).collect())
                        }
                        State::Owed(_) => State::Owed(vec![side]),
                    };
                }
                answer.copies = second
                    .map(|(copies, _)| copies.digests())
                    .unwrap_or_default();
                if second.is_some() {
                    answer.built.clone_from(&unbuilt);
                }
                answer.made_again.clone_from(&made_again);
                answer.causes.extend(faults.iter().cloned());
                answer
            })
            .collect();
        Ok((answers, unbuilt))
    })
}

fn answer((name, replay): (&str, Option<&Seen>), head: (&str, Option<&Seen>)) -> Answer {
    let mut causes = Vec::new();
    let mut read = |name: &str, seen: Option<&Seen>| match seen {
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
        replay: read(name, replay),
        head: read(head.0, head.1),
    });
    Answer {
        state,
        causes,
        copies: Digests::new(),
        built: BTreeSet::new(),
        made_again: BTreeSet::new(),
    }
}

/// A test with variants runs once for each, and its result is that of the last one here.
const WORST_LAST: [Run; 5] = [
    Run::Passed,
    Run::Skipped,
    Run::FailedByTest,
    Run::TimedOut,
    Run::DidNotStart,
];

/// The title as the file writes it: Flutter adds the variant of a widget test to it.
fn without_variant(title: &str) -> Option<&str> {
    let (title, _) = title.strip_suffix(')')?.rsplit_once(" (variant: ")?;
    Some(title)
}

fn run_of_end(end: &CaseEnd) -> Run {
    match end {
        CaseEnd::Passed => Run::Passed,
        CaseEnd::Skipped => Run::Skipped,
        CaseEnd::Failed(kind) => match kind.as_deref() {
            Some("AssertionError") => Run::FailedByTest,
            Some("TimeoutError") => Run::TimedOut,
            _ => Run::DidNotStart,
        },
    }
}

fn run_of(name: &str, cases: &[Ended]) -> Result<Run, String> {
    let ends_of = |is_named: &dyn Fn(&Ended) -> bool| -> Vec<&CaseEnd> {
        let named = cases.iter().filter(|case| is_named(case));
        named.map(|case| &case.end).collect()
    };
    let is_it = |case: &Ended, title: &str| {
        title == name || test_calls::in_groups(&case.groups, title) == name
    };
    let ends = ends_of(&|case| is_it(case, &case.name));
    let of_variant = |case: &Ended| {
        let title = without_variant(&case.name);
        title.is_some_and(|title| is_it(case, title))
    };
    let variants = ends_of(&of_variant);
    // A variant with no name of its own keeps the title of the file.
    if ends.len() < 2 && !variants.is_empty() {
        let runs = ends.iter().chain(&variants).map(|end| run_of_end(end));
        if let Some(worst) = runs.max_by_key(|run| WORST_LAST.iter().position(|one| one == run)) {
            return Ok(worst);
        }
    }
    let failed = |end: &CaseEnd| matches!(end, CaseEnd::Failed(_));
    match ends.as_slice() {
        [] if cases.iter().any(|case| failed(&case.end)) => Ok(Run::DidNotStart),
        [] => Ok(Run::NotListed),
        [end] => Ok(run_of_end(end)),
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
            .filter(|package| loaded.starts_in(package));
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
    // What a test leaves in the temporary folder does not reach the next run.
    let own = ShortFolder::create(out.path()).map_err(work::io)?;
    let mut command = work::tool_command(&bun.fresh_path()?, folder);
    command
        .envs(work::TEST_ENV)
        .env("TMPDIR", own.path())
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
    Ok(report::junit_ended(&text).map_err(|_| Stop::NoReport))
}
