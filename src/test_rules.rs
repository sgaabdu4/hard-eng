//! The job `test-rules`: the floor of line cover of a changed package, the risk score of the changed
//! functions, the test files that are too slow and the removed test cases that are still needed.

use crate::booking;
use crate::browser_helpers;
use crate::covered::{self, Changed, project_path};
use crate::floor_rounds::Short;
use crate::foreign;
use crate::git;
use crate::graph;
use crate::jobs;
use crate::own_format::Split;
use crate::removed_tests;
use crate::report::{self, Format, JsonType, Location, Outcome};
use crate::risk::{self, Cover};
use crate::store::{Lookup, Store};
use crate::supply;
use crate::test_calls;
use crate::tools::{self, sha256_hex};
use crate::verify;
use crate::verify::Start;
use crate::work::{self, CheckError, Job, Loaded, identity, io};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use tree_sitter::{Node, Tree};

const EVIDENCE: &str = "test-rules.evidence.json";
const TOOL: &str = "fallow";
/// The least part of the lines of a package that its tests run, in percent.
const FLOOR: usize = 70;
const SLOW_SECONDS: u64 = 60;
const NANOS: u64 = 1_000_000_000;
const NAMED_FILES: usize = 3;

const FUNCTIONS: [&str; 7] = [
    "function_declaration",
    "generator_function_declaration",
    "function_expression",
    "generator_function",
    "arrow_function",
    "method_definition",
    "class_static_block",
];
const TYPES_ONLY: [&str; 4] = [
    "interface_declaration",
    "type_alias_declaration",
    "ambient_declaration",
    "function_signature",
];

pub(crate) struct Inputs<'a> {
    pub(crate) loaded: &'a Loaded,
    pub(crate) dir: &'a Path,
    pub(crate) tests: &'a BTreeSet<String>,
    /// Not all tests of the packages ran, so they say nothing of the floor of line cover.
    pub(crate) is_part: bool,
    pub(crate) starts: &'a [Start],
    pub(crate) test_key: Option<&'a str>,
    pub(crate) store: Option<&'a Store>,
    /// The test reports come from the store.
    pub(crate) is_stored: bool,
    /// The changed lines, when the job for them already read them.
    pub(crate) changed: Option<&'a [Changed]>,
    pub(crate) bun: &'a work::Tool,
}

pub(crate) enum Answer {
    Done {
        job: Job,
        /// No tool started.
        hit: bool,
        note: Option<String>,
    },
    Owed {
        said: String,
        command: String,
    },
}

/// The inputs that the record names. A stage run can work them out from the coverage reports alone.
pub(crate) fn key(
    loaded: &Loaded,
    test_key: &str,
    reports: &[(String, PathBuf)],
) -> Result<String, CheckError> {
    let failed = |error: tools::ToolsError| CheckError(error.to_string());
    let lock = tools::embedded_lock().map_err(failed)?;
    let platform =
        tools::platform().ok_or_else(|| CheckError("this platform has no pinned tools".into()))?;
    let pin = tools::pin(&lock, TOOL, platform).map_err(failed)?;
    let mut parts = vec![
        "hard-eng test-rules 4".to_owned(),
        test_key.to_owned(),
        loaded.base.clone(),
        loaded.diff_identity.clone(),
        env!("PROGRAM_BUILD").to_owned(),
        pin.version,
        pin.content_sha256,
    ];
    for (folder, report) in reports {
        parts.push(folder.clone());
        parts.push(digest(report)?);
    }
    Ok(sha256_hex(format!("{parts:?}").as_bytes()))
}

