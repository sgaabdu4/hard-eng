//! Which lines of a Python file need a test: not a comment, not the settings of a tool, not a step of a database migration.

use super::python::{OwnTests, own_tests};
use super::{is_generated, text_of};
use crate::git::{self, TreeHasher};
use crate::work::{CheckError, Loaded};
use ast_grep_core::AstGrep;
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use globset::Glob;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Only its tool reads such a file.
const TOOL_SETTINGS: [&str; 2] = ["conftest.py", "gunicorn.conf.py"];
/// Such a name says too little, so the file has to name its tool as well.
const TOOL_FILES: [(&str, &[&str]); 5] = [
    ("env.py", &["from alembic import context"]),
    ("hatch_build.py", &["hatchling"]),
    ("manage.py", &["execute_from_command_line"]),
    ("noxfile.py", &["nox"]),
    ("setup.py", &["setuptools", "distutils", "skbuild"]),
];
/// Sphinx reads `conf.py` in one of these folders.
const DOCUMENTS: [&str; 3] = ["doc", "docs", "documentation"];
/// Each makes a name for a type and does nothing else.
const TYPE_MAKERS: [&str; 5] = [
    "NewType",
    "ParamSpec",
    "TypeAliasType",
    "TypeVar",
    "TypeVarTuple",
];
/// A decorator that adds no code of the project to a class or a function.
const TYPE_MARKS: [&str; 5] = [
    "abstractmethod",
    "final",
    "overload",
    "property",
    "runtime_checkable",
];

type Node<'r> = ast_grep_core::Node<'r, StrDoc<SupportLang>>;

/// Each new app of Django gets a file of this name, often with no test in it.
const DJANGO_TESTS: &str = "tests";

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub(crate) fn is_test_file(path: &str) -> bool {
    let stem = name_of(path).strip_suffix(".py");
    stem.is_some_and(|stem| {
        stem.starts_with("test_") || stem.ends_with("_test") || stem == DJANGO_TESTS
    })
}

/// Whether a pattern of `python_files` fits, as pytest reads it.
fn fits(pattern: &str, path: &str) -> bool {
    let (pattern, path) = if pattern.contains('/') {
        (format!("**/{pattern}"), path)
    } else {
        (pattern.to_owned(), name_of(path))
    };
    Glob::new(&pattern).is_ok_and(|glob| glob.compile_matcher().is_match(path))
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn is_inside(folder: &str, places: &[String], path: &str) -> bool {
    let rest = Path::new(path).strip_prefix(folder);
    let is_in = |rest: &Path| {
        let mut places = places.iter();
        places.any(|one| rest.starts_with(one.trim_start_matches("./")) || one.contains('*'))
    };
    rest.is_ok_and(is_in)
}

/// A name alone makes no test: code can have it too. With no folders for tests, a pattern for each file, such as `*.py`, counts only where the path says test.
fn is_own_test(root: &Path, own: &OwnTests, path: &str) -> bool {
    if !path.ends_with(".py") || ["conftest.py", "__init__.py"].contains(&name_of(path)) {
        return false;
    }
    let is_for_all = |one: &String| fits(one, "a.py") && fits(one, "z.py");
    let says_test = || {
        let mut words = path.split(|one: char| !one.is_ascii_alphanumeric());
        words.any(|word| word == "test" || word == "tests")
    };
    let is_there = |one: &String| {
        if own.places.is_empty() {
            !is_for_all(one) || says_test()
        } else {
            is_inside(&own.folder, &own.places, path)
        }
    };
    let mut names = own.names.iter();
    names.any(|one| fits(one, path) && is_there(one)) && has_test(root, path)
}

/// A test file by the usual names or by those that the project gives.
pub(super) fn is_named_test(root: &Path, path: &str) -> bool {
    is_test_file(path) || is_own_test(root, &own_tests(root, folder_of(path)), path)
}

/// The test files among these, with the settings of each folder read once.
pub(super) fn named_tests(root: &Path, paths: &[String]) -> Vec<String> {
    let mut all = BTreeMap::new();
    let is_test = |path: &&String| {
        let folder = folder_of(path);
        let own = all.entry(folder.to_owned());
        is_test_file(path)
            || is_own_test(root, own.or_insert_with(|| own_tests(root, folder)), path)
    };
    paths.iter().filter(is_test).cloned().collect()
}

/// A script with the name of a test, such as `scripts/test_email.py`, that the settings of pytest leave out, or a `tests.py` with no test. pytest never starts it, and starting it can do anything.
pub(super) fn is_script(root: &Path, folder: &str, places: &[String], path: &str) -> bool {
    let can_be_script =
        name_of(path) == "tests.py" || !places.is_empty() && !is_inside(folder, places, path);
    can_be_script && !has_test(root, path)
}

pub(super) fn has_test(root: &Path, path: &str) -> bool {
    let Some(text) = text_of(root, path) else {
        return true;
    };
    let tree = AstGrep::new(text, SupportLang::Python);
    let is_test =
        |name: &str| name.to_ascii_lowercase().starts_with("test") || name.ends_with("Test");
    let names = |one: &Node<'_>, field: &str| {
        one.field(field)
            .is_some_and(|name| is_test(&last_word(&name)))
    };
    tree.root().dfs().any(|one| match one.kind().as_ref() {
        "function_definition" | "class_definition" => names(&one, "name"),
        "wildcard_import" => true,
        "import_from_statement" => one.field_children("name").any(|name| is_test(&name.text())),
        _ => false,
    })
}

