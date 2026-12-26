use super::each;
use crate::code::{Code, ancestors, field};
use tree_sitter::Node;

const LOOPS: [&str; 9] = [
    "for_statement",
    "for_in_statement",
    "for_element",
    "while_statement",
    "do_statement",
    "list_comprehension",
    "set_comprehension",
    "dictionary_comprehension",
    "generator_expression",
];
/// The part of a loop head that runs one time.
const ONE_TIME: [&str; 4] = ["right", "initializer", "init", "value"];
/// Calls that run the function they get for each element.
const EACH: [&str; 24] = [
    "map",
    "flatMap",
    "forEach",
    "filter",
    "some",
    "every",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "reduce",
    "reduceRight",
    "sort",
    "toSorted",
    "where",
    "any",
    "expand",
    "fold",
    "firstWhere",
    "lastWhere",
    "singleWhere",
    "removeWhere",
    "retainWhere",
    "sorted",
];

/// Each pattern on the line is built outside of a loop. One call then costs less than a millionth of a second.
pub(super) fn are_outside_loops(code: Code<'_>, row: usize) -> bool {
    let built: Vec<_> = code
        .on_row(row)
        .iter()
        .copied()
        .filter(|node| builds(code, *node))
        .collect();
    each(&built, |one| !is_repeated(code, one))
}

fn builds(code: Code<'_>, node: Node<'_>) -> bool {
    let called = field(node, "function").or_else(|| field(node, "constructor"));
    match node.kind() {
        "regex" | "call" => true,
        "call_expression" | "new_expression" => {
            code.said(node).starts_with("new")
                || called.is_some_and(|called| code.said(called).ends_with("RegExp"))
        }
        _ => false,
    }
}

fn is_repeated(code: Code<'_>, node: Node<'_>) -> bool {
    let mut inner = node;
    let mut is_list = false;
    for outer in ancestors(node) {
        let is_one_time = is_list
            || ONE_TIME
                .iter()
                .any(|part| field(outer, part) == Some(inner));
        // The list of a comprehension stands in a part of its own.
        is_list = is_one_time && outer.kind() == "for_in_clause";
        if LOOPS.contains(&outer.kind()) && !is_one_time || is_for_each(code, outer, inner) {
            return true;
        }
        inner = outer;
    }
    false
}

/// `list.map(...)` and `map(..., list)`, seen from the arguments.
fn is_for_each(code: Code<'_>, call: Node<'_>, arguments: Node<'_>) -> bool {
    field(call, "arguments") == Some(arguments)
        && field(call, "function").is_some_and(|called| {
            let word = code.said(called).rsplit(['.', '?']).next();
            word.is_some_and(|word| EACH.contains(&word))
        })
}
