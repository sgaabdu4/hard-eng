//! A Python test that is gone from the change and that fails against the new code. It can go when a new test runs the changed lines, or when what it calls is gone too.

use super::{Python, Tests, is_own, lines_of, python, read};
use crate::booking::Booking;
use crate::git::{self, Change};
use crate::languages::python_code::{code_of, is_code, is_test_file};
use crate::languages::text_of;
use crate::removed_tests::{Block, Broken, ENDLESS, Lines, RULE, blocks, judge_broken};
use crate::report::{self, LcovError, Location};
use crate::work::{CheckError, Loaded, TempFolder, io};
use ast_grep_core::{AstGrep, Node};
use ast_grep_language::SupportLang;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::thread;

const ONLY: &str = "HARD_ENG_PYTEST_ONLY";
const TOLD: &str =
    "these removed tests fail against the new code, and they ran no changed line of code";
const WENT: &str = "these removed tests fail against the new code, because the change took away the lines with the text that they ask for";
/// The most tests that run alone.
const ALONE: usize = 20;
/// The word of `stop` in the plug-in.
const STOPPED: &str = "does not end";
const UNSTARTED: &str = "these removed tests are not judged, because they do not start in a copy of the project with only the files that Git has";
/// What Python and Django say before the name of something that is not there, and the end of the name.
const GONE: [(&str, char); 8] = [
    ("cannot import name '", '\''),
    ("No module named '", '\''),
    ("has no attribute '", '\''),
    ("unexpected keyword argument '", '\''),
    ("unexpected keyword arguments: '", '\''),
    ("Cannot resolve keyword '", '\''),
    ("no such column: ", ' '),
    ("name '", '\''),
];
/// What Python says behind the name of a function that takes other values now.
const TAKES: [&str; 2] = ["() takes ", "() missing "];
/// A module that says nothing about what a test is for.
const FOR_TESTS: [&str; 6] = [
    "__future__",
    "conftest",
    "django",
    "pytest",
    "typing",
    "unittest",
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
    /// The modules that its file imports.
    uses: BTreeSet<String>,
}

impl Case {
    fn key(&self) -> (String, u32) {
        (self.file.clone(), self.line)
    }

    fn title(&self) -> &str {
        self.name.rsplit("::").next().unwrap_or(&self.name)
    }
}

