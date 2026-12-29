//! Which tests an edit can change, by the code that each test ran when it passed last. A test with no such record, and
//! each one of which the program is not sure, runs.

mod functions;
mod reports;
mod shape;
mod uses;

use crate::covered::project_path;
use crate::git;
use crate::js_reach::{Leading, Readers, Way};
use crate::key::{Disk, Named};
use crate::sealed;
use crate::store::Store;
use crate::tools::sha256_hex;
use crate::tsc;
use crate::verify::Start;
use crate::work::{self, CheckError, Loaded, TempFolder, io};
use functions::{Called, Idle};
use reports::Report;
use serde::{Deserialize, Serialize};
use shape::{Edit, Look, Shape};
use std::cell::{OnceCell, RefCell};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

const RECORDER: &str = include_str!("ran/recorder.ts");
const RECORDER_FILE: &str = "hard-eng-recorder.ts";
/// More changed files than this cost more time to compare than their tests save.
const COMPARED: usize = 60;
const REASONS: usize = 5;
/// It is another one in each checkout, whatever the files are.
const GIT: &str = ".git";

type Paths = BTreeSet<String>;
/// A script, a file, the place of what a test left out of the script, and whether the recorder heard it.
type Reading = (String, String, usize, bool);
/// What a test left out of each file that it loaded.
type Loads = BTreeMap<String, Left>;
type Looks = Rc<Vec<Look>>;
type TextAndShape = Rc<(String, Shape)>;

/// What the tests of a project ran, all for the same state of its files.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Book {
    /// The program, the machine and each file that is none of the project's own.
    ground: String,
    /// The commit that holds the text of each script that is not in `texts`.
    base: String,
    files: BTreeMap<String, String>,
    texts: BTreeMap<String, String>,
    /// The lines of each script that can run.
    lines: BTreeMap<String, BTreeSet<u32>>,
    /// What tests left out of some file. Many tests share one.
    left: Vec<Left>,
    tests: BTreeMap<String, Kept>,
}

/// What a test left out of a file that it loaded.
#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Left {
    /// `None`: nothing tells them.
    lines: Option<BTreeSet<u32>>,
    /// The functions that it surely did not call, each by the first byte of its body.
    idle: BTreeSet<usize>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Kept {
    /// The part of the `JUnit` report about this file.
    suite: String,
    /// Each file of the project that it loaded, with the place in `left`.
    files: BTreeMap<String, usize>,
    heard: Heard,
}

/// What a test did with files beside its imports.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Heard {
    is_started: bool,
    /// It took the text of a function.
    is_quoting: bool,
    /// The files that it opened and the folders that it listed or asked for.
    reads: Paths,
    /// The folders that it copied.
    trees: Paths,
    /// The folders that it listed with all below them.
    walks: Paths,
    /// The scripts that were loaded before the recorder.
    early: Paths,
}

/// What one test file wrote down when it was over.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Said {
    test: String,
    is_shared: bool,
    files: Vec<(String, Option<String>, Option<Vec<Called>>)>,
    #[serde(flatten)]
    heard: Heard,
}

/// The records of this project and what the edits since then can change.
pub(crate) struct Ran {
    place: PathBuf,
    /// Where another checkout of the repository looks when it has no record.
    last: Option<PathBuf>,
    ground: String,
    files: BTreeMap<String, String>,
    /// The records of the tests that no edit can change.
    book: Book,
    /// The changed scripts that each other test is sure to load again.
    stale: BTreeMap<String, Paths>,
    /// Those of the kept tests that can hide a name that is not there.
    mocking: Paths,
    edits: BTreeMap<String, Option<Edit>>,
    folder: Option<TempFolder>,
    recorder: PathBuf,
}

impl Book {
    /// The bytes for another checkout. A result that names this one is true only here.
    fn without(mut self, root: &Path) -> Result<Vec<u8>, CheckError> {
        let real = root.canonicalize().map_err(io)?;
        let shown = [git::shown(root), git::shown(&real)];
        self.tests
            .retain(|_, kept| !shown.iter().any(|root| tells(&kept.suite, root)));
        serde_json::to_vec(&self).map_err(|why| CheckError(why.to_string()))
    }
}

/// Whether a part of a report holds the text, which can stand there as XML writes it.
fn tells(suite: &str, text: &str) -> bool {
    const SIGNS: [(&str, &str); 5] = [
        ("&", "&amp;"),
        ("<", "&lt;"),
        (">", "&gt;"),
        ("\"", "&quot;"),
        ("'", "&apos;"),
    ];
    let escaped = SIGNS.iter().fold(text.to_owned(), |text, (sign, name)| {
        text.replace(sign, name)
    });
    suite.contains(text) || suite.contains(&escaped)
}

