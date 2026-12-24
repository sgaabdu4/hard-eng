//! A Python test that is gone from the change and that fails against the new code. It can go when a new test runs the changed lines, or when what it calls is gone too.

use super::{Python, Tests, is_own, lines_of, python, read};
use crate::booking::Booking;
use crate::git::{self, Change};
use crate::languages::python_code::{code_of, is_code, is_test_file};
use crate::languages::text_of;
use crate::removed_tests::{Block, Broken, ENDLESS, Lines, RULE, blocks, judge_broken};
use crate::report::{self, LcovError, Location};
use crate::work::{CheckError, Loaded, TempFolder, io};
use ast_grep_core::AstGrep;
use ast_grep_language::SupportLang;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::thread;

const ONLY: &str = "HARD_ENG_PYTEST_ONLY";
const TOLD: &str =
    "these removed tests fail against the new code, and they ran no changed line of code";
/// The word of `stop` in the plug-in.
const STOPPED: &str = "does not end";
/// What Python says before the name of something that is not there.
const GONE: [&str; 5] = [
    "cannot import name '",
    "No module named '",
    "has no attribute '",
    "unexpected keyword argument '",
    "name '",
];

/// One test function, with its classes in its name.
#[derive(Clone)]
struct Case {
    file: String,
    name: String,
    line: u32,
    /// Its code without its name and its list of cases, so a new title makes no new test.
    text: String,
    /// The rows of its list of cases.
    rows: BTreeSet<String>,
}

impl Case {
    fn key(&self) -> (String, u32) {
        (self.file.clone(), self.line)
    }

    fn title(&self) -> &str {
        self.name.rsplit("::").next().unwrap_or(&self.name)
    }
}

fn number(line: usize) -> u32 {
    u32::try_from(line + 1).unwrap_or(u32::MAX)
}

/// The tests of a file, without functions in other functions.
fn cases(file: &str, text: &str) -> Vec<Case> {
    let tree = AstGrep::new(text, SupportLang::Python);
    let mut found = Vec::new();
    for node in tree.root().dfs() {
        let name = node.field("name").map(|name| name.text().into_owned());
        let Some(name) = name.filter(|name| name.starts_with("test")) else {
            continue;
        };
        let mut above = node.ancestors();
        if node.kind() != "function_definition"
            || above.any(|one| one.kind() == "function_definition")
        {
            continue;
        }
        let classes = node
            .ancestors()
            .filter(|one| one.kind() == "class_definition");
        let mut names = vec![name];
        names.extend(classes.filter_map(|one| Some(one.field("name")?.text().into_owned())));
        names.reverse();
        let marked = node
            .parent()
            .filter(|one| one.kind() == "decorated_definition");
        let first = marked.unwrap_or_else(|| node.clone());
        let marks = first.children().filter(|one| one.kind() == "decorator");
        let lists = marks.flat_map(|one| one.dfs().collect::<Vec<_>>());
        let rows = lists
            .filter(|one| one.kind() == "list")
            .flat_map(|one| one.children().collect::<Vec<_>>())
            .filter(|one| one.is_named() && one.kind() != "comment")
            .map(|one| one.text().into_owned());
        let body = node.field("body").map(|body| body.text().into_owned());
        found.push(Case {
            file: file.to_owned(),
            name: names.join("::"),
            line: number(first.start_pos().line()),
            text: body.unwrap_or_default(),
            rows: rows.collect(),
        });
    }
    found
}

/// The tests that a change takes away, and the ones that it writes.
struct Tested {
    removed: Vec<Case>,
    written: Vec<Case>,
}

