use super::{Language, View};
use std::collections::{HashMap, HashSet};

type Node<'a> = ast_grep_core::Node<'a, View>;

const YES: u8 = 1;
const NO: u8 = 2;
const UNBOUND: u8 = 4;

#[derive(PartialEq)]
pub(super) enum Paths {
    Any,
    Every,
}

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

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Assign,
    Function,
    Block,
    Parameter,
    Loop,
    Catch,
    Comprehension,
    Python,
    Global,
    Nonlocal,
}

struct Write<'a> {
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
                "for_statement" if n.lang() == &Language::Dart => bind("name", Scope::Loop, None),
                "for_in_statement" => bind(
                    "left",
                    match n.field("kind").map(|v| v.text()).as_deref() {
                        Some("var") => Scope::Function,
                        Some(_) => Scope::Loop,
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
                "function_signature" => bind("parameters", Scope::Parameter, None),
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
                Scope::Parameter => Some(if function(n) {
                    n.clone()
                } else {
                    n.ancestors().find(function)?
                }),
                Scope::Loop => Some(n.clone()),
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
                declarations.insert(scope.node_id(), scope.clone());
            }
            sites.push((w, container));
        }
        let resolve = |n: &Node| {
            let mut nested = false;
            for scope in n.ancestors() {
                let key = scope.node_id();
                if scope.kind() == "class_definition" && nested {
                    continue;
                }
                nested |= function(&scope);
                match overrides.get(&key) {
                    Some(Scope::Global) => return n.ancestors().last().map(|v| v.node_id()),
                    Some(Scope::Nonlocal) => continue,
                    _ if declarations.contains_key(&key) => return Some(key),
                    _ => (),
                }
            }
            None
        };
        let key = resolve(use_at)?;
        let owner = declarations.get(&key)?.clone();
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
        paths: Paths,
        test: impl Fn(&Node<'a>) -> bool,
    ) -> Option<Node<'a>> {
        let (scope, writes) = self.selected(n, &n.text())?;
        let caller = n.ancestors().find(function);
        let owner = if function(&scope) {
            Some(scope.node_id())
        } else {
            enclosing(&scope)
        };
        let outer = owner.is_none()
            || owner != caller.as_ref().map(|f| f.node_id())
            || writes
                .iter()
                .any(|w| w.scope != Scope::Parameter && enclosing(&w.at) != owner);
        if outer {
            if paths == Paths::Any {
                return writes.iter().filter_map(|w| w.value.clone()).find(test);
            }
            let [only] = writes.as_slice() else {
                return None;
            };
            if owner == enclosing(n) && only.at.range().end > n.range().start {
                return None;
            }
            if !supported(n) || !supported(&only.at) {
                return None;
            }
            return only.value.clone().filter(test);
        }
        let mut walk = Walk::new(n.node_id());
        let mut start = UNBOUND;
        let mut selected = None;
        for w in writes {
            if !supported(&w.at) {
                return None;
            }
            if w.scope == Scope::Parameter {
                start = NO;
                continue;
            }
            let value = if let Some(v) = w.value.as_ref().filter(|v| test(v)) {
                selected = Some(v.clone());
                YES
            } else {
                NO
            };
            walk.writes.insert(w.at.node_id(), value);
        }
        if !supported(n) {
            return None;
        }
        walk.body(&caller?, start);
        selected.filter(|_| walk.found & YES != 0 && (paths == Paths::Any || walk.found & NO == 0))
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

fn supported(n: &Node) -> bool {
    n.ancestors().take_while(|a| !function(a)).all(|a| {
        let k = a.kind();
        !k.ends_with("_statement")
            || matches!(
                k.as_ref(),
                "expression_statement"
                    | "return_statement"
                    | "if_statement"
                    | "for_statement"
                    | "for_in_statement"
                    | "while_statement"
                    | "do_statement"
                    | "try_statement"
                    | "with_statement"
                    | "switch_statement"
                    | "match_statement"
                    | "throw_statement"
                    | "raise_statement"
                    | "export_statement"
                    | "assert_statement"
                    | "delete_statement"
                    | "import_statement"
                    | "import_from_statement"
            )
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
