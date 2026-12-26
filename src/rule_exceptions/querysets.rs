use crate::code::{Code, ancestors, children, field};
use tree_sitter::Node;

/// The first steps and the later steps that read no row.
const STARTS: [&str; 3] = ["all", "filter", "exclude"];
const LAZY: [&str; 9] = [
    "all",
    "filter",
    "exclude",
    "order_by",
    "select_related",
    "prefetch_related",
    "distinct",
    "annotate",
    "reverse",
];
/// The other forms of this rule that can stand on the same line.
const READS: [&str; 4] = ["get", "query", "select", "first"];

/// Each query of the line is the `queryset` of a view class. Django reads its rows only when a request asks.
pub(super) fn are_lazy(code: Code<'_>, row: usize) -> bool {
    let starting = code
        .on_row(row)
        .iter()
        .filter(|node| node.start_position().row == row);
    let mut queries = 0;
    for node in starting {
        if node.kind() == "string" && code.said(*node).to_ascii_lowercase().contains("select") {
            return false;
        }
        let Some((model, step)) = method(code, *node) else {
            continue;
        };
        if field(model, "attribute").is_some_and(|word| code.said(word) == "objects") {
            if !(STARTS.contains(&step) && is_view_queryset(code, *node)) {
                return false;
            }
            queries += 1;
        } else if READS.contains(&step) && !is_in_chain(*node) {
            return false;
        }
    }
    queries > 0
}

/// The object and the name of a method call.
fn method<'t>(code: Code<'t>, call: Node<'t>) -> Option<(Node<'t>, &'t str)> {
    let called = field(call, "function").filter(|_| call.kind() == "call")?;
    let object = field(called, "object")?;
    Some((object, code.said(field(called, "attribute")?)))
}

/// A later step of a chain, which is judged with the first one.
fn is_in_chain(call: Node<'_>) -> bool {
    ancestors(call).any(|node| node.kind() == "attribute")
}

fn is_view_queryset<'t>(code: Code<'t>, first: Node<'t>) -> bool {
    let mut value = first;
    while let Some(next) = value
        .parent()
        .filter(|step| step.kind() == "attribute" && field(*step, "object") == Some(value))
        .and_then(|step| step.parent())
    {
        if !method(code, next).is_some_and(|(_, step)| LAZY.contains(&step)) {
            return false;
        }
        value = next;
    }
    while let Some(outer) = value
        .parent()
        .filter(|node| node.kind() == "parenthesized_expression")
    {
        value = outer;
    }
    let is_named = |node: &Node<'t>| {
        field(*node, "right") == Some(value)
            && field(*node, "left").is_some_and(|name| code.said(name) == "queryset")
    };
    let class = value
        .parent()
        .filter(|node| node.kind() == "assignment" && is_named(node))
        .and_then(|assignment| assignment.parent()?.parent())
        .filter(|block| block.kind() == "block")
        .and_then(|block| block.parent())
        .filter(|class| class.kind() == "class_definition");
    let bases = class.and_then(|class| field(class, "superclasses"));
    bases.is_some_and(|bases| {
        children(bases).into_iter().any(|base| {
            let name = field(base, "attribute").unwrap_or(base);
            code.said(name).contains("View")
        })
    })
}