fn kept(place: &Path) -> Option<Book> {
    serde_json::from_slice(&sealed::kept(place, "ran")?).ok()
}

impl Ran {
    /// `None` when nothing can be recorded here.
    pub(crate) fn open(
        store: &Store,
        loaded: &Loaded,
        named: &Named,
        disk: &Disk,
    ) -> Result<Option<Ran>, CheckError> {
        let (outside, files) = disk.of_project(&loaded.listed);
        let folder = TempFolder::create("hard-eng-ran")?;
        let recorder = folder.path().join(RECORDER_FILE);
        let Ok(shown) = git::path_text(folder.path()) else {
            return Ok(None);
        };
        let real = loaded.root.canonicalize().map_err(io)?;
        let (Ok(root), Ok(real)) = (git::path_text(&loaded.root), git::path_text(&real)) else {
            return Ok(None);
        };
        let text = RECORDER
            .replace("HARD_ENG_PLACE", shown)
            .replace("HARD_ENG_ROOT", root)
            .replace("HARD_ENG_REAL_ROOT", real);
        fs::write(&recorder, text).map_err(io)?;
        let mut ran = Ran {
            place: store.ran(&loaded.root),
            last: store.ran_last(&loaded.root),
            ground: sha256_hex(format!("{}\n{outside}", named.ground()).as_bytes()),
            files,
            book: Book::default(),
            stale: BTreeMap::new(),
            mocking: Paths::new(),
            edits: BTreeMap::new(),
            folder: Some(folder),
            recorder,
        };
        let own = kept(&ran.place).map(|book| (book, false));
        let last = || Some((kept(ran.last.as_deref()?)?, true));
        if let Some((book, is_handed)) = own.or_else(last)
            && let Err(why) = ran.keep(loaded, book, is_handed)
        {
            work::stat(&format!(
                "js-test: no earlier result is kept, because {why}"
            ));
        }
        Ok(Some(ran))
    }

    /// Takes over the records of the tests that no edit since can change. With `is_handed` they come from another checkout.
    fn keep(&mut self, loaded: &Loaded, mut book: Book, is_handed: bool) -> Result<(), String> {
        if book.ground != self.ground {
            return Err("something beside the project's files changed".to_owned());
        }
        let both = self.files.keys().chain(book.files.keys());
        let changed: Paths = both
            .filter(|file| self.files.get(*file) != book.files.get(*file))
            .cloned()
            .collect();
        if changed.is_empty() && !is_handed {
            self.book = book;
            return Ok(());
        }
        if changed.len() > COMPARED {
            return Err(format!("{} files changed", changed.len()));
        }
        let was_link = |file: &&String| {
            let before = book.files.get(*file);
            before.is_some_and(|text| text.contains(" link "))
        };
        if let Some(file) = changed.iter().find(was_link) {
            return Err(format!("{file} was a link"));
        }
        // What a folder lists changes with each of these.
        let moved: Paths = changed
            .iter()
            .filter(|file| !(book.files.contains_key(*file) && self.files.contains_key(*file)))
            .cloned()
            .collect();
        let readers = Readers::read(loaded, &changed, &moved)?;
        let before = before(loaded, &book, changed.difference(&moved))?;
        for (file, old) in &before {
            let now = loaded
                .text(file)
                .ok_or_else(|| format!("{file} cannot be read"))?;
            let shapes = Shape::read(file, old).zip(Shape::read(file, &now));
            let edit = shapes.and_then(|(old, now)| old.edit(&now));
            self.edits.insert(file.clone(), edit);
        }
        let judge = Judge {
            loaded,
            book: &book,
            edits: &self.edits,
            before: &before,
            leading: changed
                .iter()
                .map(|file| {
                    let is_new_in = |place: &&Path| {
                        let mut stay = self.files.keys().filter(|one| !moved.contains(*one));
                        !stay.any(|one| Path::new(one).starts_with(place))
                    };
                    let new = Path::new(file).ancestors().skip(1).take_while(is_new_in);
                    let depth = moved.contains(file).then(|| new.count() + 1);
                    (file.clone(), readers.of(file, depth.unwrap_or_default()))
                })
                .chain(is_handed.then(|| (GIT.to_owned(), readers.of(GIT, 0))))
                .collect(),
            readers: &readers,
            moved: &moved,
            answers: Default::default(),
            shapes: Default::default(),
            passing: Default::default(),
            marks: Default::default(),
            asked: Default::default(),
            telling: Default::default(),
        };
        let (mut stale, mut mocking) = (BTreeMap::new(), Paths::new());
        let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
        for (test, kept) in &book.tests {
            let own = changed.contains(test).then(|| format!("{test} changed"));
            let place = || {
                let is_told = is_handed && judge.sees_checkout(kept);
                is_told.then(|| "they can tell one checkout from another".to_owned())
            };
            if let Some(why) = own.or_else(place).or_else(|| judge.why(kept)) {
                *reasons.entry(why).or_default() += 1;
                // Another changed script can lead past this one now.
                let loaded: Paths = kept
                    .files
                    .keys()
                    .filter(|file| changed.contains(*file))
                    .cloned()
                    .collect();
                let is_sure = loaded.len() == 1 && !judge.mocks(&kept.files);
                stale.insert(test.clone(), if is_sure { loaded } else { Paths::new() });
            } else if judge.mocks(&kept.files) {
                mocking.insert(test.clone());
            }
        }
        let mut reasons: Vec<_> = reasons.into_iter().collect();
        reasons.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        for (why, count) in reasons.iter().take(REASONS) {
            work::stat(&format!("js-test: {count} run again, because {why}"));
        }
        book.tests.retain(|test, _| !stale.contains_key(test));
        self.stale = stale;
        self.mocking = mocking;
        self.book = book;
        Ok(())
    }

