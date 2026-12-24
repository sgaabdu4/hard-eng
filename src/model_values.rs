//! Which values of a file a call uses, such as `const MODEL = "x"`. It follows plain names from the nearest block outwards.

use crate::hidden_errors::{children, lines};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use tree_sitter::Node;

/// Nodes with names of their own, beside blocks and bodies.
const FUNCTIONS: [&str; 11] = [
    "arrow_function",
    "class_definition",
    "function_declaration",
    "function_definition",
    "function_expression",
    "generator_function",
    "generator_function_declaration",
    "lambda",
    "lambda_expression",
    "method_declaration",
    "method_definition",
];

pub(crate) fn is_function(node: Node<'_>) -> bool {
    FUNCTIONS.contains(&node.kind())
}

/// What a name stands for at one place. Without a value it is a parameter or is read at run time.
#[derive(Clone, Copy)]
struct Bound<'t> {
    line_of: Node<'t>,
    value: Option<Node<'t>>,
    scope: usize,
}

#[derive(Default)]
struct Scope<'t, 's> {
    parent: Option<usize>,
    names: BTreeMap<&'s str, Vec<Bound<'t>>>,
}

pub(crate) struct Values<'t, 's> {
    text: &'s str,
    /// In Python only a function or a class has names of its own.
    has_blocks: bool,
    scopes: Vec<Scope<'t, 's>>,
    /// Later writes to a name, such as `model = "b"`, which belong where the name is declared.
    writes: Vec<(&'s str, Bound<'t>)>,
}

/// A node that a call is given, with its scope and with what the call is.
pub(crate) type Given<'t> = (Node<'t>, usize, &'static str);

impl<'t, 's> Values<'t, 's> {
    /// The scope 0 is the file.
    pub(crate) fn new(text: &'s str, has_blocks: bool) -> Values<'t, 's> {
        Values {
            text,
            has_blocks,
            scopes: vec![Scope::default()],
            writes: Vec::new(),
        }
    }

    fn of(&self, node: Node<'t>) -> &'s str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    /// The scope of what stands in `node`, which itself stands in `scope`.
    pub(crate) fn enter(&mut self, node: Node<'t>, scope: usize) -> usize {
        let kind = node.kind();
        let is_block = kind.ends_with("block") || kind.ends_with("body");
        if !is_function(node) && !(self.has_blocks && is_block) {
            return scope;
        }
        self.scopes.push(Scope {
            parent: Some(scope),
            names: BTreeMap::new(),
        });
        self.scopes.len() - 1
    }

    fn bind(&mut self, name: Node<'t>, line_of: Node<'t>, value: Option<Node<'t>>, scope: usize) {
        let text = self.of(name);
        if let Some(own) = self.scopes.get_mut(scope) {
            own.names.entry(text).or_default().push(Bound {
                line_of,
                value,
                scope,
            });
        }
    }

    /// Notes each name that `node` gives a value or takes as a parameter.
    pub(crate) fn see(&mut self, node: Node<'t>, scope: usize) {
        let field = |name| node.child_by_field_name(name);
        let is_name = |one: &Node<'t>| one.kind() == "identifier";
        let first = || children(node).into_iter().find(is_name);
        match node.kind() {
            "variable_declarator"
            | "static_final_declaration"
            | "initialized_identifier"
            | "initialized_variable_declaration" => {
                let name = field("name").or_else(first).filter(is_name);
                let value = field("value").or_else(|| children(node).pop());
                if let Some(name) = name {
                    let value = value.filter(|value| *value != name && self.is_written(*value));
                    self.bind(name, node, value, scope);
                }
            }
            "assignment"
            | "assignment_expression"
            | "augmented_assignment"
            | "augmented_assignment_expression" => self.write(node, scope),
            "required_parameter" | "optional_parameter" => {
                if let Some(name) = field("pattern").filter(is_name) {
                    self.bind(name, node, field("value"), scope);
                }
            }
            "default_parameter" | "typed_default_parameter" => {
                if let Some(name) = field("name").filter(is_name) {
                    self.bind(name, node, field("value"), scope);
                }
            }
            "assignment_pattern" | "object_assignment_pattern" => {
                if let Some(name) = field("left") {
                    self.bind(name, node, field("right"), scope);
                }
            }
            "optional_formal_parameters" => {
                let parts = children(node);
                for (one, next) in parts.iter().zip(parts.iter().skip(1)) {
                    let name = one.child_by_field_name("name");
                    if let Some(name) = name.filter(|_| next.kind() != "formal_parameter") {
                        self.bind(name, *next, Some(*next), scope);
                    }
                }
            }
            "formal_parameter" | "field_formal_parameter" => {
                if let Some(name) = field("name").or_else(first) {
                    self.bind(name, node, None, scope);
                }
            }
            "arrow_function" => {
                if let Some(name) = field("parameter") {
                    self.bind(name, node, None, scope);
                }
            }
            "shorthand_property_identifier_pattern" => self.bind(node, node, None, scope),
            "pair_pattern" => {
                if let Some(name) = field("value").filter(is_name) {
                    self.bind(name, node, None, scope);
                }
            }
            "parameters"
            | "lambda_parameters"
            | "formal_parameters"
            | "typed_parameter"
            | "list_splat_pattern"
            | "dictionary_splat_pattern"
            | "rest_pattern"
            | "array_pattern"
            | "pattern_list"
            | "tuple_pattern" => {
                for name in children(node).into_iter().filter(is_name) {
                    self.bind(name, node, None, scope);
                }
            }
            _ => {}
        }
    }

    fn write(&mut self, node: Node<'t>, scope: usize) {
        let part = |name| node.child_by_field_name(name);
        let left = part("left").map(|left| match children(left).as_slice() {
            [one] if left.kind() == "assignable_expression" => *one,
            _ => left,
        });
        let Some(name) = left.filter(|left| left.kind() == "identifier") else {
            return;
        };
        let value = part("right").filter(|value| self.is_written(*value));
        if self.has_blocks {
            let bound = Bound {
                line_of: node,
                value,
                scope,
            };
            self.writes.push((self.of(name), bound));
        } else {
            self.bind(name, node, value, scope);
        }
    }

    /// If the file writes the value out, so that a change of the value is a change of these lines.
    fn is_written(&self, mut value: Node<'t>) -> bool {
        while matches!(
            value.kind(),
            "as_expression" | "satisfies_expression" | "parenthesized_expression"
        ) {
            let Some(inner) = value.named_child(0) else {
                return false;
            };
            value = inner;
        }
        let kind = value.kind();
        if !matches!(kind, "call_expression" | "call" | "new_expression") {
            return ![
                "identifier",
                "await",
                "member",
                "attribute",
                "subscript",
                "function",
                "lambda",
            ]
            .iter()
            .any(|word| kind.contains(word));
        }
        let Some(called) = value.child_by_field_name("function") else {
            return true;
        };
        // Such as dedent`...`, `...`.trim() and ["a", "b"].join(" ").
        let is_text = |node: Option<Node<'_>>| {
            node.is_some_and(|node| {
                let kind = node.kind();
                kind.contains("string") || matches!(kind, "array" | "list_literal")
            })
        };
        let object = called.child_by_field_name("object");
        if is_text(value.child_by_field_name("arguments")) || is_text(object) {
            return true;
        }
        // Such as `GenerationConfig(temperature: 0)` and `JSON.stringify({ model })`.
        let mut names = self.of(called).split('.');
        names.any(|name| name.starts_with(char::is_uppercase))
    }

