//! The added lines that start a failed test again. A pass at a later try hides a fault that shows from time to time.

use crate::code::{self, Code, Index, WRAPPERS, below, field};
use crate::git::{self, AddedLine};
use crate::{foreign, verify, work};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::Node;

const KEYS: [&str; 2] = ["retry", "retries"];
const OFF: [&str; 5] = ["0", "false", "null", "undefined", "None"];
/// The next word belongs to the runner before it: `bun test`.
const RUNNERS: [&str; 5] = ["vitest", "playwright", "jest", "pytest", "test"];
const OPTIONS: [&str; 4] = ["--retry", "--retries", "--reruns", "--force-reruns"];
/// The words of a function that a test runner has and that takes no options of a test.
const TAKES_NO_OPTIONS: [&str; 5] = ["extend", "use", "each", "for", "step"];
const XCODE: [&str; 2] = ["retryonfailure", "-retry-tests-on-failure"];
const DART_TESTS: [&str; 7] = [
    "test",
    "group",
    "testWidgets",
    "testGoldens",
    "goldenTest",
    "patrolTest",
    "patrolWidgetTest",
];
const TEST_FOLDERS: [&str; 6] = ["test", "tests", "__tests__", "spec", "e2e", "cypress"];
/// These try a web address again, not a test.
const FETCHERS: [&str; 2] = ["curl", "wget"];
const PYTEST_TABLES: [&str; 4] = [
    "[tool.pytest.ini_options]",
    "[tool.pytest]",
    "[pytest]",
    "[tool:pytest]",
];
const TOOLS: [&str; 4] = ["playwright", "vitest", "vite", "jest"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A file with commands: scripts of a package, a workflow, a shell script.
    Commands,
    Xcode,
    /// `retry = 2` or `retry: 2` at the start of a line.
    Settings,
    Pytest,
    ScriptSettings,
    ScriptTest,
    DartTest,
    PythonTest,
}

fn kind_of(path: &str) -> Option<Kind> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let end = name.rsplit_once('.').map_or("", |(_, end)| end);
    let is_workflow = path.contains(".github/") && matches!(end, "yml" | "yaml");
    let is_settings = (TOOLS.iter().any(|tool| name.starts_with(tool))
        && name.contains(".config."))
        || name.starts_with("vitest.workspace.")
        || name.starts_with("jest.setup.");
    Some(match name {
        "package.json" | "deno.json" | "deno.jsonc" | "Makefile" | "justfile" => Kind::Commands,
        "bunfig.toml" | "dart_test.yaml" => Kind::Settings,
        "pyproject.toml" | "pytest.ini" | ".pytest.ini" | "setup.cfg" | "tox.ini" => Kind::Pytest,
        _ if end == "sh" || is_workflow => Kind::Commands,
        _ if matches!(end, "xctestplan" | "xcscheme") => Kind::Xcode,
        _ if crate::tsc::is_source(path) && is_settings => Kind::ScriptSettings,
        _ if verify::is_test_file(path) => Kind::ScriptTest,
        _ if crate::tsc::is_source(path) && is_in_test_folder(path) => Kind::ScriptTest,
        _ if name.ends_with("_test.dart") => Kind::DartTest,
        _ if end == "py"
            && (name == "conftest.py"
                || name.starts_with("test_")
                || name.ends_with("_test.py")) =>
        {
            Kind::PythonTest
        }
        _ => return None,
    })
}

fn is_in_test_folder(path: &str) -> bool {
    let mut folders = path.split('/').rev().skip(1);
    folders.any(|folder| TEST_FOLDERS.contains(&folder))
}

/// The word of a runner, or its file: `./node_modules/.bin/jest`. A web address can end in the same word.
fn is_runner(word: &str) -> bool {
    let (folder, name) = word.rsplit_once('/').unwrap_or(("", word));
    let is_file = folder.is_empty() || folder.ends_with(".bin") || folder.starts_with('.');
    is_file && RUNNERS.contains(&name)
}