    /// The tests of these that need no run. Each changed script that one of them loads still gets a run of its new text.
    pub(crate) fn settled(&self, tests: &Paths) -> Paths {
        let kept = |test: &&String| self.book.tests.contains_key(*test);
        let mut settled: Paths = tests.iter().filter(kept).cloned().collect();
        let is_loaded = |file: &String| {
            let mut stale = self.stale.iter();
            stale.any(|(test, loaded)| tests.contains(test) && loaded.contains(file))
        };
        for file in self.edits.keys().filter(|file| !is_loaded(file)) {
            let loads = |test: &&String| {
                let kept = self.book.tests.get(*test);
                kept.is_some_and(|kept| kept.files.contains_key(file))
            };
            let first = settled.iter().filter(loads).min_by_key(|test| {
                let kept = self.book.tests.get(*test);
                (
                    self.mocking.contains(*test),
                    kept.map_or(usize::MAX, |kept| kept.files.len()),
                )
            });
            if let Some(first) = first.cloned() {
                settled.remove(&first);
            }
        }
        settled
    }

    pub(crate) fn has_one_of(&self, tests: &Paths) -> bool {
        !self.settled(tests).is_empty()
    }

    /// Lets each test file write down what it ran.
    pub(crate) fn join(&self, command: &mut Command) -> Result<(), CheckError> {
        let recorder = git::path_text(&self.recorder).map_err(|why| CheckError(why.0))?;
        command.arg(format!("--preload={recorder}"));
        Ok(())
    }

    /// Whether a test failed in a call that the recorder handed on, so that only a run without it can judge.
    pub(crate) fn is_to_blame(&self, starts: &[Start]) -> bool {
        let is_named = |start: &Start| {
            let said = fs::read_to_string(&start.junit);
            said.is_ok_and(|said| said.contains(RECORDER_FILE))
        };
        starts.iter().any(is_named)
    }

    /// Adds the kept results of `settled` to the reports of a start, or makes these when nothing ran. Reports that
    /// cannot be read stay as they are, so that their reader says so.
    pub(crate) fn complete(&self, start: &Start, settled: &Paths) -> Result<(), CheckError> {
        let has_run = !start.expected.is_subset(settled);
        if has_run && !start.junit.exists() {
            return Ok(());
        }
        let Ok(mut report) = Report::read(start, RECORDER_FILE) else {
            return Ok(());
        };
        let mut loads: BTreeMap<(&String, usize), u64> = BTreeMap::new();
        for kept in settled.iter().filter_map(|test| self.book.tests.get(test)) {
            report.suites.push(kept.suite.clone());
            for (file, left) in &kept.files {
                *loads.entry((file, *left)).or_default() += 1;
            }
        }
        for ((file, left), count) in loads {
            let Some(left) = self.book.left.get(left) else {
                continue;
            };
            let known = report.lines.get(file);
            let lines = known.map(|lines| lines.keys().copied().collect());
            let Some(lines) = lines.or_else(|| self.book.lines.get(file).cloned()) else {
                continue;
            };
            let Some(open) = self.moved(file, left, Some(&lines)).lines else {
                continue;
            };
            let all = report.lines.entry(file.clone()).or_default();
            for line in lines {
                *all.entry(line).or_default() += if open.contains(&line) { 0 } else { count };
            }
        }
        report.write(start)
    }

