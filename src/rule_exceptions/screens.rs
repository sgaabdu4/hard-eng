use super::{each, placing};
use crate::code::{Code, ancestors, below, children, field, taker};
use tree_sitter::Node;

/// Words in the name of a part that only fills the time.
const WAITING: [&str; 7] = [
    "load",
    "spin",
    "progress",
    "indicator",
    "busy",
    "pending",
    "placeholder",
];
/// Calls that join class names.
const JOINS: [&str; 4] = ["cn", "clsx", "classNames", "twMerge"];

/// The styling on the line has no look: it only places parts, or it stands on a text for screen readers.
pub(super) fn are_unseen(code: Code<'_>, row: usize) -> bool {
    let nodes = code.on_row(row);
    let is_style =
        |node: &Node<'_>| node.kind().contains("identifier") && code.said(*node) == "style";
    let styles: Vec<_> = nodes.iter().copied().filter(is_style).collect();
    let in_style = |text: Node<'_>| {
        ancestors(text).any(|outer| styles.iter().any(|style| style.parent() == Some(outer)))
    };
    let texts: Vec<_> = nodes
        .iter()
        .copied()
        .filter(|node| matches!(node.kind(), "string" | "template_string"))
        .filter(|text| !in_style(*text))
        .collect();
    let has_class = texts.iter().any(|text| !is_plain(code, *text));
    let is_import = nodes.iter().any(|node| node.kind() == "import_statement");
    (has_class || !styles.is_empty())
        && !is_import
        && styles
            .iter()
            .all(|style| placing::is_placing_style(code, *style))
        && texts
            .iter()
            .all(|text| is_plain(code, *text) || is_placing(code, *text))
}

/// The words of a class list, without the texts that a template takes in. These stand as texts of their own.
fn is_placing(code: Code<'_>, text: Node<'_>) -> bool {
    let words: Vec<_> = children(text)
        .into_iter()
        .filter(|part| part.kind() != "template_substitution")
        .map(|part| code.said(part))
        .collect();
    placing::only_place(&words.join(" "))
}

/// A text of another attribute, of a call such as `t("saved")` that joins no class names, or the choice of a look that a
/// shared part gives, such as `buttonClass("primary")`.
fn is_plain<'t>(code: Code<'t>, text: Node<'t>) -> bool {
    let is_class = ancestors(text)
        .find(|outer| outer.kind() == "jsx_attribute")
        .and_then(|outer| outer.named_child(0))
        .is_some_and(|name| code.said(name).to_lowercase().contains("class"));
    let is_told = taker(text)
        .and_then(|call| field(call, "function"))
        .is_some_and(|called| !JOINS.contains(&code.said(called)));
    let word = code.said(text).trim_matches(['"', '\'']);
    match is_class {
        true => is_told && placing::is_choice(word),
        false => is_told || attribute(code, text).is_some(),
    }
}

/// The name of the attribute of which `value` is the whole value.
fn attribute<'t>(code: Code<'t>, value: Node<'t>) -> Option<&'t str> {
    let parent = value
        .parent()
        .filter(|parent| parent.kind() == "jsx_attribute")?;
    parent.named_child(0).map(|name| code.said(name))
}

/// Each `Suspense` on the line waits with real content: a part that gets the same data as a part it waits for.
pub(super) fn show_content(code: Code<'_>, row: usize) -> bool {
    let nodes = code.on_row(row);
    let is_other = nodes.iter().any(|node| match node.kind() {
        "ternary_expression" | "if_statement" | "binary_expression" => true,
        "jsx_text" | "string_fragment" => code.said(*node).contains("oading"),
        _ => false,
    });
    let waits: Vec<_> = nodes
        .iter()
        .copied()
        .filter(|node| {
            node.kind() == "jsx_opening_element"
                && matches!(name(code, *node), "Suspense" | "React.Suspense")
        })
        .collect();
    !is_other && each(&waits, |one| gets_same_data(code, one))
}

fn name<'t>(code: Code<'t>, part: Node<'t>) -> &'t str {
    field(part, "name").map_or("", |name| code.said(name))
}

fn is_part(node: &Node<'_>) -> bool {
    matches!(
        node.kind(),
        "jsx_self_closing_element" | "jsx_opening_element"
    )
}

/// The attributes that hand on a value by its name, such as `rows={rows}`.
fn data<'t>(code: Code<'t>, part: Node<'t>) -> Vec<&'t str> {
    let hands_on = |one: &Node<'t>| {
        let value = one.named_child(1).and_then(|value| value.named_child(0));
        one.kind() == "jsx_attribute"
            && value.is_some_and(|value| matches!(value.kind(), "identifier" | "member_expression"))
            && one.named_child(0).is_some_and(|name| {
                !matches!(code.said(name), "className" | "style" | "key" | "size")
            })
    };
    let all = children(part).into_iter().filter(hands_on);
    all.map(|one| code.said(one)).collect()
}

fn gets_same_data<'t>(code: Code<'t>, suspense: Node<'t>) -> bool {
    let is_fallback = |part: &Node<'t>| {
        part.kind() == "jsx_attribute"
            && part.named_child(0).map(|name| code.said(name)) == Some("fallback")
    };
    let Some(whole) = suspense.parent() else {
        return false;
    };
    let Some(fallback) = children(suspense).into_iter().find(is_fallback) else {
        return false;
    };
    let shown: Vec<_> = below(fallback).into_iter().filter(is_part).collect();
    let is_filler = |part: &Node<'t>| {
        let name = name(code, *part).to_lowercase();
        WAITING.iter().any(|word| name.contains(word))
    };
    let waited: Vec<_> = children(whole)
        .into_iter()
        .filter(|part| *part != suspense)
        .flat_map(below)
        .filter(is_part)
        .flat_map(|part| data(code, part))
        .collect();
    !shown.iter().any(is_filler)
        && !code.said(fallback).contains("oading")
        && shown
            .into_iter()
            .flat_map(|part| data(code, part))
            .any(|one| waited.contains(&one))
}
