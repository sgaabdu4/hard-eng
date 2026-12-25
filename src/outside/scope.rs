//! What each name is given, in the scope that declares it.

use super::tree::{LINKS, Nodes, field, text};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

/// The scopes that all look-ups of one file may pass.
const HOPS: usize = 2_000_000;

/// `None` stands for a value that the text does not give, as that of a parameter or an import.
pub(super) type Given<'a> = Vec<Option<Node<'a>>>;

pub(super) struct Scopes<'a> {
    source: &'a str,
    /// The nearest scope above a node.
    around: HashMap<usize, Node<'a>>,
    given: HashMap<(usize, &'a str), Given<'a>>,
    constants: HashMap<(usize, &'a str), Node<'a>>,
    /// Names that get a value in a form that the text does not show.
    overwritten: HashSet<(usize, &'a str)>,
    hops: Cell<usize>,
}

fn is_function(kind: &str) -> bool {
    matches!(
        kind,
        "function_declaration"
            | "function_expression"
            | "generator_function"
            | "generator_function_declaration"
            | "arrow_function"
            | "method_definition"
    )
}

fn is_scope(kind: &str) -> bool {
    is_function(kind)
        || matches!(
            kind,
            "program"
                | "statement_block"
                | "for_statement"
                | "for_in_statement"
                | "catch_clause"
                | "switch_body"
        )
}

fn is_of_function(nodes: &Nodes<'_>, parameter: Node<'_>) -> bool {
    let list = nodes.parent(parameter);
    let holder = list.and_then(|list| nodes.parent(list));
    holder.is_some_and(|holder| is_function(holder.kind()))
}

/// The names that a pattern binds.
fn bound(pattern: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut waiting = vec![pattern];
    while let Some(node) = waiting.pop() {
        match node.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => found.push(node),
            "pair_pattern" => waiting.extend(node.child_by_field_name("value")),
            "assignment_pattern" | "object_assignment_pattern" => {
                waiting.extend(node.child_by_field_name("left"));
            }
            "object_pattern" | "array_pattern" | "rest_pattern" => {
                let mut cursor = node.walk();
                waiting.extend(node.named_children(&mut cursor));
            }
            _ => {}
        }
    }
    found
}

impl<'a> Scopes<'a> {
    pub fn of(source: &'a str, nodes: &Nodes<'a>) -> Self {
        let mut scopes = Self {
            source,
            around: HashMap::new(),
            given: HashMap::new(),
            constants: HashMap::new(),
            overwritten: HashSet::new(),
            hops: Cell::new(HOPS),
        };
        let Some(&program) = nodes.all.first() else {
            return scopes;
        };
        for &node in &nodes.all {
            if let Some(parent) = nodes.parent(node) {
                let around = if is_scope(parent.kind()) {
                    Some(parent)
                } else {
                    scopes.around.get(&parent.id()).copied()
                };
                if let Some(around) = around {
                    scopes.around.insert(node.id(), around);
                }
            }
        }
        for &node in &nodes.all {
            scopes.declare(nodes, program, node);
        }
        for &node in &nodes.all {
            scopes.assign(program, node);
        }
        scopes
    }

    fn scope_of(&self, program: Node<'a>, node: Node<'a>) -> Node<'a> {
        self.around.get(&node.id()).copied().unwrap_or(program)
    }

    fn add(&mut self, scope: Node<'a>, name: Node<'a>, value: Option<Option<Node<'a>>>) {
        let key = (scope.id(), text(self.source, name));
        self.given.entry(key).or_default().extend(value);
    }

    fn unknown(&mut self, scope: Node<'a>, pattern: Node<'a>) {
        for name in bound(pattern) {
            self.add(scope, name, Some(None));
        }
    }

    fn declare(&mut self, nodes: &Nodes<'a>, program: Node<'a>, node: Node<'a>) {
        let around = self.scope_of(program, node);
        match node.kind() {
            "variable_declarator" => self.variable(nodes, program, node),
            // A parameter of a type, such as of `(url: string) => void`, names nothing.
            "required_parameter" | "optional_parameter" if is_of_function(nodes, node) => {
                if let Some(pattern) = node.child_by_field_name("pattern") {
                    self.unknown(around, pattern);
                    let value = node.child_by_field_name("value");
                    if let Some(value) = value.filter(|_| pattern.kind() == "identifier") {
                        self.add(around, pattern, Some(Some(value)));
                    }
                }
            }
            "arrow_function" => {
                if let Some(one) = node.child_by_field_name("parameter") {
                    self.unknown(node, one);
                }
            }
            "catch_clause" => {
                if let Some(one) = node.child_by_field_name("parameter") {
                    self.unknown(node, one);
                }
            }
            "for_in_statement" => {
                if let Some(left) = node
                    .child_by_field_name("left")
                    .filter(|_| node.child_by_field_name("kind").is_some())
                {
                    self.unknown(node, left);
                }
            }
            "function_declaration" | "generator_function_declaration" | "class_declaration" => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.add(around, name, Some(None));
                }
            }
            "import_specifier" => {
                let name = node
                    .child_by_field_name("alias")
                    .or_else(|| node.child_by_field_name("name"));
                if let Some(name) = name {
                    self.add(program, name, Some(None));
                }
            }
            "namespace_import" | "import_clause" => {
                let mut cursor = node.walk();
                for name in node.named_children(&mut cursor) {
                    if name.kind() == "identifier" {
                        self.add(program, name, Some(None));
                    }
                }
            }
            _ => {}
        }
    }

    fn variable(&mut self, nodes: &Nodes<'a>, program: Node<'a>, node: Node<'a>) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let list = nodes.parent(node);
        let mut scope = self.scope_of(program, node);
        if list.is_some_and(|list| list.kind() == "variable_declaration") {
            while !is_function(scope.kind()) && scope != program {
                scope = self.scope_of(program, scope);
            }
        }
        if name.kind() != "identifier" {
            return self.unknown(scope, name);
        }
        let value = node.child_by_field_name("value");
        self.add(scope, name, value.map(Some));
        let is_constant = list
            .and_then(|list| field(self.source, list, "kind"))
            .is_some_and(|kind| kind == "const");
        if let Some(value) = value.filter(|_| is_constant) {
            let key = (scope.id(), text(self.source, name));
            self.constants.insert(key, value);
        }
    }

    fn assign(&mut self, program: Node<'a>, node: Node<'a>) {
        let left = node.child_by_field_name("left");
        match (node.kind(), left) {
            ("assignment_expression", Some(name))
                if name.kind() == "identifier" && !self.is_built_on(node, name) =>
            {
                let value = node.child_by_field_name("right");
                let key = self.key_of(program, name, node);
                self.given.entry(key).or_default().extend(value.map(Some));
            }
            ("assignment_expression" | "augmented_assignment_expression", Some(left)) => {
                self.overwrite(program, left, node);
            }
            ("for_in_statement", Some(left)) if node.child_by_field_name("kind").is_none() => {
                self.overwrite(program, left, node);
            }
            _ => {}
        }
    }

    /// Whether the new value begins with the old one, as `+=` does.
    fn is_built_on(&self, assignment: Node<'a>, name: Node<'a>) -> bool {
        let mut at = assignment.child_by_field_name("right");
        for _ in 0..LINKS {
            let Some(node) = at else {
                break;
            };
            at = match node.kind() {
                "identifier" => return text(self.source, node) == text(self.source, name),
                "binary_expression" => node.child_by_field_name("left"),
                "parenthesized_expression" => node.named_child(0),
                "template_string" => {
                    let mut cursor = node.walk();
                    node.named_children(&mut cursor)
                        .find(|child| child.kind() == "template_substitution")
                        .and_then(|child| child.named_child(0))
                }
                _ => None,
            };
        }
        false
    }

    fn key_of(&self, program: Node<'a>, name: Node<'a>, from: Node<'a>) -> (usize, &'a str) {
        let word = text(self.source, name);
        (self.declaring(word, from).unwrap_or(program.id()), word)
    }

    fn overwrite(&mut self, program: Node<'a>, pattern: Node<'a>, from: Node<'a>) {
        for name in bound(pattern) {
            let key = self.key_of(program, name, from);
            self.given.entry(key).or_default();
            self.overwritten.insert(key);
        }
    }

    pub fn is_overwritten(&self, name: &'a str, from: Node<'a>) -> bool {
        let scope = self.declaring(name, from);
        scope.is_some_and(|scope| self.overwritten.contains(&(scope, name)))
    }

    /// The scope that declares the name, seen from a node.
    fn declaring(&self, name: &str, from: Node<'a>) -> Option<usize> {
        let mut at = Some(from);
        while let Some(node) = at {
            if self.given.contains_key(&(node.id(), name)) {
                return Some(node.id());
            }
            self.hops.set(self.hops.get().checked_sub(1)?);
            at = self.around.get(&node.id()).copied();
        }
        None
    }

    /// What the name is given, seen from a node. `None`: the file does not declare it.
    pub fn given<'b>(&'b self, name: &'b str, from: Node<'a>) -> Option<&'b Given<'a>> {
        let scope = self.declaring(name, from)?;
        self.given.get(&(scope, name))
    }

    /// The value of a `const` of this name, seen from a node.
    pub fn constant(&self, name: &str, from: Node<'a>) -> Option<Node<'a>> {
        let scope = self.declaring(name, from)?;
        self.constants.get(&(scope, name)).copied()
    }
}