    /// What a test leaves out of the new text, from what it left out of the old one. `lines` can run in the new text.
    fn moved(&self, file: &str, left: &Left, lines: Option<&BTreeSet<u32>>) -> Left {
        let Some(Some(edit)) = self.edits.get(file) else {
            return left.clone();
        };
        let old = self.book.lines.get(file);
        let open = left.lines.as_ref().zip(lines).map(|(open, lines)| {
            let ran = |line: &u32| {
                let before = edit.lines.get(line).into_iter().flatten();
                before
                    .filter(|line| old.is_some_and(|old| old.contains(line)))
                    .any(|line| !open.contains(line))
            };
            lines.iter().filter(|line| !ran(line)).copied().collect()
        });
        let idle = edit
            .places
            .iter()
            .filter(|(_, old)| left.idle.contains(old));
        Left {
            lines: open,
            idle: idle.map(|(new, _)| *new).collect(),
        }
    }

    /// The tests that these starts ran.
    fn started(&self, starts: &[Start]) -> Paths {
        let mut started = Paths::new();
        for start in starts {
            let kept = if start.is_later {
                Paths::new()
            } else {
                self.settled(&start.expected)
            };
            started.extend(start.expected.difference(&kept).cloned());
        }
        started
    }

    /// Stores what the tests of this run and the kept ones say about the files as they are now.
    pub(crate) fn save(&self, loaded: &Loaded, starts: &[Start]) -> Result<(), CheckError> {
        let mut book = Book {
            ground: self.ground.clone(),
            base: loaded.base.clone(),
            files: self.files.clone(),
            ..Book::default()
        };
        let mut known: BTreeMap<Left, usize> = BTreeMap::new();
        let mut suites = BTreeMap::new();
        for start in starts {
            let report = Report::read(start, RECORDER_FILE)?;
            for (file, lines) in report.lines {
                let all = book.lines.entry(file).or_default();
                all.extend(lines.into_keys());
            }
            // Nothing tells then which of the tests is the reason.
            let is_known = start.code == Some(0)
                || report
                    .suites
                    .iter()
                    .any(|suite| reports::passed(suite).is_none());
            for suite in report.suites.into_iter().filter(|_| is_known) {
                if let Some(test) = reports::passed(&suite) {
                    suites.insert(crate::covered::in_folder(&start.folder, &test), suite);
                }
            }
        }
        for (file, lines) in &self.book.lines {
            let is_same = self.files.contains_key(file) && !self.edits.contains_key(file);
            if is_same && !book.lines.contains_key(file) {
                book.lines.insert(file.clone(), lines.clone());
            }
        }
        let mut place = |left: Left| {
            let next = known.len();
            *known.entry(left).or_insert(next)
        };
        let said = self.said(loaded, &book.lines)?;
        let mut places: BTreeMap<(&String, usize), usize> = BTreeMap::new();
        let started = self.started(starts);
        // One of these did not even load the file, or a mock helped it, so nothing shows that the new text loads.
        let is_mock = |file: &String| loaded.text(file).is_none_or(|text| text.contains("mock"));
        let mocks: Paths = said
            .values()
            .flat_map(|(files, _)| files.keys())
            .filter(|file| is_mock(file))
            .cloned()
            .collect();
        let shows = |file: &String, can_mock: bool| {
            let mut said = started.iter().filter_map(|test| said.get(test));
            said.any(|(files, _)| {
                files.contains_key(file)
                    && (can_mock || !files.keys().any(|one| mocks.contains(one)))
            })
        };
        let is_shown = |file: &&String| {
            let mut kept = self.book.tests.iter();
            let has_better = kept
                .any(|(test, kept)| kept.files.contains_key(*file) && !self.mocking.contains(test));
            shows(file, !has_better)
        };
        let unshown: Vec<&String> = self.edits.keys().filter(|file| !is_shown(file)).collect();
        for (test, kept) in &self.book.tests {
            if started.contains(test) || unshown.iter().any(|file| kept.files.contains_key(*file)) {
                continue;
            }
            let mut files = BTreeMap::new();
            for (file, left) in &kept.files {
                let new = match places.entry((file, *left)) {
                    Entry::Occupied(known) => *known.get(),
                    Entry::Vacant(open) => {
                        // The default says that all of the file ran.
                        let left = self.book.left.get(*left).cloned().unwrap_or_default();
                        *open.insert(place(self.moved(file, &left, book.lines.get(file))))
                    }
                };
                files.insert(file.clone(), new);
            }
            let kept = Kept {
                suite: kept.suite.clone(),
                heard: kept.heard.clone(),
                files,
            };
            book.tests.insert(test.clone(), kept);
        }
        for (test, (files, heard)) in said {
            let Some(suite) = suites.remove(&test) else {
                continue;
            };
            let files = files.into_iter().map(|(file, left)| (file, place(left)));
            let files = files.collect();
            book.tests.insert(
                test,
                Kept {
                    suite,
                    files,
                    heard,
                },
            );
        }
        let mut left: Vec<_> = known.into_iter().collect();
        left.sort_by_key(|(_, at)| *at);
        book.left = left.into_iter().map(|(left, _)| left).collect();
        let changed = loaded.changes.iter().filter(|change| !change.deleted);
        let scripts = changed.filter(|change| tsc::is_source(&change.path));
        book.texts = scripts
            .filter_map(|change| Some((change.path.clone(), loaded.text(&change.path)?)))
            .collect();
        let bytes = serde_json::to_vec(&book).map_err(|why| CheckError(why.to_string()))?;
        sealed::keep(&self.place, "ran", &bytes);
        if let Some(last) = &self.last {
            sealed::keep(last, "ran", &book.without(&loaded.root)?);
        }
        Ok(())
    }

