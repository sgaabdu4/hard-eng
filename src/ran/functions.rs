//! The functions of a script, matched to those that Bun counted in its own form of the same script.

use crate::code::{all_children, below, field, tree};
use std::collections::BTreeSet;
use tree_sitter::Node;

/// A function by its first and last sign in the code that Bun ran, and whether it was called.
pub(super) type Called = (u32, u32, bool);

#[derive(Debug, Default)]
pub(super) struct Function {
    /// The first byte of its body.
    pub(super) place: usize,
    /// The first and the last line of its body.
    rows: (u32, u32),
    inside: Vec<Function>,
}

/// The functions of a script that a test did not call.
#[derive(Debug, Default)]
pub(super) struct Idle {
    pub(super) places: BTreeSet<usize>,
    /// Lines that hold nothing but code of these functions.
    pub(super) lines: Vec<(u32, u32)>,
}

#[derive(Debug, Default)]
struct Counted {
    is_called: bool,
    inside: Vec<Counted>,
}

/// Syntax for which Bun writes a function of its own, or none for one that stands there.
const OWN: [&str; 7] = [
    "accessor",
    "class_static_block",
    "decorator",
    "enum_declaration",
    "internal_module",
    "module",
    "using",
];

pub(super) fn is_function(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "arrow_function"
            | "function_declaration"
            | "function_expression"
            | "generator_function"
            | "generator_function_declaration"
            | "method_definition"
    )
}

fn find(node: Node<'_>, found: &mut Vec<Function>) {
    if let Some(body) = field(node, "body").filter(|_| is_function(node)) {
        let row = |at: usize| u32::try_from(at + 1).unwrap_or(u32::MAX);
        let mut inside = Vec::new();
        for child in all_children(node) {
            find(child, &mut inside);
        }
        found.push(Function {
            place: body.start_byte(),
            rows: (row(body.start_position().row), row(body.end_position().row)),
            inside,
        });
        return;
    }
    for child in all_children(node) {
        find(child, found);
    }
}

fn is_class(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "class" | "class_declaration" | "abstract_class_declaration"
    )
}

/// Whether Bun moves the statement before the others, or `None` when that is not known.
fn is_first(statement: Node<'_>) -> Option<bool> {
    let made = match statement.kind() {
        "export_statement" => field(statement, "declaration").or_else(|| field(statement, "value")),
        _ => Some(statement),
    };
    let Some(mut made) = made else {
        return Some(false);
    };
    let mut is_taken_on = false;
    loop {
        match made.kind() {
            "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
            | "parenthesized_expression" => {}
            "call_expression" | "member_expression" | "subscript_expression" => is_taken_on = true,
            _ => break,
        }
        made = made.named_child(0)?;
    }
    if is_taken_on {
        // The grammar takes the next statement as a part of a default that has no semicolon.
        let is_made_here = is_class(made) || is_function(made);
        return (!is_made_here).then_some(false);
    }
    if is_class(made) {
        let is_sub = all_children(made).iter().any(|part| {
            part.kind() == "class_heritage"
                && all_children(*part)
                    .iter()
                    .any(|part| part.kind() != "implements_clause")
        });
        let members = field(made, "body").map(all_children).unwrap_or_default();
        let is_static = |member: &Node<'_>| {
            member.kind().ends_with("field_definition")
                && all_children(*member)
                    .iter()
                    .any(|part| part.kind() == "static")
        };
        let is_computed = |member: &Node<'_>| {
            field(*member, "name").is_some_and(|name| name.kind() == "computed_property_name")
        };
        if members.iter().any(is_static) {
            return None;
        }
        return Some(!is_sub && !members.iter().any(is_computed));
    }
    let is_default = all_children(statement)
        .iter()
        .any(|part| part.kind() == "default");
    Some(is_default && is_function(made))
}

pub(super) fn of(file: &str, text: &str) -> Option<Vec<Function>> {
    read(tree(file, text)?.root_node())
}

/// The functions in the order in which Bun writes them, or `None` when that order is not known.
fn read(root: Node<'_>) -> Option<Vec<Function>> {
    if below(root).iter().any(|node| OWN.contains(&node.kind())) {
        return None;
    }
    let (mut first, mut rest) = (Vec::new(), Vec::new());
    for statement in all_children(root) {
        let mut found = Vec::new();
        find(statement, &mut found);
        if found.is_empty() {
            continue;
        }
        if is_first(statement)? {
            first.extend(found);
        } else {
            rest.extend(found);
        }
    }
    first.extend(rest);
    Some(first)
}

/// `called` is sorted, an outer function before those in it.
fn counted(
    called: &mut std::iter::Peekable<std::slice::Iter<'_, Called>>,
    end: u32,
) -> Vec<Counted> {
    let mut found = Vec::new();
    while let Some((_, last, is_called)) = called.next_if(|(first, _, _)| *first < end) {
        found.push(Counted {
            is_called: *is_called,
            inside: counted(called, *last),
        });
    }
    found
}

impl Idle {
    /// `None`: the functions of the script are not the ones that Bun counted.
    pub(super) fn of(functions: &[Function], called: &[Called]) -> Option<Idle> {
        let (whole, called) = called.split_first()?;
        if whole.0 != 0 || called.iter().any(|one| one.1 > whole.1) {
            return None;
        }
        let mut called = called.to_vec();
        called.sort_by_key(|(first, last, _)| (*first, std::cmp::Reverse(*last)));
        let counted = counted(&mut called.iter().peekable(), u32::MAX);
        let mut idle = Idle::default();
        idle.pair(functions, &counted, true)?;
        Some(idle)
    }

    /// Whether none of these functions was called.
    fn pair(
        &mut self,
        functions: &[Function],
        counted: &[Counted],
        is_called: bool,
    ) -> Option<bool> {
        if counted.is_empty() && !is_called {
            for one in functions {
                self.places.insert(one.place);
                self.pair(&one.inside, &[], false)?;
            }
            return Some(true);
        }
        if functions.len() != counted.len() {
            return None;
        }
        let mut is_idle = true;
        for (one, count) in functions.iter().zip(counted) {
            let inside = self.pair(&one.inside, &count.inside, count.is_called)?;
            if inside && !count.is_called {
                self.places.insert(one.place);
                self.lines
                    .push((one.rows.0 + 1, one.rows.1.saturating_sub(1)));
            } else {
                is_idle = false;
            }
        }
        Some(is_idle)
    }
}

#[cfg(test)]
mod tests {
    use super::of;

    #[test]
    fn the_order_is_unknown_where_the_default_takes_in_the_next_statement() {
        let made = |end: &str| {
            format!(
                "const f = () => 1;\nexport default function () {{\n  return 5;\n}}{end}\n[1].forEach(() => f());\n"
            )
        };
        assert!(of("src/a.ts", &made("")).is_none());
        let found = of("src/a.ts", &made(";")).unwrap_or_default();
        let places: Vec<usize> = found.iter().map(|one| one.place).collect();
        assert_eq!(places.len(), 3);
        assert!(places.first() > places.get(1), "{places:?}");
    }
}