fn digest(report: &Path) -> Result<String, CheckError> {
    match fs::read(report) {
        Ok(bytes) => Ok(sha256_hex(&bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok("absent".to_owned()),
        Err(error) => Err(io(error)),
    }
}

pub(crate) fn run(inputs: &Inputs<'_>) -> Result<Answer, CheckError> {
    let Inputs {
        loaded,
        dir,
        starts,
        ..
    } = *inputs;
    let reports = reports_of(starts);
    let record_key = inputs
        .test_key
        .map(|test| key(loaded, test, &reports))
        .transpose()?;
    let evidence = dir.join(EVIDENCE);
    let inputs_of = |files: &[String]| {
        record_key
            .clone()
            .unwrap_or_else(|| identity(&loaded.root, jobs::TEST_RULES, &[], files))
    };
    // The times of the test cases are no part of the key, so they are judged again. That needs no tool.
    if inputs.is_stored
        && let (Some(store), Some(name)) = (inputs.store, &record_key)
        && let Lookup::Report(bytes) = store.lookup(name)
        && slow_files(starts).is_ok_and(|slow| slow.is_empty())
    {
        fs::write(&evidence, bytes).map_err(io)?;
        let outcome = read_evidence(&evidence);
        if outcome == Outcome::Pass {
            let job = Job {
                name: jobs::TEST_RULES,
                outcome,
                skipped: false,
                evidence,
                inputs: inputs_of(&[]),
            };
            let note = said(&job.evidence);
            return Ok(Answer::Done {
                job,
                hit: true,
                note,
            });
        }
    }
    let (outcome, files) = match judge(inputs, &reports)? {
        Judgement::Owed { said, command } => return Ok(Answer::Owed { said, command }),
        Judgement::NotProven(why) => {
            fs::write(&evidence, format!("{why}\n")).map_err(io)?;
            (Outcome::Invalid(why), Vec::new())
        }
        Judgement::Judged {
            packages,
            findings,
            files,
            told,
        } => {
            let findings: Vec<Value> = findings
                .into_iter()
                .map(|place| {
                    json!({
                        "file": place.file,
                        "line": place.line.unwrap_or(1),
                        "rule": place.rule,
                        "message": place.message.unwrap_or_default(),
                    })
                })
                .collect();
            let body = json!({ "judged_packages": packages, "findings": findings, LEFT: told.left, BROKEN: told.broken, UNLOADED: told.unloaded, UNREAD: told.unread });
            fs::write(&evidence, body.to_string()).map_err(io)?;
            (read_evidence(&evidence), files)
        }
    };
    let job = Job {
        name: jobs::TEST_RULES,
        outcome,
        skipped: false,
        evidence,
        inputs: inputs_of(&files),
    };
    let note = said(&job.evidence);
    Ok(Answer::Done {
        job,
        hit: false,
        note,
    })
}

/// What the tests run as it stands, when one of them fails. No finding, because its repair can run more.
pub(crate) fn as_it_stands(inputs: &Inputs<'_>) -> Result<Option<String>, CheckError> {
    let loaded = inputs.loaded;
    // A test file with no case did not load, so nobody knows what it loads.
    let is_loaded = |found: removed_tests::Reported| found.values().all(|cases| !cases.is_empty());
    if inputs.is_part || !reported(inputs).is_ok_and(is_loaded) {
        return Ok(None);
    }
    let production = production_files(loaded, &changed_packages(loaded, inputs.tests))?;
    let wanted = production.values().flatten().cloned().collect();
    let Ok(cover) = covered::listed_lines(&loaded.root, &reports_of(inputs.starts), &wanted) else {
        return Ok(None);
    };
    let below = floors(loaded, &production, &cover)?;
    let below: Vec<String> = below
        .into_iter()
        .map(|place| format!("{}: {}", place.file, place.message.unwrap_or_default()))
        .collect();
    let job = jobs::TEST_RULES;
    Ok((!below.is_empty()).then(|| {
        format!(
            "{job}: cover-floor would fail as it stands, and it is judged once the tests pass. {}",
            below.join("; ")
        )
    }))
}

pub(crate) fn reports_of(starts: &[Start]) -> Vec<(String, PathBuf)> {
    // A later start that loaded no code leaves no report, and its number is known by its report alone.
    let kept = starts
        .iter()
        .filter(|start| !start.is_later || start.lcov.exists());
    kept.map(|start| (start.folder.clone(), start.lcov.clone()))
        .collect()
}

/// The changed packages of which these starts do not show that the tests run enough lines.
pub(crate) fn short_of_floor(
    loaded: &Loaded,
    tests: &BTreeSet<String>,
    starts: &[Start],
) -> Result<Vec<Short>, CheckError> {
    let production = production_files(loaded, &changed_packages(loaded, tests))?;
    let wanted = production.values().flatten().cloned().collect();
    let cover = covered::listed_lines(&loaded.root, &reports_of(starts), &wanted);
    let cover = cover.unwrap_or_default();
    let mut found = Vec::new();
    for files in production.values() {
        let of = |files: &[String]| open_lines(loaded, files, &cover);
        let short = match of(files) {
            Some(_) => of(&browser_helpers::without_test_scripts(loaded, files)),
            None => None,
        };
        found.extend(short);
    }
    Ok(found)
}

fn open_lines(loaded: &Loaded, files: &[String], cover: &Cover) -> Option<Short> {
    let (mut hit, mut total) = (0, 0);
    let mut open = BTreeMap::new();
    for file in files {
        let (ran, all) = match cover.get(file) {
            Some(lines) => (
                lines.values().filter(|hits| **hits > 0).count(),
                lines.len(),
            ),
            None => {
                let bytes = git::read_project_file(&loaded.root, file).unwrap_or_default();
                // The program that runs the tests can count more lines than hold a statement.
                let every = bytes.split(|byte| *byte == b'\n').count();
                let all = code_lines(file, &bytes).map_or(every, |lines| lines.len());
                (0, all.max(statement_lines(file, &bytes)))
            }
        };
        hit += ran;
        total += all;
        open.insert(file.clone(), all - ran);
    }
    let missing = (total * FLOOR).div_ceil(100).checked_sub(hit)?;
    (missing > 0).then_some(Short {
        missing,
        files: open,
    })
}

/// The packages whose tests run too few of their lines.
fn floors(
    loaded: &Loaded,
    production: &BTreeMap<&str, Vec<String>>,
    cover: &Cover,
) -> Result<Vec<Location>, CheckError> {
    let mut findings = Vec::new();
    for (package, files) in production {
        if below_floor(loaded, package, files, cover)?.is_some() {
            // Who uses each script of a test folder takes time to find, so it is asked only here.
            let files = browser_helpers::without_test_scripts(loaded, files);
            findings.extend(below_floor(loaded, package, &files, cover)?);
        }
    }
    Ok(findings)
}

const LEFT: &str = "faults_not_planted_for_removed_tests";
const BROKEN: &str = "removed_tests_that_fail_against_the_new_code";
const UNLOADED: &str = "removed_tests_that_do_not_load_against_the_new_code";
const UNREAD: &str = "changed_test_files_that_cannot_be_read";

/// What the job tells beside its findings.
fn said(evidence: &Path) -> Option<String> {
    let body: Value = serde_json::from_slice(&fs::read(evidence).ok()?).ok()?;
    let left = body.get(LEFT).and_then(Value::as_u64).unwrap_or(0);
    let left = (left > 0).then(|| {
        format!("the removed tests run much code, so {left} of its faults were not planted")
    });
    let lists = [
        (
            BROKEN,
            "these removed tests fail against the new code, and they ran no changed line of code",
        ),
        (
            UNLOADED,
            "these removed tests do not load against the new code, so they are not judged",
        ),
        (
            UNREAD,
            "the base text of these test files cannot be read, so no test that left them is judged",
        ),
    ];
    let named = |(key, words)| report::listed(&body, key, words);
    let lists = lists.into_iter().filter_map(named);
    let parts: Vec<String> = left.into_iter().chain(lists).collect();
    (!parts.is_empty()).then(|| format!("{}: {}", jobs::TEST_RULES, parts.join("; ")))
}

fn slow_files(starts: &[Start]) -> Result<Vec<Location>, String> {
    let mut slow = Vec::new();
    for start in starts {
        let text = fs::read_to_string(&start.junit)
            .map_err(|error| format!("a JUnit report cannot be read: {error}"))?;
        slow.extend(slow_tests(&start.folder, &text)?);
    }
    Ok(slow)
}

fn read_evidence(evidence: &Path) -> Outcome {
    let spec = Format::Json(&[("judged_packages", JsonType::Number)]);
    report::read(&spec, Some(0), evidence)
}

enum Judgement {
    Judged {
        packages: usize,
        findings: Vec<Location>,
        files: Vec<String>,
        told: removed_tests::Told,
    },
    NotProven(String),
    Owed {
        said: String,
        command: String,
    },
}

/// The changed lines of a file, or `None` when each line of it counts as changed.
type Touched = BTreeMap<String, Option<BTreeSet<u32>>>;

fn judge(inputs: &Inputs<'_>, reports: &[(String, PathBuf)]) -> Result<Judgement, CheckError> {
    let loaded = inputs.loaded;
    let packages = changed_packages(loaded, inputs.tests);
    let production = production_files(loaded, &packages)?;
    let read;
    let changed = match inputs.changed {
        Some(changed) => changed,
        None => {
            read = covered::changed_source(loaded)?;
            &read
        }
    };
    let touched = touched_files(loaded, changed)?;
    let mut wanted: BTreeSet<String> = production.values().flatten().cloned().collect();
    wanted.extend(touched.keys().cloned());
    let mut cover: Cover = match covered::listed_lines(&loaded.root, reports, &wanted) {
        Ok(cover) => cover,
        Err(why) => return Ok(Judgement::NotProven(why)),
    };
    let mut findings = match inputs.is_part {
        true => Vec::new(),
        false => floors(loaded, &production, &cover)?,
    };
    let judged = with_changed_functions(loaded, &touched);
    if !judged.is_empty() {
        let program = match supply::installed(TOOL) {
            Ok(program) => program,
            Err(said) => {
                let command = format!("hard-eng tools install {TOOL}");
                return Ok(Judgement::Owed { said, command });
            }
        };
        // A judged file that no test loaded has no tested line.
        for file in &judged {
            cover.entry(file.clone()).or_default();
        }
        let units = loaded.pick.packages();
        let score = |touched: &Touched| {
            let keep = |file: &str, first: u32, last: u32| match touched.get(file) {
                Some(Some(lines)) => lines.range(first..=last).next().is_some(),
                Some(None) => true,
                None => false,
            };
            booking::run(&loaded.root, jobs::TEST_RULES, units.clone(), |lease| {
                risk::run(&program, &loaded.root, &judged, &cover, keep, |command| {
                    lease.output(command)
                })
            })
        };
        let mut scored = score(&touched)?;
        if let Outcome::Findings { locations, .. } = &scored {
            let named = locations.iter().map(|place| place.file.as_str()).collect();
            if let Some(changed) = covered::without_format(loaded, inputs.bun, &named)? {
                scored = score(&touched_files(loaded, &changed)?)?;
            }
        }
        match scored {
            Outcome::Pass => {}
            Outcome::Findings { locations, .. } => findings.extend(locations),
            Outcome::Invalid(why) => return Ok(Judgement::NotProven(why)),
        }
    }
    match slow_files(inputs.starts) {
        Ok(slow) => findings.extend(slow),
        Err(why) => return Ok(Judgement::NotProven(why)),
    }
    let reported = match reported(inputs) {
        Ok(reported) => reported,
        Err(why) => return Ok(Judgement::NotProven(why)),
    };
    let told = removed_tests::judge_loaded(loaded, inputs.bun, Some(&reported))?;
    match &told.outcome {
        Outcome::Pass => {}
        Outcome::Findings { locations, .. } => findings.extend(locations.iter().cloned()),
        Outcome::Invalid(why) => return Ok(Judgement::NotProven(why.clone())),
    }
    Ok(Judgement::Judged {
        packages: packages.len(),
        findings,
        files: wanted.into_iter().collect(),
        told,
    })
}

/// The lines of the test cases that ran or were skipped, for each test file of the run.
fn reported(inputs: &Inputs<'_>) -> Result<removed_tests::Reported, String> {
    let none = |file: &String| (file.clone(), BTreeSet::new());
    let mut found: removed_tests::Reported = inputs.tests.iter().map(none).collect();
    for start in inputs.starts {
        let text = fs::read_to_string(&start.junit)
            .map_err(|error| format!("a JUnit report cannot be read: {error}"))?;
        for case in report::junit_ended(&text)? {
            let file = case
                .file
                .and_then(|file| project_path(&start.folder, &file));
            if let (Some(file), Some(line)) = (file, case.line) {
                found.entry(file).or_default().insert(line);
            }
        }
    }
    Ok(found)
}

/// The packages that own a changed, added or deleted file and have tests.
fn changed_packages<'a>(loaded: &'a Loaded, tests: &BTreeSet<String>) -> BTreeSet<&'a str> {
    let owner = |file: &str| graph::owner(loaded.head_packages.iter(), file);
    let tested: BTreeSet<&String> = tests.iter().filter_map(|test| owner(test)).collect();
    loaded
        .changes
        .iter()
        .filter_map(|change| owner(&change.path))
        .filter(|package| tested.contains(package))
        .map(String::as_str)
        .collect()
}