    /// The files that each test of this run loaded, with what it left out of each.
    fn said(
        &self,
        loaded: &Loaded,
        lines: &BTreeMap<String, BTreeSet<u32>>,
    ) -> Result<BTreeMap<String, (Loads, Heard)>, CheckError> {
        let mut found = BTreeMap::new();
        let mut written = BTreeMap::new();
        let Some(folder) = &self.folder else {
            return Ok(found);
        };
        let top = loaded.root.canonicalize().map_err(io)?;
        let own = |file: &str| {
            let file = Path::new(file);
            let inside = file.strip_prefix(&top).or(file.strip_prefix(&loaded.root));
            let inside = inside.ok()?;
            Some(inside.to_str()?.to_owned())
        };
        for entry in fs::read_dir(folder.path()).map_err(io)? {
            let path = entry.map_err(io)?.path();
            if path.extension().is_none_or(|ending| ending != "json") {
                continue;
            }
            let said = fs::read(&path).map_err(io)?;
            let Ok(said) = serde_json::from_slice::<Said>(&said) else {
                continue;
            };
            let Some(test) = own(&said.test).filter(|_| !said.is_shared) else {
                continue;
            };
            let recorder = git::shown(&self.recorder);
            let files = said
                .files
                .into_iter()
                .filter(|(file, ..)| *file != recorder);
            let files: Option<Loads> = files
                .map(|(file, open, called)| {
                    // A script that is loaded twice has another name each time.
                    if let Some((file, _)) = file.split_once('?') {
                        return Some((own(file)?, Left::default()));
                    }
                    let file = own(&file)?;
                    let known = lines.get(&file);
                    let open = open.filter(|_| known.is_some());
                    let mut left = Left {
                        lines: open.and_then(|open| reports::ranges(&open)),
                        idle: BTreeSet::new(),
                    };
                    if let Some(called) = called {
                        let functions = written
                            .entry(file.clone())
                            .or_insert_with(|| functions::of(&file, &loaded.text(&file)?));
                        let functions = functions.as_ref();
                        if let Some(idle) = functions.and_then(|all| Idle::of(all, &called)) {
                            left.take(idle, known);
                        }
                    }
                    Some((file, left))
                })
                .collect();
            let files = files.map(|mut files| {
                files.retain(|file, _| self.files.contains_key(file));
                files
            });
            if let Some(files) = files.filter(|files| files.contains_key(&test)) {
                let own = |paths: &Paths| paths.iter().filter_map(|path| own(path)).collect();
                let mut early: Paths = own(&said.heard.early);
                early.retain(|file| files.contains_key(file));
                let heard = Heard {
                    is_started: said.heard.is_started,
                    is_quoting: said.heard.is_quoting,
                    reads: own(&said.heard.reads),
                    trees: own(&said.heard.trees),
                    walks: own(&said.heard.walks),
                    early,
                };
                found.insert(test, (files, heard));
            }
        }
        Ok(found)
    }
}

impl Left {
    /// The lines come from all tests that one worker of Bun ran before this one ended, the calls from this one alone.
    fn take(&mut self, idle: Idle, known: Option<&BTreeSet<u32>>) {
        self.idle = idle.places;
        if let Some((open, known)) = self.lines.as_mut().zip(known) {
            for (first, last) in idle.lines.iter().filter(|(first, last)| first <= last) {
                open.extend(known.range(first..=last));
            }
        }
    }
}

