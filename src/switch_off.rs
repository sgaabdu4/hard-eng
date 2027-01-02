use crate::code::{self, Code, DEPTH, Index, TESTS, WRAPPERS, below, children, field};
use crate::git::{self, AddedLine, GitError};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use tree_sitter::{Node, Point, Tree};

const COMMENTS: [&str; 7] = [
    "eslint-disable",
    "oxlint-disable",
    "oxfmt-ignore",
    "prettier-ignore",
    "biome-ignore",
    "@ts-ignore",
    "@ts-expect-error",
];
const CALLS: [&str; 7] = [
    ".only(",
    ".only.each(",
    ".skip(",
    ".skip.each(",
    ".skipIf(",
    ".todoIf(",
    ".fixme(",
];
const WORDS: [&str; 5] = ["only", "skip", "skipIf", "todoIf", "fixme"];
/// The compiler reads this name in each letter case, unlike its other comments.
const ANY_CASE: &str = "@ts-nocheck";
/// On a test runner object these expect the test to fail.
const EXPECTED_FAILURES: [&str; 4] = [".fail(", ".fails(", ".fails.each(", ".fails.for("];
const TEST_OBJECTS: [&str; 2] = ["test", "it"];
/// `failing` turns a test only on a chain that starts at one of these or at another name of a test function.
const RUNNERS: [&str; 3] = ["test", "it", "describe"];
const CONDITIONAL_RUNS: [&str; 3] = ["test.if(", "it.if(", "describe.if("];
pub(crate) const RULES: &str = "analysis_options.yaml";
/// A word of a path, a module or a name that belongs to tests.
const OF_TESTS: [&str; 15] = [
    "test",
    "tests",
    "testing",
    "e2e",
    "spec",
    "fixture",
    "fixtures",
    "playwright",
    "vitest",
    "jest",
    "mocha",
    "jasmine",
    "ava",
    "cypress",
    "uvu",
];
/// A word of a call that can give a test.
const MAKES_TESTS: [&str; 5] = ["extend", "require", "describe", "suite", "runner"];
/// The type of a running test.
const RUNNING: [&str; 3] = ["TestContext", "TestInfo", "Mocha"];

/// The added lines that switch a check or a test off.
pub(crate) fn switch_offs<'l>(root: &Path, added: &[&'l AddedLine]) -> Vec<&'l AddedLine> {
    let mut found = Vec::new();
    let mut calls: BTreeMap<&str, Vec<&AddedLine>> = BTreeMap::new();
    let mut turned: BTreeMap<&str, Vec<&AddedLine>> = BTreeMap::new();
    let mut dart: BTreeMap<&str, Vec<&AddedLine>> = BTreeMap::new();
    let mut returns: BTreeMap<&str, Vec<&AddedLine>> = BTreeMap::new();
    for &line in added {
        let text = &line.text;
        if line.path.ends_with(".dart") {
            if !dart_places(text, is_in_lib(&line.path)).is_empty() {
                dart.entry(&line.path).or_default().push(line);
            }
        } else if is_of_swift(&line.path) {
            let is_target = line.path.ends_with(".xctestplan");
            found.extend(is_swift_switch_off(text, is_target).then_some(line));
        } else if COMMENTS.iter().any(|word| text.contains(word))
            || text.to_ascii_lowercase().contains(ANY_CASE)
            || is_conditional(text)
            || expects_failure(text)
        {
            found.push(line);
        } else {
            // Read in test files only: product code can have a member with this name.
            if text.contains("failing") && crate::verify::is_test_file(&line.path) {
                turned.entry(&line.path).or_default().push(line);
            }
            if CALLS.iter().any(|call| text.contains(call)) {
                calls.entry(&line.path).or_default().push(line);
            }
            if text.contains("return") && crate::verify::is_test_file(&line.path) {
                returns.entry(&line.path).or_default().push(line);
            }
        }
    }
    for (path, lines) in calls {
        found.extend(of_a_test(root, path, lines));
    }
    for (path, lines) in turned {
        found.extend(of_a_runner(root, path, lines));
    }
    for (path, lines) in returns {
        found.extend(quiet_returns(root, path, lines));
    }
    for (path, lines) in dart {
        found.extend(outside_text(root, path, lines));
    }
    found.sort_by_key(|line| (&line.path, line.line));
    found.dedup_by_key(|line| (&line.path, line.line));
    found
}

/// The rules that the settings of the Dart analyzer switch off, its own under `errors` and those of a plugin. None when the text is no YAML.
fn ignored_rules(text: &[u8]) -> Option<BTreeSet<String>> {
    let settings: yaml_serde::Value = yaml_serde::from_slice(text).ok()?;
    let errors = settings.get("analyzer").and_then(|one| one.get("errors"));
    let plugins = settings.get("plugins").and_then(|one| one.as_mapping());
    let plugins = plugins.into_iter().flatten();
    let plugins = plugins.filter_map(|(_, plugin)| plugin.get("diagnostics"));
    let is_off = |value: &yaml_serde::Value| {
        let is_word =
            |text: &str| text.eq_ignore_ascii_case("ignore") || text.eq_ignore_ascii_case("false");
        value.as_str().is_some_and(is_word) || value.as_bool() == Some(false)
    };
    let sections = errors.into_iter().chain(plugins);
    Some(
        sections
            .filter_map(yaml_serde::Value::as_mapping)
            .flatten()
            .filter(|(_, value)| is_off(value))
            .filter_map(|(rule, _)| rule.as_str().map(str::to_owned))
            .collect(),
    )
}

/// The added lines that switch off a rule which the base does not switch off.
pub(crate) fn newly_ignored<'l>(
    root: &Path,
    base: &str,
    file: &str,
    added: &[&'l AddedLine],
) -> Result<Vec<&'l AddedLine>, GitError> {
    let lines: Vec<&AddedLine> = added
        .iter()
        .copied()
        .filter(|line| line.path == file)
        .collect();
    let old = git::file_at(root, base, file)?;
    let before = old.and_then(|text| ignored_rules(&text));
    let now = git::read_project_file(root, file).and_then(|text| ignored_rules(&text));
    let (before, now) = (before.unwrap_or_default(), now.unwrap_or_default());
    let place = |rule: &String| {
        let names = |line: &&&AddedLine| line.text.contains(rule.as_str());
        lines.iter().find(names).or(lines.first()).copied()
    };
    let mut found: Vec<&AddedLine> = now.difference(&before).filter_map(place).collect();
    found.sort_by_key(|line| line.line);
    Ok(found)
}

