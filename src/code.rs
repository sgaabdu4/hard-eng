use crate::design_parts;
use crate::test_calls;
use std::cell::RefCell;
use std::collections::HashMap;
use tree_sitter::{Node, Tree};

pub(crate) const TESTS: [&str; 4] = ["test", "it", "describe", "suite"];
const SCOPES: [&str; 6] = [
    "statement_block",
    "program",
    "block",
    "source_file",
    "for_statement",
    "for_in_statement",
];
pub(crate) const WRAPPERS: [&str; 5] = [
    "parenthesized_expression",
    "as_expression",
    "satisfies_expression",
    "non_null_expression",
    "null_assertion_expression",
];
pub(crate) const DECLARATORS: [&str; 3] = [
    "variable_declarator",
    "initialized_variable_declaration",
    "static_final_declaration",
];
/// How many names in a row are followed.
pub(crate) const DEPTH: usize = 6;

/// The syntax tree of a file that its grammar reads in full.
pub(crate) fn tree(file: &str, text: &str) -> Option<Tree> {
    if crate::tsc::is_source(file) {
        return test_calls::parsed(file, text).ok();
    }
    let grammar = match file.rsplit_once('.')?.1 {
        "dart" => tree_sitter_dart::LANGUAGE,
        "py" => tree_sitter_python::LANGUAGE,
        _ => return None,
    };
    whole(text, &grammar.into())
}

pub(crate) fn whole(text: &str, grammar: &tree_sitter::Language) -> Option<Tree> {
    design_parts::parse(text, grammar).filter(|tree| !tree.root_node().has_error())
}

pub(crate) fn field<'t>(node: Node<'t>, name: &str) -> Option<Node<'t>> {
    node.child_by_field_name(name)
}

pub(crate) fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.named_children(&mut node.walk())
        .filter(|child| child.kind() != "comment")
        .collect()
}

pub(crate) fn all_children(node: Node<'_>) -> Vec<Node<'_>> {
    node.children(&mut node.walk()).collect()
}

pub(crate) fn is_function(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "arrow_function" | "function_expression" | "function_declaration" | "method_definition"
    )
}

