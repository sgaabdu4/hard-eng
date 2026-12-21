use super::{Language, View};
use std::collections::{HashMap, HashSet};

type Node<'a> = ast_grep_core::Node<'a, View>;

const YES: u8 = 1;
const NO: u8 = 2;
const UNBOUND: u8 = 4;

fn function(n: &Node) -> bool {
    matches!(
        n.kind().as_ref(),
        "function_definition"
            | "lambda"
            | "function_declaration"
            | "local_function_declaration"
            | "method_declaration"
            | "function_expression"
            | "arrow_function"
            | "method_definition"
            | "generator_function"
            | "generator_function_declaration"
    )
}

fn enclosing(n: &Node) -> Option<usize> {
    n.ancestors().find(function).map(|a| a.node_id())
}

fn dart_constructor(n: &Node) -> bool {
    n.lang() == &Language::Dart
        && matches!(
            n.kind().as_ref(),
            "constructor_signature"
                | "constant_constructor_signature"
                | "factory_constructor_signature"
                | "redirecting_factory_constructor_signature"
        )
}

fn dart_signature_scope<'a>(signature: &Node<'a>) -> Option<(Node<'a>, Scope)> {
    signature.ancestors().find_map(|n| match n.kind().as_ref() {
        "local_function_declaration" => {
            let parent = n.ancestors().find(|p| p.kind() != "labeled_statement")?;
            match parent.kind().as_ref() {
                "block" => Some((parent, Scope::Region)),
                "switch_statement_case" | "switch_statement_default" => {
                    let colon = parent.children().find(|c| c.kind() == ":")?;
                    Some((parent, Scope::CaseBody(colon.range().end)))
                }
                _ => Some((n, Scope::Region)),
            }
        }
        "class_body" | "enum_body" | "extension_body" => Some((n, Scope::Region)),
        _ => None,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Assign,
    Function,
    Block,
    Parameter,
    Region,
    CaseBody(usize),
    Catch,
    Comprehension,
    Python,
    Global,
    Nonlocal,
}

struct Write<'a> {
    target: usize,
    at: Node<'a>,
    scope: Scope,
    value: Option<Node<'a>>,
}

#[derive(Default)]
pub(super) struct Bindings<'a>(HashMap<String, Vec<Write<'a>>>);

