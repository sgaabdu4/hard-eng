//! Writes the counting into a copy of the text of a file. Each line keeps its number.

use super::doors::{Doors, Read, Way, said};
use crate::code::{self, below, children, field};
use crate::test_calls;
use std::collections::BTreeSet;
use tree_sitter::Node;

/// Calls in a test statement that starts several requests at one moment.
const SET_UP: [&str; 2] = [
    "'package:test/test.dart';",
    "'package:flutter_test/flutter_test.dart';",
];
/// The first call of a Dart test file.
pub(super) const START: &str = "heStart(";
const TOGETHER: [&str; 6] = [
    "Future.wait",
    "Promise.all",
    "Promise.race",
    ".wait",
    "waitBoth(",
    "both(",
];

/// One place that asks the database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Site {
    pub(super) file: String,
    pub(super) line: u32,
    pub(super) method: String,
    pub(super) is_read: bool,
    /// It asks something. Another place only ends what is known.
    pub(super) is_question: bool,
    /// The groups of doors. None: a change of all of them.
    pub(super) groups: BTreeSet<usize>,
    /// The name that the answer gets, or nothing.
    pub(super) answer: String,
}

/// What stands first at one position.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Order {
    End,
    Step,
    Begin,
}

struct Added {
    at: usize,
    order: Order,
    text: String,
}

/// `added` names an outer part before the parts in it.
fn written(text: &str, added: Vec<Added>) -> String {
    let (mut ends, mut parts): (Vec<Added>, Vec<Added>) =
        added.into_iter().partition(|one| one.order == Order::End);
    // At one position the inner part ends first.
    ends.reverse();
    ends.append(&mut parts);
    ends.sort_by_key(|one| (one.at, one.order));
    let mut out = String::with_capacity(text.len() * 2);
    let mut from = 0;
    for one in ends {
        out.push_str(text.get(from..one.at).unwrap_or_default());
        out.push_str(&one.text);
        from = one.at;
    }
    out.push_str(text.get(from..).unwrap_or_default());
    out
}

fn is_dart(file: &str) -> bool {
    file.ends_with(".dart")
}

fn line(node: Node<'_>) -> u32 {
    u32::try_from(node.start_position().row + 1).unwrap_or(u32::MAX)
}

