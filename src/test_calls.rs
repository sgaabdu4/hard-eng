mod python;

use crate::code;
use crate::design_parts;
use crate::verify;
use std::collections::BTreeSet;
use std::ops::Range;
use tree_sitter::{Node, Parser, Tree};

/// Stands between the titles of the groups and the title of the test, as in a report of the runner.
const GROUP: &str = " > ";

pub(crate) const MODIFIERS: [&str; 9] = [
    "only",
    "skip",
    "todo",
    "failing",
    "concurrent",
    "serial",
    "if",
    "skipIf",
    "todoIf",
];

const DENO: &str = "Deno";
const ON_A_DEVICE: &str = "integration_test";

/// Whether a row of a criteria file can name a test of this file.
pub(crate) fn is_test_file(path: &str) -> bool {
    runner(path).is_some()
}

/// What starts the tests of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Runner {
    Bun,
    Dart,
    Pytest,
}

pub(crate) fn runner(path: &str) -> Option<Runner> {
    if verify::is_test_file(path) {
        Some(Runner::Bun)
    } else if is_dart(path) {
        Some(Runner::Dart)
    } else {
        crate::languages::is_python_test(path).then_some(Runner::Pytest)
    }
}

/// Kinds of files that `runner` knows by their names, and kinds that hold no test in any language.
const NO_OTHER_TEST: &[&str] = &[
    "dart",
    "py",
    "md",
    "mdx",
    "txt",
    "json",
    "jsonc",
    "yaml",
    "yml",
    "toml",
    "lock",
    "html",
    "css",
    "scss",
    "xml",
    "csv",
    "svg",
    "png",
    "jpg",
    "pdf",
    "snap",
    "vue",
    "svelte",
    "astro",
    "ipynb",
    "pyi",
    "ini",
    "cfg",
    "conf",
    "env",
    "properties",
    "graphql",
    "gql",
    "proto",
    "prisma",
    "markdown",
    "rst",
    "adoc",
    "log",
    "htm",
    "less",
    "sass",
    "plist",
    "arb",
    "tsv",
    "gif",
    "jpeg",
    "webp",
    "ico",
    "patch",
    "diff",
];

/// Whether the file can hold tests in a language that nothing here reads, such as Rust, Swift or Go.
pub(crate) fn is_unread(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let kind = name.rsplit_once('.').map(|(_, kind)| kind.to_lowercase());
    !is_test_file(path)
        && !name.starts_with('.')
        && !crate::tsc::is_source(&name.to_lowercase())
        && kind.is_some_and(|kind| !NO_OTHER_TEST.contains(&kind.as_str()))
}

/// Whether a text holds the name as a whole word. For a language with no reader nothing more is known.
pub(crate) fn has_name(source: &str, name: &str) -> bool {
    let goes_on =
        |letter: Option<char>| letter.is_some_and(|one| one.is_alphanumeric() || one == '_');
    source.match_indices(name).any(|(at, found)| {
        let before = source.get(..at).and_then(|text| text.chars().next_back());
        let after = source
            .get(at + found.len()..)
            .and_then(|text| text.chars().next());
        !goes_on(before) && !goes_on(after)
    })
}

fn is_dart(path: &str) -> bool {
    let mut folders = path.split('/').rev().skip(1);
    path.ends_with("_test.dart") && folders.any(|part| ["test", ON_A_DEVICE].contains(&part))
}

/// Flutter runs such a test in the app itself, on a phone, an emulator or a desktop.
pub(crate) fn needs_a_device(path: &str) -> bool {
    is_dart(path) && path.split('/').any(|part| part == ON_A_DEVICE)
}

/// The names of the calls that hold a test or a group.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Words {
    Script,
    Dart,
}

impl Words {
    fn of(file: &str) -> Words {
        if is_dart(file) {
            Words::Dart
        } else {
            Words::Script
        }
    }

    fn is_test(self, word: &str) -> bool {
        match self {
            Words::Script => ["test", "it"].contains(&word),
            // `testWidgets`, `testGoldens`, `blocTest`.
            Words::Dart => {
                let rest = word.strip_prefix("test");
                rest.is_some_and(|rest| !rest.starts_with(char::is_lowercase))
                    || word.ends_with("Test")
            }
        }
    }

