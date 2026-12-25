use super::{call_of, each, holds, is_wrapper, named_by};
use crate::code::{Code, DEPTH, ancestors, arguments, below, children, field, is_function, taker};
use std::collections::BTreeSet;
use tree_sitter::Node;

const TIMERS: [&str; 3] = ["setTimeout", "globalThis.setTimeout", "window.setTimeout"];
const RACES: [&str; 2] = ["Promise.race", "Promise.any"];
const THEN: [&str; 3] = ["then", "catch", "finally"];
const LISTENS: [&str; 5] = ["on", "once", "addListener", "addEventListener", "then"];

/// Each wait on the line is the upper limit of other work and no wait of a fixed length.
pub(super) fn are_limits(code: Code<'_>, row: usize) -> bool {
    let waits: Vec<_> = code
        .on_row(row)
        .iter()
        .copied()
        .filter(|node| is_wait(code, *node))
        .filter(|node| !is_timer(code, *node) || promise_of(code, *node).is_some())
        .collect();
    each(&waits, |wait| {
        let promise = promise_of(code, wait);
        is_in_race(code, promise.unwrap_or(wait), DEPTH)
            || promise.is_some_and(|promise| has_other_end(code, promise, wait))
    })
}

fn is_timer(code: Code<'_>, call: Node<'_>) -> bool {
    field(call, "function").is_some_and(|called| TIMERS.contains(&code.said(called)))
}

fn is_wait(code: Code<'_>, node: Node<'_>) -> bool {
    let Some(called) = field(node, "function").filter(|_| node.kind() == "call_expression") else {
        return false;
    };
    let name = code.property(called).unwrap_or_else(|| code.said(called));
    is_timer(code, node) || matches!(name, "sleep" | "waitForTimeout" | "setTimeout")
}

/// The promise that the timer ends.
fn promise_of<'t>(code: Code<'t>, timer: Node<'t>) -> Option<Node<'t>> {
    let promise = ancestors(timer).find(|node| {
        let made = field(*node, "constructor").filter(|_| node.kind() == "new_expression");
        made.is_some_and(|made| code.said(made) == "Promise")
    });
    promise.filter(|_| is_timer(code, timer))
}

/// One side of a race with other work, by itself, by its name or as the result of a function that only races call.
fn is_in_race<'t>(code: Code<'t>, value: Node<'t>, depth: usize) -> bool {
    if depth == 0 {
        return false;
    }
    let mut value = value;
    while let Some(parent) = value.parent() {
        let chained = code
            .property(parent)
            .filter(|word| THEN.contains(word))
            .and_then(|_| call_of(parent));
        value = match chained {
            Some(call) => call,
            None if is_wrapper(parent) => parent,
            None => break,
        };
    }
    let Some(parent) = value.parent() else {
        return false;
    };
    if parent.kind() == "array" {
        return is_race(code, parent)
            && children(parent)
                .into_iter()
                .any(|other| other != value && !waits_itself(code, other, DEPTH));
    }
    if let Some(named) = named_by(value) {
        return code.once("name in a race", named, || {
            field(named, "name").is_some_and(|name| {
                each(&code.uses(named, name), |one| {
                    is_in_race(code, one, depth - 1)
                })
            })
        });
    }
    made_by(value).is_some_and(|function| {
        code.once("result in a race", function, || {
            is_called_in_race(code, function, depth)
        })
    })
}

fn is_called_in_race<'t>(code: Code<'t>, function: Node<'t>, depth: usize) -> bool {
    let calls = Some(function).and_then(|function| {
        let declaration = named_by(function).or_else(|| {
            let is_open = function.parent()?.kind() != "export_statement";
            (function.kind() == "function_declaration" && is_open).then_some(function)
        })?;
        Some(code.uses(declaration, field(declaration, "name")?))
    });
    calls.is_some_and(|calls| {
        each(&calls, |one| {
            call_of(one).is_some_and(|call| is_in_race(code, call, depth - 1))
        })
    })
}

fn is_race(code: Code<'_>, list: Node<'_>) -> bool {
    let called = taker(list).and_then(|call| field(call, "function"));
    called.is_some_and(|called| RACES.contains(&code.said(called)))
}