/// The places on a line of a comment that a Dart tool obeys, or of a form that leaves other tests out.
fn dart_places(text: &str, is_in_lib: bool) -> Vec<usize> {
    let is_comment = |at: usize| {
        let before = text.get(..at).unwrap_or_default();
        let is_text = before.ends_with(':') || is_in_dart_text(before);
        let comment = text.get(at..).filter(|_| !is_text).unwrap_or_default();
        let words = comment.trim_start_matches('/').trim_start();
        [
            "ignore:",
            "ignore_for_file:",
            "dart format off",
            "coverage:ignore",
        ]
        .iter()
        .any(|form| words.starts_with(form))
    };
    // Product code can have a parameter with this name.
    let is_call = !is_in_lib
        || ["test(", "Widgets(", "group("]
            .iter()
            .any(|form| text.contains(form));
    let all = |form| text.match_indices(form).map(|(at, _)| at);
    all("//")
        .filter(|at| is_comment(*at))
        .chain(all("@Skip("))
        .chain(all("solo: true").filter(|_| is_call))
        .collect()
}

/// The lines with a place that is no text of a string. A file that the grammar does not read in full
/// keeps the answer of the line alone.
fn outside_text<'l>(root: &Path, path: &str, lines: Vec<&'l AddedLine>) -> Vec<&'l AddedLine> {
    let Some((text, tree)) = read(root, path) else {
        return lines;
    };
    let rows: Vec<&str> = text.split('\n').collect();
    let is_code = |line: &&AddedLine| {
        let row = usize::try_from(line.line).unwrap_or(1).saturating_sub(1);
        if rows.get(row).map(|row| row.trim_end()) != Some(line.text.trim_end()) {
            return true;
        }
        dart_places(&line.text, is_in_lib(path))
            .into_iter()
            .any(|column| !is_in_string(tree.root_node(), Point::new(row, column)))
    };
    lines.into_iter().filter(is_code).collect()
}

/// The code in `${…}` is no text of the string around it.
fn is_in_string(top: Node<'_>, at: Point) -> bool {
    let found = top.descendant_for_point_range(at, Point::new(at.row, at.column + 1));
    std::iter::successors(found, Node::parent)
        .find_map(|node| match node.kind() {
            "template_substitution" => Some(false),
            kind if kind.ends_with("comment") => Some(false),
            kind if kind.contains("string_literal_") => Some(true),
            _ => None,
        })
        .unwrap_or(false)
}

fn is_in_lib(path: &str) -> bool {
    !path.ends_with("_test.dart") && (path.starts_with("lib/") || path.contains("/lib/"))
}

/// Whether a text that began on the same line is still open after `before`. A line with a text of three quotes, a backslash, a `$` or a comment before counts as code, so nothing hides in it.
fn is_in_dart_text(before: &str) -> bool {
    if ["\"\"\"", "'''", "\\", "$", "//", "/*", "*/"]
        .iter()
        .any(|form| before.contains(form))
    {
        return false;
    }
    let mut open = None;
    for char in before.chars().filter(|char| ['\'', '"'].contains(char)) {
        match open {
            None => open = Some(char),
            Some(quote) if quote == char => open = None,
            Some(_) => {}
        }
    }
    open.is_some()
}

/// Swift code, or the settings of Xcode that choose the tests.
pub(crate) fn is_of_swift(path: &str) -> bool {
    let ends = [".swift", ".xcscheme", ".xctestplan"];
    // CocoaPods writes the folder `Pods`.
    ends.iter().any(|end| path.ends_with(end)) && !path.split('/').any(|part| part == "Pods")
}

/// In a test plan a target can be switched off too.
fn is_swift_switch_off(text: &str, is_plan: bool) -> bool {
    const FORMS: [&str; 9] = [
        "swift-format-ignore",
        "XCTSkip",
        "XCTExpectFailure",
        "<SkippedTests>",
        "<SelectedTests>",
        "\"skippedTests\"",
        "\"selectedTests\"",
        "skipped=\"YES\"",
        ".enabled(if:false)",
    ];
    let plain: String = text.split_whitespace().collect();
    // A view has `.disabled(…)` too.
    let is_test = ["@Test(", "@Suite("]
        .iter()
        .any(|form| plain.contains(form));
    FORMS.iter().any(|form| plain.contains(form))
        || is_plan && plain.contains("\"enabled\":false")
        || is_test && plain.contains(".disabled(")
}

fn read(root: &Path, path: &str) -> Option<(String, Tree)> {
    let text = git::project_text(root, path)?;
    let tree = code::tree(path, &text)?;
    Some((text, tree))
}

/// A file that the grammar does not read in full keeps the answer of the line alone.
fn of_a_test<'l>(root: &Path, path: &str, lines: Vec<&'l AddedLine>) -> Vec<&'l AddedLine> {
    let Some((text, tree)) = read(root, path) else {
        return lines;
    };
    let top = tree.root_node();
    let index = Index::new(top, &text);
    let code = Code {
        root: top,
        text: &text,
        index: &index,
    };
    let is_of_tests = is_of_tests(code, path);
    let runs = std::cell::OnceCell::new();
    let file = root.join(path);
    let file = file.canonicalize().unwrap_or(file);
    let mut rows = BTreeSet::new();
    for member in below(top) {
        let word = field(member, "property").filter(|_| member.kind() == "member_expression");
        if let Some(word) = word.filter(|word| WORDS.contains(&code.said(*word)))
            && switches_off(code, member, is_of_tests)
            && !honest_skip(code, member).is_some_and(|name| {
                runs.get_or_init(|| playwright_runs(root))
                    .iter()
                    .any(|run| run.allows(name, &file))
            })
        {
            rows.insert(word.start_position().row);
        }
    }
    on_rows(lines, &rows)
}