impl<'a> Bindings<'a> {
    fn add(&mut self, at: &Node<'a>, target: Node<'a>, scope: Scope, value: Option<Node<'a>>) {
        match target.kind().as_ref() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                self.0
                    .entry(target.text().into_owned())
                    .or_default()
                    .push(Write {
                        target: target.node_id(),
                        at: at.clone(),
                        scope,
                        value,
                    });
            }
            "assignable_expression" if target.children().filter(|n| n.is_named()).count() == 1 => {
                if let Some(id) = target.child(0) {
                    self.add(at, id, scope, value);
                }
            }
            "pair_pattern"
            | "assignment_pattern"
            | "object_assignment_pattern"
            | "default_parameter"
            | "typed_default_parameter"
            | "required_parameter"
            | "optional_parameter"
            | "formal_parameter" => {
                if let Some(id) = ["pattern", "left", "name", "value"]
                    .iter()
                    .find_map(|k| target.field(k))
                    .or_else(|| target.children().find(|c| c.kind() == "identifier"))
                {
                    self.add(at, id, scope, None);
                }
            }
            "typed_parameter" | "dotted_name" => {
                if let Some(id) = target.children().find(|n| n.is_named()) {
                    self.add(at, id, scope, None);
                }
            }
            "parameters"
            | "lambda_parameters"
            | "formal_parameters"
            | "formal_parameter_list"
            | "tuple_pattern"
            | "list_pattern"
            | "array_pattern"
            | "object_pattern"
            | "rest_pattern"
            | "list_splat_pattern"
            | "dictionary_splat_pattern"
            | "pattern_list"
            | "as_pattern_target"
            | "expression_list"
            | "tuple"
            | "list"
            | "non_null_expression"
            | "as_expression"
            | "type_assertion"
            | "satisfies_expression"
            | "parenthesized_expression" => {
                for id in target.children().filter(|c| c.is_named()) {
                    self.add(at, id, scope, None);
                }
            }
            _ => (),
        }
    }

    pub(super) fn read(root: &Node<'a>) -> Self {
        let mut map = Self::default();
        let python = root.lang() == &Language::Python;
        let assign = if python { Scope::Python } else { Scope::Assign };
        for n in root.dfs() {
            let mut bind = |key: &str, scope, value| {
                if let Some(target) = n.field(key) {
                    map.add(&n, target, scope, value)
                }
            };
            match n.kind().as_ref() {
                "assignment" | "assignment_expression" => {
                    let value = n.field("right").filter(|_| {
                        n.children()
                            .any(|c| c.kind() == "=" || (!c.is_named() && c.text() == "="))
                    });
                    bind("left", assign, value);
                }
                "augmented_assignment" | "augmented_assignment_expression" => {
                    bind("left", assign, None)
                }
                "update_expression" | "postfix_expression" | "prefix_expression" => {
                    bind("argument", assign, None)
                }
                "named_expression" => bind("name", assign, None),
                "variable_declarator"
                | "initialized_variable_declaration"
                | "initialized_identifier"
                | "static_final_declaration" => {
                    let scope = if n
                        .parent()
                        .is_some_and(|p| p.kind() == "variable_declaration")
                    {
                        Scope::Function
                    } else {
                        Scope::Block
                    };
                    bind("name", scope, n.field("value"));
                }
                "for_statement" if python => bind("left", Scope::Python, None),
                "for_statement" if n.lang() == &Language::Dart => bind("name", Scope::Region, None),
                "variable_pattern" if n.lang() == &Language::Dart => {
                    if let Some(name) = n.field("name")
                        && let Some(owner) = n.ancestors().find(|a| {
                            matches!(
                                a.kind().as_ref(),
                                "switch_statement_case"
                                    | "switch_expression_case"
                                    | "if_statement"
                                    | "if_element"
                                    | "for_element"
                                    | "for_statement"
                                    | "pattern_variable_declaration"
                            )
                        })
                    {
                        match owner.kind().as_ref() {
                            "pattern_variable_declaration" => map.add(&n, name, Scope::Block, None),
                            "if_statement" | "if_element" => {
                                if let Some(guard) = owner.field("guard") {
                                    map.add(&guard, name.clone(), Scope::Region, None);
                                }
                                if let Some(body) = owner.field("consequence") {
                                    map.add(&body, name, Scope::Region, None);
                                }
                            }
                            "for_element" => {
                                if let Some(body) = owner.field("body") {
                                    map.add(&body, name, Scope::Region, None);
                                }
                            }
                            _ => map.add(&owner, name, Scope::Region, None),
                        }
                    }
                }
                "for_in_statement" => bind(
                    "left",
                    match n.field("kind").map(|v| v.text()).as_deref() {
                        Some("var") => Scope::Function,
                        Some(_) => Scope::Region,
                        None => Scope::Assign,
                    },
                    None,
                ),
                "for_in_clause" => bind("left", Scope::Comprehension, None),
                "catch_clause" => {
                    bind("parameter", Scope::Catch, None);
                    bind("exception", Scope::Catch, None);
                    bind("stack_trace", Scope::Catch, None);
                }
                "as_pattern" if python => bind("alias", Scope::Python, None),
                "case_pattern" if python => {
                    if let Some(id) = n.child(0).filter(|id| {
                        id.kind() == "dotted_name" && id.children().count() == 1 && id.text() != "_"
                    }) {
                        map.add(&n, id, Scope::Python, None)
                    }
                }
                "delete_statement" | "global_statement" | "nonlocal_statement" => {
                    let scope = match n.kind().as_ref() {
                        "global_statement" => Scope::Global,
                        "nonlocal_statement" => Scope::Nonlocal,
                        _ => Scope::Python,
                    };
                    for id in n.children().filter(|c| c.is_named()) {
                        map.add(&n, id, scope, None)
                    }
                }
                "import_statement" | "import_from_statement" if python => {
                    for part in n.children().filter(|p| p.is_named()) {
                        if n.field("module_name")
                            .is_some_and(|m| m.node_id() == part.node_id())
                        {
                            continue;
                        }
                        map.add(&n, part.field("alias").unwrap_or(part), Scope::Python, None)
                    }
                }
                "import_specifier" => {
                    if let Some(id) = n.field("alias").or_else(|| n.field("name")) {
                        map.add(&n, id, Scope::Block, None)
                    }
                }
                "namespace_import" | "import_clause" => {
                    for id in n.children().filter(|c| c.kind() == "identifier") {
                        map.add(&n, id, Scope::Block, None)
                    }
                }
                "class_definition" | "class_declaration" => bind(
                    "name",
                    if python { Scope::Python } else { Scope::Block },
                    None,
                ),
                _ if dart_constructor(&n) => bind("parameters", Scope::Parameter, None),
                "function_signature" | "getter_signature" | "setter_signature" => {
                    bind("parameters", Scope::Parameter, None);
                    if n.lang() == &Language::Dart
                        && let Some(name) = n.field("name")
                        && let Some((region, scope)) = dart_signature_scope(&n)
                    {
                        map.add(&region, name, scope, None);
                    }
                }
                _ if function(&n) => {
                    bind("parameter", Scope::Parameter, None);
                    bind("parameters", Scope::Parameter, None);
                    bind(
                        "name",
                        if python {
                            Scope::Python
                        } else if n.kind() == "function_expression" {
                            Scope::Parameter
                        } else {
                            Scope::Block
                        },
                        None,
                    );
                }
                _ => (),
            }
        }
        map
    }

    pub(super) fn literals(root: &Node<'a>) -> Self {
        let mut map = Self::read(root);
        map.0
            .retain(|_, writes| writes.iter().any(|w| w.value.is_some()));
        if map.0.is_empty() {
            return map;
        }
        let targets: HashSet<_> = map.0.values().flatten().map(|w| w.target).collect();
        for id in root.dfs().filter(|n| {
            matches!(
                n.kind().as_ref(),
                "identifier"
                    | "identifier_dollar_escaped"
                    | "shorthand_property_identifier"
                    | "shorthand_property_identifier_pattern"
            )
        }) {
            let Some(writes) = map.0.get_mut(id.text().as_ref()) else {
                continue;
            };
            if !known_position(&id, targets.contains(&id.node_id())) {
                writes.push(Write {
                    target: id.node_id(),
                    at: id,
                    scope: Scope::Assign,
                    value: None,
                });
            }
        }
        map
    }

    pub(super) fn guarded_import(&self, name: &str) -> bool {
        self.0.get(name).is_some_and(|writes| {
            writes.iter().any(|w| {
                if matches!(w.scope, Scope::Global | Scope::Nonlocal) {
                    return false;
                }
                let guarded = |a: Node| match a.kind().as_ref() {
                    "finally_clause" | "switch_statement" | "switch_expression" => true,
                    "for_statement" | "while_statement" => {
                        a.children().any(|c| c.kind() == "else_clause")
                    }
                    _ => false,
                };
                guarded(w.at.clone()) || w.at.ancestors().any(guarded)
            })
        })
    }

    fn selected(&self, use_at: &Node, name: &str) -> Option<(Node<'a>, Vec<&Write<'a>>)> {
        let writes = self.0.get(name)?;
        let mut declarations = HashMap::new();
        let mut overrides = HashMap::new();
        let mut sites = Vec::new();
        for w in writes {
            let n = &w.at;
            let container = match w.scope {
                Scope::Global | Scope::Nonlocal => {
                    overrides.insert(enclosing(n)?, w.scope);
                    continue;
                }
                Scope::Assign => None,
                Scope::Parameter if n.kind() == "setter_signature" || dart_constructor(n) => {
                    Some(n.ancestors().find(|a| {
                        matches!(
                            a.kind().as_ref(),
                            "member_declaration"
                                | "setter_declaration"
                                | "external_setter_declaration"
                        )
                    })?)
                }
                Scope::Parameter => Some(if function(n) {
                    n.clone()
                } else {
                    n.ancestors().find(function)?
                }),
                Scope::Region | Scope::CaseBody(_) => Some(n.clone()),
                Scope::Catch => Some(if n.lang() == &Language::Dart {
                    n.next()?
                } else {
                    n.clone()
                }),
                Scope::Comprehension => n.ancestors().find(|a| {
                    matches!(
                        a.kind().as_ref(),
                        "list_comprehension"
                            | "set_comprehension"
                            | "dictionary_comprehension"
                            | "generator_expression"
                    )
                }),
                Scope::Function => n.ancestors().find(|a| function(a) || a.kind() == "program"),
                Scope::Python => n.ancestors().find(|a| {
                    function(a) || matches!(a.kind().as_ref(), "class_definition" | "module")
                }),
                Scope::Block => n.ancestors().find(|a| {
                    function(a)
                        || matches!(
                            a.kind().as_ref(),
                            "block"
                                | "statement_block"
                                | "switch_body"
                                | "for_statement"
                                | "class_body"
                                | "source_file"
                                | "program"
                        )
                }),
            };
            if let Some(scope) = &container {
                let start = match w.scope {
                    Scope::CaseBody(start) => start,
                    _ => 0,
                };
                declarations
                    .entry(scope.node_id())
                    .or_insert_with(|| (scope.clone(), start));
            }
            sites.push((w, container));
        }
        let resolve = |n: &Node| {
            let mut nested = false;
            for scope in std::iter::once(n.clone()).chain(n.ancestors()) {
                let key = scope.node_id();
                if scope.kind() == "class_definition" && nested {
                    continue;
                }
                nested |= function(&scope);
                match overrides.get(&key) {
                    Some(Scope::Global) => return n.ancestors().last().map(|v| v.node_id()),
                    Some(Scope::Nonlocal) => continue,
                    _ if declarations
                        .get(&key)
                        .is_some_and(|(_, start)| n.range().start >= *start) =>
                    {
                        return Some(key);
                    }
                    _ => (),
                }
            }
            None
        };
        let key = resolve(use_at)?;
        let owner = declarations.get(&key)?.0.clone();
        let selected = sites
            .into_iter()
            .filter_map(|(w, decl)| {
                let binding = match decl {
                    Some(d) if !overrides.contains_key(&d.node_id()) => Some(d.node_id()),
                    _ => resolve(&w.at),
                };
                (binding == Some(key)).then_some(w)
            })
            .collect();
        Some((owner, selected))
    }

    pub(super) fn reaches(
        &self,
        n: &Node,
        name: &str,
        accepts: impl Fn(usize) -> bool,
    ) -> Option<bool> {
        let (scope, writes) = self.selected(n, name)?;
        let after = scope.kind() == "module" && enclosing(n).is_some();
        let mut walk = Walk::new(n.node_id());
        for w in writes {
            let check = accepts(w.at.node_id());
            if scope.kind() == "module" && enclosing(&w.at).is_some() {
                if check {
                    return Some(true);
                }
                continue;
            }
            walk.writes
                .insert(w.at.node_id(), if check { YES } else { NO });
        }
        let end = walk.body(&scope, UNBOUND);
        Some((if after { end } else { walk.found }) & YES != 0)
    }

    pub(super) fn literal(
        &self,
        n: &Node<'a>,
        test: impl Fn(&Node<'a>) -> bool,
    ) -> Option<Node<'a>> {
        let (_, writes) = self.selected(n, &n.text())?;
        let [only] = writes.as_slice() else {
            return None;
        };
        only.value.clone().filter(test)
    }
}