/// The texts of these files when the tests ran.
fn before<'a>(
    loaded: &Loaded,
    book: &Book,
    files: impl Iterator<Item = &'a String>,
) -> Result<BTreeMap<String, String>, String> {
    let scripts = files.filter(|file| tsc::is_source(file));
    let (kept, landed): (Vec<_>, Vec<_>) = scripts.partition(|file| book.texts.contains_key(*file));
    let names: Vec<&str> = landed.iter().map(|file| file.as_str()).collect();
    let texts = git::bytes_at(&loaded.root, &book.base, &names).map_err(|why| why.0)?;
    let landed = landed.into_iter().zip(texts);
    let landed = landed.map(|(file, text)| {
        let is_same = book
            .files
            .get(file)
            .is_some_and(|digest| digest.ends_with(&sha256_hex(&text)));
        let text = String::from_utf8(text).ok().filter(|_| is_same);
        text.map(|text| (file.clone(), text))
            .ok_or_else(|| format!("the earlier text of {file} is gone"))
    });
    let kept = kept
        .into_iter()
        .filter_map(|file| Some(Ok((file.clone(), book.texts.get(file)?.clone()))));
    landed.chain(kept).collect()
}

struct Judge<'a> {
    loaded: &'a Loaded,
    book: &'a Book,
    edits: &'a BTreeMap<String, Option<Edit>>,
    before: &'a BTreeMap<String, String>,
    leading: BTreeMap<String, Leading>,
    readers: &'a Readers<'a>,
    /// The changed files that are new or gone.
    moved: &'a Paths,
    answers: RefCell<BTreeMap<Reading, Option<Way>>>,
    shapes: RefCell<BTreeMap<String, Option<TextAndShape>>>,
    passing: RefCell<BTreeMap<(String, String), bool>>,
    marks: OnceCell<Marks>,
    asked: RefCell<BTreeMap<(String, usize), Looks>>,
    telling: RefCell<BTreeMap<(String, usize), bool>>,
}

/// Scripts by the words in them that make a record say less.
#[derive(Default)]
struct Marks {
    /// It can put another module, without the names that it does not know, in the place of one.
    mocks: Paths,
    /// Bun runs a part of it before the tests, or it can empty the list of what is loaded.
    hides: Paths,
    /// It can ask for the numbers of lines.
    tells: Paths,
    /// It asks for the folder that it runs in.
    homes: Paths,
}

const TELLS: [&str; 10] = [
    "%o",
    "%O",
    "getOwnPropertyDescriptor",
    "stack",
    "Stack",
    "getCallSite",
    "inspect",
    "trace",
    "rror.line",
    "rror.column",
];

const HOMES: [&str; 7] = [
    "cwd()", "{ cwd }", "PWD", ".git\"", ".git'", ".git`", ".git/",
];

/// Whether a call makes a whole path from a relative one, or from nothing.
fn asks_for_home(text: &str) -> bool {
    const QUOTES: [char; 3] = ['"', '\'', '`'];
    // A promise has a `resolve()` too.
    let has_paths = QUOTES.iter().any(|quote| {
        ["node:path", "path"]
            .iter()
            .any(|name| text.contains(&format!("{quote}{name}{quote}")))
    });
    ["resolve(", "pathToFileURL("].iter().any(|call| {
        text.split(call).skip(1).any(|rest| {
            let rest = rest.trim_start();
            let is_empty = rest.starts_with(')') && has_paths;
            is_empty
                || rest
                    .strip_prefix(QUOTES)
                    .is_some_and(|name| !name.starts_with('/'))
        })
    })
}

impl Marks {
    fn read<'a>(
        scripts: impl Iterator<Item = &'a String>,
        text: impl Fn(&str) -> Option<String>,
    ) -> Self {
        const HIDES: [&str; 5] = [
            "\"macro\"",
            "'macro'",
            "macro:",
            "require.cache",
            "resetModules",
        ];
        let mut marks = Marks::default();
        for script in scripts {
            let text = text(script);
            let has = |words: &[&str]| {
                text.as_ref()
                    .is_none_or(|text| words.iter().any(|word| text.contains(word)))
            };
            if text.as_deref().is_some_and(asks_for_home) {
                marks.homes.insert(script.clone());
            }
            for (paths, words) in [
                (&mut marks.mocks, &["mock"][..]),
                (&mut marks.hides, &HIDES),
                (&mut marks.tells, &TELLS),
                (&mut marks.homes, &HOMES),
            ] {
                if has(words) {
                    paths.insert(script.clone());
                }
            }
        }
        marks
    }
}

/// The name by which an import can take the file.
fn short(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let stem = stem.strip_suffix("/index").unwrap_or(stem);
    stem.rsplit('/').next().unwrap_or(stem).to_lowercase()
}