impl Tested {
    fn of(old: Vec<Case>, now: Vec<Case>) -> Tested {
        let same = |one: &Case, other: &Case| one.file == other.file && one.name == other.name;
        let is_new = |one: &Case| !old.iter().any(|old| same(old, one));
        let lost_rows = |old: &Case, now: &Case| {
            old.text == now.text
                && old.rows.len() > now.rows.len()
                && old.rows.is_superset(&now.rows)
        };
        let stays = |one: &Case| {
            let mut now = now.iter().filter(|now| !lost_rows(one, now));
            now.any(|now| {
                same(now, one)
                    || is_new(now) && (now.title() == one.title() || now.text == one.text)
            })
        };
        let is_known = |one: &&Case| {
            let mut old = old.iter();
            old.any(|old| old.text == one.text && old.rows.is_superset(&one.rows))
        };
        let written = now.iter().filter(|one| !is_known(one));
        Tested {
            removed: old.iter().filter(|one| !stays(one)).cloned().collect(),
            written: written.cloned().collect(),
        }
    }
}

fn texts_at_base(
    loaded: &Loaded,
    paths: &[&Change],
) -> Result<BTreeMap<String, Vec<u8>>, CheckError> {
    let known: BTreeSet<&str> = loaded.base_files.iter().map(String::as_str).collect();
    let paths = paths.iter().map(|change| change.path.as_str());
    let paths: Vec<String> = paths
        .filter(|path| known.contains(path))
        .map(str::to_owned)
        .collect();
    let texts = git::texts_at(&loaded.root, &loaded.base, &paths)?;
    Ok(texts.into_iter().collect())
}

/// A file that only tests use.
fn is_help(path: &str) -> bool {
    let mut parts = path.split('/');
    is_test_file(path)
        || path.ends_with("conftest.py")
        || parts.any(|part| part == "tests" || part == "test")
}

fn put(place: &Path, path: &str, bytes: &[u8]) -> Result<(), CheckError> {
    let file = place.join(path);
    if let Some(above) = file.parent() {
        fs::create_dir_all(above).map_err(io)?;
    }
    fs::write(file, bytes).map_err(io)
}

/// Files of the project in another place.
struct Copy {
    root: PathBuf,
    _folder: TempFolder,
}

/// The project as it is now, with some files of the base over it.
fn place<'a>(
    loaded: &Loaded,
    folder: &str,
    over: impl Iterator<Item = (&'a String, &'a Vec<u8>)>,
) -> Result<Copy, CheckError> {
    let temp = TempFolder::create("hard-eng-removed")?;
    let root = fs::canonicalize(temp.path()).map_err(io)?;
    fs::create_dir_all(root.join(folder)).map_err(io)?;
    let listed = loaded.listed.iter();
    for path in listed.filter(|path| Path::new(path).starts_with(folder)) {
        if let Some(bytes) = git::read_project_file(&loaded.root, path) {
            put(&root, path, &bytes)?;
        }
    }
    for (path, bytes) in over {
        put(&root, path, bytes)?;
    }
    Ok(Copy {
        root,
        _folder: temp,
    })
}

/// Starts given tests in `root`.
struct Bench<'a> {
    root: &'a Path,
    folder: &'a str,
    dir: PathBuf,
    first: Vec<PathBuf>,
    lease: &'a Booking<'a>,
}

struct Said {
    /// What each failed test said, by its file and line.
    failed: BTreeMap<(String, u32), String>,
    lines: Lines,
}