// A nested declaration cannot write from the loop if nothing outside
// its body refers to it. Even passing the function as a value is enough.
fn active_write(at: &Node, body: &Node, call: &Node) -> bool {
    for declaration in at
        .ancestors()
        .take_while(|a| body.range().contains(&a.range().start))
        .filter(|a| a.kind() == "function_declaration")
    {
        if declaration.range().contains(&call.range().start)
            || declaration
                .parent()
                .is_some_and(|p| p.kind() == "export_statement")
        {
            continue;
        }
        let (Some(name), Some(block), Some(root)) = (
            declaration.field("name"),
            declaration.field("body"),
            declaration.ancestors().last(),
        ) else {
            continue;
        };
        if !root.dfs().any(|n| {
            matches!(
                n.kind().as_ref(),
                "identifier" | "shorthand_property_identifier"
            ) && n.node_id() != name.node_id()
                && !block.range().contains(&n.range().start)
                && n.text() == name.text()
        }) {
            return false;
        }
    }
    true
}

pub(super) fn independent(call: &Node) -> bool {
    let Some(args) = call.field("arguments") else {
        return false;
    };
    for loop_node in call.ancestors().filter(|a| {
        matches!(a.kind().as_ref(), "for_in_statement" | "for_statement")
            || (matches!(a.kind().as_ref(), "arrow_function" | "function_expression")
                && a.parent().is_some_and(|p| p.kind() == "arguments"))
    }) {
        let Some(body) = loop_node.field("body") else {
            return false;
        };
        if !body.range().contains(&call.range().start) {
            continue;
        }
        let map = Bindings::read(&loop_node);
        let mut seen = HashSet::new();
        let mut stack = vec![args.clone()];
        while let Some(value) = stack.pop() {
            for id in value.dfs().filter(|i| {
                matches!(
                    i.kind().as_ref(),
                    "identifier" | "shorthand_property_identifier"
                )
            }) {
                let name = id.text();
                let Some(writes) = map.0.get(name.as_ref()) else {
                    continue;
                };
                let selected = map.selected(&id, &name);
                let owner = selected.as_ref().map(|(scope, _)| scope.node_id());
                if !seen.insert((name.to_string(), owner)) {
                    continue;
                }
                let writes = selected.map_or_else(
                    || {
                        writes
                            .iter()
                            .filter(|w| {
                                w.scope == Scope::Assign && map.selected(&w.at, &name).is_none()
                            })
                            .collect()
                    },
                    |(_, v)| v,
                );
                for w in writes {
                    if w.at.node_id() == loop_node.node_id()
                        || !body.range().contains(&w.at.range().start)
                    {
                        return false;
                    }
                    if !active_write(&w.at, &body, call) {
                        continue;
                    }
                    if let Some(rhs) = w
                        .value
                        .clone()
                        .or_else(|| w.at.field("right"))
                        .or_else(|| w.at.field("value"))
                    {
                        stack.push(rhs);
                    }
                }
            }
        }
    }
    true
}