impl Look {
    /// Whether the name can mean the file. An import can leave out its ending, and the `index` in a folder.
    fn can_be(&self, script: &str, file: &str, is_moved: bool) -> bool {
        let last = |name: &str| name.rsplit('/').next().unwrap_or_default().to_lowercase();
        match self {
            Look::Named(name) | Look::Loads(name) => {
                let name = name.strip_suffix("/index").unwrap_or(name);
                let bare = name.rsplit_once('.').map_or(name, |(bare, _)| bare);
                let is_folder = last(name).trim_matches('.').is_empty();
                is_folder || [last(name), last(bare)].contains(&short(file))
            }
            Look::Starts(start) if start.starts_with('.') => {
                let folder = Path::new(script).parent().unwrap_or(Path::new(""));
                let start = start.rsplit_once('/').map_or("..", |(folder, _)| folder);
                let inside = project_path(folder.to_str().unwrap_or_default(), start);
                inside.is_none_or(|inside| Path::new(file).starts_with(inside))
            }
            Look::Starts(_) | Look::Any => is_moved || tsc::is_source(file),
        }
    }
}

impl Heard {
    /// Whether the test opened the file, or saw that it is there or not.
    fn holds(&self, leading: &Leading) -> bool {
        let is_in = |paths: &Paths, place: &Path| {
            let place = place.to_str().map(str::to_lowercase);
            paths.iter().any(|path| Some(path.to_lowercase()) == place)
        };
        let is_moved = !leading.lists.is_empty();
        let lists = leading.lists.iter().map(Path::new);
        lists
            .chain(leading.own.iter().map(Path::new))
            .any(|one| is_in(&self.reads, one))
            || leading.own.iter().any(|one| {
                let mut above = Path::new(one).ancestors();
                above
                    .any(|place| is_in(&self.trees, place) || is_moved && is_in(&self.walks, place))
            })
    }
}