/// The settings of a tool, as `eslint.config.js` in JavaScript.
pub(super) fn is_settings(root: &Path, path: &str) -> bool {
    let mut folders = path.split('/').rev().skip(1);
    let tool = TOOL_FILES.iter().find(|(name, _)| *name == name_of(path));
    let names_tool = |words: &[&str]| {
        let text = text_of(root, path).unwrap_or_default();
        words.iter().any(|word| text.contains(word))
    };
    tool.is_some_and(|(_, words)| names_tool(words))
        || TOOL_SETTINGS.contains(&name_of(path))
        || name_of(path) == "conf.py" && folders.any(|one| DOCUMENTS.contains(&one))
}

/// A test must reach the lines of this file.
pub(super) fn is_code(root: &Path, path: &str) -> bool {
    path.ends_with(".py")
        && !is_named_test(root, path)
        && !is_settings(root, path)
        && !is_generated(root, path)
}

/// The tool whose program runs the steps of this file, by the place of the file and by its own names.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Migration {
    Alembic,
    Django,
}

fn migration_of(path: &str, root: &Node<'_>) -> Option<Migration> {
    let folder = path.rsplit('/').nth(1)?;
    let sets = |name: &str| {
        root.children()
            .filter_map(|one| one.child(0))
            .filter(|one| one.kind() == "assignment")
            .any(|one| one.field("left").is_some_and(|left| left.text() == name))
    };
    let is_migration = |one: Node<'_>| {
        one.field("name")
            .is_some_and(|name| name.text() == "Migration")
    };
    if sets("revision") && sets("down_revision") {
        return Some(Migration::Alembic);
    }
    (folder == "migrations" && root.children().any(is_migration)).then_some(Migration::Django)
}

/// The tool itself runs these parts of a migration. The other functions of the file are code like each other.
fn is_step(migration: Migration, node: &Node<'_>) -> bool {
    let definition = node.field("definition");
    let own = definition.as_ref().unwrap_or(node);
    let Some(name) = own.field("name").filter(|_| is_definition(own)) else {
        return true;
    };
    match migration {
        Migration::Alembic => ["upgrade", "downgrade"].contains(&name.text().as_ref()),
        Migration::Django => name.text() == "Migration",
    }
}

