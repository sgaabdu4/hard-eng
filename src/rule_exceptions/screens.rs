use super::each;
use crate::code::{Code, ancestors, below, children, field};
use tree_sitter::Node;

/// Words in the name of a part that only fills the time.
const WAITING: [&str; 9] = [
    "load",
    "spin",
    "progress",
    "busy",
    "wait",
    "pending",
    "placeholder",
    "blank",
    "empty",
];
/// Attributes that only change how a part looks.
const LOOKS: [&str; 11] = [
    "className",
    "style",
    "size",
    "width",
    "height",
    "label",
    "title",
    "variant",
    "color",
    "tone",
    "key",
];

/// The only styling on the line is `className="sr-only"`: a text for screen readers has no look.
pub(super) fn are_unseen(code: Code<'_>, row: usize) -> bool {
    let nodes = code.on_row(row);
    let texts: Vec<_> = nodes
        .iter()
        .copied()
        .filter(|node| matches!(node.kind(), "string" | "template_string"))
        .collect();
    let has_class = texts.iter().any(|text| is_unseen(code, *text));
    let is_styled = nodes
        .iter()
        .any(|node| node.kind() == "import_statement" || code.said(*node) == "style");
    has_class && !is_styled && each(&texts, |text| is_unseen(code, text) || is_plain(code, text))
}

fn is_unseen<'t>(code: Code<'t>, text: Node<'t>) -> bool {
    attribute(code, text) == Some("className")
        && code.said(text).trim_matches(['"', '\'']).trim() == "sr-only"
}

fn is_plain<'t>(code: Code<'t>, text: Node<'t>) -> bool {
    attribute(code, text).is_some_and(|name| !name.to_lowercase().contains("class"))
}

/// The name of the attribute of which `value` is the whole value.
fn attribute<'t>(code: Code<'t>, value: Node<'t>) -> Option<&'t str> {
    let parent = value
        .parent()
        .filter(|parent| parent.kind() == "jsx_attribute")?;
    parent.named_child(0).map(|name| code.said(name))
}

/// Each `Suspense` on the line shows real content while it waits, a part that gets data of the page.
pub(super) fn show_content(code: Code<'_>, row: usize) -> bool {
    let line = code.text.split('\n').nth(row).unwrap_or_default();
    if tells_to_wait(line) {
        return false;
    }
    let waits: Vec<_> = code
        .on_row(row)
        .iter()
        .copied()
        .filter(|node| {
            matches!(
                node.kind(),
                "jsx_opening_element" | "ternary_expression" | "if_statement" | "binary_expression"
            )
        })
        .filter(|node| {
            node.kind() != "jsx_opening_element"
                || code.said(*node).starts_with("<Suspense")
                || code.said(*node).starts_with("<React.Suspense")
        })
        .collect();
    each(&waits, |one| {
        children(one)
            .into_iter()
            .find(|part| {
                part.kind() == "jsx_attribute"
                    && part.named_child(0).map(|name| code.said(name)) == Some("fallback")
            })
            .is_some_and(|fallback| is_content(code, fallback))
    })
}

fn tells_to_wait(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("loading") || text.contains("pending")
}

fn is_content(code: Code<'_>, fallback: Node<'_>) -> bool {
    let part = fallback
        .named_child(1)
        .and_then(|value| value.named_child(0))
        .map(|part| match part.kind() {
            "jsx_element" => field(part, "open_tag").unwrap_or(part),
            _ => part,
        });
    let is_part = |part: &Node<'_>| {
        matches!(
            part.kind(),
            "jsx_self_closing_element" | "jsx_opening_element"
        ) && field(*part, "name").is_some_and(|name| {
            let name = code.said(name);
            let small = name.to_lowercase();
            name.starts_with(|c: char| c.is_uppercase())
                && !WAITING.iter().any(|word| small.contains(word))
        })
    };
    let gets_data = |part: Node<'_>| {
        children(part).into_iter().any(|one| {
            let name = one.named_child(0).map_or("", |name| code.said(name));
            one.kind() == "jsx_attribute"
                && !LOOKS.contains(&name)
                && one
                    .named_child(1)
                    .is_some_and(|value| value.kind() == "jsx_expression" && is_data(code, value))
        })
    };
    !tells_to_wait(code.said(fallback)) && part.filter(is_part).is_some_and(gets_data)
}

/// A number, a text or a function is no data of the page.
fn is_data(code: Code<'_>, value: Node<'_>) -> bool {
    below(value).iter().any(|node| {
        node.kind() == "identifier"
            && !ancestors(*node)
                .take_while(|outer| *outer != value)
                .any(crate::code::is_function)
            && !code.said(*node).starts_with("on")
    })
}