    fn group(self) -> &'static str {
        match self {
            Words::Script => "describe",
            Words::Dart => "group",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Calls<'a> {
    None,
    /// The text of the call.
    One(&'a str),
    /// `test.failing`: the runner turns the result of the test round.
    Failing,
    Several,
}

struct Call<'a> {
    text: &'a str,
    /// In `text`, with its quotes.
    title: Range<usize>,
    is_failing: bool,
    /// Its start in the file.
    start: usize,
    /// With the titles of its groups. `None`: one of them is no literal text.
    path: Option<String>,
    /// It stands at the top of the file or directly in groups, so each run of the file registers it.
    is_plain: bool,
}

/// The `test` and `it` calls that `name` names: by the literal title, or by the literal titles of every group
/// around it and its own, with ` > ` between them. A title goes before groups. `Err`: the file does not parse.
pub fn named<'a>(file: &str, source: &'a str, name: &str) -> Result<Calls<'a>, NotParsed> {
    Ok(match found(file, source, name)?.as_slice() {
        [] => Calls::None,
        [call] if call.is_failing => Calls::Failing,
        [call] => Calls::One(call.text),
        _ => Calls::Several,
    })
}

/// Whether the one test that a name means is a `Deno.test`, which nothing but Deno can start.
pub(crate) fn is_of_deno(file: &str, source: &str, name: &str) -> bool {
    let calls = found(file, source, name).unwrap_or_default();
    matches!(calls.as_slice(), [call] if call.text.starts_with(DENO))
}

/// The text of the one call that `name` names, without its title.
pub(crate) fn untitled(file: &str, source: &str, name: &str) -> Option<String> {
    let calls = found(file, source, name).ok()?;
    let [call] = calls.as_slice() else {
        return None;
    };
    let after = call.text.get(call.title.end..)?;
    Some(format!("{}{after}", call.text.get(..call.title.start)?))
}

/// The name of the one test of `then` whose text, without its title, is that of the test `name` of `now`, when that
/// test has another title there.
pub(crate) fn earlier_title(file: &str, then: &str, now: &str, name: &str) -> Option<String> {
    let calls = found(file, now, name).ok()?;
    let [call] = calls.as_slice() else {
        return None;
    };
    let (before, after) = (
        call.text.get(..call.title.start)?,
        call.text.get(call.title.end..)?,
    );
    let body = format!("{before}{after}");
    let groups = name.strip_suffix(own_title(name)).unwrap_or_default();
    let mut titles = BTreeSet::new();
    for (at, _) in then.match_indices(before) {
        let rest = then.get(at + before.len()..)?;
        let Some(end) = rest.find(after) else {
            continue;
        };
        let title = rest.get(..end)?;
        let title = title.trim_matches(|one| ['"', '\'', '`'].contains(&one));
        if title.is_empty() || title.contains('\n') || title == own_title(name) {
            continue;
        }
        let old = format!("{groups}{title}");
        if untitled(file, then, &old).as_deref() == Some(body.as_str()) {
            titles.insert(old);
        }
    }
    let mut titles = titles.into_iter();
    titles.next().filter(|_| titles.next().is_none())
}

/// The one test that a name means in a file, as the titles of its groups and its own.
pub(crate) fn path_of(file: &str, source: &str, name: &str) -> Option<String> {
    let mut calls = found(file, source, name).ok()?;
    let call = calls.pop()?;
    calls.is_empty().then_some(call.path).flatten()
}

/// Whether the one test that a name means stands under a condition, in a loop or in a function that is no group.
pub(crate) fn can_be_left_out(file: &str, source: &str, name: &str) -> bool {
    let calls = found(file, source, name).unwrap_or_default();
    matches!(calls.as_slice(), [call] if !call.is_plain)
}