fn known_position(id: &Node, target: bool) -> bool {
    if target
        && id.lang() == &Language::Dart
        && id.parent().is_some_and(|p| p.kind() == "variable_pattern")
    {
        return true;
    }
    id.ancestors().enumerate().all(|(depth, parent)| {
        let direct = depth == 0 && !target;
        let field = |key| {
            parent
                .field(key)
                .is_some_and(|n| n.node_id() == id.node_id())
        };
        match parent.kind().as_ref() {
            "assignment"
            | "assignment_expression"
            | "augmented_assignment"
            | "augmented_assignment_expression"
            | "named_expression"
            | "variable_declarator"
            | "initialized_variable_declaration"
            | "initialized_identifier"
            | "static_final_declaration"
            | "default_parameter"
            | "typed_default_parameter"
            | "assignment_pattern"
            | "object_assignment_pattern" => !direct || field("right") || field("value"),
            "for_in_statement" | "for_in_clause" => !direct || field("right"),
            "for_statement" => {
                !direct
                    || field("right")
                    || field("value")
                    || field("condition")
                    || field("increment")
                    || field("initializer")
            }
            "if_statement" | "while_statement" | "do_statement" => !direct || field("condition"),
            "pair_pattern" => !direct || field("key"),
            "enum_entry" => id.lang() == &Language::Dart && !field("name"),
            "constant_pattern" | "labeled_statement" | "setter_signature" => {
                id.lang() == &Language::Dart
            }
            _ if dart_constructor(&parent) => true,
            "export_statement" => {
                !direct
                    || field("value")
                    || (matches!(id.lang(), Language::TypeScript | Language::Tsx)
                        && parent
                            .children()
                            .any(|token| matches!(token.kind().as_ref(), "=" | "namespace")))
            }
            "map_element" | "throw_expression" => {
                id.lang() == &Language::Dart
                    && parent
                        .field("value")
                        .is_some_and(|value| value.range().contains(&id.range().start))
            }
            "set_or_map_literal" => id
                .ancestors()
                .take(depth)
                .last()
                .is_some_and(|entry| entry.kind() == "map_element"),
            "with_statement" | "with_clause" | "with_item" => {
                id.lang() == &Language::Python && !direct
            }
            "slice"
            | "if_clause"
            | "list_comprehension"
            | "set_comprehension"
            | "dictionary_comprehension"
            | "generator_expression"
            | "concatenated_string" => id.lang() == &Language::Python,
            "import_specifier"
            | "export_specifier"
            | "dotted_name"
            | "global_statement"
            | "nonlocal_statement"
            | "type"
            | "type_annotation"
            | "label"
            | "function_signature"
            | "keyword_argument"
            | "named_argument"
            | "member_expression"
            | "attribute"
            | "pair"
            | "arguments"
            | "argument_list"
            | "call"
            | "call_expression"
            | "new_expression"
            | "return_statement"
            | "expression_statement"
            | "arrow_function"
            | "function_body"
            | "function_expression_body"
            | "lambda"
            | "subscript_expression"
            | "subscript"
            | "index_expression"
            | "parenthesized_expression"
            | "binary_operator"
            | "binary_expression"
            | "boolean_operator"
            | "comparison_operator"
            | "unary_operator"
            | "unary_expression"
            | "not_operator"
            | "conditional_expression"
            | "ternary_expression"
            | "sequence_expression"
            | "jsx_expression"
            | "template_substitution"
            | "interpolation"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
            | "type_assertion"
            | "object"
            | "array"
            | "list"
            | "tuple"
            | "set"
            | "list_literal"
            | "map_literal"
            | "spread_element"
            | "await"
            | "await_expression"
            | "throw_statement"
            | "raise_statement"
            | "logical_and_expression"
            | "logical_or_expression"
            | "equality_expression"
            | "additive_expression"
            | "relational_expression"
            | "multiplicative_expression" => true,
            "program"
            | "module"
            | "source_file"
            | "block"
            | "statement_block"
            | "class_body"
            | "enum_body"
            | "enum_declaration"
            | "class_definition"
            | "class_declaration"
            | "member_declaration"
            | "method_signature"
            | "formal_parameters"
            | "formal_parameter_list"
            | "formal_parameter"
            | "parameters"
            | "required_parameter"
            | "optional_parameter"
            | "typed_parameter"
            | "lambda_parameters"
            | "declaration"
            | "lexical_declaration"
            | "variable_declaration"
            | "variable_pattern"
            | "initialized_identifier_list"
            | "static_final_declaration_list"
            | "record_pattern"
            | "top_level_variable_declaration"
            | "local_variable_declaration"
            | "pattern_variable_declaration"
            | "try_statement"
            | "catch_clause"
            | "except_clause"
            | "finally_clause"
            | "elif_clause"
            | "else_clause"
            | "switch_statement"
            | "switch_body"
            | "switch_case"
            | "switch_default"
            | "switch_block"
            | "switch_statement_case"
            | "switch_statement_default"
            | "switch_expression"
            | "switch_expression_case"
            | "match_statement"
            | "case_clause"
            | "export_clause"
            | "import_statement"
            | "import_from_statement"
            | "aliased_import"
            | "import_clause"
            | "named_imports"
            | "decorated_definition"
            | "decorator"
            | "update_expression"
            | "jsx_element"
            | "jsx_attribute"
            | "jsx_opening_element"
            | "jsx_self_closing_element"
            | "string"
            | "template_string"
            | "string_literal"
            | "string_literal_single_quotes"
            | "string_literal_double_quotes"
            | "dictionary" => !direct,
            _ => !direct && function(&parent),
        }
    })
}