/// The code with no comment and with one space for each other one.
fn plain(node: &Node<'_, impl ast_grep_core::Doc>) -> String {
    let words = node
        .dfs()
        .filter(|one| one.is_leaf() && one.kind() != "comment");
    words
        .map(|one| one.text().into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

fn number(line: usize) -> u32 {
    u32::try_from(line + 1).unwrap_or(u32::MAX)
}

/// The tests of a file, without functions in other functions.
fn cases(file: &str, text: &str) -> Vec<Case> {
    let tree = AstGrep::new(text, SupportLang::Python);
    let imports = text.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        let is_import = ["from", "import"].contains(&words.next()?);
        let module = words.next()?.trim_end_matches(',');
        let first = module.split('.').next()?;
        (is_import && !FOR_TESTS.contains(&first)).then(|| module.to_owned())
    });
    let uses: BTreeSet<String> = imports.collect();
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
        let body = node.field("body").map(|body| plain(&body));
        found.push(Case {
            file: file.to_owned(),
            name: names.join("::"),
            line: number(first.start_pos().line()),
            text: body.unwrap_or_default(),
            rows: rows.collect(),
            uses: uses.clone(),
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
        // Many files have a `test_create`. One of the same name is the old one only when it is about the same code.
        let is_moved = |now: &Case, one: &Case| {
            now.text == one.text
                || now.title() == one.title()
                    && (now.file == one.file || !now.uses.is_disjoint(&one.uses))
        };
        let stays = |one: &Case| {
            let mut now = now.iter().filter(|now| !lost_rows(one, now));
            now.any(|now| same(now, one) || is_new(now) && is_moved(now, one))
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

/// Puts a file of the project as it is, with its right to start and as a link when it is one.
fn put_as_is(from: &Path, place: &Path, path: &str) -> Result<(), CheckError> {
    if let Some(bytes) = git::read_project_file(from, path) {
        put(place, path, &bytes)?;
        let rights = fs::metadata(from.join(path)).map_err(io)?.permissions();
        return fs::set_permissions(place.join(path), rights).map_err(io);
    }
    let Ok(target) = fs::read_link(from.join(path)) else {
        return Ok(());
    };
    if target.is_absolute() {
        return Ok(());
    }
    let link = place.join(path);
    if let Some(above) = link.parent() {
        fs::create_dir_all(above).map_err(io)?;
    }
    std::os::unix::fs::symlink(target, link).map_err(io)
}

/// The project as it is now without some files, and with some files of the base over it.
fn place<'a>(
    loaded: &Loaded,
    folder: &str,
    without: &BTreeSet<&String>,
    over: impl Iterator<Item = (&'a String, &'a Vec<u8>)>,
) -> Result<Copy, CheckError> {
    let temp = TempFolder::create("hard-eng-removed")?;
    let root = fs::canonicalize(temp.path()).map_err(io)?;
    fs::create_dir_all(root.join(folder)).map_err(io)?;
    let listed = loaded.listed.iter();
    let is_wanted = |path: &&String| Path::new(path).starts_with(folder) && !without.contains(path);
    for path in listed.filter(is_wanted) {
        put_as_is(&loaded.root, &root, path)?;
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
fn beside_lost(before: &str, now: &str, new: &BTreeSet<u32>) -> Vec<(u32, u32)> {
    let lost = git::inserted_lines(now, before);
    let count = u32::try_from(before.lines().count()).unwrap_or(u32::MAX);
    let (mut old, mut at) = (1, 1);
    let mut found = Vec::new();
    while old <= count {
        if lost.contains(&old) {
            if !new.contains(&at) && !new.contains(&at.saturating_sub(1)) {
                found.extend([(at.saturating_sub(1), old), (at, old)]);
            }
            old += 1;
        } else if new.contains(&at) {
            at += 1;
        } else {
            old += 1;
            at += 1;
        }
    }
    // Between functions it is the next one that stands there, and Python runs its first line for each test.
    let inner = inner_lines(now);
    found.retain(|(line, _)| inner.contains(line));
    found
}

/// The texts between quotes in some code, each with its line.
fn quoted(text: &str) -> Vec<(u32, String)> {
    let tree = AstGrep::new(text, SupportLang::Python);
    let root = tree.root();
    let texts = root.dfs().filter(|node| node.kind() == "string_content");
    texts
        .map(|node| {
            (
                number(node.start_pos().line()),
                node.text().trim().to_owned(),
            )
        })
        .filter(|(_, text)| !text.is_empty())
        .collect()
}

/// Changed code that a test has to run.
struct Changed {
    block: Block,
    /// Where lines only went away: the texts in them that the file has no more.
    went: BTreeSet<String>,
}

/// The changed code. A block that has lines in a function counts with those only.
fn changed_blocks(
    loaded: &Loaded,
    paths: &[&Change],
    before: &BTreeMap<String, Vec<u8>>,
) -> Vec<Changed> {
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
        let lost = beside_lost(old, &now, &new);
        lines.extend(lost.iter().map(|(line, _)| line));
        lines.retain(|line| code.lines.contains_key(line));
        let inner = inner_lines(&now);
        let still: BTreeSet<String> = quoted(&now).into_iter().map(|(_, text)| text).collect();
        let mut texts = quoted(old);
        texts.retain(|(_, text)| !still.contains(text));
        for (file, block) in blocks([(path.clone(), lines)]) {
            let went = if block.is_disjoint(&new) {
                let old: BTreeSet<u32> = lost
                    .iter()
                    .filter(|(line, _)| block.contains(line))
                    .map(|(_, old)| *old)
                    .collect();
                let texts = texts.iter().filter(|(line, _)| old.contains(line));
                texts.map(|(_, text)| text.clone()).collect()
            } else {
                BTreeSet::new()
            };
            let inside: BTreeSet<u32> = block.intersection(&inner).copied().collect();
            let block = if inside.is_empty() { block } else { inside };
            found.push(Changed {
                block: (file, block),
                went,
            });
        }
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

/// Each function and class of a file, with its classes in its name, and what it takes.
fn definitions(text: &str) -> BTreeMap<String, String> {
    let is_one = |kind: &str| ["class_definition", "function_definition"].contains(&kind);
    let tree = AstGrep::new(text, SupportLang::Python);
    let mut found = BTreeMap::new();
    for node in tree.root().dfs().filter(|node| is_one(&node.kind())) {
        let above = node.ancestors().filter(|one| is_one(&one.kind()));
        let mut names: Vec<String> = std::iter::once(node.clone())
            .chain(above)
            .filter_map(|one| Some(one.field("name")?.text().into_owned()))
            .collect();
        names.reverse();
        let takes = node.field("parameters").map(|takes| plain(&takes));
        found.insert(names.join("."), takes.unwrap_or_default());
    }
    found
}

/// What the change took away.
#[derive(Default)]
struct Lost {
    /// The words that the changed code had at the base and has no more, and the names of its functions that are gone.
    words: BTreeSet<String>,
    /// The functions that take other values now.
    changed: BTreeSet<String>,
    /// All words of the test files and their helpers at the base. A name that none of them says is missed by the code itself.
    said: BTreeSet<String>,
}

fn lost(loaded: &Loaded, before: &BTreeMap<String, Vec<u8>>) -> Lost {
    let mut lost = Lost::default();
    let help = before.iter().filter(|(path, _)| is_help(path));
    let help = help.filter_map(|(path, text)| Some((path, std::str::from_utf8(text).ok()?)));
    lost.said
        .extend(help.flat_map(|(path, text)| words(path, text)));
    let still = loaded.listed.iter().filter(|path| is_help(path));
    let still = still.filter_map(|path| Some((path, text_of(&loaded.root, path)?)));
    lost.said
        .extend(still.flat_map(|(path, text)| words(path, &text)));
    for (path, old) in before.iter().filter(|(path, _)| !is_help(path)) {
        let Ok(old) = std::str::from_utf8(old) else {
            continue;
        };
        let now = text_of(&loaded.root, path);
        let has = now.as_deref().map(|now| words(path, now));
        let has = has.unwrap_or_default();
        lost.words
            .extend(words(path, old).difference(&has).cloned());
        let has = now.as_deref().map(definitions).unwrap_or_default();
        for (name, takes) in definitions(old) {
            let last = name.rsplit('.').next().unwrap_or(&name).to_owned();
            match has.get(&name) {
                None => lost.words.insert(last),
                Some(now) if *now != takes => lost.changed.insert(last),
                Some(_) => false,
            };
        }
    }
    lost
}

/// The lines of an old test file that import a name which is gone, without that name. So only the tests that use it miss it.
fn without_gone_imports(text: &str, lost: &Lost) -> String {
    let tree = AstGrep::new(text, SupportLang::Python);
    let mut cuts = Vec::new();
    for node in tree.root().dfs() {
        if node.kind() != "import_from_statement" {
            continue;
        }
        let module = node
            .field("module_name")
            .map(|name| name.text().into_owned());
        let of_module = module.unwrap_or_default();
        let is_gone = |name: &str| {
            lost.words
                .contains(name.split_whitespace().next().unwrap_or(name))
        };
        let names: Vec<String> = node
            .field_children("name")
            .map(|name| name.text().into_owned())
            .collect();
        let kept: Vec<&String> = names.iter().filter(|name| !is_gone(name)).collect();
        if names.is_empty() || kept.len() == names.len() {
            continue;
        }
        let lines = node.text().matches('\n').count();
        let kept: Vec<&str> = kept.into_iter().map(String::as_str).collect();
        let new = if kept.is_empty() {
            "pass".to_owned()
        } else {
            format!("from {of_module} import {}", kept.join(", "))
        };
        cuts.push((node.range(), new + &"\n".repeat(lines)));
    }
    let mut found = String::new();
    let mut at = 0;
    for (range, new) in cuts {
        found.push_str(text.get(at..range.start).unwrap_or_default());
        found.push_str(&new);
        at = range.end;
    }
    found.push_str(text.get(at..).unwrap_or_default());
    found
}

/// Whether a test failed only because it names what the change took away.
fn names_lost(said: &str, lost: &Lost) -> bool {
    // The code gives nothing now, so the name after it says nothing about what is gone.
    if said.contains("'NoneType' object has no attribute") {
        return false;
    }
    let is_lost = |part: &str| lost.words.contains(part) && lost.said.contains(part);
    let names_one = GONE.iter().any(|(start, end)| {
        let name = said.split_once(start);
        let name = name.and_then(|(_, rest)| rest.split(*end).next());
        name.is_some_and(|name| name.split('.').any(is_lost))
    });
    let takes_other = TAKES.iter().any(|end| {
        let name = said.split_once(end);
        let name = name.and_then(|(name, _)| name.rsplit([' ', '.']).next());
        name.is_some_and(|name| lost.changed.contains(name))
    });
    names_one || takes_other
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

    fn join(&mut self, other: Removed) {
        self.findings.extend(other.findings);
        let notes = [self.note.take(), other.note];
        let notes: Vec<String> = notes.into_iter().flatten().collect();
        self.note = Some(notes.join("\n")).filter(|note| !note.is_empty());
    }
}

fn place_of(case: &Case) -> String {
    format!("{}:{} {}", case.file, case.line, case.title())
}

/// A copy has no file that Git ignores and none above the project, so a project can start here and not there.
fn unstarted(cases: &[Case], why: &str) -> Removed {
    let names: Vec<String> = cases.iter().map(place_of).collect();
    Removed {
        note: Some(format!("{UNSTARTED}: {}. {why}", names.join(", "))),
        ..Removed::default()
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
    let lost = lost(loaded, &before);
    let mut helps: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (path, bytes) in before.iter().filter(|(path, _)| is_help(path)) {
        let bytes = match std::str::from_utf8(bytes) {
            Ok(text) => without_gone_imports(text, &lost).into_bytes(),
            Err(_) => bytes.clone(),
        };
        helps.insert(path.clone(), bytes);
    }
    let none = BTreeSet::new();
    let mut changed = place(loaded, wide, &none, helps.iter())?;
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
    let mut head = start("removed", &changed.root, &tested.removed)?;
    if head.is_err() {
        // The old helpers can name what is gone. Those of now can fit the old tests.
        let tests = helps.iter().filter(|(path, _)| is_test_file(path));
        changed = place(loaded, wide, &none, tests)?;
        head = start("removed", &changed.root, &tested.removed)?;
    }
    let mut head = match head {
        Ok(said) => said,
        Err(why) => return Ok(unstarted(&tested.removed, &why)),
    };
    let is_broken = |said: &Said, case: &Case| {
        let said = said.failed.get(&case.key());
        said.is_some_and(|said| !names_lost(said, &lost))
    };
    let mut failing = tested.removed.clone();
    failing.retain(|case| is_broken(&head, case));
    if failing.is_empty() {
        return Ok(Removed::default());
    }
    // A test that fails with the code of the base too says nothing about the change.
    let new = loaded.changes.iter().map(|change| &change.path);
    let new: BTreeSet<&String> = new
        .filter(|path| !loaded.base_files.contains(path))
        .collect();
    let old = place(loaded, wide, &new, before.iter())?;
    match start("removed-base", &old.root, &failing)? {
        Ok(base) => failing.retain(|case| !base.failed.contains_key(&case.key())),
        Err(why) => return Ok(unstarted(&failing, &why)),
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
    // A test that fails now and then fails by chance, so it has to fail twice.
    head = match start("removed-failing", &changed.root, &failing)? {
        Ok(said) => said,
        Err(why) => return Ok(unstarted(&failing, &why)),
    };
    failing.retain(|case| is_broken(&head, case));
    if failing.is_empty() {
        return Ok(Removed::default());
    }
    let ran = head.lines;
    let new = if tested.written.is_empty() {
        Lines::new()
    } else {
        match start("written", &loaded.root, &tested.written)? {
            Ok(said) => said.lines,
            Err(why) => return Ok(Removed::fault(&why)),
        }
    };
    let mut stays = match ran_lines(stay, lease)? {
        Ok(lines) => lines,
        Err(why) => return Ok(Removed::fault(&why)),
    };
    // A line outside a function runs with each import, and in the copy it can be another one, such as after `except ImportError`.
    for (file, lines) in &ran {
        let inner = inner_lines(&text_of(&loaded.root, file).unwrap_or_default());
        let outer = lines.difference(&inner).copied();
        if let Some(by) = stays.get_mut(file) {
            by.extend(outer);
        }
    }
    let blocks = changed_blocks(loaded, &own, &before);
    let asks = |case: &Case, one: &Changed| {
        let texts = quoted(&case.text);
        texts.iter().any(|(_, text)| one.went.contains(text))
    };
    let tell = |cases: &[Case], ran: &Lines| {
        let is_gone = |case: &&Case| blocks.iter().any(|one| asks(case, one));
        let (gone, failing): (Vec<&Case>, Vec<&Case>) = cases.iter().partition(is_gone);
        let mut told = Removed::default();
        for (cases, is_gone) in [(failing, false), (gone, true)] {
            if cases.is_empty() {
                continue;
            }
            let counts = |one: &&Changed| !is_gone || !cases.iter().any(|case| asks(case, one));
            let wanted: Vec<Block> = blocks
                .iter()
                .filter(counts)
                .map(|one| one.block.clone())
                .collect();
            let names = || {
                cases
                    .iter()
                    .map(|case| place_of(case))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            match judge_broken(&wanted, ran, &stays, &new) {
                Broken::Found(why) => told
                    .findings
                    .extend(cases.iter().map(|case| finding(case, &why))),
                Broken::Told => {
                    let why = if is_gone { WENT } else { TOLD };
                    told.join(Removed {
                        note: Some(format!("{why}: {}", names())),
                        ..Removed::default()
                    });
                }
                Broken::Meant => {}
            }
        }
        told
    };
    let all = tell(&failing, &ran);
    if all.findings.is_empty() || failing.len() > ALONE {
        return Ok(all);
    }
    // The lines of all together do not say which test ran them, so each one that is held back runs alone.
    let mut told = Removed::default();
    for case in &failing {
        let case = std::slice::from_ref(case);
        let said = match start("removed-alone", &changed.root, case)? {
            Ok(said) => said,
            Err(_) => return Ok(all),
        };
        if case.iter().any(|case| is_broken(&said, case)) {
            told.join(tell(case, &said.lines));
        }
    }
    Ok(told)
}