fn is_definition(node: &Node<'_>) -> bool {
    ["class_definition", "function_definition"].contains(&node.kind().as_ref())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Arm {
    Lambda,
    /// One side of an `if ... else` in an expression, with no other part of it on its line.
    Side,
}

pub(super) struct Code {
    /// Each line with code, and the line on which its statement starts. A comment and a text of its own are no code.
    pub(super) lines: BTreeMap<u32, u32>,
    /// The parts of longer statements that can be left out when the statement runs, by the line of each.
    pub(super) arms: BTreeMap<u32, Arm>,
    /// The file only names types, so nothing in it can run wrong.
    pub(super) has_only_types: bool,
    /// No test is asked for its steps.
    pub(super) is_migration: bool,
}

fn add(node: &Node<'_>, start: u32, lines: &mut BTreeMap<u32, u32>) {
    let kind = node.kind();
    if kind == "comment" || is_own_text(node) {
        return;
    }
    let number = |line: usize| u32::try_from(line + 1).unwrap_or(u32::MAX);
    let first = number(node.start_pos().line());
    let start = if kind.ends_with("_statement") || kind.ends_with("_definition") {
        first
    } else {
        start
    };
    if node.is_leaf() {
        for line in first..=number(node.end_pos().line()) {
            lines.entry(line).or_insert(start);
        }
    }
    for child in node.children() {
        add(&child, start, lines);
    }
}

/// A `try` or `if` with an import and at most 3 other lines, such as `try: import yaml` with `yaml = None` below `except ImportError`.
fn guards_imports(node: &Node<'_>) -> bool {
    let long = |one: &Node<'_>| one.end_pos().line() - one.start_pos().line() + 1;
    let imports: usize = node
        .dfs()
        .filter(|one| ["import_statement", "import_from_statement"].contains(&one.kind().as_ref()))
        .map(|one| long(&one))
        .sum();
    imports > 0 && long(node) <= imports + 3
}

/// The lines that do something. Files can start in the same way, and two functions can take the same parameters, with nothing that one place could own.
pub(super) fn working_lines(text: &str) -> BTreeSet<u32> {
    let tree = AstGrep::new(text, SupportLang::Python);
    let mut lines = BTreeSet::new();
    let mut open = vec![tree.root()];
    while let Some(node) = open.pop() {
        let kind = node.kind();
        let is_text =
            kind == "expression_statement" && node.children().all(|child| child.kind() == "string");
        let guard = ["try_statement", "if_statement"].contains(&kind.as_ref());
        if is_text || kind == "comment" || kind.contains("import") {
            continue;
        }
        if guard && guards_imports(&node) {
            continue;
        }
        if ["function_definition", "class_definition"].contains(&kind.as_ref()) {
            open.extend(node.field("body"));
            continue;
        }
        if node.is_leaf() {
            let line = |line: usize| u32::try_from(line + 1).unwrap_or(u32::MAX);
            lines.extend(line(node.start_pos().line())..=line(node.end_pos().line()));
        }
        open.extend(node.children());
    }
    lines
}

fn arms(top: &Node<'_>, lines: &BTreeMap<u32, u32>) -> BTreeMap<u32, Arm> {
    let first = |one: &Node<'_>| u32::try_from(one.start_pos().line() + 1).unwrap_or(u32::MAX);
    let last = |one: &Node<'_>| u32::try_from(one.end_pos().line() + 1).unwrap_or(u32::MAX);
    let mut found = BTreeMap::new();
    for one in top.dfs() {
        if one.kind() == "lambda" {
            found.insert(first(&one), Arm::Lambda);
        } else if one.kind() == "conditional_expression" {
            let parts: Vec<Node<'_>> = one.children().filter(|part| part.is_named()).collect();
            let [yes, asked, no] = parts.as_slice() else {
                continue;
            };
            if last(yes) < first(asked) {
                found.entry(first(yes)).or_insert(Arm::Side);
            }
            if last(asked) < first(no) {
                found.entry(first(no)).or_insert(Arm::Side);
            }
        }
    }
    found.retain(|line, _| lines.get(line).is_some_and(|start| start != line));
    found
}

fn inner<'r>(node: &Node<'r>) -> Vec<Node<'r>> {
    let parts = node.children();
    parts
        .filter(|one| one.is_named() && one.kind() != "comment")
        .collect()
}

/// A text of its own, which Python reads and drops.
fn is_own_text(node: &Node<'_>) -> bool {
    node.kind() == "expression_statement" && node.children().all(|child| child.kind() == "string")
}

/// `if __name__ == "__main__":`, which holds only when Python starts the file itself, never in a test that loads it.
fn is_start(node: &Node<'_>) -> bool {
    let Some(mut asked) = node
        .field("condition")
        .filter(|_| node.kind() == "if_statement")
    else {
        return false;
    };
    while asked.kind() == "parenthesized_expression"
        && let Some(one) = inner(&asked).pop()
    {
        asked = one;
    }
    let is_name = |one: &Node<'_>| one.text() == "__name__";
    let is_main = |one: &Node<'_>| {
        one.kind() == "string" && one.text().trim_matches(['"', '\'']) == "__main__"
    };
    let is_equal = asked.children().any(|one| one.text() == "==");
    let sides = inner(&asked);
    asked.kind() == "comparison_operator"
        && is_equal
        && matches!(sides.as_slice(), [one, other]
            if is_name(one) && is_main(other) || is_main(one) && is_name(other))
}