/// The files of the project that a person writes.
fn written(root: &Path, base: &str, mut files: Vec<String>) -> Result<Vec<String>, CheckError> {
    files.retain(|file| git::is_project_file(root, file));
    Ok(Split::of(root, base, &files)?.judged)
}

fn production_files<'a>(
    loaded: &Loaded,
    packages: &BTreeSet<&'a str>,
) -> Result<BTreeMap<&'a str, Vec<String>>, CheckError> {
    let settings = covered::unnamed_configs(
        &loaded.root,
        packages,
        &loaded.head_packages,
        loaded.listed.iter().map(String::as_str),
        &loaded.listed,
    );
    let mut found = BTreeMap::new();
    for package in packages {
        let one = BTreeSet::from([*package]);
        let files = loaded
            .listed
            .iter()
            .filter(|file| {
                verify::owns(&loaded.head_packages, package, file)
                    && !foreign::is_foreign(&loaded.root, file)
                    && !crate::languages::is_of_deno(&loaded.root, file)
                    && covered::counted(&one, file)
                    && !settings.contains(*file)
            })
            .cloned()
            .collect();
        found.insert(*package, written(&loaded.root, &loaded.base, files)?);
    }
    Ok(found)
}

/// The production files that the change touched.
fn touched_files(loaded: &Loaded, changed: &[Changed]) -> Result<Touched, CheckError> {
    let files = changed.iter().map(|item| item.file.clone()).collect();
    let files: BTreeSet<String> = written(&loaded.root, &loaded.base, files)?
        .into_iter()
        .collect();
    let written = changed.iter().filter(|item| files.contains(&item.file));
    Ok(written
        .map(|item| {
            let is_all = item.unknown || item.repair.is_some();
            let lines = (!is_all).then(|| {
                let bytes = git::read_project_file(&loaded.root, &item.file);
                let code = bytes.and_then(|bytes| code_lines(&item.file, &bytes));
                let holds_code = |line: &u32| code.as_ref().is_none_or(|code| code.contains(line));
                item.lines.iter().copied().filter(holds_code).collect()
            });
            (item.file.clone(), lines)
        })
        .collect())
}