fn is_plain(call: Node<'_>, source: &str, words: Words) -> bool {
    let mut inner = call;
    while let Some(outer) = inner.parent() {
        let is_open = match outer.kind() {
            "program" | "expression_statement" | "statement_block" | "arguments" => true,
            "source_file" | "function_body" | "block" | "function_expression_body" => true,
            "function_declaration" => is_main(outer, source),
            "arrow_function" | "function_expression" => outer
                .parent()
                .and_then(|arguments| arguments.parent())
                .is_some_and(|group| group_title(group, source, words).is_some()),
            "call_expression" => group_title(outer, source, words).is_some(),
            _ => false,
        };
        if !is_open {
            return false;
        }
        inner = outer;
    }
    true
}

/// The function that a Dart test file starts with.
fn is_main(function: Node<'_>, source: &str) -> bool {
    let name = function
        .child_by_field_name("signature")
        .and_then(|signature| signature.child_by_field_name("name"));
    name.and_then(|name| source.get(name.byte_range())) == Some("main")
        && function
            .parent()
            .is_some_and(|parent| parent.kind() == "source_file")
}

/// Whether the file still has the test `old`, whose groups and title were `path`, beside the test that `own` names.
/// Without a test of this path each test that `old` names counts.
pub(crate) fn still_has(
    file: &str,
    source: &str,
    (old, path): (&str, Option<&str>),
    own: Option<&str>,
) -> bool {
    let calls = |name| found(file, source, name).unwrap_or_default();
    let own = match own.map(calls).as_deref() {
        Some([call]) => Some(call.start),
        _ => None,
    };
    let mut olds = calls(old);
    if olds.iter().any(|call| call.path.as_deref() == path) && path.is_some() {
        olds.retain(|call| call.path.as_deref() == path);
    }
    olds.iter().any(|call| Some(call.start) != own)
}

/// The part of a name that a file must hold when it holds the test.
pub(crate) fn own_title(name: &str) -> &str {
    name.rsplit(GROUP).next().unwrap_or(name)
}

pub(crate) fn in_groups(groups: &[String], title: &str) -> String {
    let titles: Vec<&str> = groups.iter().map(String::as_str).chain([title]).collect();
    titles.join(GROUP)
}

fn found<'a>(file: &str, source: &'a str, name: &str) -> Result<Vec<Call<'a>>, NotParsed> {
    if !source.contains(own_title(name)) {
        return Ok(Vec::new());
    }
    if runner(file) == Some(Runner::Pytest) {
        return python::found(source, name);
    }
    let words = Words::of(file);
    let tree = match words {
        Words::Script => parsed(file, source)?,
        // The grammar knows less than Dart does, so an error in it hides no test. Dart itself finds a real fault when it runs the file.
        Words::Dart => {
            design_parts::parse(source, &tree_sitter_dart::LANGUAGE.into()).ok_or(NotParsed)?
        }
    };
    let (mut titled, mut grouped) = (Vec::new(), Vec::new());
    let mut waiting = vec![(tree.root_node(), Some(String::new()))];
    while let Some((node, groups)) = waiting.pop() {
        if let Some((title, mut call)) = call_of(node, source, words, |word| words.is_test(word)) {
            call.path = groups.as_ref().map(|groups| format!("{groups}{title}"));
            if title == name {
                titled.push(call);
            } else if call.path.as_deref() == Some(name) {
                grouped.push(call);
            }
        }
        let inner = match group_title(node, source, words) {
            None => groups,
            Some(title) => groups
                .zip(title)
                .map(|(groups, title)| format!("{groups}{title}{GROUP}")),
        };
        let mut cursor = node.walk();
        let children = node.named_children(&mut cursor);
        waiting.extend(children.map(|child| (child, inner.clone())));
    }
    Ok(if titled.is_empty() { grouped } else { titled })
}

/// The places in the tree are those of `source`. The grammar takes a bare `&` in the text or in an attribute of JSX,
/// such as `<p>Terms & Conditions</p>`, for the start of an entity, `using` for the start of a declaration also where
/// it is a name, and it does not know a type such as `import("./x").Y[]`. Other bytes stand there for the parser.
pub(crate) fn parsed(file: &str, source: &str) -> Result<Tree, NotParsed> {
    let grammar = if file.ends_with(".tsx") || file.ends_with(".jsx") || file.ends_with(".js") {
        tree_sitter_typescript::LANGUAGE_TSX
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    };
    let mut parser = Parser::new();
    parser
        .set_language(&grammar.into())
        .map_err(|_| NotParsed)?;
    let tree = parser.parse(source, None).ok_or(NotParsed)?;
    if !tree.root_node().has_error() {
        return Ok(tree);
    }
    let bytes = without_using_names(&without_import_calls(source)).into_bytes();
    without_ands(&mut parser, bytes).ok_or(NotParsed)
}

