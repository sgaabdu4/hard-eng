use super::each;
use crate::code::{Code, ancestors, children, field, is_function};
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
const EACH: [&str; 36] = [
    "from",
    "generate",
    "apply",
    "applymap",
    "transform",
    "each",
    "groupBy",
    "takeWhile",
    "skipWhile",
    "indexWhere",
    "lastIndexWhere",
    "replaceAllMapped",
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

/// The functions of `re` that build a pattern.
const PYTHON: [&str; 9] = [
    "compile",
    "match",
    "fullmatch",
    "search",
    "sub",
    "subn",
    "split",
    "findall",
    "finditer",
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
        "regex" => true,
        "call" => called.is_some_and(|called| {
            let word = code.said(called).rsplit('.').next();
            word.is_some_and(|word| PYTHON.contains(&word))
        }),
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
    let mut is_in_function = false;
    for outer in ancestors(node) {
        let is_one_time = is_list
            || ONE_TIME
                .iter()
                .any(|part| field(outer, part) == Some(inner));
        // The list of a comprehension stands in a part of its own.
        is_list = is_one_time && is_first_list(outer);
        if LOOPS.contains(&outer.kind()) && !is_one_time
            || is_in_function && is_for_each(code, outer, inner)
        {
            return true;
        }
        if matches!(outer.kind(), "arguments" | "argument_list") {
            is_in_function = is_any_function(inner);
        }
        inner = outer;
    }
    false
}

/// The list of the first `for` of a comprehension is read one time, and that of a second `for` on each pass of the first.
fn is_first_list(clause: Node<'_>) -> bool {
    let is_clause = |node: &Node<'_>| node.kind() == "for_in_clause";
    let first = clause
        .parent()
        .and_then(|whole| children(whole).into_iter().find(is_clause));
    first == Some(clause)
}

/// A function as an argument, also in brackets or as `key=lambda ...`.
fn is_any_function(node: Node<'_>) -> bool {
    match node.kind() {
        "lambda" => true,
        "keyword_argument" => field(node, "value").is_some_and(is_any_function),
        "parenthesized_expression" => node.named_child(0).is_some_and(is_any_function),
        _ => is_function(node),
    }
}

/// `all.map<bool>` as `all.map`. A `<` further to the front belongs to another call.
fn without_types(said: &str) -> &str {
    let mut open = 0_usize;
    for (at, letter) in said.char_indices().rev() {
        match letter {
            '>' => open += 1,
            '<' => open = open.saturating_sub(1),
            _ => {}
        }
        if open == 0 {
            return if letter == '<' {
                said.get(..at).unwrap_or(said)
            } else {
                said
            };
        }
    }
    said
}

/// `list.map(...)` and `map(..., list)`, seen from the arguments.
fn is_for_each(code: Code<'_>, call: Node<'_>, arguments: Node<'_>) -> bool {
    field(call, "arguments") == Some(arguments)
        && field(call, "function").is_some_and(|called| {
            let word = without_types(code.said(called)).rsplit(['.', '?']).next();
            word.is_some_and(|word| EACH.contains(&word))
        })
}