#[derive(Default)]
struct Walk {
    target: usize,
    found: u8,
    writes: HashMap<usize, u8>,
    breaks: u8,
    continues: u8,
    seen: u8,
}

impl Walk {
    fn new(target: usize) -> Self {
        Self {
            target,
            ..Self::default()
        }
    }
    fn body(&mut self, n: &Node, input: u8) -> u8 {
        if let Some(b) = n
            .field("body")
            .or_else(|| n.children().find(|c| c.kind() == "function_body"))
        {
            self.visit(&b, input)
        } else {
            self.sequence(n, input)
        }
    }
    fn sequence(&mut self, n: &Node, input: u8) -> u8 {
        n.children()
            .filter(|c| c.is_named())
            .fold(input, |state, c| self.visit(&c, state))
    }
    fn visit(&mut self, n: &Node, input: u8) -> u8 {
        if input == 0 {
            return 0;
        }
        if n.node_id() == self.target {
            self.found |= input
        }
        let mut next = match n.kind().as_ref() {
            "if_statement" | "elif_clause" | "conditional_expression" | "ternary_expression" => {
                let start = n
                    .field("condition")
                    .map_or(input, |c| self.visit(&c, input));
                let mut arms = n
                    .field("consequence")
                    .map_or(start, |b| self.visit(&b, start));
                let mut has_else = false;
                for arm in n.children().filter(|c| {
                    matches!(c.kind().as_ref(), "else_clause" | "elif_clause")
                        || n.field("alternative")
                            .is_some_and(|a| a.node_id() == c.node_id())
                }) {
                    has_else |= arm.kind() != "elif_clause";
                    arms |= self.visit(&arm, start);
                }
                if has_else { arms } else { arms | start }
            }
            "while_statement" | "for_statement" | "for_in_statement" | "do_statement" => {
                let outer = (self.breaks, self.continues);
                self.breaks = 0;
                self.continues = 0;
                let initial = n
                    .field("initializer")
                    .or_else(|| n.field("init"))
                    .map_or(input, |i| self.visit(&i, input));
                let mut state = initial;
                loop {
                    let start = n
                        .field("condition")
                        .map_or(state, |c| self.visit(&c, state));
                    let start = self.writes.get(&n.node_id()).copied().unwrap_or(start);
                    let end = self.body(n, start) | self.continues;
                    let end = n
                        .field("increment")
                        .or_else(|| n.field("update"))
                        .map_or(end, |i| self.visit(&i, end));
                    if state | end == state {
                        break;
                    }
                    state |= end;
                }
                let end = state | self.breaks;
                (self.breaks, self.continues) = outer;
                return n
                    .field("alternative")
                    .map_or(end, |a| self.visit(&a, state) | end);
            }
            "try_statement" => {
                let prev = self.seen;
                self.seen = input;
                let mut normal = self.body(n, input);
                let caught = self.seen | normal;
                self.seen |= prev;
                let mut handlers = 0;
                for c in n.children().filter(|c| c.is_named()) {
                    match c.kind().as_ref() {
                        "except_clause" | "catch_clause" => {
                            let handler = self.visit(&c, caught);
                            handlers |= if n.lang() == &Language::Dart {
                                c.next().map_or(handler, |b| self.visit(&b, handler))
                            } else {
                                handler
                            };
                        }
                        "else_clause" => normal = self.visit(&c, normal),
                        "finally_clause" => return self.visit(&c, normal | handlers),
                        _ => (),
                    }
                }
                normal | handlers
            }
            "match_statement" | "switch_statement" => {
                let outer = self.breaks;
                self.breaks = 0;
                let mut end = 0;
                let mut arms = input;
                if let Some(body) = n.field("body") {
                    for case in body.children().filter(|c| c.is_named()) {
                        end = self.visit(&case, input | end);
                        if n.kind() == "match_statement" {
                            arms |= end;
                            end = 0;
                        }
                    }
                }
                arms |= end | self.breaks;
                self.breaks = outer;
                arms
            }
            "break_statement" => {
                self.breaks |= input;
                0
            }
            "continue_statement" => {
                self.continues |= input;
                0
            }
            "return_statement" | "throw_statement" | "raise_statement" | "throw_expression" => {
                self.sequence(n, input);
                0
            }
            "catch_clause" => {
                let state = self.writes.get(&n.node_id()).copied().unwrap_or(input);
                return self.sequence(n, state);
            }
            _ if function(n) => input,
            _ => self.sequence(n, input),
        };
        if next != 0
            && let Some(write) = self.writes.get(&n.node_id())
        {
            next = *write;
            self.seen |= next;
        }
        next
    }
}