/// The tree of a script that only has errors where its grammar is wrong, with other bytes in the same places.
pub(crate) fn reread(grammar: &tree_sitter::Language, source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(grammar).ok()?;
    without_ands(&mut parser, without_using_names(source).into_bytes())
}

/// The tree of a script when each bare `&` in the text or in an attribute of its JSX is another byte, and none when it has another error.
pub(crate) fn without_ands(parser: &mut Parser, mut bytes: Vec<u8>) -> Option<Tree> {
    let mut tree = parser.parse(&bytes, None)?;
    let mut changed = Vec::new();
    for _ in 0..MOST_ROUNDS {
        let errors = errors(&tree);
        let is_and = |at: &usize| bytes.get(*at) == Some(&b'&');
        let ends = errors
            .iter()
            .flat_map(|range| [range.start, range.end.saturating_sub(1)]);
        let mut found: Vec<usize> = ends.filter(is_and).collect();
        if found.is_empty() {
            found = errors
                .into_iter()
                .flatten()
                .filter(is_and)
                .take(1)
                .collect();
        }
        if found.is_empty() {
            break;
        }
        changed.extend(found.iter().copied());
        for at in found {
            if let Some(byte) = bytes.get_mut(at) {
                *byte = b'_';
            }
        }
        tree = parser.parse(&bytes, None)?;
    }
    // In code the other byte would join an operator with the name behind it and hide a call.
    let is_text = |at: &usize| {
        let mut node = tree.root_node().descendant_for_byte_range(*at, at + 1);
        while let Some(one) = node {
            match one.kind() {
                "jsx_text" | "jsx_attribute" => return true,
                "jsx_expression" => return false,
                _ => node = one.parent(),
            }
        }
        false
    };
    let is_right = !tree.root_node().has_error() && changed.iter().all(is_text);
    is_right.then_some(tree)
}

/// A name of the same length stands for each `import("…")`. It is right as a value and as the start of a type.
fn without_import_calls(source: &str) -> String {
    const START: &str = "import(";
    let mut text = String::with_capacity(source.len());
    let mut rest = source;
    while let Some((before, after)) = rest.split_once(START) {
        text.push_str(before);
        let end = after.find(')').filter(|end| {
            let path = after.get(..*end).unwrap_or_default().trim();
            let inner = path.trim_matches(['"', '\'']);
            path.len() == inner.len() + 2 && !inner.contains(['"', '\'', '\n'])
        });
        let Some(end) = end else {
            text.push_str(START);
            rest = after;
            continue;
        };
        text.push_str(&"_".repeat(START.len() + end + 1));
        rest = after.get(end + 1..).unwrap_or_default();
    }
    text + rest
}

/// A word of the same length stands for each `using` that is a name and starts no declaration.
fn without_using_names(source: &str) -> String {
    const WORD: &str = "using";
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    let mut text = String::with_capacity(source.len());
    let mut rest = source;
    while let Some((before, after)) = rest.split_once(WORD) {
        text.push_str(before);
        let is_word = !text.ends_with(is_part) && !after.starts_with(is_part);
        let is_name = is_word && starts_no_declaration(after);
        text.push_str(if is_name { "usin_" } else { WORD });
        rest = after;
    }
    text + rest
}

/// A declaration has the name of its variable behind `using`, on the same line.
fn starts_no_declaration(after: &str) -> bool {
    let next = past_blanks(after);
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '\\');
    let word = next.split(|c| !is_part(c)).next().unwrap_or_default();
    let behind = next.get(word.len()..).unwrap_or_default();
    match word {
        "" => !next.starts_with('{'),
        "in" | "instanceof" | "as" | "satisfies" | "of" => {
            let behind = past_blanks(behind);
            !behind.starts_with('=') || behind.starts_with("==")
        }
        _ => false,
    }
}