pub(crate) fn added<'l>(root: &Path, lines: &'l [AddedLine]) -> Vec<&'l AddedLine> {
    let mut files: BTreeMap<&str, Vec<&AddedLine>> = BTreeMap::new();
    for line in lines.iter().filter(|line| may_hold(&line.text)) {
        files.entry(&line.path).or_default().push(line);
    }
    let mut found = Vec::new();
    for (path, lines) in files {
        let Some(kind) = kind_of(path) else { continue };
        if work::has_modules_folder(path) || foreign::is_foreign(root, path) {
            continue;
        }
        let bytes = git::read_project_file(root, path).unwrap_or_default();
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        let rows = match kind {
            Kind::ScriptSettings | Kind::ScriptTest | Kind::DartTest => rows_of(path, &text, kind),
            _ => None,
        };
        found.extend(lines.into_iter().filter(|line| match &rows {
            Some(rows) => rows.contains(&(usize::try_from(line.line).unwrap_or(1) - 1)),
            None => is_retry_line(line, &text, kind),
        }));
    }
    found
}

fn may_hold(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    ["retry", "retries", "rerun", "flaky"]
        .iter()
        .any(|word| text.contains(word))
}

/// Without a tree the line alone decides.
fn is_retry_line(line: &AddedLine, file: &str, kind: Kind) -> bool {
    let text = line.text.trim();
    match kind {
        Kind::Commands => has_option(text),
        Kind::Xcode => {
            let text = text.to_ascii_lowercase();
            XCODE.iter().any(|word| text.contains(word)) && !text.contains("false")
        }
        Kind::Settings => is_set(text, "retry"),
        Kind::Pytest => {
            is_set(text, "reruns")
                || !text.starts_with(['#', ';'])
                    && words(text).any(|(word, value)| {
                        ["--reruns", "--force-reruns"].contains(&word) && is_on(value)
                    })
                || is_in_pytest_table(file, line.line)
                    && (is_set(text, "retries")
                        || words(text).any(|(word, value)| word == "--retries" && is_on(value)))
        }
        Kind::PythonTest => text.starts_with("@flaky") || text.contains("mark.flaky"),
        Kind::DartTest if text.contains("@Retry(") => true,
        Kind::ScriptSettings | Kind::ScriptTest | Kind::DartTest => {
            text.contains("jest.retryTimes(") || KEYS.iter().any(|key| is_set(text, key))
        }
    }
}

fn is_on(value: &str) -> bool {
    !value.is_empty() && !OFF.contains(&value.trim())
}

/// Whether the line starts with this key and a value that is not zero.
fn is_set(line: &str, key: &str) -> bool {
    line.strip_prefix(key)
        .map(str::trim_start)
        .and_then(|rest| rest.strip_prefix(['=', ':']))
        .map(|value| value.split(['#', ',']).next().unwrap_or_default())
        .is_some_and(|value| is_on(value.trim()))
}

/// Each option of a line with its value, which stands behind `=` or is the next word.
fn words(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let is_mark = |letter: char| letter.is_whitespace() || "\"'`,[]()\\".contains(letter);
    let all: Vec<&str> = text
        .split(is_mark)
        .filter(|word| !word.is_empty())
        .collect();
    let next: Vec<&str> = all.iter().skip(1).copied().chain([""]).collect();
    all.into_iter().zip(next).map(|(word, next)| {
        let (word, value) = word.split_once('=').unwrap_or((word, next));
        (word, if value.is_empty() { "1" } else { value })
    })
}

/// Whether a command of the line starts a test runner with an option for another try. An option that stands alone in
/// quotes belongs to a list of arguments.
fn has_option(line: &str) -> bool {
    let is_listed = |option: &str| line.contains(&format!("\"{option}"));
    line.split(['|', ';', '&']).any(|command| {
        let mut runs_tests = false;
        let is_fetch = words(command).any(|(word, _)| FETCHERS.contains(&word));
        words(command).any(|(word, value)| {
            runs_tests |= !is_fetch && is_runner(word);
            OPTIONS.contains(&word) && is_on(value) && (runs_tests || is_listed(word))
        })
    })
}