impl Bench<'_> {
    fn run(&self, python: Python, cases: &[Case]) -> Result<Result<Said, String>, CheckError> {
        let mut tests = Tests::new(self.root, self.dir.clone(), self.folder, python)?;
        tests.first.clone_from(&self.first);
        let mut files: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for case in cases {
            let inside = Path::new(&case.file).strip_prefix(self.folder).ok();
            let inside = inside.and_then(Path::to_str).unwrap_or(&case.file);
            let name = format!("{inside}::{}", case.name);
            files.entry(&case.file).or_default().push(name);
        }
        let mut starts = Vec::new();
        for (at, (file, names)) in files.into_iter().enumerate() {
            let only = tests.dir.join(format!("only-{at}.json"));
            fs::write(&only, serde_json::json!(names).to_string()).map_err(io)?;
            let report = tests.dir.join(format!("report-{at}.json"));
            starts.push(([file.to_owned()], only, report));
        }
        let mut failed = BTreeMap::new();
        for ((file, _, report), output) in starts.iter().zip(self.outputs(&tests, &starts)?) {
            let findings = match read(
                self.root,
                self.folder,
                file,
                &output,
                report,
                &BTreeSet::new(),
            ) {
                Ok((findings, _)) => findings,
                Err(why) => return Ok(Err(why)),
            };
            let findings = findings
                .into_iter()
                .filter(|one| one.rule.as_deref() == Some("test-failed"));
            for one in findings {
                let said = one.message.unwrap_or_default();
                for case in cases.iter().filter(|case| case.file == one.file) {
                    if one.line.is_none_or(|line| line == case.line) {
                        failed.insert(case.key(), said.clone());
                    }
                }
            }
        }
        let lines = ran_lines(&tests, self.lease)?;
        Ok(lines.map(|lines| Said { failed, lines }))
    }

    /// Each file has a start of its own, because two old files can have one name.
    fn outputs(
        &self,
        tests: &Tests<'_>,
        starts: &[([String; 1], PathBuf, PathBuf)],
    ) -> Result<Vec<Output>, CheckError> {
        let count = usize::try_from(self.lease.workers).unwrap_or(1).max(1);
        let mut ended = Vec::new();
        for some in starts.chunks(count) {
            ended.extend(thread::scope(|scope| {
                let running: Vec<_> = some
                    .iter()
                    .map(|(file, only, report)| {
                        let mut command = tests.start(file, report);
                        command.env(ONLY, only);
                        scope.spawn(move || self.lease.output(command))
                    })
                    .collect();
                let lost = |_| Err(std::io::Error::other("a test run was lost"));
                let running = running.into_iter();
                running
                    .map(|one| one.join().unwrap_or_else(lost).map_err(io))
                    .collect::<Vec<_>>()
            }));
        }
        ended.into_iter().collect()
    }
}

/// The lines of the project's own code that the runs of `tests` reached.
fn ran_lines(tests: &Tests<'_>, lease: &Booking<'_>) -> Result<Result<Lines, String>, CheckError> {
    let lcov = match lines_of(tests, "whole.info", &[], lease)? {
        Ok(Some(lcov)) => fs::read(lcov).map_err(io)?,
        Ok(None) => return Ok(Ok(Lines::new())),
        Err(why) => return Ok(Err(why)),
    };
    let parts = [(tests.folder, lcov.as_slice())];
    let records = match report::lcov_files(tests.root, parts, &BTreeSet::new()) {
        Ok(records) | Err(LcovError::Missing { records, .. }) => records,
        Err(LcovError::Invalid(why)) => return Ok(Err(why)),
    };
    let mut found = Lines::new();
    for record in records {
        let is_judged = |path: &String| is_own(path) && !is_help(path) && is_code(tests.root, path);
        if let Some(path) = record.project_path.filter(is_judged) {
            let ran = record.lines.iter().filter(|(_, count)| *count > 0);
            let ran: BTreeSet<u32> = ran.map(|(line, _)| *line).collect();
            if !ran.is_empty() {
                found.insert(path, ran);
            }
        }
    }
    Ok(Ok(found))
}

/// The lines in the body of a function. Python runs each other line when it loads the file.
fn inner_lines(text: &str) -> BTreeSet<u32> {
    let tree = AstGrep::new(text, SupportLang::Python);
    let mut found = BTreeSet::new();
    for node in tree.root().dfs() {
        if node.kind() == "function_definition"
            && let Some(body) = node.field("body")
        {
            found.extend(number(body.start_pos().line())..=number(body.end_pos().line()));
        }
    }
    found
}

/// The lines before and behind each group of lines that went away with nothing in its place.
fn beside_lost(before: &str, now: &str, new: &BTreeSet<u32>) -> Vec<u32> {
    let lost = git::inserted_lines(now, before);
    let count = u32::try_from(before.lines().count()).unwrap_or(u32::MAX);
    let (mut old, mut at) = (1, 1);
    let mut found = Vec::new();
    while old <= count {
        if lost.contains(&old) {
            if !new.contains(&at) && !new.contains(&at.saturating_sub(1)) {
                found.extend([at.saturating_sub(1), at]);
            }
            old += 1;
        } else if new.contains(&at) {
            at += 1;
        } else {
            old += 1;
            at += 1;
        }
    }
    found
}

