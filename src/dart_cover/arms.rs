use super::reach::{SKIPPED, holds, line_of, start};
use crate::code::all_children;
use tree_sitter::Node;

fn token<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    all_children(node)
        .into_iter()
        .find(|part| part.kind() == kind)
}

fn named<'t>(node: Node<'t>) -> Option<Node<'t>> {
    all_children(node)
        .into_iter()
        .find(|part| part.is_named() && !SKIPPED.contains(&part.kind()))
}

pub fn is_null_aware(node: Node<'_>) -> bool {
    match node.kind() {
        "null_aware_expression_element" | "null_aware_map_element" => true,
        "spread_element" => holds(node, "...?"),
        _ => false,
    }
}

pub fn counts_default(cases: &[Node<'_>]) -> bool {
    cases
        .iter()
        .filter(|case| case.kind() == "switch_statement_case")
        .all(|case| {
            holds(*case, "constant_pattern") && !holds(*case, "when") && !holds(*case, "||")
        })
}

fn ends_with_a_name(holder: Node<'_>, text: &str) -> bool {
    let parts = all_children(holder).into_iter();
    let mut pending: Vec<_> = parts.skip_while(|part| part.kind() != "case").collect();
    if pending.iter().any(|part| part.kind() == "when") {
        return false;
    }
    let body = holder.child_by_field_name("consequence");
    pending.retain(|part| body.is_none_or(|body| part.end_byte() <= body.start_byte()));
    pending.reverse();
    let is_blank = |node: Node<'_>| text.get(node.byte_range()) == Some("_");
    let (mut ends, mut listed) = (false, false);
    while let Some(part) = pending.pop() {
        let name = part.child_by_field_name("name");
        if part.kind() == "variable_pattern" && name.is_some_and(|name| !is_blank(name)) {
            (ends, listed) = (true, false);
        } else if SKIPPED.contains(&part.kind()) {
            continue;
        } else if part.child_count() > 0 {
            pending.extend(all_children(part).into_iter().rev());
        } else {
            listed |= part.kind() == ",";
            ends &= match part.kind() {
                "||" => return false,
                ")" | "]" | "}" | "," | "..." | "var" | "final" => true,
                "&&" => false,
                _ => !listed || is_blank(part),
            };
        }
    }
    ends
}

fn is_consequence(holder: Node<'_>, body: Node<'_>) -> bool {
    holder.child_by_field_name("consequence") == Some(body)
}

fn starts_an_arm(node: Node<'_>, text: &str) -> bool {
    node.parent().is_some_and(|holder| {
        let is = |name| holder.child_by_field_name(name) == Some(node);
        let counted = match holder.kind() {
            "for_statement" => !holds(holder, "await"),
            "for_element" => !holds(holder, "in"),
            _ => !is_consequence(holder, node) || !ends_with_a_name(holder, text),
        };
        counted && (is("consequence") || is("alternative") || is("body"))
    })
}

// Dart counts an arm where its compiled code starts, which is not always its first word.
pub fn arm_row(holder: Node<'_>, body: Node<'_>, text: &str) -> Option<u32> {
    if is_consequence(holder, body) && ends_with_a_name(holder, text) {
        let is_else_block = body.kind() == "block"
            && holder
                .parent()
                .is_some_and(|outer| outer.child_by_field_name("alternative") == Some(holder));
        return (is_else_block || !starts_an_arm(holder, text)).then(|| start(holder));
    }
    let each = holds(holder, "in");
    if each && holds(holder, "await") {
        return Some(start(holder));
    }
    match body.kind() {
        "for_statement" if holds(body, "in") && !holds(body, "await") && !each => None,
        "try_statement" if !each => None,
        "empty_statement" => None,
        "labeled_statement" => arm_row(holder, all_children(body).pop()?, text),
        "expression_statement" if each => Some(line_of(body.end_position().row)),
        "expression_statement" => place(named(body)?),
        "assert_statement" if !each => place(named(named(body)?)?),
        kind if kind == "block" || kind.ends_with("_statement") => Some(start(body)),
        _ if each || is_null_aware(body) || holds(body, "in") => None,
        _ => element_row(body),
    }
}

pub fn element_row(element: Node<'_>) -> Option<u32> {
    match element.kind() {
        "map_element" | "null_aware_map_element" => token(element, ":").map(start),
        "spread_element" => place(element.child_by_field_name("value")?),
        "null_aware_expression_element" => place(named(element)?),
        "if_element" | "for_element" => Some(start(element)),
        _ => place(element),
    }
}

fn null_checked(node: Node<'_>) -> Option<Node<'_>> {
    let mut link = node;
    loop {
        link = match link.kind() {
            "null_aware_member_expression" | "null_aware_index_expression" => {
                return link.child_by_field_name("object");
            }
            "call_expression" | "instantiation_expression" => link.child_by_field_name("function"),
            "null_assertion_expression" => link.child_by_field_name("value"),
            _ => link.child_by_field_name("object"),
        }?;
    }
}

fn placed_by(value: Node<'_>) -> Option<Node<'_>> {
    let field = |name| value.child_by_field_name(name);
    let checked = null_checked(value);
    if checked.is_some() {
        return checked;
    }
    match value.kind() {
        "call_expression" => field("function").filter(|called| {
            matches!(
                called.kind(),
                "identifier"
                    | "member_expression"
                    | "instantiation_expression"
                    | "static_member_shorthand"
            )
        }),
        "instantiation_expression" => field("function"),
        "assignment_expression" => field("left").filter(|_| !holds(value, "??=")),
        "postfix_expression" => field("argument"),
        "parenthesized_expression" | "cascade" => named(value),
        "unary_expression" => all_children(value)
            .pop()
            .filter(|_| holds(value, "increment_operator")),
        _ => None,
    }
}

fn place(expression: Node<'_>) -> Option<u32> {
    let mut value = expression;
    while let Some(inner) = placed_by(value) {
        value = inner;
    }
    let field = |name| value.child_by_field_name(name);
    let at = match value.kind() {
        "call_expression" => field("arguments")?,
        "assignment_expression" => field("operator").filter(|sign| start(*sign) == start(value))?,
        "member_expression" => field("property")?,
        "index_expression" => token(value, "[")?,
        "assignable_expression" => field("property")
            .or_else(|| token(value, "["))
            .unwrap_or(value),
        "null_assertion_expression" => token(value, "!")?,
        "conditional_expression" => token(value, "?")?,
        "if_null_expression" => token(value, "??")?,
        "logical_and_expression" => token(value, "&&")?,
        "logical_or_expression" => token(value, "||")?,
        "type_test_expression" | "type_cast_expression" => all_children(value).pop()?,
        "new_expression" => field("type")?,
        "string_literal" if value.child_count() > 1 => return None,
        "unary_expression"
        | "throw_expression"
        | "constructor_invocation"
        | "function_expression"
        | "switch_expression"
        | "static_member_shorthand"
        | "string_literal"
        | "symbol_literal"
        | "list_literal"
        | "set_or_map_literal"
        | "record_literal"
        | "identifier" => value,
        _ => field("operator")?,
    };
    Some(start(at))
}
