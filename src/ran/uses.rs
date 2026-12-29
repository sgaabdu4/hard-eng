//! Which imports of a script Bun keeps. It leaves out one that no code uses, with all that the file of it does when it
//! loads.

use super::functions::is_function;
use crate::code::{all_children, field};
use std::collections::BTreeMap;
use std::ops::Range;
use tree_sitter::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Use {
    None,
    /// The name stands there, and Bun can still find that nothing uses it.
    Unsure,
    Sure,
}

/// Where a name is used, and where it means something else than the import.
#[derive(Debug, Default)]
struct Seen {
    uses: Vec<usize>,
    hidden: Vec<Range<usize>>,
}

pub(super) struct Uses<'t> {
    text: &'t str,
    is_left_out: &'t dyn Fn(Node<'_>) -> bool,
    seen: BTreeMap<&'t str, Seen>,
    /// Bun can write a name for each tag that does not stand in the script.
    has_tags: bool,
}

impl<'t> Uses<'t> {
    pub(super) fn read(
        root: Node<'_>,
        text: &'t str,
        is_left_out: &'t dyn Fn(Node<'_>) -> bool,
    ) -> Self {
        let mut uses = Uses {
            text,
            is_left_out,
            seen: BTreeMap::new(),
            has_tags: false,
        };
        uses.visit(root);
        uses
    }

    pub(super) fn of(&self, name: &str) -> Use {
        let Some(seen) = self.seen.get(name) else {
            return if self.has_tags {
                Use::Unsure
            } else {
                Use::None
            };
        };
        let is_free = |at: &usize| !seen.hidden.iter().any(|range| range.contains(at));
        if seen.uses.iter().any(is_free) {
            Use::Sure
        } else {
            Use::Unsure
        }
    }

    fn said(&self, node: Node<'_>) -> &'t str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    fn visit(&mut self, node: Node<'_>) {
        if node.kind() == "import_statement" || (self.is_left_out)(node) {
            return;
        }
        // The other side of these is a type.
        if matches!(
            node.kind(),
            "as_expression" | "satisfies_expression" | "non_null_expression"
        ) {
            node.named_child(0)
                .into_iter()
                .for_each(|value| self.visit(value));
            return;
        }
        let children = all_children(node);
        if children.is_empty() {
            self.leaf(node);
        }
        for child in children {
            self.visit(child);
        }
    }

    fn leaf(&mut self, node: Node<'_>) {
        let said = self.said(node);
        let names = said.split(|sign: char| !(sign.is_alphanumeric() || "_$".contains(sign)));
        for name in names.filter(|name| !name.is_empty()) {
            self.seen.entry(name).or_default();
        }
        if !matches!(
            node.kind(),
            "identifier"
                | "shorthand_property_identifier"
                | "type_identifier"
                | "shorthand_property_identifier_pattern"
        ) {
            return;
        }
        let parent = node.parent();
        let is_tag = parent.is_some_and(|parent| parent.kind().starts_with("jsx_"));
        self.has_tags |= is_tag;
        let seen = self.seen.entry(said).or_default();
        if let Some(scope) = bound_in(node) {
            seen.hidden.push(scope);
        } else if node.kind() != "type_identifier"
            && !(is_tag && said.starts_with(|sign: char| sign.is_lowercase()))
        {
            seen.uses.push(node.start_byte());
        }
    }
}

/// Where a name that the code makes here hides the import, or `None` when this is a use.
fn bound_in(name: Node<'_>) -> Option<Range<usize>> {
    let mut made = name;
    let mut parent = name.parent()?;
    let mut is_pattern = name.kind() == "shorthand_property_identifier_pattern";
    loop {
        let is_field = |field_name: &str| field(parent, field_name) == Some(made);
        match parent.kind() {
            "object_pattern" | "array_pattern" | "rest_pattern" => is_pattern = true,
            "assignment_pattern" | "object_assignment_pattern" if is_field("right") => return None,
            "assignment_pattern" | "object_assignment_pattern" => is_pattern = true,
            "pair_pattern" if is_field("value") => is_pattern = true,
            _ => break,
        }
        made = parent;
        parent = parent.parent()?;
    }
    let is_field = |field_name: &str| field(parent, field_name) == Some(made);
    let from = match parent.kind() {
        "variable_declarator" if is_field("name") => parent,
        "required_parameter" | "optional_parameter" if is_field("pattern") => parent,
        "arrow_function" if is_field("parameter") => parent.child(0)?,
        "catch_clause" if is_field("parameter") => parent,
        "for_in_statement" if is_field("left") => parent,
        kind if is_field("name")
            && (is_function(parent)
                || kind.contains("class")
                || kind.contains("enum")
                || kind.contains("module")) =>
        {
            parent
        }
        _ if is_pattern => parent,
        _ => return None,
    };
    let mut scope = from.parent()?;
    while !is_function(scope) {
        let Some(next) = scope.parent() else {
            break;
        };
        scope = next;
    }
    Some(scope.byte_range())
}