/// Whether the side of a race only pauses: it waits, it never ends, or a function of this file that it calls does so.
fn waits_itself<'t>(code: Code<'t>, node: Node<'t>, depth: usize) -> bool {
    let value = Some(node)
        .filter(|node| node.kind() == "identifier")
        .and_then(|name| code.value(name));
    below(value.unwrap_or(node)).into_iter().any(|part| {
        is_wait(code, part) || never_ends(code, part) || depth > 0 && calls_pause(code, part, depth)
    })
}

fn never_ends<'t>(code: Code<'t>, node: Node<'t>) -> bool {
    let is_promise = node.kind() == "new_expression"
        && field(node, "constructor").is_some_and(|made| code.said(made) == "Promise");
    is_promise
        && arguments(node).first().is_some_and(|work| {
            is_function(*work)
                && given(code, *work)
                    .iter()
                    .all(|word| code.named(word, *work).len() < 2)
        })
}

fn calls_pause<'t>(code: Code<'t>, call: Node<'t>, depth: usize) -> bool {
    let called = field(call, "function")
        .filter(|called| call.kind() == "call_expression" && called.kind() == "identifier");
    called.is_some_and(|called| {
        let declared = code
            .named(code.said(called), code.root)
            .iter()
            .find_map(|name| {
                name.parent().filter(|parent| {
                    parent.kind() == "function_declaration" && field(*parent, "name") == Some(*name)
                })
            });
        let function = code.value(called).or(declared);
        function
            .filter(|one| is_function(*one))
            .is_some_and(|function| {
                code.once("pauses", function, || {
                    waits_itself(code, function, depth - 1)
                })
            })
    })
}

/// The function whose result is `value`.
fn made_by(value: Node<'_>) -> Option<Node<'_>> {
    let parent = value.parent()?;
    if parent.kind() == "arrow_function" {
        return Some(parent);
    }
    let block = parent
        .parent()
        .filter(|_| parent.kind() == "return_statement")?;
    block.parent().filter(|outer| is_function(*outer))
}

/// Something besides the timer ends the promise: a listener beside it with the same function, or, for a timer that only rejects, any use of the other function.
fn has_other_end<'t>(code: Code<'t>, promise: Node<'t>, timer: Node<'t>) -> bool {
    let Some(work) = arguments(promise).first().copied() else {
        return false;
    };
    // Inside a listener the timer is a pause after its event.
    if ancestors(timer).find(|node| is_function(*node)) != Some(work) {
        return false;
    }
    let Some(ends) = arguments(timer).first().map(|end| code.called_by(*end)) else {
        return false;
    };
    let given = given(code, work);
    let own: BTreeSet<&str> = below(work)
        .into_iter()
        .filter(|node| matches!(node.kind(), "variable_declarator" | "function_declaration"))
        .filter_map(|node| field(node, "name"))
        .map(|name| code.said(name))
        .chain(given.iter().copied())
        .collect();
    let ends: BTreeSet<&str> = ends.intersection(&own).copied().collect();
    let only_rejects = ends.len() == 1 && given.get(1).is_some_and(|word| ends.contains(word));
    let is_resolved = only_rejects
        && given.first().is_some_and(|word| {
            let uses = code.named(word, work);
            uses.iter().skip(1).any(|one| !holds(timer, *one))
        });
    let is_same = |node: Node<'t>| !holds(timer, node) && !code.called_by(node).is_disjoint(&ends);
    is_resolved
        || below(work)
            .into_iter()
            .any(|node| listeners(code, node).into_iter().any(is_same))
}

fn given<'t>(code: Code<'t>, work: Node<'t>) -> Vec<&'t str> {
    if let Some(one) = field(work, "parameter") {
        return vec![code.said(one)];
    }
    let list = field(work, "parameters").map(children).unwrap_or_default();
    list.into_iter()
        .map(|part| code.said(field(part, "pattern").unwrap_or(part)))
        .collect()
}

/// The functions that `node` sets as listeners, as in `child.once("exit", done)` or `image.onload = done`.
fn listeners<'t>(code: Code<'t>, node: Node<'t>) -> Vec<Node<'t>> {
    let word = |member: Option<Node<'t>>| member.and_then(|member| code.property(member));
    match node.kind() {
        "call_expression"
            if word(field(node, "function")).is_some_and(|word| LISTENS.contains(&word)) =>
        {
            arguments(node)
        }
        "assignment_expression"
            if word(field(node, "left")).is_some_and(|word| word.starts_with("on")) =>
        {
            field(node, "right").into_iter().collect()
        }
        _ => Vec::new(),
    }
}