/// Words that tell no cause of a skip.
const FILLER: [&str; 9] = [
    "flaky",
    "todo",
    "later",
    "temp",
    "temporary",
    "wip",
    "fixme",
    "broken",
    "tbd",
];

/// The name of the environment variable in `test.skip(<check of process.env.NAME>, "<reason>")` inside a test, when the
/// check reads nothing else and the reason names NAME in at least four words with no filler. The run tells such a skip.
fn honest_skip<'t>(code: Code<'t>, member: Node<'t>) -> Option<&'t str> {
    // Only a skip is told as skipped by the run; fixme and the others stay switch-offs.
    let call = member.parent().filter(|call| {
        call.kind() == "call_expression"
            && field(*call, "function") == Some(member)
            && code.property(member) == Some("skip")
    })?;
    let [condition, reason] = code::arguments(call)[..] else {
        return None;
    };
    let is_in_test = code::ancestors(call).any(|node| {
        code::is_function(node)
            && code::taker(node)
                .and_then(|outer| field(outer, "function"))
                .is_some_and(|called| code.is_test(called))
    });
    let name = environment_name(code, condition)?;
    let words = code.said(reason);
    let words = ['"', '\''].iter().find_map(|quote| {
        words
            .strip_prefix(*quote)
            .and_then(|rest| rest.strip_suffix(*quote))
    })?;
    let parts: Vec<String> = words
        .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
        .filter(|part| !part.is_empty())
        .map(str::to_lowercase)
        .collect();
    let is_genuine = parts.len() >= 4
        && parts.iter().any(|part| part.eq_ignore_ascii_case(name))
        && !parts.iter().any(|part| FILLER.contains(&part.as_str()));
    (reason.kind() == "string" && is_in_test && is_genuine).then_some(name)
}

/// NAME of a condition `!process.env.NAME`, which skips only where NAME is not set.
fn environment_name<'t>(code: Code<'t>, condition: Node<'t>) -> Option<&'t str> {
    let read = field(condition, "argument").filter(|_| {
        condition.kind() == "unary_expression" && code.said(condition).starts_with('!')
    })?;
    let object = field(read, "object")?;
    let is_env = read.kind() == "member_expression" && code.said(object) == "process.env";
    is_env.then(|| code.property(read)).flatten()
}

/// A step of a workflow that runs Playwright for a change.
struct Run {
    /// The names of the environment that the workflow, the job or the step itself sets, never another step.
    set: BTreeSet<String>,
    /// Each `playwright test` of the step.
    tests: Vec<Test>,
}

/// One `playwright test` of a step.
struct Test {
    /// The folder in which it starts, which the command can change from that of the step.
    folder: PathBuf,
    /// The words behind it.
    words: Vec<String>,
    /// The names that the command unsets or empties before it starts.
    gone: BTreeSet<String>,
    /// Whether the command gives it an empty environment.
    is_cleared: bool,
    /// The names that the command gives a value.
    given: BTreeSet<String>,
}

impl Run {
    /// Whether the step runs this test file with the value: the file lies in the folder of a command that keeps the value,
    /// and a command that names spec files names it.
    fn allows(&self, name: &str, file: &Path) -> bool {
        let holds = |test: &Test| {
            (!test.is_cleared || test.given.contains(name)) && !test.gone.contains(name)
        };
        self.set.contains(name)
            && self
                .tests
                .iter()
                .filter(|test| holds(test) && file.starts_with(&test.folder))
                .any(|test| {
                    let mut specs = named_specs(&test.words).peekable();
                    specs.peek().is_none() || specs.any(|spec| is_named(file, spec))
                })
    }
}

/// The words that name spec files, without a line behind the name.
fn named_specs(words: &[String]) -> impl Iterator<Item = &str> {
    // The next word is the value of these options and no file.
    const VALUED: [&str; 5] = ["-g", "--grep", "--grep-invert", "--reporter", "--output"];
    let mut is_value = false;
    words.iter().filter_map(move |word| {
        let is_skipped = is_value || word.starts_with('-');
        is_value = VALUED.contains(&word.as_str());
        let name = word.split(':').next().unwrap_or_default();
        let last = name.rsplit('/').next().unwrap_or_default();
        let is_spec = last.contains(".spec") || last.contains(".test");
        (!is_skipped && is_spec).then_some(name.strip_prefix("./").unwrap_or(name))
    })
}

/// Playwright reads such a word as a pattern of the path. A shell fills in a `*` first.
fn is_named(file: &Path, spec: &str) -> bool {
    let is_pattern = file.to_str().is_some_and(|path| {
        fancy_regex::Regex::new(spec).is_ok_and(|it| it.is_match(path).unwrap_or(false))
    });
    is_pattern
        || globset::GlobBuilder::new(&format!("**/{spec}"))
            .literal_separator(true)
            .build()
            .is_ok_and(|it| it.compile_matcher().is_match(file))
}

/// The workflows that run for each change: by their own events, or called by such a workflow with `uses:`.
fn for_a_change(workflows: &BTreeMap<String, yaml_serde::Value>) -> Vec<&yaml_serde::Value> {
    let mut found: BTreeSet<&str> = workflows
        .iter()
        .filter(|(_, workflow)| is_started_by(workflow, &["push", "pull_request"]))
        .map(|(path, _)| path.as_str())
        .collect();
    let mut open: Vec<&str> = found.iter().copied().collect();
    while let Some(path) = open.pop() {
        let jobs = workflows
            .get(path)
            .and_then(|workflow| workflow.get("jobs")?.as_mapping());
        for (_, job) in jobs.into_iter().flatten().filter(|(_, job)| !is_never(job)) {
            let uses = job.get("uses").and_then(yaml_serde::Value::as_str);
            let called = uses.and_then(|uses| workflows.get_key_value(uses.strip_prefix("./")?));
            if let Some((path, workflow)) = called
                && is_started_by(workflow, &["workflow_call"])
                && found.insert(path)
            {
                open.push(path);
            }
        }
    }
    found
        .iter()
        .filter_map(|path| workflows.get(*path))
        .collect()
}