/// The parts of a start that need a test. One call that hands on what is there needs none, and all other code belongs in a function.
fn started<'r>(node: &Node<'r>) -> Vec<Node<'r>> {
    let parts = node.children();
    let parts: Vec<Node<'r>> = parts
        .filter(|one| ["block", "elif_clause", "else_clause"].contains(&one.kind().as_ref()))
        .collect();
    let steps = |body: &Node<'r>| -> Vec<Node<'r>> {
        let steps = inner(body).into_iter();
        steps.filter(|one| !is_own_text(one)).collect()
    };
    if let [body] = parts.as_slice()
        && let [only] = steps(body).as_slice()
        && let [value] = inner(only).as_slice()
    {
        let is_exit = || {
            let called = value.field("function");
            called.is_some_and(|called| called.text() == "SystemExit")
        };
        let is_statement = match only.kind().as_ref() {
            "expression_statement" => true,
            "raise_statement" => is_exit(),
            _ => false,
        };
        let awaited = Some(value.clone()).filter(|one| one.kind() == "await");
        let call = awaited.and_then(|one| inner(&one).pop());
        let is_call = call.as_ref().unwrap_or(value).kind() == "call";
        if is_statement && is_call && hands_on(value) {
            return Vec::new();
        }
    }
    parts
}

/// A value with no logic in it: `main(sys.argv[1:])`.
fn hands_on(node: &Node<'_>) -> bool {
    match node.kind().as_ref() {
        "identifier" | "integer" | "float" | "true" | "false" | "none" | "ellipsis" => true,
        "string" => !node.dfs().any(|part| part.kind() == "interpolation"),
        "unary_operator" => node
            .field("argument")
            .is_some_and(|one| ["integer", "float"].contains(&one.kind().as_ref())),
        "keyword_argument" => node.field("value").is_some_and(|one| hands_on(&one)),
        "argument_list"
        | "attribute"
        | "await"
        | "call"
        | "concatenated_string"
        | "dictionary"
        | "list"
        | "pair"
        | "parenthesized_expression"
        | "set"
        | "slice"
        | "subscript"
        | "tuple" => inner(node).iter().all(hands_on),
        _ => false,
    }
}

pub(super) fn code_of(root: &Path, path: &str) -> Option<Code> {
    let tree = AstGrep::new(text_of(root, path)?, SupportLang::Python);
    let top = tree.root();
    let migration = migration_of(path, &top);
    let mut lines = BTreeMap::new();
    let owed = |one: &Node<'_>| migration.is_none_or(|migration| !is_step(migration, one));
    for child in top.children().filter(owed) {
        if is_start(&child) {
            for part in started(&child) {
                add(&part, 1, &mut lines);
            }
        } else {
            add(&child, 1, &mut lines);
        }
    }
    Some(Code {
        arms: arms(&top, &lines),
        lines,
        has_only_types: top.children().all(|one| is_type(&one, false)),
        is_migration: migration.is_some(),
    })
}

/// The last word of `typing.TypeVar`.
fn last_word(node: &Node<'_>) -> String {
    let text = node.text();
    text.rsplit('.').next().unwrap_or_default().to_owned()
}

/// The right side of `Name = ...` names a type: `int | None`, `dict[str, int]`, `TypeVar("T")`.
fn makes_type(node: &Node<'_>) -> bool {
    match node.kind().as_ref() {
        "binary_operator" => {
            let sides = [node.field("left"), node.field("right")];
            node.field("operator").is_some_and(|one| one.text() == "|")
                && sides.into_iter().flatten().all(|one| makes_type(&one))
        }
        "none" => true,
        "identifier" | "attribute" => {
            let name = last_word(node);
            let is_class = name.starts_with(|first: char| first.is_ascii_uppercase())
                && name.contains(|one: char| one.is_ascii_lowercase());
            is_class || ["bool", "bytes", "float", "int", "object", "str"].contains(&name.as_str())
        }
        "subscript" => node.field("value").is_some_and(|value| {
            let holders = ["dict", "frozenset", "list", "set", "tuple", "type"];
            makes_type(&value) || holders.contains(&value.text().as_ref())
        }),
        "call" => node
            .field("function")
            .is_some_and(|name| TYPE_MAKERS.contains(&last_word(&name).as_str())),
        _ => false,
    }
}

/// A child class writes the methods of such a class.
const OPEN_CLASSES: [&str; 3] = ["ABC", "ABCMeta", "Protocol"];

fn has_parent(node: &Node<'_>, is_wanted: impl Fn(&str) -> bool) -> bool {
    node.field("superclasses").is_some_and(|parents| {
        let mut words = parents.dfs().filter(|one| one.kind() == "identifier");
        words.any(|word| is_wanted(&word.text()))
    })
}