impl Judge<'_> {
    /// Whether the test looked at Git's own files or asks for the folder that it runs in.
    fn sees_checkout(&self, kept: &Kept) -> bool {
        let heard = &kept.heard;
        let mut seen = heard.reads.iter().chain(&heard.trees).chain(&heard.walks);
        // The root lists `.git`, which is a folder in one checkout and a file in another.
        seen.any(|path| {
            path.is_empty() || path.split('/').any(|part| part.eq_ignore_ascii_case(GIT))
        }) || kept
            .files
            .keys()
            .any(|one| self.marks().homes.contains(one))
    }

    /// Why the test can end in another way now.
    fn why(&self, kept: &Kept) -> Option<String> {
        self.leading.iter().find_map(|(file, leading)| {
            let left = kept.files.get(file);
            if left.is_some_and(|left| self.runs(kept, file, *left)) {
                return Some(format!("they ran the changed code of {file}"));
            }
            // Bun loads what these name, and what that loads.
            let is_page = |loaded: &&String| {
                loaded.ends_with(".html") || leading.styles.contains(loaded.as_str())
            };
            let marks = self.marks();
            if let Some(script) = kept.files.keys().find(|one| marks.hides.contains(*one)) {
                return Some(format!("{script} hides what it loads"));
            }
            if let Some(page) = kept.files.keys().find(is_page) {
                return Some(format!("they loaded {page}, which can load {file}"));
            }
            if let Some(script) = self.asks_for(kept, file, &leading.users) {
                return Some(format!("{script} asked for {file}"));
            }
            if kept.heard.is_started {
                return Some(format!("a program that they started can read {file}"));
            }
            if kept.heard.holds(leading) {
                return Some(format!("they read {file}"));
            }
            let mut loaded = kept.files.iter();
            loaded.find_map(|(script, left)| {
                leading.scripts.contains(script).then_some(())?;
                let is_heard = !kept.heard.early.contains(script);
                let how = match self.reads((script, is_heard), *left, (file, &leading.names))? {
                    Way::Program => "a program that it starts",
                    Way::Name => "its name",
                    Way::Place => "a place that it reads",
                };
                Some(format!("{script} can read {file} by {how}"))
            })
        })
    }

    /// Whether the code of the file that the test ran is another one now.
    fn runs(&self, kept: &Kept, file: &str, left: usize) -> bool {
        let Some(Some(edit)) = self.edits.get(file) else {
            return true;
        };
        edit.bodies.iter().any(|body| self.ran(left, *body))
            || !edit.bodies.is_empty() && kept.heard.is_quoting
            || edit.has_shift
                && kept
                    .files
                    .iter()
                    .any(|(script, left)| self.tells(script, *left))
            || edit.has_new_import && self.mocks(&kept.files)
            || edit.has_new_export && kept.files.keys().any(|script| self.passes_on(script, file))
    }

    /// Whether the test can have called the function with this body.
    fn ran(&self, left: usize, body: usize) -> bool {
        let left = self.book.left.get(left);
        left.is_none_or(|left| !left.idle.contains(&body))
    }

    /// Whether the script can see a new export of the file without naming it.
    fn passes_on(&self, script: &str, file: &str) -> bool {
        const ALL: [&str; 5] = ["* as", "export *", "import(", "require(", "mock"];
        let ask = || {
            let text = self.text(script);
            let text = text.map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "));
            text.is_none_or(|text| ALL.iter().any(|word| text.contains(word)))
                && self.readers.imports(script, file)
        };
        let place = (script.to_owned(), file.to_owned());
        *self.passing.borrow_mut().entry(place).or_insert_with(ask)
    }

    fn mocks(&self, loads: &BTreeMap<String, usize>) -> bool {
        let mocks = &self.marks().mocks;
        loads.keys().any(|script| mocks.contains(script))
    }

    fn marks(&self) -> &Marks {
        self.marks.get_or_init(|| {
            let scripts = self.book.files.keys().filter(|file| tsc::is_source(file));
            Marks::read(scripts, |script| self.text(script))
        })
    }

    /// The script of the test that asked for the file when it was not there, or for one that loads it and that threw:
    /// no list holds such a one.
    fn asks_for<'k>(&self, kept: &'k Kept, file: &String, users: &Paths) -> Option<&'k String> {
        let is_moved = self.moved.contains(file);
        let edit = self.edits.get(file).and_then(Option::as_ref);
        if kept.files.contains_key(file) && !edit.is_some_and(|edit| edit.has_new_export) {
            return None;
        }
        let lost: Vec<&String> = users
            .iter()
            .filter(|user| !kept.files.contains_key(*user))
            .collect();
        let is_asking = |(script, left): &(&String, &usize)| {
            is_moved && self.readers.imports(script, file)
                || self.looks(script, **left).iter().any(|look| match look {
                    Look::Named(_) => is_moved && look.can_be(script, file, true),
                    Look::Loads(_) => lost.iter().any(|user| {
                        look.can_be(script, user, is_moved) || self.readers.imports(script, user)
                    }),
                    _ => lost.iter().any(|user| look.can_be(script, user, is_moved)),
                })
        };
        kept.files.iter().find(is_asking).map(|(script, _)| script)
    }

    /// The files that the code of the script asked for when the test ran it.
    fn looks(&self, script: &str, left: usize) -> Looks {
        let ask = || match self.shape(script) {
            Some(held) => {
                let looks = held.1.looks(&|body| self.ran(left, body));
                Rc::new(looks.into_iter().cloned().collect())
            }
            None if tsc::is_source(script) => Rc::new(vec![Look::Any]),
            None => Rc::default(),
        };
        let mut asked = self.asked.borrow_mut();
        let place = (script.to_owned(), left);
        asked.entry(place).or_insert_with(ask).clone()
    }

    /// Whether the code of the script that the test ran can ask for the number of a line.
    fn tells(&self, script: &str, left: usize) -> bool {
        let ask = || {
            let Some(held) = self.shape(script) else {
                return true;
            };
            let (code, _) = held.1.left(&held.0, &|body| self.ran(left, body));
            TELLS.iter().any(|word| code.contains(word))
        };
        let place = (script.to_owned(), left);
        self.marks().tells.contains(script)
            && *self.telling.borrow_mut().entry(place).or_insert_with(ask)
    }

    fn text(&self, script: &str) -> Option<String> {
        let before = self.before.get(script).cloned();
        before.or_else(|| self.loaded.text(script))
    }

    fn shape(&self, script: &str) -> Option<TextAndShape> {
        let read = || {
            let text = self.text(script)?;
            let shape = Shape::read(script, &text)?;
            Some(Rc::new((text, shape)))
        };
        let mut shapes = self.shapes.borrow_mut();
        shapes.entry(script.to_owned()).or_insert_with(read).clone()
    }

    /// How the code of the script that the test ran can read the file.
    fn reads(
        &self,
        (script, is_heard): (&str, bool),
        left: usize,
        (file, names): (&str, &Paths),
    ) -> Option<Way> {
        let ask = || {
            let Some(held) = self.shape(script) else {
                return Some(Way::Place);
            };
            let (text, shape) = &*held;
            let (code, bare) = shape.left(text, &|body| self.ran(left, body));
            let is_moved = self.moved.contains(file);
            self.readers
                .way(script, (&code, &bare), names, (is_moved, is_heard))
        };
        let place = (script.to_owned(), file.to_owned(), left, is_heard);
        if let Some(known) = self.answers.borrow().get(&place) {
            return *known;
        }
        let answer = ask();
        self.answers.borrow_mut().insert(place, answer);
        answer
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_report_tells_a_folder_also_as_xml_writes_it() {
        let suite = "<testcase name=\"in /a/R&amp;D/ws\" />";
        assert!(super::tells(suite, "/a/R&D/ws"));
        assert!(super::tells("<testcase name=\"in /a/ws\" />", "/a/ws"));
        assert!(!super::tells(suite, "/a/ws"));
    }
}