/// Whether one of these events starts the workflow.
fn is_started_by(workflow: &yaml_serde::Value, wanted: &[&str]) -> bool {
    let is_wanted =
        |event: &yaml_serde::Value| event.as_str().is_some_and(|name| wanted.contains(&name));
    match workflow.get("on") {
        Some(yaml_serde::Value::Sequence(events)) => events.iter().any(is_wanted),
        Some(yaml_serde::Value::Mapping(events)) => {
            events.iter().any(|(event, _)| is_wanted(event))
        }
        Some(event) => is_wanted(event),
        None => false,
    }
}

fn playwright_runs(root: &Path) -> Vec<Run> {
    let top = git::repository(root).unwrap_or_else(|_| root.to_owned());
    let mut runs = Vec::new();
    let Ok(entries) = std::fs::read_dir(top.join(".github/workflows")) else {
        return runs;
    };
    let mut workflows = BTreeMap::new();
    // GitHub runs only the .yml and .yaml files of the folder itself.
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str().filter(|name| crate::work::is_yaml(name)) else {
            continue;
        };
        let path = format!(".github/workflows/{name}");
        let Some(text) = git::read_project_file(&top, &path) else {
            continue;
        };
        let Ok(mut workflow) = yaml_serde::from_slice::<yaml_serde::Value>(&text) else {
            continue;
        };
        if workflow.apply_merge().is_ok() {
            workflows.insert(path, workflow);
        }
    }
    for workflow in for_a_change(&workflows) {
        let jobs = workflow.get("jobs").and_then(yaml_serde::Value::as_mapping);
        for (_, job) in jobs.into_iter().flatten().filter(|(_, job)| !is_never(job)) {
            let steps = job.get("steps").and_then(yaml_serde::Value::as_sequence);
            for step in steps.into_iter().flatten().filter(|step| !is_never(step)) {
                let Some(run) = step.get("run").and_then(yaml_serde::Value::as_str) else {
                    continue;
                };
                let in_defaults = |level: &yaml_serde::Value| {
                    let run = level.get("defaults")?.get("run")?;
                    run.get("working-directory")?.as_str().map(str::to_owned)
                };
                let own = step.get("working-directory");
                let folder = own
                    .and_then(yaml_serde::Value::as_str)
                    .map(str::to_owned)
                    .or_else(|| in_defaults(job))
                    .or_else(|| in_defaults(workflow));
                let mut at = top.clone();
                go(
                    &top,
                    &mut at,
                    &filled_in(&of_workspace(&folder.unwrap_or_default())).0,
                );
                // A folder that is not there holds no test.
                let text = filled_in(&of_workspace(run)).0;
                let tests: Vec<Test> = starts_playwright(&top, &at, &text, 0)
                    .into_iter()
                    .filter_map(|mut test| {
                        test.folder = test.folder.canonicalize().ok()?;
                        Some(test)
                    })
                    .collect();
                if !tests.is_empty() {
                    let set = set_for_step([workflow, job, step]);
                    runs.push(Run { set, tests });
                }
            }
        }
    }
    runs
}

/// A job or a step whose `if:` is a plain false never runs.
fn is_never(level: &yaml_serde::Value) -> bool {
    match level.get("if") {
        Some(yaml_serde::Value::Bool(held)) => !held,
        Some(yaml_serde::Value::String(text)) => {
            let text = text.trim();
            let inner = text
                .strip_prefix("${{")
                .and_then(|rest| rest.strip_suffix("}}"));
            inner.unwrap_or(text).trim() == "false"
        }
        _ => false,
    }
}

/// The values of the `github` context that each run has. `head_ref`, `base_ref` and the `event` can be empty.
const GITHUB_FILLS: [&str; 16] = [
    "actor",
    "api_url",
    "event_name",
    "job",
    "ref",
    "ref_name",
    "ref_type",
    "repository",
    "repository_owner",
    "run_attempt",
    "run_id",
    "run_number",
    "server_url",
    "sha",
    "token",
    "workflow",
];

/// Whether a part of an expression is never empty: a literal with text, a value that GitHub always fills, or a
/// comparison, which is `true` or `false`.
fn is_filled(part: &str) -> bool {
    let is_text = part.len() > 2 && part.starts_with('\'') && part.ends_with('\'');
    // A sign inside a text compares nothing.
    let code: String = part.split('\'').step_by(2).collect();
    is_text
        || matches!(part, "true" | "false")
        || part.parse::<f64>().is_ok()
        || part
            .strip_prefix("github.")
            .is_some_and(|name| GITHUB_FILLS.contains(&name))
        || ["==", "!=", "<", ">"]
            .iter()
            .any(|sign| code.contains(sign))
}

/// A text with `x` for each `${{ }}` expression, and whether it holds a value even where each expression that can be
/// empty is empty.
fn filled_in(text: &str) -> (String, bool) {
    let (mut plain, mut holds, mut rest) = (String::new(), false, text);
    while let Some((before, after)) = rest.split_once("${{")
        && let Some((inner, tail)) = after.split_once("}}")
    {
        // The last choice of `a || b` is what stands where all before it are empty.
        let last = inner.rsplit("||").next().unwrap_or_default().trim();
        holds |= !before.is_empty() || last.split("&&").all(|part| is_filled(part.trim()));
        plain.push_str(before);
        // A value that only the run knows.
        plain.push_str("${x}");
        rest = tail;
    }
    plain.push_str(rest);
    (plain, holds || !rest.is_empty())
}

/// Stands for the workspace of the run, which holds the repository.
const WORKSPACE: &str = "/__workspace__";

/// The text with each name of the workspace in one form.
fn of_workspace(text: &str) -> String {
    let forms = r"\$\{\{\s*github\.workspace\s*\}\}|\$\{GITHUB_WORKSPACE\}|\$GITHUB_WORKSPACE\b";
    let Ok(forms) = fancy_regex::Regex::new(forms) else {
        return text.to_owned();
    };
    forms.replace_all(text, WORKSPACE).into_owned()
}