/// The text behind the spaces and the comments that end on the same line.
fn past_blanks(mut text: &str) -> &str {
    loop {
        text = text.trim_start_matches([' ', '\t']);
        let comment = text
            .strip_prefix("/*")
            .and_then(|inner| inner.split_once("*/"));
        match comment {
            Some((inner, behind)) if !inner.contains('\n') => text = behind,
            _ => return text,
        }
    }
}

/// One error can hide the next one. Most files need one round.
const MOST_ROUNDS: usize = 20;

fn errors(tree: &Tree) -> Vec<Range<usize>> {
    let mut waiting = vec![tree.root_node()];
    let mut found = Vec::new();
    while let Some(node) = waiting.pop() {
        if node.is_error() {
            found.push(node.byte_range());
        }
        let mut cursor = node.walk();
        waiting.extend(node.children(&mut cursor).filter(|child| child.has_error()));
    }
    found
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotParsed;

/// The literal title and the call, when `node` calls one that `is_one` knows.
fn call_of<'a>(
    node: Node<'_>,
    source: &'a str,
    words: Words,
    is_one: impl Fn(&str) -> bool,
) -> Option<(&'a str, Call<'a>)> {
    if node.kind() != "call_expression" {
        return None;
    }
    let found = modifiers(node.child_by_field_name("function")?, source, is_one)?;
    let start = node.start_byte();
    let first = code::arguments(node).first().copied()?;
    let is_deno = source.get(start..)?.starts_with(DENO);
    let title = match named_field(first, source) {
        Some(name) if is_deno => name,
        _ => first,
    };
    let call = Call {
        text: source.get(node.byte_range())?,
        title: title.start_byte().checked_sub(start)?..title.end_byte().checked_sub(start)?,
        is_failing: found.contains(&"failing"),
        start,
        path: None,
        is_plain: is_plain(node, source, words),
    };
    Some((literal(title, source)?, call))
}

/// The value of `name` in `Deno.test({ name: "sum", fn() {} })`.
fn named_field<'a>(options: Node<'a>, source: &str) -> Option<Node<'a>> {
    let mut cursor = options.walk();
    let mut fields = options
        .named_children(&mut cursor)
        .filter(|field| field.kind() == "pair");
    let is_name = |field: &Node<'_>| {
        let key = field.child_by_field_name("key");
        key.and_then(|key| source.get(key.byte_range())) == Some("name")
    };
    let field = fields.find(is_name)?;
    field.child_by_field_name("value")
}

/// `None`: no group. `Some(None)`: a group whose title is no literal text.
fn group_title<'a>(node: Node<'_>, source: &'a str, words: Words) -> Option<Option<&'a str>> {
    let callee = (node.kind() == "call_expression")
        .then(|| node.child_by_field_name("function"))
        .flatten()?;
    let text = source.get(callee.byte_range())?;
    let group = words.group();
    let is_group = match words {
        Words::Script => text.starts_with(group),
        Words::Dart => text == group,
    };
    if !is_group {
        return None;
    }
    Some(call_of(node, source, words, |word| word == group).map(|(title, _)| title))
}

pub(crate) fn literal<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    if node.kind() == "string_literal" {
        return dart_literal(node, source);
    }
    let is_plain = matches!(node.kind(), "string" | "template_string")
        && node
            .named_children(&mut node.walk())
            .all(|part| part.kind() == "string_fragment");
    let text = source.get(node.byte_range()).filter(|_| is_plain)?;
    text.get(1..text.len().checked_sub(1)?)
}

/// The text between two quotes. `None` for one with a value, an escape, a line break or a second text behind it.
fn dart_literal<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let mut cursor = node.walk();
    let mut parts = node.named_children(&mut cursor);
    let only = parts.next().filter(|_| parts.next().is_none())?;
    let is_plain = [
        "string_literal_single_quotes",
        "string_literal_double_quotes",
    ]
    .contains(&only.kind())
        && only
            .named_children(&mut only.walk())
            .all(|part| part.kind().starts_with("template_chars"));
    let text = source.get(only.byte_range()).filter(|_| is_plain)?;
    text.get(1..text.len().checked_sub(1)?)
}