    /// The nearest scope from `scope` outwards that knows the name.
    fn find(&self, name: &str, scope: usize) -> Option<usize> {
        let up = |at: &usize| self.scopes.get(*at)?.parent;
        let has = |at: &usize| {
            let scope = self.scopes.get(*at);
            scope.is_some_and(|scope| scope.names.contains_key(name))
        };
        std::iter::successors(Some(scope), up).find(has)
    }

    /// The names in `from`. A node is read one time only, and functions in it are not read.
    fn names(&self, from: Node<'t>, read: &mut BTreeSet<usize>) -> Vec<&'s str> {
        let mut names = Vec::new();
        let mut waiting = vec![from];
        while let Some(node) = waiting.pop() {
            let kind = node.kind();
            if !read.insert(node.id()) || is_function(node) || kind == "label" {
                continue;
            }
            if matches!(kind, "identifier" | "shorthand_property_identifier") {
                names.push(self.of(node));
            }
            let parts = children(node).into_iter();
            match kind {
                // The name after the dot is no name of the file.
                "attribute" | "member_expression" => waiting.extend(parts.take(1)),
                "keyword_argument" => waiting.extend(parts.skip(1)),
                _ => waiting.extend(parts),
            }
        }
        names
    }

    /// The lines of each written value that a call uses, also through another such value.
    pub(crate) fn given(mut self, calls: Vec<Given<'t>>) -> Vec<(RangeInclusive<u32>, String)> {
        for (name, bound) in std::mem::take(&mut self.writes) {
            let own = self.find(name, bound.scope);
            if let Some(own) = own.and_then(|own| self.scopes.get_mut(own)) {
                own.names.entry(name).or_default().push(bound);
            }
        }
        let (mut read, mut asked, mut told) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let mut given = Vec::new();
        let mut waiting = calls;
        waiting.reverse();
        while let Some((node, scope, what)) = waiting.pop() {
            for name in self.names(node, &mut read) {
                if !asked.insert((scope, name)) {
                    continue;
                }
                let Some(found) = self.find(name, scope).filter(|at| told.insert((*at, name)))
                else {
                    continue;
                };
                let bound = self.scopes.get(found).and_then(|own| own.names.get(name));
                for one in bound.into_iter().flatten() {
                    if let Some(value) = one.value {
                        given.push((lines(one.line_of, one.line_of), format!("value for {what}")));
                        waiting.push((value, one.scope, what));
                    }
                }
            }
        }
        given
    }
}