/// Moves to the folder that a step or a command names. One that only the run knows, absolute or from a variable, leaves
/// the folder as it is.
fn go(top: &Path, folder: &mut PathBuf, to: &str) {
    let in_workspace = to
        .strip_prefix(WORKSPACE)
        .filter(|rest| rest.is_empty() || rest.starts_with('/'));
    match in_workspace {
        Some(rest) => *folder = top.join(rest.trim_start_matches('/')),
        None if to.starts_with(['/', '~']) || to.contains(['$', crate::guard::RUN_TIME]) => {}
        None => folder.push(to),
    }
}

/// Scripts that start other scripts are followed this far.
const SCRIPT_DEPTH: usize = 4;

/// Each command of the text that starts the tests of Playwright, itself or through a script of a package.
fn starts_playwright(top: &Path, folder: &Path, text: &str, depth: usize) -> Vec<Test> {
    let mut found = Vec::new();
    for command in crate::guard::commands_run(text) {
        let mut folder = folder.to_owned();
        for to in &command.moves {
            go(top, &mut folder, to);
        }
        for words in &command.words {
            let first = words.first().map_or("", String::as_str);
            // These put their own words before the command that they start.
            let wrapped = matches!(first, "xvfb-run" | "cross-env").then(|| 1..words.len());
            let behind = words.iter().position(|word| word == "--");
            let starts = std::iter::once(0)
                .chain(wrapped.into_iter().flatten())
                .chain(behind.map(|at| at + 1));
            let tests = starts
                .map(|at| command_starts(top, &folder, words.get(at..).unwrap_or_default(), depth))
                .find(|tests| !tests.is_empty());
            found.extend(tests.into_iter().flatten().map(|mut test| {
                // What the command drops holds for its scripts, unless a script sets it again.
                let dropped = command.gone.iter();
                let dropped = dropped.filter(|name| !test.given.contains(*name));
                test.gone.extend(dropped.cloned().collect::<Vec<_>>());
                if !test.is_cleared {
                    test.given.extend(command.given.iter().cloned());
                }
                test.is_cleared |= command.is_cleared;
                test
            }));
        }
    }
    found
}

fn command_starts(top: &Path, folder: &Path, words: &[String], depth: usize) -> Vec<Test> {
    let Some((first, rest)) = words.split_first() else {
        return Vec::new();
    };
    let first = first.rsplit('/').next().unwrap_or(first);
    match first {
        "npx" | "bunx" => {
            let at = rest.iter().position(|word| !word.starts_with('-'));
            let words = at.and_then(|at| rest.get(at..)).unwrap_or_default();
            is_test_run(folder, words).into_iter().collect()
        }
        "bun" | "npm" | "pnpm" | "yarn" => script_starts(top, folder, first, rest, depth),
        _ => is_test_run(folder, words).into_iter().collect(),
    }
}

/// `playwright test`, also by the file of its package.
fn is_test_run(folder: &Path, words: &[String]) -> Option<Test> {
    let (first, rest) = words.split_first()?;
    if first == "node" {
        return is_test_run(folder, rest);
    }
    let last = first.rsplit('/').next().unwrap_or(first);
    let is_it = last.split('@').next() == Some("playwright")
        || first.starts_with("@playwright/test")
        || first.ends_with("playwright/cli.js")
        || first.ends_with("playwright/test/cli.js");
    let told = rest.iter().position(|word| !word.starts_with('-'))?;
    let (told, behind) = rest.get(told..)?.split_first()?;
    (is_it && told == "test").then(|| Test {
        folder: folder.to_owned(),
        words: behind.to_vec(),
        gone: BTreeSet::new(),
        is_cleared: false,
        given: BTreeSet::new(),
    })
}

/// A package manager starts Playwright itself, or a script of a package whose text does.
fn script_starts(
    top: &Path,
    folder: &Path,
    manager: &str,
    words: &[String],
    depth: usize,
) -> Vec<Test> {
    let mut folder = folder.to_owned();
    let mut package = None;
    let mut words = words.iter();
    let mut is_run = false;
    while let Some(word) = words.next() {
        let (option, value) = match word.split_once('=') {
            Some((option, value)) => (option, Some(value.to_owned())),
            None => (word.as_str(), None),
        };
        match option {
            "--cwd" | "--prefix" | "--dir" | "-C" => {
                let to = value.or_else(|| words.next().cloned());
                go(top, &mut folder, &to.unwrap_or_default());
            }
            "--filter" | "-F" | "--workspace" | "-w" | "workspace" => {
                package = value.or_else(|| words.next().cloned());
            }
            "-r" | "--recursive" | "--workspaces" => package = Some(String::new()),
            "run" | "run-script" => is_run = true,
            "exec" | "x" | "dlx" if !is_run => {
                let rest: Vec<String> = words.skip_while(|word| *word == "--").cloned().collect();
                return is_test_run(&folder, &rest).into_iter().collect();
            }
            option if option.starts_with('-') => {}
            name => {
                let rest: Vec<String> = words.cloned().collect();
                let own = (manager != "npm")
                    .then(|| is_test_run(&folder, &[&[name.to_owned()], rest.as_slice()].concat()))
                    .flatten();
                // `npm` starts a script by its bare name only for `test`, and `bun test` is a runner of its own.
                let is_script = is_run
                    || match manager {
                        "npm" => matches!(name, "test" | "t"),
                        "bun" => name != "test",
                        _ => true,
                    };
                if own.is_some() || !is_script || depth >= SCRIPT_DEPTH {
                    return own.into_iter().collect();
                }
                let wanted = crate::guard::Packed {
                    name: if name == "t" { "test" } else { name }.to_owned(),
                    package,
                    after: rest,
                    ..Default::default()
                };
                return crate::live_data::packaged(&folder, &wanted)
                    .iter()
                    .flat_map(|(folder, text)| {
                        starts_playwright(top, Path::new(folder), &of_workspace(text), depth + 1)
                    })
                    .collect();
            }
        }
    }
    Vec::new()
}

