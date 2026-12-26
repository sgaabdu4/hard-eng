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
    /// The code without its comments, spaces and line ends.
    code: String,
    /// Each name in it.
    names: BTreeSet<String>,
}

#[derive(Debug, Default, Clone)]
pub(super) struct Functions {
    all: Vec<Function>,
    /// The code of each line without its spaces.
    lines: Vec<String>,
}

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

fn code_of(node: Node<'_>, inner: &[Node<'_>], text: &str) -> String {
    let is_comment = |one: &&Node<'_>| one.kind().contains("comment");
    let mut comments: Vec<_> = inner
        .iter()
        .filter(is_comment)
        .map(|one| one.byte_range())
        .collect();
    comments.sort_by_key(|one| one.start);
    let mut code = String::new();
    let mut from = node.start_byte();
    for comment in comments {
        code.extend(
            text.get(from..comment.start)
                .unwrap_or_default()
                .split_whitespace(),
        );
        from = from.max(comment.end);
    }
    code.extend(
        text.get(from..node.end_byte())
            .unwrap_or_default()
            .split_whitespace(),
    );
    code
}

fn row(at: usize) -> u32 {
    u32::try_from(at + 1).unwrap_or(u32::MAX)
}

/// The code of a file that lies in no function, in the form of `Function::code`.
pub(super) fn outside(Read { text, tree }: &Read) -> Option<String> {
    let mut code = String::new();
    let mut open = vec![tree.as_ref()?.root_node()];
    while let Some(node) = open.pop() {
        if node.kind().contains("comment") || name_of(node).is_some() {
            continue;
        }
        let inner = children(node);
        if inner.is_empty() {
            code.extend(said(node, text).split_whitespace());
        }
        open.extend(inner);
    }
    Some(code)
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
            let inner = below(node);
            let names = inner
                .iter()
                .filter(|one| one.kind().ends_with("identifier"));
            found.push(Function {
                name: said(name, text).to_owned(),
                first: row(node.start_position().row),
                last: row(node.end_position().row),
                code: code_of(node, &inner, text),
                names: names.map(|one| said(*one, text).to_owned()).collect(),
            });
        }
        let squeezed = |line: &str| line.split_whitespace().collect();
        Functions {
            all: found,
            lines: text.lines().map(squeezed).collect(),
        }
    }

    /// The innermost function around a line.
    pub(super) fn at(&self, line: u32) -> Option<&Function> {
        let around = self
            .all
            .iter()
            .filter(|one| one.first <= line && line <= one.last);
        around.min_by_key(|one| one.last - one.first)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Function> {
        self.all.iter()
    }

    pub(super) fn line(&self, line: u32) -> &str {
        let at = usize::try_from(line).unwrap_or_default().checked_sub(1);
        at.and_then(|at| self.lines.get(at))
            .map_or("", String::as_str)
    }

    /// How often a function has this line.
    pub(super) fn times(&self, function: &Function, text: &str) -> usize {
        let lines = function.first..=function.last;
        lines.filter(|line| self.line(*line) == text).count()
    }
}

impl Function {
    pub(super) fn code(&self) -> &str {
        &self.code
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }
}