/// The lines with something other than a comment. `None`: the file cannot be parsed.
fn code_lines(file: &str, source: &[u8]) -> Option<BTreeSet<u32>> {
    let tree = tree_of(file, source)?;
    let mut found = BTreeSet::new();
    let mut waiting = vec![tree.root_node()];
    while let Some(node) = waiting.pop() {
        if node.kind() == "comment" {
            continue;
        }
        if node.child_count() == 0 {
            let row = |row: usize| u32::try_from(row + 1).unwrap_or(u32::MAX);
            found.extend(row(node.start_position().row)..=row(node.end_position().row));
        }
        waiting.extend(node.children(&mut node.walk()));
    }
    Some(found)
}

fn below_floor(
    loaded: &Loaded,
    package: &str,
    files: &[String],
    cover: &Cover,
) -> Result<Option<Location>, CheckError> {
    let (mut hit, mut total) = (0, 0);
    let mut unloaded: Vec<(usize, &str)> = Vec::new();
    for file in files {
        if let Some(lines) = cover.get(file) {
            total += lines.len();
            hit += lines.values().filter(|hits| **hits > 0).count();
            continue;
        }
        let Some(bytes) = git::read_project_file(&loaded.root, file) else {
            return Err(CheckError(format!("{file} changed during the run")));
        };
        let count = statement_lines(file, &bytes);
        total += count;
        if count > 0 {
            let inside = file.strip_prefix(package).unwrap_or(file);
            unloaded.push((count, inside.trim_start_matches('/')));
        }
    }
    if hit * 100 >= total * FLOOR {
        return Ok(None);
    }
    let missing = (total * FLOOR).div_ceil(100) - hit;
    let word = if missing == 1 { "line" } else { "lines" };
    let mut message = format!(
        "the tests run {hit} of {total} production lines ({}%), and at least {FLOOR}% is needed: {missing} more {word}",
        hit * 100 / total
    );
    unloaded.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    if !unloaded.is_empty() {
        let named: Vec<&str> = unloaded.iter().take(NAMED_FILES).map(|one| one.1).collect();
        message.push_str(&format!(". No test loads: {}", named.join(", ")));
    }
    Ok(Some(Location {
        file: graph::join(package, "package.json"),
        line: Some(1),
        rule: Some("cover-floor".to_owned()),
        message: Some(message),
    }))
}