/// The names that hold a value in the environment of a step: a later level replaces the value of an earlier one, and an
/// value that can be empty, or a missing one, leaves the name unset.
fn set_for_step(levels: [&yaml_serde::Value; 3]) -> BTreeSet<String> {
    let mut environment = BTreeMap::new();
    for level in levels {
        let map = level.get("env").and_then(yaml_serde::Value::as_mapping);
        for (key, value) in map.into_iter().flatten() {
            let is_set = match value {
                yaml_serde::Value::String(text) => filled_in(text).1,
                yaml_serde::Value::Number(_) | yaml_serde::Value::Bool(_) => true,
                _ => false,
            };
            if let Some(key) = key.as_str() {
                environment.insert(key, is_set);
            }
        }
    }
    let set = environment.into_iter().filter(|(_, is_set)| *is_set);
    set.map(|(name, _)| name.to_owned()).collect()
}

/// Calls that run around tests or inside one and are no test themselves: a step that returns early ends only that step.
const HOOKS: [&str; 5] = ["beforeEach", "afterEach", "beforeAll", "afterAll", "step"];

/// Whether a function is the body of a test, or of the one step that is a test's whole work: such a test returns from that
/// step as from the test. A hook, or a step beside other work, is no start of a test.
fn opens_a_test<'t>(code: Code<'t>, function: Node<'t>) -> bool {
    let Some(called) = code::taker(function).and_then(|call| field(call, "function")) else {
        return false;
    };
    if !code.is_test(called) {
        return false;
    }
    let last = code.said(called).rsplit('.').next().unwrap_or_default();
    if last != "step" {
        return !HOOKS.contains(&last);
    }
    let statement = code::ancestors(called)
        .find(|node| node.kind() == "expression_statement" || code::is_function(*node))
        .filter(|node| node.kind() == "expression_statement");
    let Some(statement) = statement else {
        return false;
    };
    let block = statement
        .parent()
        .filter(|block| block.kind() == "statement_block");
    let outer = block
        .and_then(|block| block.parent())
        .filter(|outer| code::is_function(*outer));
    block.map(children) == Some(vec![statement])
        && outer.is_some_and(|outer| opens_a_test(code, outer))
}

/// A test with `if (<condition>) { ...; return; }` before its first check passes with no check where the condition holds.
fn quiet_returns<'l>(root: &Path, path: &str, lines: Vec<&'l AddedLine>) -> Vec<&'l AddedLine> {
    let Some((text, tree)) = read(root, path) else {
        return Vec::new();
    };
    let top = tree.root_node();
    let index = Index::new(top, &text);
    let code = Code {
        root: top,
        text: &text,
        index: &index,
    };
    // A check of the test is a call of expect or assert, in any form (expect.soft, test.expect, assert.ok), made by the
    // statement itself or by a function that it hands to a call, and not by one that it only defines.
    let checks = |then: Node<'_>| {
        below(then).into_iter().any(|call| {
            let is_check = field(call, "function").is_some_and(|called| {
                code.said(called)
                    .split('.')
                    .any(|word| word == "expect" || word == "assert")
            });
            let runs = code::ancestors(call)
                .take_while(|node| *node != then)
                .filter(|node| code::is_function(*node))
                .all(|node| code::taker(node).is_some());
            call.kind() == "call_expression" && is_check && runs
        })
    };
    let mut rows = BTreeSet::new();
    for function in below(top)
        .into_iter()
        .filter(|node| code::is_function(*node))
    {
        let body = field(function, "body")
            .filter(|body| opens_a_test(code, function) && body.kind() == "statement_block");
        guard_rows(body.map(children).unwrap_or_default(), &checks, &mut rows);
    }
    on_rows(lines, &rows)
}

/// The rows of the returns that end a test with no check, among the statements that run before its first check, also in a
/// try block, a block of its own, a branch of an outer `if`, a loop, a case of a switch or a labeled statement.
fn guard_rows(
    statements: Vec<Node<'_>>,
    checks: &dyn Fn(Node<'_>) -> bool,
    rows: &mut BTreeSet<usize>,
) {
    for statement in statements {
        match statement.kind() {
            "statement_block" => guard_rows(children(statement), checks, rows),
            "try_statement" | "for_statement" | "for_in_statement" | "while_statement"
            | "do_statement" | "labeled_statement" => {
                guard_rows(field(statement, "body").into_iter().collect(), checks, rows);
            }
            "switch_statement" => {
                let cases = field(statement, "body").map(children).unwrap_or_default();
                for case in cases {
                    let own = children(case);
                    quiet_end(&own, checks, rows);
                    guard_rows(own, checks, rows);
                }
            }
            "if_statement" => {
                let then = field(statement, "consequence");
                let other = field(statement, "alternative")
                    .and_then(|other| children(other).first().copied());
                for branch in then.into_iter().chain(other) {
                    quiet_end(&[branch], checks, rows);
                    guard_rows(vec![branch], checks, rows);
                }
            }
            _ => {}
        }
        if checks(statement) {
            break;
        }
    }
}

/// A branch that checks nothing and ends with a return, with or without a value, ends the test where it is taken.
fn quiet_end(
    statements: &[Node<'_>],
    checks: &dyn Fn(Node<'_>) -> bool,
    rows: &mut BTreeSet<usize>,
) {
    if statements.iter().any(|one| checks(*one)) {
        return;
    }
    match statements.last() {
        Some(last) if last.kind() == "return_statement" => {
            rows.insert(last.start_position().row);
        }
        Some(last) if last.kind() == "statement_block" => {
            quiet_end(&children(*last), checks, rows);
        }
        _ => {}
    }
}

fn on_rows<'l>(lines: Vec<&'l AddedLine>, rows: &BTreeSet<usize>) -> Vec<&'l AddedLine> {
    lines
        .into_iter()
        .filter(|line| {
            let row = usize::try_from(line.line).unwrap_or(1).saturating_sub(1);
            rows.contains(&row)
        })
        .collect()
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn expects_failure(text: &str) -> bool {
    EXPECTED_FAILURES.iter().any(|form| {
        text.match_indices(form).any(|(at, _)| {
            let before = text.get(..at).unwrap_or_default();
            let chain = before.rsplit(|c| !is_name(c) && c != '.').next();
            let object = chain.and_then(|chain| chain.split('.').next());
            object.is_some_and(|object| TEST_OBJECTS.contains(&object))
        })
    })
}

/// The lines on which `failing` is taken from a test function. A file that the grammar does not read
/// in full keeps the answer of the line alone.
fn of_a_runner<'l>(root: &Path, path: &str, lines: Vec<&'l AddedLine>) -> Vec<&'l AddedLine> {
    let Some((text, tree)) = read(root, path) else {
        return lines
            .into_iter()
            .filter(|line| names_failing(&line.text))
            .collect();
    };
    let top = tree.root_node();
    let index = Index::new(top, &text);
    let code = Code {
        root: top,
        text: &text,
        index: &index,
    };
    let runners = runners(code);
    let rows: BTreeSet<usize> = below(top)
        .into_iter()
        .filter_map(|node| turned(code, node, &runners))
        .map(|word| word.start_position().row)
        .collect();
    on_rows(lines, &rows)
}