fn is_in_pytest_table(file: &str, line: u32) -> bool {
    let above = usize::try_from(line).unwrap_or(1).saturating_sub(1);
    let above: Vec<&str> = file.lines().take(above).collect();
    let mut heads = above.iter().rev().map(|line| line.trim());
    heads
        .find(|line| line.starts_with('[') && line.contains(']') && !line.contains(['=', ',', '"']))
        .is_some_and(|head| {
            let head = head.split(['#', ';']).next().unwrap_or_default();
            PYTEST_TABLES.contains(&head.trim())
        })
}

/// The rows of the forms that turn another try on. `None`: the grammar does not read the file in full.
fn rows_of(path: &str, text: &str, kind: Kind) -> Option<BTreeSet<usize>> {
    let tree = code::tree(path, text)?;
    let top = tree.root_node();
    let index = Index::new(top, text);
    let code = Code {
        root: top,
        text,
        index: &index,
    };
    let mut rows = BTreeSet::new();
    for node in below(top) {
        let is_retry = match kind {
            Kind::DartTest => is_dart_retry(code, node),
            _ => is_script_retry(code, node, kind),
        };
        if is_retry {
            rows.insert(node.start_position().row);
        }
    }
    Some(rows)
}

fn is_dart_retry(code: Code<'_>, node: Node<'_>) -> bool {
    let said = code.said(node);
    match node.kind() {
        "annotation" | "marker_annotation" => said.starts_with("@Retry("),
        "named_argument" => {
            let is_of_test = || {
                // The call whose own list holds the argument. A constructor and a cascade are none.
                let call = node.parent().and_then(|list| list.parent());
                let call = call.filter(|outer| outer.kind() == "call_expression");
                let called = call.and_then(|call| field(call, "function"));
                called.is_some_and(|called| {
                    let word = code.said(called).split('<').next().unwrap_or_default();
                    // `.test()` is a constructor of the type that the place wants.
                    let is_library = |name: &str| code.text.contains(&format!(" as {name};"));
                    match word.split_once('.') {
                        Some((library, word)) => {
                            !library.is_empty() && DART_TESTS.contains(&word) && is_library(library)
                        }
                        None => DART_TESTS.contains(&word),
                    }
                })
            };
            is_set(said, "retry") && is_of_test()
        }
        _ => false,
    }
}

fn is_script_retry<'t>(code: Code<'t>, node: Node<'t>, kind: Kind) -> bool {
    if node.kind() == "call_expression" {
        return starts_again(code, node);
    }
    let value = match node.kind() {
        "pair" => {
            let key = field(node, "key").map_or("", |key| code.said(key));
            let is_key = KEYS.contains(&key.trim_matches(['"', '\'']));
            field(node, "value").filter(|_| is_key)
        }
        "shorthand_property_identifier" => {
            Some(node).filter(|node| KEYS.contains(&code.said(*node)))
        }
        _ => None,
    };
    let Some(value) = value else { return false };
    let known = code
        .value(value)
        .filter(|_| value.kind().ends_with("identifier"));
    is_on(code.said(known.unwrap_or(value)))
        && (kind == Kind::ScriptSettings
            || node
                .parent()
                .is_some_and(|options| is_given_to_test(code, options)))
}

/// `jest.retryTimes(2)`, and `this.retries(2)` of Mocha.
fn starts_again<'t>(code: Code<'t>, call: Node<'t>) -> bool {
    let Some(called) = field(call, "function").filter(|one| one.kind() == "member_expression")
    else {
        return false;
    };
    let is_counted = || {
        let count = code::arguments(call).first().copied();
        count.is_some_and(|count| is_on(code.said(count)))
    };
    let object = field(called, "object");
    match code.property(called) {
        Some("retryTimes") => is_counted(),
        Some("retries") => {
            is_counted()
                && object.is_some_and(|object| code.said(object) == "this" || code.is_test(object))
        }
        _ => false,
    }
}

/// Whether the object is an argument of a test call, itself or by the name that it has.
fn is_given_to_test<'t>(code: Code<'t>, options: Node<'t>) -> bool {
    let mut outer = options;
    while let Some(parent) = outer.parent().filter(|one| WRAPPERS.contains(&one.kind())) {
        outer = parent;
    }
    let Some(parent) = outer.parent() else {
        return false;
    };
    match parent.kind() {
        "arguments" => parent
            .parent()
            .and_then(|call| field(call, "function"))
            .is_some_and(|called| takes_options(code, called)),
        "variable_declarator" => field(parent, "name").is_some_and(|name| {
            let uses = code.uses(parent, name);
            uses.into_iter().any(|one| is_argument_of_test(code, one))
        }),
        _ => false,
    }
}