fn is_class_of_types(node: &Node<'_>) -> bool {
    let is_open = has_parent(node, |name| OPEN_CLASSES.contains(&name));
    let is_choice = has_parent(node, |name| {
        name.ends_with("Enum") || name.ends_with("Flag")
    });
    let is_part = |one: Node<'_>| is_type(&one, is_open) || is_choice && is_fixed(&one);
    node.field("body")
        .is_some_and(|body| body.children().all(is_part))
}

/// `NAME = "text"`, `NAME = 1` or `NAME = auto()`.
fn is_fixed(node: &Node<'_>) -> bool {
    let is_value = |right: Node<'_>| match right.kind().as_ref() {
        "string" => !right.dfs().any(|part| part.kind() == "interpolation"),
        "integer" => true,
        "call" => right
            .field("function")
            .is_some_and(|name| last_word(&name) == "auto"),
        _ => false,
    };
    node.children()
        .all(|one| one.kind() == "assignment" && one.field("right").is_some_and(is_value))
}

/// `__all__ = ["Name"]`
fn is_list_of_names(node: &Node<'_>) -> bool {
    let is_all = |left: Node<'_>| left.text() == "__all__";
    let is_list = |right: Node<'_>| {
        ["list", "tuple"].contains(&right.kind().as_ref())
            && right
                .children()
                .filter(|one| one.is_named())
                .all(|one| one.kind() == "string")
    };
    node.field("left").is_some_and(is_all) && node.field("right").is_some_and(is_list)
}

/// The statement does nothing but name a type. `is_open` says that its empty methods are written by another class.
fn is_type(node: &Node<'_>, is_open: bool) -> bool {
    match node.kind().as_ref() {
        "comment"
        | "import_statement"
        | "import_from_statement"
        | "future_import_statement"
        | "pass_statement"
        | "type_alias_statement" => true,
        "expression_statement" => node.children().all(|one| match one.kind().as_ref() {
            "string" | "ellipsis" => true,
            "assignment" => {
                is_list_of_names(&one) || one.field("right").is_none_or(|right| makes_type(&right))
            }
            _ => false,
        }),
        "if_statement" => {
            let is_checking = |one: Node<'_>| last_word(&one) == "TYPE_CHECKING";
            node.field("condition").is_some_and(is_checking) && node.field("alternative").is_none()
        }
        "class_definition" => is_class_of_types(node),
        "function_definition" if !is_open => false,
        "function_definition" => node.field("body").is_some_and(|body| {
            let is_empty = |one: Node<'_>| {
                one.kind() == "pass_statement"
                    || one.kind() == "comment"
                    || one.kind() == "expression_statement"
                        && one
                            .children()
                            .all(|part| ["string", "ellipsis"].contains(&part.kind().as_ref()))
            };
            body.children().all(is_empty)
        }),
        "decorated_definition" => {
            let is_mark = |one: &Node<'_>| {
                let name = one.child(1).map(|name| last_word(&name));
                let is_data = one.text().trim_start_matches('@').starts_with("dataclass");
                is_data || name.is_some_and(|name| TYPE_MARKS.contains(&name.as_str()))
            };
            let marks: Vec<Node<'_>> = node
                .children()
                .filter(|one| one.kind() == "decorator")
                .collect();
            let leaves_open = |one: &Node<'_>| {
                let name = one.child(1).map(|name| last_word(&name));
                name.is_some_and(|name| ["abstractmethod", "overload"].contains(&name.as_str()))
            };
            let is_open = is_open || marks.iter().any(leaves_open);
            marks.iter().all(is_mark)
                && node
                    .field("definition")
                    .is_some_and(|one| is_type(&one, is_open))
        }
        _ => false,
    }
}

/// The lines that are new in each file that came from another path. A move alone owes no test.
pub(super) fn moved(
    loaded: &Loaded,
    files: &[String],
    is_one: fn(&str) -> bool,
) -> Result<BTreeMap<String, BTreeSet<u32>>, CheckError> {
    let is_new = |path: &&String| !loaded.base_files.contains(path);
    let new: BTreeSet<&str> = files.iter().filter(is_new).map(String::as_str).collect();
    let has_left = |change: &git::Change| change.deleted && is_one(&change.path);
    if new.is_empty() || !loaded.changes.iter().any(has_left) {
        return Ok(BTreeMap::new());
    }
    let tree = TreeHasher::new(&loaded.root).hash()?;
    let from = git::renamed(&loaded.root, &loaded.base, &tree, &new)?;
    Ok(from
        .into_iter()
        .filter_map(|(file, (_, before))| {
            let lines = git::inserted_lines(&before?, &text_of(&loaded.root, &file)?);
            Some((file, lines))
        })
        .collect())
}