fn has_child(node: Node<'_>, kind: &str) -> bool {
    node.children(&mut node.walk())
        .any(|child| child.kind() == kind)
}

/// Whether an import or export brings no code: `type` stands before it or before each of its names.
fn is_type_only(node: Node<'_>) -> bool {
    if has_child(node, "type") {
        return true;
    }
    if let Some(declaration) = node.child_by_field_name("declaration") {
        return TYPES_ONLY.contains(&declaration.kind());
    }
    let mut waiting = vec![node];
    let (mut names, mut typed) = (0, 0);
    while let Some(node) = waiting.pop() {
        match node.kind() {
            "import_specifier" | "export_specifier" => {
                names += 1;
                typed += usize::from(has_child(node, "type"));
            }
            "namespace_import" | "namespace_export" | "identifier" | "*" => return false,
            "import_clause" | "named_imports" | "export_clause" | "import_statement"
            | "export_statement" => waiting.extend(node.children(&mut node.walk())),
            _ => {}
        }
    }
    let is_empty_export = node.kind() == "export_statement"
        && node.child_by_field_name("value").is_none()
        && has_child(node, "export_clause")
        && names == 0;
    is_empty_export || names > 0 && names == typed
}

fn tree_of(file: &str, source: &[u8]) -> Option<Tree> {
    let text = str::from_utf8(source).ok()?;
    test_calls::parsed(file, text).ok()
}

