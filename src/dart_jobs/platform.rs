//! Which test files the Dart virtual machine on this system leaves out.

use crate::graph;
use tree_sitter::{Node, Parser};

/// The words of a `@TestOn` line that no test on the Dart virtual machine meets.
const BROWSERS: [&str; 10] = [
    "browser",
    "chrome",
    "firefox",
    "safari",
    "edge",
    "js",
    "node",
    "dart2js",
    "dart2wasm",
    "blink",
];
const SYSTEMS: [&str; 5] = ["android", "ios", "linux", "mac-os", "windows"];
/// The words that hold on each system that this program runs on.
const HERE: [&str; 3] = ["vm", "dart-vm", "posix"];
const TESTS: [&str; 3] = ["test", "testWidgets", "group"];
const AROUND: [&str; 4] = ["setUp", "tearDown", "setUpAll", "tearDownAll"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    Here,
    Browser,
    OtherSystem,
}

fn system() -> &'static str {
    match std::env::consts::OS {
        "macos" => "mac-os",
        other => other,
    }
}

/// True for a word that is known not to hold in a test run here.
fn is_unmet(word: &str) -> bool {
    match word.trim().strip_prefix('!') {
        Some(word) => HERE.contains(&word) || word == system(),
        None => {
            let word = word.trim();
            BROWSERS.contains(&word) || SYSTEMS.contains(&word) && word != system()
        }
    }
}

/// Where a test with this expression runs. One that is not understood counts as a test for here.
fn place(expression: &str) -> Place {
    let is_out = |is_unmet: &dyn Fn(&str) -> bool| {
        if expression.contains(['(', '?']) {
            let words = expression.split(['|', '&', ' ', '(', ')']);
            words.filter(|word| !word.is_empty()).all(is_unmet)
        } else {
            let mut choices = expression.split("||");
            choices.all(|choice| choice.split("&&").any(is_unmet))
        }
    };
    if is_out(&|word| BROWSERS.contains(&word.trim())) {
        Place::Browser
    } else if is_out(&is_unmet) {
        Place::OtherSystem
    } else {
        Place::Here
    }
}

fn first<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .find(|child| child.kind() == kind)
}

fn text<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    source.get(node.byte_range())
}

/// The expressions of all tests in a block, or none when it does more than to define tests that each have one.
fn all_in(block: Node<'_>, source: &str, found: &mut Vec<String>) -> Option<()> {
    let mut cursor = block.walk();
    for statement in block.named_children(&mut cursor) {
        match statement.kind() {
            "comment" | "documentation_comment" => {}
            "local_variable_declaration" if !text(statement, source)?.contains('(') => {}
            "expression_statement" => of_call(first(statement, "call_expression")?, source, found)?,
            _ => return None,
        }
    }
    Some(())
}

fn of_call(call: Node<'_>, source: &str, found: &mut Vec<String>) -> Option<()> {
    let name = text(first(call, "identifier")?, source)?;
    if AROUND.contains(&name) {
        return Some(());
    }
    if !TESTS.contains(&name) {
        return None;
    }
    let arguments = first(call, "arguments")?;
    let mut cursor = arguments.walk();
    for argument in arguments.named_children(&mut cursor) {
        let is_platform = first(argument, "label")
            .and_then(|label| text(first(label, "identifier")?, source))
            == Some("testOn");
        if is_platform {
            let value = text(first(argument, "string_literal")?, source)?;
            found.push(graph::literal(value)?.to_owned());
            return Some(());
        }
    }
    if name != "group" {
        return None;
    }
    let body = first(
        first(arguments, "function_expression")?,
        "function_expression_body",
    )?;
    all_in(first(body, "block")?, source, found)
}

/// The expressions of all tests, when `main` does nothing but define tests that each have one.
fn of_each_test(source: &str) -> Option<Vec<String>> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_dart::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(source, None)?;
    if tree.root_node().has_error() {
        return None;
    }
    let mut cursor = tree.walk();
    let main = tree.root_node().named_children(&mut cursor).find(|one| {
        let signature = first(*one, "function_signature");
        let name = signature.and_then(|signature| first(signature, "identifier"));
        name.and_then(|name| text(name, source)) == Some("main")
    })?;
    let block = first(first(main, "function_body")?, "block")?;
    let mut found = Vec::new();
    all_in(block, source, &mut found)?;
    Some(found)
}

pub(super) fn of(source: &str) -> Place {
    let whole = graph::test_on(source).map_or(Place::Here, |expression| place(&expression));
    if whole != Place::Here || !source.contains("testOn") {
        return whole;
    }
    let each = of_each_test(source).unwrap_or_default();
    let mut places = each.iter().map(|expression| place(expression));
    match places.next() {
        Some(first) if first != Place::Here && places.all(|other| other != Place::Here) => first,
        _ => Place::Here,
    }
}

#[cfg(test)]
mod tests {
    use super::{Place, of, system};

    #[test]
    fn a_file_is_left_out_only_when_no_test_of_it_can_run_here() {
        let other = if system() == "windows" {
            "linux"
        } else {
            "windows"
        };
        let here = system();
        for (expression, want) in [
            (other, Place::OtherSystem),
            ("ios || android", Place::OtherSystem),
            (&format!("vm && {other}"), Place::OtherSystem),
            (&format!("!{here}"), Place::OtherSystem),
            ("!vm", Place::OtherSystem),
            (&format!("(ios || {other}) && vm"), Place::Here),
            ("(ios || android)", Place::OtherSystem),
            ("browser || chrome", Place::Browser),
            (&format!("browser || {other}"), Place::OtherSystem),
            ("browser && !chrome", Place::Browser),
            (here, Place::Here),
            (&format!("{here} || {other}"), Place::Here),
            (&format!("!{other}"), Place::Here),
            (&format!("!({other})"), Place::Here),
            ("vm ? windows : ios", Place::Here),
            ("vm", Place::Here),
            ("strange", Place::Here),
            ("", Place::Here),
        ] {
            let source = format!("@TestOn('{expression}')\nlibrary;\nvoid main() {{}}\n");
            assert_eq!(of(&source), want, "{expression}");
        }
    }

    #[test]
    fn a_platform_of_each_test_counts_only_when_no_other_code_can_define_a_test() {
        let out = "test('a', () {}, testOn: 'ios');";
        for (body, want) in [
            (out, Place::OtherSystem),
            (
                "final a = 1;\n// A.\nsetUp(() {});\ngroup('g', () { test('a', () {}, testOn: 'ios'); });",
                Place::OtherSystem,
            ),
            (
                "group('g', () { test('a', () {}); }, testOn: 'ios');",
                Place::OtherSystem,
            ),
            ("test('a', () {}, testOn: 'chrome');", Place::Browser),
            (&format!("{out} test('b', () {{}});"), Place::Here),
            (&format!("{out} shared();"), Place::Here),
            (&format!("{out} final a = shared();"), Place::Here),
            (&format!("{out} if (a) {out}"), Place::Here),
            (&format!("{out} group('g', shared);"), Place::Here),
            ("test('a', () {}, testOn: name);", Place::Here),
            ("test('a', () { b(testOn: 'ios'); });", Place::Here),
        ] {
            let source = format!("void main() {{\n{body}\n}}\n");
            assert_eq!(of(&source), want, "{body}");
        }
    }
}