fn modifiers<'a>(
    callee: Node<'_>,
    source: &'a str,
    is_one: impl Fn(&str) -> bool,
) -> Option<Vec<&'a str>> {
    let text = |node: Node<'_>| source.get(node.byte_range());
    let mut callee = callee;
    let mut found = Vec::new();
    loop {
        callee = match callee.kind() {
            "identifier" => {
                return is_one(text(callee)?).then_some(found);
            }
            "member_expression" => {
                let object = callee.child_by_field_name("object")?;
                let word = text(callee.child_by_field_name("property")?)?;
                if object.kind() == "identifier" && text(object) == Some(DENO) {
                    return (word == "test" && is_one(word)).then_some(found);
                }
                found.push(*MODIFIERS.iter().find(|known| **known == word)?);
                object
            }
            // `blocTest<Counter, int>(…)` in Dart.
            "call_expression" | "instantiation_expression" => {
                callee.child_by_field_name("function")?
            }
            _ => return None,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::{Calls, NotParsed, can_be_left_out, is_test_file, named, needs_a_device, untitled};

    #[test]
    fn a_snapshot_a_page_or_a_settings_file_holds_no_test_of_another_language() {
        for path in [
            "src/__snapshots__/a.test.ts.snap",
            "src/View.vue",
            "src/view.svelte",
            "notes/a.ipynb",
            "lib/a.pyi",
            ".gitignore",
            "app/.env.example",
            "setup.ini",
            "a.graphql",
            "docs/a.markdown",
            "run.log",
            "Makefile",
        ] {
            assert!(!super::is_unread(path), "{path}");
        }
        for path in [
            "tests/total.rs",
            "a/WayTests.swift",
            "total_test.go",
            "TotalTest.kt",
            "db/total.sql",
            "tests/total.bats",
            "test/total_test.exs",
        ] {
            assert!(super::is_unread(path), "{path}");
        }
    }

    #[test]
    fn a_test_is_found_by_its_literal_title_only() {
        let cases = [
            ("test('sum', () => {})", Calls::One("test('sum', () => {})")),
            (
                "describe('a', () => { it(\"sum\", () => {}) })",
                Calls::One("it(\"sum\", () => {})"),
            ),
            ("test(`sum`, () => {})", Calls::One("test(`sum`, () => {})")),
            (
                "test(/* why */ 'sum', () => {})",
                Calls::One("test(/* why */ 'sum', () => {})"),
            ),
            (
                "test.skip('sum', () => {})",
                Calls::One("test.skip('sum', () => {})"),
            ),
            (
                "test.if(true)('sum', () => {})",
                Calls::One("test.if(true)('sum', () => {})"),
            ),
            ("test.failing('sum', () => {})", Calls::Failing),
            ("test.concurrent.failing('sum', () => {})", Calls::Failing),
            ("test('sum', a); it('sum', b)", Calls::Several),
            ("test.failing('sum', a); it('sum', b)", Calls::Several),
            ("test('sum of', () => {})", Calls::None),
            ("test('a' + 'sum', () => {})", Calls::None),
            ("test(`sum${1}`, () => {})", Calls::None),
            ("describe('sum', () => {})", Calls::None),
            ("test.includes('sum')", Calls::None),
            ("run.test('sum')", Calls::None),
            ("// test('sum', () => {})", Calls::None),
            ("const a = \"test('sum', () => {})\"", Calls::None),
            ("other(", Calls::None),
            (
                "Deno.test(\n  'sum', () => {})",
                Calls::One("Deno.test(\n  'sum', () => {})"),
            ),
            (
                "Deno.test({ fn() {}, name: 'sum' })",
                Calls::One("Deno.test({ fn() {}, name: 'sum' })"),
            ),
            ("Deno.test('sum', a); test('sum', b)", Calls::Several),
            ("Deno.test(name, { name: 'sum' })", Calls::None),
            ("Deno.test({ name: 'a', other: 'sum' })", Calls::None),
            ("Deno.test('a', (t) => t.step('sum', b))", Calls::None),
            ("Deno.bench('sum', () => {})", Calls::None),
            ("Other.test('sum', () => {})", Calls::None),
        ];
        for (source, wanted) in cases {
            assert_eq!(named("a.test.ts", source, "sum"), Ok(wanted), "{source}");
        }
    }

    #[test]
    fn a_name_with_groups_holds_the_literal_title_of_each_group_in_order() {
        let source = "describe('a', () => { describe.only(`b`, () => { it('sum', x) }); it('sum', y) }); \
            describe(name, () => { it('sum', z) }); describe.each([1])('c', () => { test('sum', v) }); \
            test('d > sum', w); describe('d', () => { test('sum', u) })";
        for (name, wanted) in [
            ("a > b > sum", Calls::One("it('sum', x)")),
            ("a > sum", Calls::One("it('sum', y)")),
            ("d > sum", Calls::One("test('d > sum', w)")),
            ("b > sum", Calls::None),
            ("b > a > sum", Calls::None),
            ("name > sum", Calls::None),
            ("c > sum", Calls::None),
            ("sum", Calls::Several),
        ] {
            assert_eq!(named("a.test.ts", source, name), Ok(wanted), "{name}");
        }
    }

    #[test]
    fn a_call_without_its_title_keeps_every_other_byte() {
        let of = |source: &str, name| untitled("a.test.ts", source, name);
        assert_eq!(
            of("test(/* sum */ 'sum', 'sum')", "sum").as_deref(),
            Some("test(/* sum */ , 'sum')")
        );
        assert_eq!(of("test('a', x)", "a"), of("test(\"b\", x)", "b"));
        assert_ne!(of("test('a', x)", "a"), of("test('b', y)", "b"));
        assert_ne!(of("test('a', x)", "a"), of("test.skip('b', x)", "b"));
        assert_eq!(of("test('a', x); it('a', x)", "a"), None);
    }

    #[test]
    fn a_file_that_holds_the_name_and_does_not_parse_is_an_error() {
        assert_eq!(named("a.test.ts", "test('sum', (", "sum"), Err(NotParsed));
    }

    #[test]
    fn a_form_that_the_grammar_does_not_know_hides_no_test_beside_it() {
        let call = "test('sum', () => { a(1 & 2); })";
        for before in [
            "const a = <a href=\"/s?q=1&page=2\">b</a>;",
            "const a = <p title='R&D'>Terms & Conditions &amp; a && b</p>;",
            "const a = <A title=\"R&D\" />; const b = <A title=\"&\">&</A>;",
            "type A = import(\"./x\").Y[];",
            "let a: import(\"bun\").Server<unknown>;",
            "let a: import(\"./x\").Y[\"z\"];",
        ] {
            let source = format!("describe('é', () => {{ {before}\n{call}; }});");
            for name in ["sum", "é > sum"] {
                let found = named("a.test.tsx", &source, name);
                assert_eq!(found, Ok(Calls::One(call)), "{source}");
            }
            let other = format!("{before} // sum");
            let other = named("a.test.tsx", &other, "sum");
            assert_eq!(other, Ok(Calls::None), "{before}");
        }
        let inner = "test('sum', () => { b(<p>Terms & Conditions</p>); })";
        assert_eq!(named("a.test.tsx", inner, "sum"), Ok(Calls::One(inner)));
        for faulty in [
            "test('sum', () => { a(; })",
            "test('sum', () => {}); test('sum', () => { a(; })",
            "describe('a', () => { test('sum', () => {});",
            "const a = 1 & ; const b = \"sum\";",
        ] {
            assert_eq!(
                named("a.test.tsx", faulty, "sum"),
                Err(NotParsed),
                "{faulty}"
            );
        }
    }

    #[test]
    fn a_dart_test_is_named_by_its_literal_title_and_its_groups() {
        let file = "test/a_test.dart";
        let code = |body: &str| format!("Future<void> main() async {{\n{body}\n}}\n");
        for call in [
            "test('sum', () {})",
            "test(\"sum\", () {}, skip: false)",
            "testWidgets('sum', (tester) async {})",
            "blocTest<Counter, int>('sum', build: () => Counter())",
            "test(\n// why\n'sum', () {})",
        ] {
            let source = code(&format!("group('all', () {{ setUp(() {{}}); {call}; }});"));
            for name in ["sum", "all > sum"] {
                assert_eq!(named(file, &source, name), Ok(Calls::One(call)));
            }
            assert!(!can_be_left_out(file, &source, "sum"), "{call}");
            let source = code(&format!("if (a) {{ {call}; }}"));
            assert!(can_be_left_out(file, &source, "sum"), "{call}");
        }
        for call in [
            "test('''sum''', () {})",
            "test(r'sum', () {})",
            "test('$sum', () {})",
            "test('a' 'sum', () {})",
            "test('sum\\n', () {})",
            "testing('sum', () {})",
            "print('sum')",
        ] {
            let source = code(&format!("{call};"));
            assert_eq!(named(file, &source, "sum"), Ok(Calls::None), "{call}");
        }
        let twice = code("test('sum', () {}); test('sum', () {});");
        assert_eq!(named(file, &twice, "sum"), Ok(Calls::Several));
        let one = "void main() => test('sum', () {});";
        assert!(!can_be_left_out(file, one, "sum"));
    }

    #[test]
    fn a_python_test_is_named_by_its_function_and_its_classes() {
        let file = "tests/test_a.py";
        let marked =
            "@pytest.mark.parametrize(\"a\", [1, 2])\nasync def test_sum(a):\n    assert a";
        let source = format!(
            "import pytest\n\n{marked}\n\nclass TestAll:\n    def test_sum(self):\n        def test_inner(): ...\n\n    @unittest.expectedFailure\n    def test_known(self): ...\n\nif a:\n    def test_some(): ...\n\ndef load(): ...\n"
        );
        let calls = |name: &str| named(file, &source, name);
        assert_eq!(calls("test_sum"), Ok(Calls::Several));
        let own = "def test_sum(self):\n        def test_inner(): ...";
        assert_eq!(calls("TestAll > test_sum"), Ok(Calls::One(own)));
        assert_eq!(calls("TestAll > test_known"), Ok(Calls::Failing));
        for name in ["test_inner", "load", "TestAll", "TestAll > test_some"] {
            assert_eq!(calls(name), Ok(Calls::None), "{name}");
        }
        assert!(can_be_left_out(file, &source, "test_some"));
        assert!(!can_be_left_out(file, &source, "TestAll > test_sum"));
        let alone = format!("{marked}\n");
        assert_eq!(named(file, &alone, "test_sum"), Ok(Calls::One(marked)));
        assert_eq!(
            untitled(file, &alone, "test_sum"),
            Some(marked.replace("test_sum", ""))
        );
        assert_eq!(named(file, "def test_a(:\n", "test_a"), Err(NotParsed));
    }

    #[test]
    fn a_dart_test_file_stands_below_test_or_integration_test() {
        for (file, is_test, on_device) in [
            ("test/a_test.dart", true, false),
            ("apps/a/test/deep/a_test.dart", true, false),
            ("apps/a/integration_test/a_test.dart", true, true),
            ("test/a.dart", false, false),
            ("lib/a_test.dart", false, false),
            ("latest/a_test.dart", false, false),
            ("integration_test/a.test.ts", true, false),
            ("tests/test_a.py", true, false),
            ("tests/conftest.py", false, false),
        ] {
            let found = (is_test_file(file), needs_a_device(file));
            assert_eq!(found, (is_test, on_device), "{file}");
        }
    }

    #[test]
    fn each_file_ending_has_its_grammar() {
        let element = "test('sum', () => { const a = <b>c</b>; })";
        let cast = "test('sum', () => { const a = <T>c; })";
        for (file, source, reads) in [
            ("a.test.tsx", element, true),
            ("a.test.jsx", element, true),
            ("a.test.js", element, true),
            ("a.test.ts", element, false),
            ("a.test.ts", cast, true),
            ("a.test.tsx", cast, false),
        ] {
            assert_eq!(named(file, source, "sum").is_ok(), reads, "{file} {source}");
        }
    }
}