/// The number of lines on which a statement starts that is still there when the types are gone. A
/// file that cannot be parsed counts each line with text.
pub(crate) fn statement_lines(file: &str, source: &[u8]) -> usize {
    if [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|end| file.ends_with(end))
    {
        return 0;
    }
    let Some(tree) = tree_of(file, source) else {
        let lines = source.split(|byte| *byte == b'\n');
        return lines.filter(|line| !line.trim_ascii().is_empty()).count();
    };
    let (mut code, mut imports) = (BTreeSet::new(), BTreeSet::new());
    let mut waiting = vec![tree.root_node()];
    while let Some(node) = waiting.pop() {
        let kind = node.kind();
        let is_import = kind == "import_statement";
        if TYPES_ONLY.contains(&kind)
            || (is_import || kind == "export_statement") && is_type_only(node)
        {
            continue;
        }
        let row = node.start_position().row;
        if is_import && has_child(node, "import_clause") {
            // A file with nothing but types drops the imports that serve them.
            imports.insert(row);
        } else if (kind.ends_with("_statement") || kind.ends_with("_declaration"))
            && !matches!(kind, "statement_block" | "empty_statement")
            || kind == "import_alias"
        {
            code.insert(row);
        }
        waiting.extend(node.named_children(&mut node.walk()));
    }
    if code.is_empty() {
        return 0;
    }
    code.union(&imports).count()
}