/// The text of a source file that tells each of its calls. `None`: it has none.
pub(super) fn source(
    file: &str,
    Read { text, tree }: &Read,
    doors: &Doors,
    sites: &mut Vec<Site>,
) -> Option<String> {
    let tree = tree.as_ref()?;
    let mut added = Vec::new();
    for call in below(tree.root_node()) {
        let Some(told) = doors.told(file, call, text) else {
            continue;
        };
        let (site, method) = (sites.len(), told.method.as_str());
        let mut put = |at, order, text| added.push(Added { at, order, text });
        let (from, to) = (told.part.start_byte(), told.part.end_byte());
        sites.push(Site {
            file: file.to_owned(),
            line: line(call),
            method: method.to_owned(),
            is_read: told.is_read,
            is_question: told.way == Way::Asks,
            groups: told.groups.clone(),
            answer: answer(call, text).unwrap_or_default().to_owned(),
        });
        if told.way == Way::Begins {
            put(from, Order::Begin, format!("heBegins({site},"));
            put(to, Order::End, ")".to_owned());
            continue;
        }
        if told.way == Way::Changes {
            let (start, end) = if is_dart(file) {
                ("(~(heChange", "))")
            } else {
                ("__heGot(__heChange", ")")
            };
            put(from, Order::Begin, format!("{start}({site}),"));
            put(to, Order::End, end.to_owned());
            continue;
        }
        let object = field(call, "function").and_then(|one| {
            field(one, "object").or_else(|| field(field(one, "function")?, "object"))
        });
        let (Some(arguments), Some(object)) = (field(call, "arguments"), object) else {
            continue;
        };
        if is_dart(file) {
            let values = children(arguments);
            let known = locals(call, text);
            let mut early = Vec::new();
            put(call.start_byte(), Order::Begin, String::new());
            let begin = added.len() - 1;
            for (number, value) in values.iter().enumerate() {
                let parts = children(*value);
                let (label, value) = match (value.kind(), parts.first(), parts.last()) {
                    ("named_argument", Some(label), Some(value)) => {
                        (said(*label, text).trim_end_matches(':').trim(), *value)
                    }
                    _ => ("", *value),
                };
                let own = said(value, text);
                if is_inert(value, own, &known) {
                    early.push(format!("{number}:('{label}',{own})"));
                    continue;
                }
                added.push(Added {
                    at: value.start_byte(),
                    order: Order::Begin,
                    text: format!("heValue({site},{number},'{label}',"),
                });
                added.push(Added {
                    at: value.end_byte(),
                    order: Order::End,
                    text: ")".to_owned(),
                });
            }
            let (size, early) = (values.len(), early.join(","));
            if let Some(begin) = added.get_mut(begin) {
                begin.text = format!("(~(heCall({site},'{method}',{size},{{{early}}}),");
            }
            let mut put = |at, order, text| added.push(Added { at, order, text });
            put(call.end_byte(), Order::End, "))".to_owned());
            put(object.start_byte(), Order::Begin, format!("heOn({site},"));
            put(object.end_byte(), Order::End, ")".to_owned());
        } else {
            put(call.start_byte(), Order::Begin, format!("__heGot({site},"));
            put(call.end_byte(), Order::End, ")".to_owned());
            put(object.start_byte(), Order::Begin, format!("__heOn({site},"));
            put(object.end_byte(), Order::End, ")".to_owned());
            let ask = format!("...__heAsk({site},'{method}',[");
            let (from, to) = (arguments.start_byte() + 1, arguments.end_byte() - 1);
            if from == to {
                put(from, Order::Begin, ask + "])");
            } else {
                put(from, Order::Begin, ask);
                put(to, Order::End, "])".to_owned());
            }
        }
    }
    (!added.is_empty()).then(|| written(text, added))
}

/// The names that the functions around a node declare themselves.
fn locals<'t>(node: Node<'_>, text: &'t str) -> BTreeSet<&'t str> {
    let is_function = |one: &Node<'_>| {
        one.kind().contains("function") && !one.kind().contains("body")
            || one.kind() == "method_declaration"
    };
    let Some(function) = code::ancestors(node).filter(is_function).last() else {
        return BTreeSet::new();
    };
    let declares = |one: &Node<'_>| {
        matches!(
            one.kind(),
            "formal_parameter"
                | "initialized_variable_declaration"
                | "initialized_identifier"
                | "variable_pattern"
        )
    };
    let names = below(function).into_iter().filter(declares);
    names
        .filter_map(|one| Some(said(field(one, "name")?, text)))
        .collect()
}

/// To read this value once more changes nothing. Around it a counter would make its line one that a test can cover.
fn is_inert(value: Node<'_>, own: &str, locals: &BTreeSet<&str>) -> bool {
    match value.kind() {
        // Each line keeps its number.
        _ if own.contains('\n') => false,
        "identifier" => locals.contains(own),
        "string_literal" => !own.contains('$'),
        "null_literal" | "decimal_integer_literal" | "true" | "false" | "boolean_literal" => true,
        _ => own.starts_with("const "),
    }
}

/// `row` in `const row = await store.get(id)`.
fn answer<'t>(call: Node<'_>, text: &'t str) -> Option<&'t str> {
    let mut node = call.parent()?;
    while matches!(
        node.kind(),
        "await_expression"
            | "unary_expression"
            | "parenthesized_expression"
            | "non_null_expression"
    ) {
        node = node.parent()?;
    }
    field(node, "name").map(|name| said(name, text))
}