/// The changed code. A block that has lines in a function counts with those only.
fn changed_blocks(
    loaded: &Loaded,
    paths: &[&Change],
    before: &BTreeMap<String, Vec<u8>>,
) -> Vec<Block> {
    let mut found = Vec::new();
    for path in paths.iter().filter(|one| !one.deleted).map(|one| &one.path) {
        if is_help(path) || !is_code(&loaded.root, path) {
            continue;
        }
        let (Some(now), Some(code)) = (text_of(&loaded.root, path), code_of(&loaded.root, path))
        else {
            continue;
        };
        let old = before
            .get(path)
            .and_then(|old| std::str::from_utf8(old).ok());
        let old = old.unwrap_or_default();
        let new = git::inserted_lines(old, &now);
        let mut lines: Vec<u32> = new.iter().copied().collect();
        lines.extend(beside_lost(old, &now, &new));
        lines.retain(|line| code.lines.contains_key(line));
        let inner = inner_lines(&now);
        found.extend(
            blocks([(path.clone(), lines)])
                .into_iter()
                .map(|(file, block)| {
                    let inside: BTreeSet<u32> = block.intersection(&inner).copied().collect();
                    (file, if inside.is_empty() { block } else { inside })
                }),
        );
    }
    found
}

/// What a file of the project's code calls itself or names: its words, and its own name.
fn words(path: &str, text: &str) -> BTreeSet<String> {
    let is_sign = |sign: char| !sign.is_alphanumeric() && sign != '_';
    let own = path.strip_suffix(".py").unwrap_or(path).split('/');
    let all = text.split(is_sign).chain(own);
    all.map(str::to_owned).collect()
}

/// The words that the changed code had at the base and has no more.
fn lost_words(loaded: &Loaded, before: &BTreeMap<String, Vec<u8>>) -> BTreeSet<String> {
    let mut lost = BTreeSet::new();
    for (path, old) in before.iter().filter(|(path, _)| !is_help(path)) {
        let Ok(old) = std::str::from_utf8(old) else {
            continue;
        };
        let now = text_of(&loaded.root, path).map(|now| words(path, &now));
        let now = now.unwrap_or_default();
        lost.extend(words(path, old).difference(&now).cloned());
    }
    lost
}

/// Whether a test failed only because it names what the change took away.
fn names_lost(said: &str, lost: &BTreeSet<String>) -> bool {
    // The code gives nothing now, so the name after it says nothing about what is gone.
    if said.contains("'NoneType' object has no attribute") {
        return false;
    }
    GONE.iter().any(|start| {
        let name = said
            .split_once(start)
            .and_then(|(_, rest)| rest.split('\'').next());
        name.is_some_and(|name| name.split('.').any(|part| lost.contains(part)))
    })
}

#[derive(Default)]
pub(super) struct Removed {
    pub(super) findings: Vec<Location>,
    pub(super) fault: Option<String>,
    pub(super) note: Option<String>,
}

impl Removed {
    fn fault(why: &str) -> Removed {
        Removed {
            fault: Some(format!("the removed tests cannot be judged: {why}")),
            ..Removed::default()
        }
    }
}

fn finding(case: &Case, why: &str) -> Location {
    Location {
        file: case.file.clone(),
        line: Some(case.line),
        rule: Some(RULE.to_owned()),
        message: Some(format!("{}: {why}", case.title())),
    }
}