/// The call or the construction of which `node` is one argument.
pub(crate) fn taker(node: Node<'_>) -> Option<Node<'_>> {
    let list = node.parent().filter(|list| list.kind() == "arguments")?;
    list.parent()
}

pub(crate) fn arguments(call: Node<'_>) -> Vec<Node<'_>> {
    field(call, "arguments").map(children).unwrap_or_default()
}

pub(crate) fn ancestors(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    std::iter::successors(node.parent(), Node::parent)
}

pub(crate) fn below(root: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut waiting = vec![root];
    while let Some(node) = waiting.pop() {
        found.push(node);
        waiting.extend(node.named_children(&mut node.walk()));
    }
    found
}

/// The names of one file, read once, and the answers that more than one line asks for.
pub(crate) struct Index<'t> {
    names: HashMap<&'t str, Vec<Node<'t>>>,
    rows: HashMap<usize, Vec<Node<'t>>>,
    imports: HashMap<&'t str, &'t str>,
    declared: RefCell<HashMap<(usize, &'t str), Vec<Node<'t>>>>,
    values: RefCell<HashMap<usize, Option<Node<'t>>>>,
    answers: RefCell<HashMap<(&'static str, usize), bool>>,
    lists: RefCell<HashMap<usize, Vec<Node<'t>>>>,
}

impl<'t> Index<'t> {
    pub(crate) fn new(root: Node<'t>, text: &'t str) -> Index<'t> {
        let said = |node: Node<'t>| text.get(node.byte_range()).unwrap_or_default();
        let mut names: HashMap<&str, Vec<Node>> = HashMap::new();
        let mut rows: HashMap<usize, Vec<Node>> = HashMap::new();
        for node in below(root) {
            rows.entry(node.start_position().row)
                .or_default()
                .push(node);
            if node.kind().contains("identifier") {
                names.entry(said(node)).or_default().push(node);
            }
        }
        for found in names.values_mut() {
            found.sort_by_key(Node::start_byte);
        }
        let imports = children(root)
            .into_iter()
            .filter(|node| node.kind() == "import_statement")
            .flat_map(below)
            .filter(|node| node.kind() == "import_specifier")
            .filter_map(|node| {
                let own = field(node, "name")?;
                let local = field(node, "alias").unwrap_or(own);
                Some((said(local), said(own)))
            })
            .collect();
        Index {
            names,
            rows,
            imports,
            declared: RefCell::default(),
            values: RefCell::default(),
            answers: RefCell::default(),
            lists: RefCell::default(),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Code<'t> {
    pub(crate) root: Node<'t>,
    pub(crate) text: &'t str,
    pub(crate) index: &'t Index<'t>,
}

impl<'t> Code<'t> {
    pub(crate) fn said(&self, node: Node<'_>) -> &'t str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    /// The nodes that start on the line with this number, counted from zero.
    pub(crate) fn on_row(&self, row: usize) -> &'t [Node<'t>] {
        self.index.rows.get(&row).map_or(&[], Vec::as_slice)
    }

    /// The nodes that lie on the line with this number, counted from zero, or reach over it.
    pub(crate) fn across(&self, row: usize) -> Vec<Node<'t>> {
        let mut found = Vec::new();
        let mut waiting = vec![self.root];
        while let Some(node) = waiting.pop() {
            found.push(node);
            waiting.extend(node.named_children(&mut node.walk()).filter(|child| {
                child.start_position().row <= row && row <= child.end_position().row
            }));
        }
        found
    }

    pub(crate) fn property(&self, member: Node<'_>) -> Option<&'t str> {
        let is_member = matches!(
            member.kind(),
            "member_expression" | "null_aware_member_expression"
        );
        field(member, "property")
            .filter(|_| is_member)
            .map(|name| self.said(name))
    }

    fn is_use(&self, node: Node<'_>, name: &str) -> bool {
        let is_name = node.kind().contains("identifier") && node.kind() != "type_identifier";
        let is_word_of_other = || {
            node.kind() == "property_identifier"
                || node.parent().is_some_and(|parent| {
                    parent.kind() == "label" || field(parent, "property") == Some(node)
                })
        };
        is_name && self.said(node) == name && !is_word_of_other()
    }

    /// Each node of the name inside `outer`, in the order of the file.
    pub(crate) fn named(&self, word: &str, outer: Node<'_>) -> &'t [Node<'t>] {
        let all = self.index.names.get(word).map_or(&[][..], Vec::as_slice);
        let from = all.partition_point(|node| node.start_byte() < outer.start_byte());
        let after = all.get(from..).unwrap_or_default();
        let to = after.partition_point(|node| node.start_byte() < outer.end_byte());
        after.get(..to).unwrap_or_default()
    }

    /// An answer that is asked for once for each node. A question that leads back to itself gets `false`.
    pub(crate) fn once(
        &self,
        question: &'static str,
        node: Node<'t>,
        answer: impl FnOnce() -> bool,
    ) -> bool {
        let key = (question, node.id());
        if let Some(known) = self.index.answers.borrow().get(&key) {
            return *known;
        }
        self.index.answers.borrow_mut().insert(key, false);
        let found = answer();
        self.index.answers.borrow_mut().insert(key, found);
        found
    }

    /// A list of nodes that is made once for each node.
    pub(crate) fn listed(
        &self,
        node: Node<'t>,
        make: impl FnOnce() -> Vec<Node<'t>>,
    ) -> Vec<Node<'t>> {
        if let Some(known) = self.index.lists.borrow().get(&node.id()) {
            return known.clone();
        }
        let made = make();
        self.index
            .lists
            .borrow_mut()
            .insert(node.id(), made.clone());
        made
    }

    /// The node that declares this name: a declarator, a function, a class, an import, a `for`, a `catch` or a parameter.
    pub(crate) fn binder(name: Node<'t>) -> Option<Node<'t>> {
        let holds = |outer: &Node<'t>, part: Node<'t>| match outer.kind() {
            "object_pattern" | "array_pattern" | "rest_pattern" => true,
            "pair_pattern" => field(*outer, "value") == Some(part),
            "assignment_pattern" | "object_assignment_pattern" => {
                field(*outer, "left") == Some(part)
            }
            _ => false,
        };
        let mut part = name;
        while let Some(outer) = part.parent().filter(|outer| holds(outer, part)) {
            part = outer;
        }
        let outer = part.parent()?;
        let is_at = |place| field(outer, place) == Some(part);
        let binds = match outer.kind() {
            "variable_declarator"
            | "function_declaration"
            | "generator_function_declaration"
            | "class_declaration" => is_at("name"),
            "for_in_statement" => is_at("left") && field(outer, "kind").is_some(),
            "catch_clause" | "arrow_function" => is_at("parameter"),
            "required_parameter" | "optional_parameter" => is_at("pattern"),
            "import_specifier" => {
                field(outer, "alias").or_else(|| field(outer, "name")) == Some(part)
            }
            "namespace_import" | "import_clause" | "formal_parameters" => true,
            _ => false,
        };
        binds.then_some(outer)
    }

    /// Whether a declaration of the name, of any form but a parameter, reaches this use.
    pub(crate) fn is_bound(&self, name: Node<'t>) -> bool {
        self.named(self.said(name), self.root)
            .iter()
            .filter_map(|one| Code::binder(*one))
            .any(|by| {
                let scope = match by.kind() {
                    "for_in_statement" => Some(by),
                    _ => ancestors(by).find(|node| SCOPES.contains(&node.kind())),
                };
                scope.is_some_and(|scope| ancestors(name).any(|outer| outer == scope))
            })
    }

    /// Each use of a declared name in the block of its declaration.
    pub(crate) fn uses(&self, declaration: Node<'t>, name: Node<'t>) -> Vec<Node<'t>> {
        let block = ancestors(declaration).find(|node| SCOPES.contains(&node.kind()));
        let word = self.said(name);
        self.named(word, block.unwrap_or(self.root))
            .iter()
            .copied()
            .filter(|node| *node != name && self.is_use(*node, word))
            .collect()
    }

    /// The declarators that give the name in this block.
    fn declarators(&self, block: Node<'t>, word: &'t str) -> Vec<Node<'t>> {
        let key = (block.id(), word);
        if let Some(known) = self.index.declared.borrow().get(&key) {
            return known.clone();
        }
        let found: Vec<_> = self
            .named(word, block)
            .iter()
            .filter_map(|node| {
                let parent = node.parent()?;
                let is_named =
                    DECLARATORS.contains(&parent.kind()) && field(parent, "name") == Some(*node);
                is_named.then_some(parent)
            })
            .collect();
        self.index.declared.borrow_mut().insert(key, found.clone());
        found
    }

    /// The only declaration of the name in the nearest block that holds one.
    pub(crate) fn declared(&self, name: Node<'t>) -> Option<Node<'t>> {
        let word = self.said(name);
        let blocks = ancestors(name).filter(|node| SCOPES.contains(&node.kind()));
        for block in blocks {
            match self.declarators(block, word).as_slice() {
                [] => {}
                [one] => return Some(*one),
                _ => return None,
            }
        }
        None
    }

    /// The value of a name that is given one time.
    pub(crate) fn value(&self, name: Node<'t>) -> Option<Node<'t>> {
        let declaration = self.declared(name)?;
        if let Some(known) = self.index.values.borrow().get(&declaration.id()) {
            return *known;
        }
        let uses = self.uses(declaration, field(declaration, "name")?);
        let is_changed = |node: &Node<'_>| {
            node.parent().is_some_and(|parent| {
                parent.kind() == "update_expression"
                    || parent.kind().contains("assignment") && field(parent, "left") == Some(*node)
            })
        };
        let value = field(declaration, "value").filter(|_| !uses.iter().any(is_changed));
        self.index
            .values
            .borrow_mut()
            .insert(declaration.id(), value);
        value
    }

    /// The first name of a chain such as `test.describe.only`, and the words after it.
    pub(crate) fn chain(&self, node: Node<'t>) -> Option<(Node<'t>, Vec<&'t str>)> {
        let mut words = Vec::new();
        let mut node = node;
        loop {
            node = match node.kind() {
                "identifier" | "this" => return Some((node, words)),
                "member_expression" => {
                    words.push(self.property(node)?);
                    field(node, "object")?
                }
                "call_expression" => field(node, "function")?,
                kind if WRAPPERS.contains(&kind) => node.named_child(0)?,
                _ => return None,
            };
        }
    }

    /// Whether a called part is a function of a test runner: by its word, its import or its value.
    pub(crate) fn is_test(&self, called: Node<'t>) -> bool {
        self.is_test_within(called, DEPTH)
    }

    fn is_test_within(&self, called: Node<'t>, depth: usize) -> bool {
        let Some((head, words)) = self.chain(called).filter(|_| depth > 0) else {
            return false;
        };
        if words.iter().any(|word| TESTS.contains(word)) {
            return true;
        }
        let name = self.said(head);
        if let Some(from) = self.imported(name) {
            return TESTS.contains(&from) || from == "context";
        }
        if TESTS.contains(&name) {
            return true;
        }
        match self.value(head) {
            Some(value) => value != called && self.is_test_within(value, depth - 1),
            None => name == "context" && self.parameter(head).is_none(),
        }
    }

    /// The name that a module gives to what this file calls `name`.
    pub(crate) fn imported(&self, name: &str) -> Option<&'t str> {
        self.index.imports.get(name).copied()
    }

    /// The nearest function that takes the name as a parameter.
    pub(crate) fn parameter(&self, name: Node<'t>) -> Option<Node<'t>> {
        let word = self.said(name);
        ancestors(name)
            .filter(|node| is_function(*node))
            .find(|node| {
                let list = field(*node, "parameters").or_else(|| field(*node, "parameter"));
                list.is_some_and(|list| {
                    below(list).into_iter().any(|part| {
                        part.kind().contains("identifier")
                            && part.kind() != "type_identifier"
                            && self.said(part) == word
                    })
                })
            })
    }

    /// Whether the name stands for the running test: a whole parameter of a function that a test runner gets, or its `this`.
    pub(crate) fn is_running_test(&self, name: Node<'t>) -> bool {
        let is_given = |function: Node<'t>| {
            taker(function)
                .and_then(|call| field(call, "function"))
                .is_some_and(|called| self.is_test(called))
        };
        if name.kind() == "this" {
            return ancestors(name).any(|node| is_function(node) && is_given(node));
        }
        let word = self.said(name);
        self.parameter(name).is_some_and(|function| {
            let list = field(function, "parameters").map(children);
            let is_whole = |part: Node<'t>| {
                let pattern = field(part, "pattern").unwrap_or(part);
                pattern.kind() == "identifier" && self.said(pattern) == word
            };
            let is_single = field(function, "parameter").is_some();
            (is_single || list.unwrap_or_default().into_iter().any(is_whole)) && is_given(function)
        })
    }
}