/// The text of a test file in which each statement begins a unit: what one statement of a test starts is one request.
pub(super) fn test(file: &str, text: &str) -> Option<String> {
    let tree = code::tree(file, text)?;
    let mut added = Vec::new();
    let start = if is_dart(file) { "" } else { "__" };
    for node in below(tree.root_node()) {
        let mut put = |at, order, text| added.push(Added { at, order, text });
        let label = || {
            let own = said(node, text);
            // One step of a test that draws a screen can send several requests.
            let is_many = file.ends_with('x') || TOGETHER.iter().any(|call| own.contains(call));
            format!("'{file}:{}{}'", line(node), if is_many { "!" } else { "" })
        };
        let (from, to) = (node.start_byte(), node.end_byte());
        if let Some(body) = main_of(file, node, text) {
            // A file that only calls the tests of others knows no `setUp`.
            let first = format!("{START}'{file}')");
            let is_known = SET_UP.iter().any(|one| text.contains(one));
            let first = if is_known {
                format!("setUp({first});")
            } else {
                format!("{first};")
            };
            put(body, Order::Step, first);
        }
        match place_of(node) {
            Place::Statement | Place::Body => {
                let Some(is_test) = holder(node, text) else {
                    continue;
                };
                let word = if is_test { "heStep" } else { "heHelp" };
                let step = format!("{start}{word}({});", label());
                if place_of(node) == Place::Body {
                    put(from, Order::Step, format!("{{{step}"));
                    put(to, Order::End, "}".to_owned());
                } else {
                    put(from, Order::Step, step);
                }
            }
            // `async () => expect(await ask()).toBe(1)` has no statement.
            Place::Answer if holder(node, text) == Some(true) => {
                if is_dart(file) {
                    put(from, Order::Begin, format!("heIs({}) ? (", label()));
                    put(to, Order::End, ") : throw 0".to_owned());
                } else {
                    put(from, Order::Begin, format!("(__heStep({}),", label()));
                    put(to, Order::End, ")".to_owned());
                }
            }
            // Each answer that one statement waits for ends a request.
            Place::Await if is_one_of_many(node) => {
                let Some(is_test) = holder(node, text) else {
                    continue;
                };
                put(
                    from,
                    Order::Begin,
                    format!("{start}heAfter({is_test},{},", label()),
                );
                put(to, Order::End, ")".to_owned());
            }
            _ => {}
        }
    }
    (!added.is_empty()).then(|| written(text, added))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// In a block.
    Statement,
    /// What a loop or a condition runs, with no block around it.
    Body,
    /// What an arrow function answers.
    Answer,
    Await,
    None,
}

fn place_of(node: Node<'_>) -> Place {
    let kind = node.kind();
    let outer = node.parent();
    let holder = outer.map(|one| one.kind()).unwrap_or_default();
    let is = |name: &str| outer.and_then(|one| field(one, name)) == Some(node);
    let is_block = matches!(kind, "block" | "statement_block" | "function_body");
    if kind.contains("function") && kind.ends_with("_declaration") {
        return Place::None;
    }
    if kind.ends_with("_statement") || kind.ends_with("_declaration") {
        return match holder {
            "block" | "statement_block" => Place::Statement,
            "else_clause" => Place::Body,
            "for_statement" | "for_in_statement" | "while_statement" if is("body") => Place::Body,
            "if_statement" if is("consequence") || is("alternative") => Place::Body,
            _ => Place::None,
        };
    }
    match holder {
        "arrow_function" if is("body") && !is_block => Place::Answer,
        "function_expression_body" if node.is_named() && !is_block => Place::Answer,
        _ if kind == "await_expression" && holder != "expression_statement" => Place::Await,
        _ => Place::None,
    }
}