/// The names of test functions in this file: the usual ones, what a module of tests or of fixtures
/// gives, and each name that takes one of these.
fn runners<'t>(code: Code<'t>) -> BTreeSet<&'t str> {
    let all = below(code.root);
    let mut names: BTreeSet<&str> = RUNNERS.into();
    let of_tests = all.iter().filter(|node| {
        node.kind() == "import_statement"
            && field(**node, "source").is_some_and(|from| says(code.said(from), &OF_TESTS))
    });
    for node in of_tests.flat_map(|import| below(*import)) {
        let local = match node.kind() {
            "import_specifier" => field(node, "alias").or_else(|| field(node, "name")),
            "identifier" => node
                .parent()
                .filter(|parent| matches!(parent.kind(), "import_clause" | "namespace_import"))
                .map(|_| node),
            _ => None,
        };
        names.extend(local.map(|local| code.said(local)));
    }
    let given: Vec<(Node, Node)> = all
        .iter()
        .filter(|node| node.kind() == "variable_declarator")
        .filter_map(|node| Some((field(*node, "name")?, field(*node, "value")?)))
        .collect();
    for _ in 0..DEPTH {
        for (name, value) in &given {
            if starts_at(code, *value, &names) {
                let bound = below(*name).into_iter().filter(|part| {
                    matches!(
                        part.kind(),
                        "identifier" | "shorthand_property_identifier_pattern"
                    )
                });
                names.extend(bound.map(|part| code.said(part)));
            }
        }
    }
    names
}

/// Whether the first name of a value is a test function, or the value loads a module of tests.
fn starts_at(code: Code<'_>, node: Node<'_>, names: &BTreeSet<&str>) -> bool {
    let from = |name: &str| field(node, name).is_some_and(|one| starts_at(code, one, names));
    match node.kind() {
        "identifier" => names.contains(code.said(node)),
        "member_expression" | "subscript_expression" => from("object"),
        "call_expression" => {
            let loads = field(node, "function")
                .is_some_and(|called| matches!(code.said(called), "require" | "import"));
            let module = code::arguments(node).first().copied();
            loads && module.is_some_and(|module| says(code.said(module), &OF_TESTS))
                || from("function")
        }
        "ternary_expression" => from("consequence") || from("alternative"),
        "binary_expression" => from("left") || from("right"),
        kind if kind == "await_expression" || WRAPPERS.contains(&kind) => node
            .named_child(0)
            .is_some_and(|inner| starts_at(code, inner, names)),
        _ => false,
    }
}

/// The word `failing`, when this node takes it from a test function.
fn turned<'t>(code: Code<'t>, node: Node<'t>, names: &BTreeSet<&str>) -> Option<Node<'t>> {
    let is_word = |word: &Node<'t>| code.said(*word).trim_matches(['"', '\'', '`']) == "failing";
    let (word, object) = match node.kind() {
        "member_expression" => (field(node, "property"), field(node, "object")),
        "subscript_expression" => (field(node, "index"), field(node, "object")),
        "variable_declarator" => (taken(node, "name"), field(node, "value")),
        "assignment_expression" => (taken(node, "left"), field(node, "right")),
        _ => return None,
    };
    let word = match node.kind() {
        "variable_declarator" | "assignment_expression" => word.and_then(|pattern| {
            children(pattern)
                .into_iter()
                .map(|part| {
                    field(part, "key")
                        .or_else(|| field(part, "left"))
                        .unwrap_or(part)
                })
                .find(is_word)
        }),
        _ => word.filter(is_word),
    };
    word.filter(|_| object.is_some_and(|object| starts_at(code, object, names)))
}

/// The pattern that takes parts out of an object.
fn taken<'t>(node: Node<'t>, side: &str) -> Option<Node<'t>> {
    field(node, side).filter(|pattern| pattern.kind() == "object_pattern")
}

fn names_failing(text: &str) -> bool {
    let is_member = text.match_indices(".failing").any(|(at, found)| {
        let after = text.get(at + found.len()..).unwrap_or_default();
        !after.starts_with(is_name)
    });
    let is_key = ["[\"failing\"]", "['failing']", "[`failing`]"]
        .iter()
        .any(|key| text.contains(key));
    let is_taken_out = text.split_once("} =").is_some_and(|(names, from)| {
        let from = from.trim_start().split(|c| !is_name(c)).next();
        from.is_some_and(|from| TEST_OBJECTS.contains(&from) || from == "describe")
            && names.split(|c| !is_name(c)).any(|name| name == "failing")
    });
    is_member || is_key || is_taken_out
}

fn is_conditional(text: &str) -> bool {
    CONDITIONAL_RUNS.iter().any(|form| {
        text.match_indices(form).any(|(at, _)| {
            text.get(..at)
                .is_none_or(|before| !before.ends_with(is_name))
        })
    })
}

/// Whether a part of the text is one of the words, also inside a name such as `dbTest`.
fn says(text: &str, words: &[&str]) -> bool {
    let mut broken = String::new();
    for letter in text.chars() {
        if letter.is_uppercase() && broken.ends_with(char::is_lowercase) {
            broken.push(' ');
        }
        broken.push(letter);
    }
    let broken = broken.to_lowercase();
    let mut parts = broken.split(|letter: char| !letter.is_alphanumeric());
    parts.any(|part| words.contains(&part))
}