fn holds_changed_function(file: &str, source: &[u8], lines: Option<&BTreeSet<u32>>) -> bool {
    let Some(tree) = tree_of(file, source) else {
        return true;
    };
    let mut waiting = vec![tree.root_node()];
    while let Some(node) = waiting.pop() {
        if FUNCTIONS.contains(&node.kind()) {
            let row = |row: usize| u32::try_from(row + 1).unwrap_or(u32::MAX);
            let span = row(node.start_position().row)..=row(node.end_position().row);
            if lines.is_none_or(|lines| lines.range(span).next().is_some()) {
                return true;
            }
        }
        waiting.extend(node.named_children(&mut node.walk()));
    }
    false
}

/// The touched files in which a changed line lies in a function.
fn with_changed_functions(loaded: &Loaded, touched: &Touched) -> BTreeSet<String> {
    let holds = |(file, lines): &(&String, &Option<BTreeSet<u32>>)| {
        git::read_project_file(&loaded.root, file)
            .is_some_and(|bytes| holds_changed_function(file, &bytes, lines.as_ref()))
    };
    touched
        .iter()
        .filter(holds)
        .map(|(file, _)| file.clone())
        .collect()
}

/// The nanoseconds of a time as a `JUnit` report writes it: seconds as a plain decimal number.
fn nanos(text: &str) -> Option<u64> {
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let is_digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if !is_digits(whole) || !is_digits(part) {
        return None;
    }
    let part: String = part.chars().chain(std::iter::repeat('0')).take(9).collect();
    let whole = whole.parse::<u64>().ok()?.checked_mul(NANOS)?;
    whole.checked_add(part.parse().ok()?)
}

/// The test files of one start whose cases, or whose whole run with its hooks, took more than the
/// limit. `folder` is the folder of the start.
pub fn slow_tests(folder: &str, report: &str) -> Result<Vec<Location>, String> {
    let time = |file: &str, text: Option<&str>| {
        text.and_then(nanos).ok_or_else(|| {
            let said =
                text.map_or_else(|| "no time".to_owned(), |text| format!("the time {text:?}"));
            format!("the JUnit report gives {file} {said}, and a time is a number of seconds")
        })
    };
    let times = report::junit_times(report)?;
    let mut cases: BTreeMap<&str, u64> = BTreeMap::new();
    for (file, text) in &times.cases {
        let sum = cases.entry(file).or_default();
        *sum = sum.saturating_add(time(file, text.as_deref())?);
    }
    for (file, text) in &times.suites {
        let whole = time(file, text.as_deref())?;
        let most = cases.entry(file).or_default();
        *most = whole.max(*most);
    }
    let mut slow = Vec::new();
    for (file, most) in cases {
        if most <= SLOW_SECONDS * NANOS {
            continue;
        }
        let file = project_path(folder, file)
            .ok_or_else(|| format!("the JUnit report names {file}, which is not in the project"))?;
        let tenths = most.div_ceil(NANOS / 10);
        slow.push(Location {
            file,
            line: Some(1),
            rule: Some("slow-test".to_owned()),
            message: Some(format!(
                "its tests take {}.{} s, and one test file may take {SLOW_SECONDS} s. Make its tests faster, or split the file",
                tenths / 10,
                tenths % 10
            )),
        });
    }
    Ok(slow)
}

pub(crate) fn not_run(said: &str, command: &str) -> String {
    format!(
        "{}: not run, {said}. Next step: run {command}",
        jobs::TEST_RULES
    )
}
