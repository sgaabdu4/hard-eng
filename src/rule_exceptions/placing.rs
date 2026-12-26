//! What on a line of a screen only places its parts and gives them no look.

use crate::code::{Code, DECLARATORS, WRAPPERS, below, children, field};
use tree_sitter::Node;

/// Class names that place, each alone or with `-` and a value behind it.
const CLASSES: [&str; 84] = [
    "absolute",
    "align",
    "aspect",
    "auto-cols",
    "auto-rows",
    "basis",
    "block",
    "bottom",
    "box-border",
    "box-content",
    "clear",
    "col",
    "columns",
    "contents",
    "container",
    "end",
    "fixed",
    "flex",
    "float",
    "flow-root",
    "gap",
    "gap-x",
    "gap-y",
    "grid",
    "grow",
    "h",
    "hidden",
    "inline",
    "inline-block",
    "inline-flex",
    "inline-grid",
    "inset",
    "inset-x",
    "inset-y",
    "invisible",
    "isolate",
    "isolation",
    "items",
    "justify",
    "left",
    "m",
    "max-h",
    "max-w",
    "mb",
    "me",
    "min-h",
    "min-w",
    "ml",
    "mr",
    "ms",
    "mt",
    "mx",
    "my",
    "not-sr-only",
    "object",
    "order",
    "overflow",
    "p",
    "pb",
    "pe",
    "pl",
    "place",
    "pr",
    "ps",
    "pt",
    "px",
    "py",
    "relative",
    "right",
    "row",
    "self",
    "shrink",
    "size",
    "space-x",
    "space-y",
    "sr-only",
    "start",
    "static",
    "sticky",
    "top",
    "translate",
    "visible",
    "w",
    "z",
];
/// Words behind `text-` that place a text. All others give it a size or a colour.
const TEXT: [&str; 6] = ["center", "end", "justify", "left", "right", "start"];
/// Class names of one word that give a look.
const LOOKS: [&str; 17] = [
    "antialiased",
    "blur",
    "border",
    "capitalize",
    "grayscale",
    "invert",
    "italic",
    "lowercase",
    "outline",
    "overline",
    "ring",
    "rounded",
    "shadow",
    "transition",
    "truncate",
    "underline",
    "uppercase",
];
/// Properties that place, each alone or with a further part behind it, such as `marginTop`.
const PROPERTIES: [&str; 40] = [
    "align",
    "aspect-ratio",
    "block-size",
    "bottom",
    "box-sizing",
    "clear",
    "column-gap",
    "contain",
    "container",
    "display",
    "flex",
    "float",
    "gap",
    "grid",
    "height",
    "inline-size",
    "inset",
    "isolation",
    "justify",
    "left",
    "margin",
    "max",
    "min",
    "object",
    "order",
    "overflow",
    "padding",
    "place",
    "position",
    "right",
    "rotate",
    "row-gap",
    "scale",
    "text-align",
    "top",
    "transform",
    "translate",
    "vertical-align",
    "visibility",
    "width",
];
/// How many names a style is followed through.
const DEPTH: usize = 4;

/// Whether each class name in this text only places a part.
pub(super) fn only_place(words: &str) -> bool {
    words.split_whitespace().all(places)
}

/// Whether the word names a choice such as `primary`, and is no class name of Tailwind with a look.
pub(super) fn is_choice(word: &str) -> bool {
    !word.is_empty() && word.chars().all(char::is_alphanumeric) && !LOOKS.contains(&word)
}

fn places(word: &str) -> bool {
    let mut depth = 0_usize;
    let after_variants = word
        .char_indices()
        .filter(|(_, c)| {
            match c {
                '[' | '(' => depth += 1,
                ']' | ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
            *c == ':' && depth == 0
        })
        .last()
        .map_or(0, |(at, _)| at + 1);
    let name = word.get(after_variants..).unwrap_or_default();
    let name = name.trim_matches('!').trim_start_matches('-');
    if let Some(kind) = name.strip_prefix("text-") {
        return TEXT.contains(&kind);
    }
    // An inner shadow and an inner ring begin with the word of a place.
    let is_drawn = is_of(&["inset-shadow", "inset-ring"], name);
    !is_drawn && (is_of(&CLASSES, name) || name == "z-index")
}

/// Whether `name` is one of the list, or one of it with `-` and more behind it.
fn is_of(list: &[&str], name: &str) -> bool {
    list.iter().any(|one| {
        name.strip_prefix(one)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-') && rest.len() > 1)
    })
}

/// Whether the attribute, the name or the assignment `style` here gives only places.
pub(super) fn is_placing_style<'t>(code: Code<'t>, word: Node<'t>) -> bool {
    let Some(outer) = word.parent() else {
        return false;
    };
    let value = match outer.kind() {
        "jsx_attribute" => outer.named_child(1).and_then(|value| value.named_child(0)),
        "assignment_expression" => field(outer, "right"),
        kind if DECLARATORS.contains(&kind) => field(outer, "value"),
        _ => None,
    };
    value.is_some_and(|value| gives_places(code, value, DEPTH))
}

fn gives_places<'t>(code: Code<'t>, style: Node<'t>, depth: usize) -> bool {
    let is_part = |place: &str| {
        field(style, place).is_some_and(|part| gives_places(code, part, depth.saturating_sub(1)))
    };
    match style.kind() {
        _ if depth == 0 => false,
        "object" => children(style).into_iter().all(|one| match one.kind() {
            "pair" => is_place(code, one),
            "spread_element" => one
                .named_child(0)
                .is_some_and(|inner| gives_places(code, inner, depth - 1)),
            "shorthand_property_identifier" => is_property(code.said(one)),
            _ => false,
        }),
        "identifier" => code
            .value(style)
            .is_some_and(|value| gives_places(code, value, depth - 1)),
        "ternary_expression" => is_part("consequence") && is_part("alternative"),
        "undefined" | "null" => true,
        "call_expression" => field(style, "function")
            .filter(|called| called.kind() == "identifier")
            .and_then(|called| code.value(called))
            .filter(|made| made.kind() == "arrow_function")
            .and_then(|made| field(made, "body"))
            .is_some_and(|body| gives_places(code, body, depth - 1)),
        kind if WRAPPERS.contains(&kind) => style
            .named_child(0)
            .is_some_and(|inner| gives_places(code, inner, depth)),
        _ => false,
    }
}

fn is_place<'t>(code: Code<'t>, pair: Node<'t>) -> bool {
    let Some(key) = field(pair, "key") else {
        return false;
    };
    let name = code.said(key).trim_matches(['"', '\'']);
    // A value of the page that its stylesheet reads. A fixed one belongs in the stylesheet.
    if name.starts_with("--") {
        return field(pair, "value").is_some_and(|value| is_computed(code, value));
    }
    is_property(name)
}

fn is_property(name: &str) -> bool {
    let mut words = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            words.push('-');
        }
        words.push(c.to_ascii_lowercase());
    }
    words == "z-index" || is_of(&PROPERTIES, &words)
}

/// Whether the value holds a name that this file does not set to a fixed text or number.
fn is_computed<'t>(code: Code<'t>, value: Node<'t>) -> bool {
    below(value).into_iter().any(|part| {
        part.kind() == "identifier"
            && code.value(part).is_none_or(|set| {
                !matches!(set.kind(), "string" | "number" | "template_string")
                    || below(set).iter().any(|inner| inner.kind() == "identifier")
            })
    })
}
