//! Writes the counting into a copy of the text of a file. Each line keeps its number.

use super::doors::{Doors, Read, said};
use crate::code::{self, below, children, field};
use crate::test_calls;
use tree_sitter::Node;

/// Calls in a test statement that starts several requests at one moment.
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
        let Some(asked) = doors.asked(file, call, text) else {
            continue;
        };
        let Some(arguments) = field(call, "arguments") else {
            continue;
        };
        let (site, method) = (sites.len(), asked.method.as_str());
        let mut put = |at, order, text| added.push(Added { at, order, text });
        if is_dart(file) {
            let values: Vec<Node<'_>> = children(arguments);
            put(
                call.start_byte(),
                Order::Begin,
                format!("(heCall({site},'{method}',{}),", values.len()),
            );
            put(call.end_byte(), Order::End, ").heGot".to_owned());
            for value in values {
                let parts = children(value);
                let (label, value) = match (value.kind(), parts.first(), parts.last()) {
                    ("named_argument", Some(label), Some(value)) => {
                        (said(*label, text).trim_end_matches(':').trim(), *value)
                    }
                    _ => ("", value),
                };
                put(
                    value.start_byte(),
                    Order::Begin,
                    format!("heValue({site},'{label}',"),
                );
                put(value.end_byte(), Order::End, ")".to_owned());
            }
        } else {
            put(call.start_byte(), Order::Begin, format!("__heGot({site},"));
            put(call.end_byte(), Order::End, ")".to_owned());
            let ask = format!("...__heAsk({site},'{method}',[");
            let (from, to) = (arguments.start_byte() + 1, arguments.end_byte() - 1);
            if from == to {
                put(from, Order::Begin, ask + "])");
            } else {
                put(from, Order::Begin, ask);
                put(to, Order::End, "])".to_owned());
            }
        }
        sites.push(Site {
            file: file.to_owned(),
            line: line(call),
            method: asked.method,
            is_read: asked.is_read,
            answer: answer(call, text).unwrap_or_default().to_owned(),
        });
    }
    (!added.is_empty()).then(|| written(text, added))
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
    for node in below(tree.root_node()) {
        let kind = node.kind();
        let is_statement = kind.ends_with("_statement") || kind.ends_with("_declaration");
        let is_function = kind.contains("function");
        let in_block = node
            .parent()
            .is_some_and(|outer| matches!(outer.kind(), "block" | "statement_block"));
        if !is_statement || is_function || !in_block {
            continue;
        }
        let Some(is_test) = holder(node, text) else {
            continue;
        };
        let word = if is_test { "heStep" } else { "heHelp" };
        let start = if is_dart(file) { "" } else { "__" };
        let own = said(node, text);
        let many = if TOGETHER.iter().any(|call| own.contains(call)) {
            "!"
        } else {
            ""
        };
        added.push(Added {
            at: node.start_byte(),
            order: Order::Step,
            text: format!("{start}{word}('{file}:{}{many}');", line(node)),
        });
    }
    (!added.is_empty()).then(|| written(text, added))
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