fn is_argument_of_test<'t>(code: Code<'t>, name: Node<'t>) -> bool {
    name.parent()
        .filter(|parent| parent.kind() == "arguments")
        .and_then(|list| field(list.parent()?, "function"))
        .is_some_and(|called| takes_options(code, called))
}

fn takes_options<'t>(code: Code<'t>, called: Node<'t>) -> bool {
    let is_other = called.kind() == "member_expression"
        && code
            .property(called)
            .is_some_and(|word| TAKES_NO_OPTIONS.contains(&word));
    !is_other && code.is_test(called)
}

#[cfg(test)]
mod tests {
    use super::added;
    use crate::git::AddedLine;
    use crate::work::TempFolder;
    use std::fs;

    /// The lines of the file, counted from 1, that turn another try on.
    fn found(path: &str, text: &str) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
        let folder = TempFolder::create("hard-eng-retries").map_err(|error| error.0)?;
        let place = folder.path().join(path);
        fs::create_dir_all(place.parent().ok_or("a file has a folder")?)?;
        fs::write(place, text)?;
        let lines: Vec<AddedLine> = (1..)
            .zip(text.lines())
            .map(|(line, text)| AddedLine {
                path: path.to_owned(),
                line,
                text: text.to_owned(),
            })
            .collect();
        Ok(added(folder.path(), &lines)
            .iter()
            .map(|line| line.line)
            .collect())
    }

    #[test]
    fn each_form_that_starts_a_failed_test_again_is_found() -> Result<(), Box<dyn std::error::Error>>
    {
        for (path, line) in [
            ("a.test.ts", "test('a', () => {}, { retry: 5 });"),
            (
                "a.test.ts",
                "test('a', { timeout: 9, 'retry': 2 }, () => {});",
            ),
            ("a.spec.ts", "test.describe.configure({ retries: 2 });"),
            (
                "a.test.ts",
                "const o = { retry: 3 }; test('a', () => {}, o);",
            ),
            (
                "a.test.ts",
                "const retry = 3; test('a', () => {}, { retry });",
            ),
            (
                "a.test.ts",
                "test('a', () => {}, { retry: process.env.CI ? 2 : 0 });",
            ),
            (
                "a.test.ts",
                "test.each([1])('a %d', () => {}, { retry: 1 } as const);",
            ),
            ("a.test.ts", "jest.retryTimes(3);"),
            (
                "a.test.js",
                "describe('a', function () { this.retries(2); });",
            ),
            ("jest.setup.ts", "jest.retryTimes(3);"),
            ("test/setup.ts", "jest.retryTimes(3);"),
            ("scripts/t.sh", "node_modules/.bin/jest --retry 2"),
            (
                "test/a_test.dart",
                "import 'package:test/test.dart' as t; void main() { t.test('a', () {}, retry: 1); }",
            ),
            (
                "playwright.config.ts",
                "export default { retries: process.env.CI ? 2 : 0 };",
            ),
            ("vitest.config.ts", "export default { test: { retry: 2 } };"),
            (
                "package.json",
                "{\"scripts\":{\"test\":\"bun test --retry 3\"}}",
            ),
            (
                "package.json",
                "{\"scripts\":{\"e2e\":\"lint && playwright test --retries=2\"}}",
            ),
            (
                ".github/workflows/ci.yml",
                "      - run: bunx vitest run --retry=3",
            ),
            ("scripts/t.sh", "bun test \"--retry\" 2"),
            ("bunfig.toml", "retry = 2"),
            ("dart_test.yaml", "  retry: 3"),
            (
                "test/a_test.dart",
                "void main() { test('a', () {}, retry: 3); }",
            ),
            (
                "test/a_test.dart",
                "void main() { group('a', () {}, retry: 1); }",
            ),
            (
                "test/a_test.dart",
                "void main() { group('a', () { test('b', () { f(const A(retry: true)); }, retry: 2); }); }",
            ),
            (
                "test/a_test.dart",
                "void main() { testWidgets('a', (t) async { h..handle(e, retry: true); }, retry: 1); }",
            ),
            ("test/a_test.dart", "@Retry(2)\nimport 'a.dart';"),
            ("tests/test_a.py", "@pytest.mark.flaky(reruns=3)"),
            ("pyproject.toml", "addopts = \"--reruns 3\""),
            (
                "App.xctestplan",
                "\"testRepetitionMode\" : \"retryOnFailure\"",
            ),
        ] {
            assert_eq!(found(path, line)?, [1], "{path}: {line}");
        }
        assert_eq!(found("setup.cfg", "[tool:pytest]\nretries = 2")?, [2]);
        Ok(())
    }

    #[test]
    fn a_retry_of_the_product_and_a_retry_that_is_off_are_none()
    -> Result<(), Box<dyn std::error::Error>> {
        for (path, line) in [
            (
                "a.test.ts",
                "test('a', () => { load({ retry: 5 }); }, { retry: 0 });",
            ),
            (
                "a.test.ts",
                "const o = { retries: 3 }; test('a', () => { load(o); });",
            ),
            ("a.test.ts", "const it2 = test.extend({ retry: 3 });"),
            ("a.test.ts", "test.each([{ retry: 3 }])('a', () => {});"),
            ("a.test.ts", "expect(calls).toEqual({ retries: 2 });"),
            ("a.test.ts", "// { retry: 3 }"),
            ("a.test.ts", "jest.retryTimes(0);"),
            ("src/load.ts", "load({ retry: 5 });"),
            ("next.config.ts", "export default { retries: 2 };"),
            (
                "package.json",
                "{\"dependencies\":{\"async-retry\":\"1.3.3\"}}",
            ),
            (
                "package.json",
                "{\"scripts\":{\"test\":\"bun test && curl --retry 3 a\"}}",
            ),
            (
                "package.json",
                "{\"scripts\":{\"test\":\"bun test --retry 0\"}}",
            ),
            (
                ".github/workflows/ci.yml",
                "      - run: curl --retry 3 https://a.test",
            ),
            (".github/workflows/ci.yml", "          retries: 3"),
            (
                "test/a_test.dart",
                "void main() { test('a', () { load(retry: 3); }); }",
            ),
            (
                "test/a_test.dart",
                "void main() { test('a', () {}, retry: 0); }",
            ),
            ("lib/a.dart", "final a = load(retry: 3);"),
            (
                "test/a_test.dart",
                "final a = ProviderContainer.test(retry: (_, __) => null);",
            ),
            ("test/a_test.dart", "final a = createTest(retry: 3);"),
            (
                "test/a_test.dart",
                "ProviderContainer make() => .test(retry: noRetry);",
            ),
            (
                "test/a_test.dart",
                "void main() { test('a', () { f({const A(): const .new(retry: true)}); }); }",
            ),
            (
                "test/a_test.dart",
                "void main() { test('a', () { f(.new(retry: true)); }); }",
            ),
            (
                "test/a_test.dart",
                "void main() { testWidgets('a', (t) async { await t.pumpWidget(const Panel(retry: true)); }); }",
            ),
            (
                "test/a_test.dart",
                "void main() { test('a', () { new Panel(retry: true); }); }",
            ),
            (
                "test/a_test.dart",
                "void main() { test('a', () { f(Panel<int>.of(retry: true)); }); }",
            ),
            (
                "test/a_test.dart",
                "void main() { test('a', () { handler..handle(error, retry: true); }); }",
            ),
            ("test/fake.ts", "export const load = { retry: 5 };"),
            ("scripts/t.sh", "curl \"$BASE/api/test\" --retry 3"),
            ("scripts/t.sh", "curl https://a.test/jest --retry 3"),
            ("tests/test_a.py", "def test_flaky_network(): ..."),
            ("pyproject.toml", "retries = 3"),
            ("pyproject.toml", "# addopts = \"--reruns 3\""),
        ] {
            assert_eq!(found(path, line)?, [0_u32; 0], "{path}: {line}");
        }
        Ok(())
    }
}