/// Its statement waits more than once, or a loop asks for it each time.
fn is_one_of_many(node: Node<'_>) -> bool {
    let is_end = |one: &Node<'_>| {
        one.kind().ends_with("_statement")
            || one.kind().ends_with("_declaration")
            || one.kind().contains("function")
    };
    let Some(statement) = code::ancestors(node).find(is_end) else {
        return false;
    };
    let is_same = |one: &Node<'_>| code::ancestors(*one).find(is_end) == Some(statement);
    let waits = below(statement);
    let waits = waits
        .iter()
        .filter(|one| one.kind() == "await_expression" && is_same(one));
    statement.kind() == "while_statement" || waits.count() > 1
}

/// Where the statements begin of the function in a Dart file that defines its tests.
fn main_of(file: &str, node: Node<'_>, text: &str) -> Option<usize> {
    let is_test = is_dart(file) && test_calls::is_test_file(file);
    if !is_test || !matches!(node.kind(), "block") {
        return None;
    }
    let function = code::ancestors(node).take(2).last()?;
    let head = text.get(function.start_byte()..node.start_byte())?;
    let is_main = head.split_whitespace().collect::<String>();
    [
        "voidmain()",
        "main()",
        "Future<void>main()async",
        "voidmain()async",
    ]
    .contains(&is_main.as_str())
    .then_some(node.start_byte() + 1)
}

/// Whether the function around a statement is the body of a test. `None`: no function runs it.
fn holder(statement: Node<'_>, text: &str) -> Option<bool> {
    let mut node = statement;
    while let Some(outer) = node.parent() {
        match outer.kind() {
            "method_declaration"
            | "method_definition"
            | "function_declaration"
            | "local_function_declaration" => return Some(false),
            "arrow_function" | "function_expression" => return Some(is_body_of_test(outer, text)),
            _ => node = outer,
        }
    }
    None
}

fn is_body_of_test(function: Node<'_>, text: &str) -> bool {
    let call = code::ancestors(function)
        .take(4)
        .find(|one| one.kind() == "call_expression");
    let name = call.and_then(|call| field(call, "function"));
    let name = name.map(|name| said(name, text)).unwrap_or_default();
    let name = name.split(['.', '(', '<']).next().unwrap_or_default();
    ["test", "it", "testWidgets"].contains(&name)
}

/// The text of a Dart library that can use the counter. A part takes it from its library.
pub(super) fn with_import(
    file: &str,
    original: &str,
    text: String,
    library: &str,
) -> Option<String> {
    let tree = code::tree(file, original)?;
    let (mut place, mut is_named) = (0, false);
    for node in children(tree.root_node()) {
        match node.kind() {
            "part_of_directive" => return Some(text),
            "library_name" => (place, is_named) = (node.end_byte(), true),
            "import_or_export" | "part_directive" => {
                place = if is_named { place } else { node.start_byte() };
                break;
            }
            _ => {}
        }
    }
    let (before, after) = (text.get(..place)?, text.get(place..)?);
    Some(format!("{before} import '{library}'; {after}"))
}

/// Whether a file belongs to the tests: it runs them or helps them.
pub(super) fn is_of_tests(file: &str) -> bool {
    const FOLDERS: [&str; 7] = [
        "test",
        "tests",
        "__tests__",
        "e2e",
        "integration_test",
        "test_driver",
        "testing",
    ];
    let mut folders = file.split('/').rev().skip(1);
    test_calls::is_test_file(file) || folders.any(|folder| FOLDERS.contains(&folder))
}

#[cfg(test)]
mod tests {
    use super::{Added, Order, written};

    #[test]
    fn parts_at_one_position_close_and_open_in_the_right_order() {
        let one = |at, order, text: &str| Added {
            at,
            order,
            text: text.to_owned(),
        };
        // An outer call around an inner one that ends where the outer one ends.
        let added = vec![
            one(0, Order::Begin, "A("),
            one(3, Order::End, ")a"),
            one(0, Order::Begin, "B("),
            one(3, Order::End, ")b"),
            one(3, Order::Step, "S;"),
        ];
        assert_eq!(written("xyz", added), "A(B(xyz)b)aS;");
    }
}