/// The removed tests of a project whose tests all pass. `stay` has the data of that run.
pub(super) fn judge(
    loaded: &Loaded,
    stay: &Tests<'_>,
    is_mine: &dyn Fn(&str) -> bool,
    lease: &Booking<'_>,
) -> Result<Removed, CheckError> {
    let folder = stay.folder;
    let is_from_root = !stay.first.is_empty();
    let wide = if is_from_root { "" } else { folder };
    let changes = loaded.changes.iter();
    let own: Vec<&Change> = changes
        .filter(|one| Path::new(&one.path).starts_with(wide) && is_own(&one.path))
        .collect();
    let is_test = |change: &&&Change| is_test_file(&change.path) && is_mine(&change.path);
    if !own.iter().any(|one| is_test(&one)) || own.iter().all(|one| is_help(&one.path)) {
        return Ok(Removed::default());
    }
    let before = texts_at_base(loaded, &own)?;
    let mut old = Vec::new();
    let mut now = Vec::new();
    for path in own.iter().filter(is_test).map(|one| &one.path) {
        if let Some(text) = before
            .get(path)
            .and_then(|old| std::str::from_utf8(old).ok())
        {
            old.extend(cases(path, text));
        }
        if let Some(text) = text_of(&loaded.root, path) {
            now.extend(cases(path, &text));
        }
    }
    let tested = Tested::of(old, now);
    if tested.removed.is_empty() {
        return Ok(Removed::default());
    }
    let helps = before.iter().filter(|(path, _)| is_help(path));
    let changed = place(loaded, wide, helps)?;
    let start = |name: &str, root: &Path, cases: &[Case]| {
        let inside = root.join(folder);
        let mut first = Vec::new();
        if root != loaded.root {
            first.extend([inside.join("src"), inside]);
        }
        if is_from_root {
            first.push(root.to_owned());
        }
        let bench = Bench {
            root,
            folder,
            dir: stay.dir.join(name),
            first,
            lease,
        };
        match python(&loaded.root, folder) {
            Ok(python) => bench.run(python, cases),
            Err(why) => Ok(Err(why)),
        }
    };
    let head = match start("removed", &changed.root, &tested.removed)? {
        Ok(said) => said,
        Err(why) => return Ok(Removed::fault(&why)),
    };
    let lost = lost_words(loaded, &before);
    let is_broken = |case: &Case| {
        let said = head.failed.get(&case.key());
        said.is_some_and(|said| !names_lost(said, &lost))
    };
    let mut failing = tested.removed.clone();
    failing.retain(is_broken);
    if failing.is_empty() {
        return Ok(Removed::default());
    }
    // A test that fails with the code of the base too says nothing about the change.
    let old = place(loaded, wide, before.iter())?;
    match start("removed-base", &old.root, &failing)? {
        Ok(base) => failing.retain(|case| !base.failed.contains_key(&case.key())),
        Err(why) => return Ok(Removed::fault(&why)),
    }
    if failing.is_empty() {
        return Ok(Removed::default());
    }
    let has_end = |case: &&Case| {
        let said = head.failed.get(&case.key());
        !said.is_some_and(|said| said.contains(STOPPED))
    };
    let endless = failing.iter().filter(|case| !has_end(case));
    let endless: Vec<Location> = endless.map(|case| finding(case, ENDLESS)).collect();
    if !endless.is_empty() {
        return Ok(Removed {
            findings: endless,
            ..Removed::default()
        });
    }
    let ran = if failing.len() == tested.removed.len() {
        head.lines
    } else {
        match start("removed-failing", &changed.root, &failing)? {
            Ok(said) => said.lines,
            Err(why) => return Ok(Removed::fault(&why)),
        }
    };
    let new = if tested.written.is_empty() {
        Lines::new()
    } else {
        match start("written", &loaded.root, &tested.written)? {
            Ok(said) => said.lines,
            Err(why) => return Ok(Removed::fault(&why)),
        }
    };
    let stays = match ran_lines(stay, lease)? {
        Ok(lines) => lines,
        Err(why) => return Ok(Removed::fault(&why)),
    };
    let blocks = changed_blocks(loaded, &own, &before);
    Ok(match judge_broken(&blocks, &ran, &stays, &new) {
        Broken::Found(why) => Removed {
            findings: failing.iter().map(|case| finding(case, &why)).collect(),
            ..Removed::default()
        },
        Broken::Told => {
            let place = |case: &Case| format!("{}:{} {}", case.file, case.line, case.title());
            let names: Vec<String> = failing.iter().map(place).collect();
            Removed {
                note: Some(format!("{TOLD}: {}", names.join(", "))),
                ..Removed::default()
            }
        }
        Broken::Meant => Removed::default(),
    })
}