/// Whether the file is a test or a helper of tests: by its path, a module that it loads, a word of a test runner or the type of a running test.
fn is_of_tests(code: Code<'_>, path: &str) -> bool {
    says(path, &OF_TESTS)
        || below(code.root).into_iter().any(|node| match node.kind() {
            "import_statement" | "export_statement" => {
                field(node, "source").is_some_and(|from| says(code.said(from), &OF_TESTS))
            }
            "call_expression" => {
                let called = field(node, "function").map_or("", |called| code.said(called));
                matches!(called, "require" | "import")
                    && code::arguments(node)
                        .first()
                        .is_some_and(|from| says(code.said(*from), &OF_TESTS))
            }
            "identifier" | "type_identifier" => {
                let word = code.said(node);
                let is_named_in_import = || {
                    node.parent()
                        .is_some_and(|part| part.kind() == "import_specifier")
                };
                RUNNING.contains(&word)
                    || TESTS.contains(&word)
                        && !is_named_in_import()
                        && code.parameter(node).is_none()
                        && !code.is_bound(node)
            }
            _ => false,
        })
}

fn switches_off<'t>(code: Code<'t>, member: Node<'t>, is_of_tests: bool) -> bool {
    field(member, "object").is_some_and(|object| {
        code.is_test(object)
            || code.is_running_test(object)
            || is_of_tests && !is_own_thing(code, member, object)
    })
}

/// In a file of tests: `ctl.skip(id)` with at most one value, on a name that the file only gives an object, a `new` or a call,
/// when nothing in it belongs to tests and the file never calls the name.
fn is_own_thing<'t>(code: Code<'t>, member: Node<'t>, object: Node<'t>) -> bool {
    let is_plain_call = matches!(code.property(member), Some("skip" | "only"))
        && member.parent().is_some_and(|call| {
            let given = code::arguments(call);
            field(call, "function") == Some(member)
                && given.len() < 2
                && !given.into_iter().any(code::is_function)
        });
    let object = bare(object);
    let first = code.named(code.said(object), code.root).first();
    let Some(first) = first.filter(|_| is_plain_call && object.kind() == "identifier") else {
        return false;
    };
    let is_in_reach = |declaration: Node<'t>| {
        let block = code::ancestors(declaration).find(|node| node.kind().ends_with("block"));
        block.is_none_or(|block| code::ancestors(object).any(|outer| outer == block))
    };
    code.parameter(object).is_none()
        && !code.once("a test or bound by a pattern", *first, || {
            code.named(code.said(object), code.root)
                .iter()
                .any(|name| is_called_or_in_pattern(code, *name))
        })
        && code.declared(object).is_some_and(is_in_reach)
        && given(code, object).is_some_and(|values| {
            !values.is_empty() && values.into_iter().all(|value| is_product(code, value))
        })
        && !declared_type(code, object).is_some_and(|one| is_from_tests(code, one))
}

fn declared_type<'t>(code: Code<'t>, name: Node<'t>) -> Option<Node<'t>> {
    code.declared(name)
        .and_then(|declaration| field(declaration, "type"))
}

/// The node without the parentheses and the non-null marks around it.
fn bare(node: Node<'_>) -> Node<'_> {
    let mut node = node;
    while let Some(inner) = node.named_child(0).filter(|_| {
        matches!(
            node.kind(),
            "parenthesized_expression" | "non_null_expression"
        )
    }) {
        node = inner;
    }
    node
}

/// Each value that the declared name gets: the one of its declaration, and for a `let` each assignment too.
fn given<'t>(code: Code<'t>, name: Node<'t>) -> Option<Vec<Node<'t>>> {
    let declaration = code.declared(name)?;
    let is_let = declaration
        .parent()
        .and_then(|list| list.child(0))
        .is_some_and(|word| word.kind() == "let");
    if !is_let {
        return code.value(name).map(|value| vec![value]);
    }
    let mut values: Vec<_> = field(declaration, "value").into_iter().collect();
    for one in code.uses(declaration, field(declaration, "name")?) {
        let parent = one.parent()?;
        let changes = parent.kind() == "update_expression"
            || (parent.kind().contains("assignment") || parent.kind() == "for_in_statement")
                && field(parent, "left") == Some(one);
        if changes {
            let right = field(parent, "right").filter(|_| parent.kind() == "assignment_expression");
            values.push(right?);
        }
    }
    values.retain(|value| !matches!(code.said(*value), "null" | "undefined"));
    Some(values)
}

fn is_product<'t>(code: Code<'t>, value: Node<'t>) -> bool {
    let mut inner = value;
    while let Some(next) = inner
        .named_child(0)
        .filter(|_| inner.kind() == "await_expression" || WRAPPERS.contains(&inner.kind()))
    {
        inner = next;
    }
    matches!(
        inner.kind(),
        "object" | "new_expression" | "call_expression"
    ) && !is_from_tests(code, value)
}

/// Whether a word in this part belongs to tests or can give a test, also in a type.
fn is_from_tests<'t>(code: Code<'t>, part: Node<'t>) -> bool {
    let is_mock = |node: Node<'t>| {
        code.said(node) == "jest"
            && node
                .parent()
                .and_then(|member| code.property(member))
                .is_some_and(|word| matches!(word, "fn" | "spyOn"))
    };
    below(part).into_iter().any(|node| {
        let word = code.said(node);
        node.kind().contains("identifier")
            && !is_mock(node)
            && (says(word, &OF_TESTS) || says(word, &MAKES_TESTS) || code.is_test(node))
    })
}

fn is_called_or_in_pattern<'t>(code: Code<'t>, name: Node<'t>) -> bool {
    let mut name = name;
    while let Some(outer) = name.parent().filter(|outer| bare(*outer) != *outer) {
        name = outer;
    }
    name.parent().is_some_and(|parent| {
        field(parent, "function") == Some(name)
            || parent.kind().ends_with("_pattern")
            || parent.kind() == "member_expression" && code.is_test(parent)
    })
}
