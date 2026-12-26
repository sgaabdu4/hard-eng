//! The functions of a file, so that a place on the stack has a name and a change is seen in the function it lies in.

use super::doors::{Read, said};
use crate::code::{below, children, field};
use std::collections::BTreeSet;
use tree_sitter::Node;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Function {
    pub(super) name: String,
    first: u32,
    last: u32,
    /// The code without its spaces and line ends.
    code: String,
    /// Each name in it.
    names: BTreeSet<String>,
}

#[derive(Debug, Default)]
pub(super) struct Functions(Vec<Function>);

fn name_of(node: Node<'_>) -> Option<Node<'_>> {
    let holds_function =
        |value: Node<'_>| matches!(value.kind(), "arrow_function" | "function_expression");
    match node.kind() {
        "function_declaration" | "method_definition" => {
            field(node, "name").or_else(|| signature_name(field(node, "signature")?))
        }
        "method_declaration" | "local_function_declaration" => {
            let held = || {
                children(node)
                    .into_iter()
                    .find(|one| one.kind() == "function_signature")
            };
            signature_name(field(node, "signature").or_else(held)?)
        }
        "variable_declarator" | "public_field_definition" => {
            field(node, "value").filter(|value| holds_function(*value))?;
            field(node, "name")
        }
        "pair" => {
            field(node, "value").filter(|value| holds_function(*value))?;
            field(node, "key")
        }
        _ => None,
    }
}

fn signature_name(signature: Node<'_>) -> Option<Node<'_>> {
    field(signature, "name").or_else(|| {
        children(signature)
            .into_iter()
            .find_map(|one| field(one, "name"))
    })
}

fn row(at: usize) -> u32 {
    u32::try_from(at + 1).unwrap_or(u32::MAX)
}

impl Functions {
    pub(super) fn read(Read { text, tree }: &Read) -> Functions {
        let Some(tree) = tree else {
            return Functions::default();
        };
        let mut found = Vec::new();
        for node in below(tree.root_node()) {
            let Some(name) = name_of(node) else {
                continue;
            };
            let names = below(node).into_iter();
            let names = names.filter(|one| one.kind().ends_with("identifier"));
            found.push(Function {
                name: said(name, text).to_owned(),
                first: row(node.start_position().row),
                last: row(node.end_position().row),
                code: said(node, text).split_whitespace().collect(),
                names: names.map(|one| said(one, text).to_owned()).collect(),
            });
        }
        Functions(found)
    }

    /// The innermost function around a line.
    pub(super) fn at(&self, line: u32) -> Option<&Function> {
        let around = self
            .0
            .iter()
            .filter(|one| one.first <= line && line <= one.last);
        around.min_by_key(|one| one.last - one.first)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Function> {
        self.0.iter()
    }
}

impl Function {
    pub(super) fn code(&self) -> &str {
        &self.code
    }

    pub(super) fn uses(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}
