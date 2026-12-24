use crate::test_calls::{NotParsed, parsed};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use tree_sitter::Node;

/// The most faults that one run plants.
pub const CAP: usize = 20;

const SWAPS: [(&str, &str); 10] = [
    ("<", "<="),
    ("<=", "<"),
    (">", ">="),
    (">=", ">"),
    ("===", "!=="),
    ("!==", "==="),
    ("&&", "||"),
    ("||", "&&"),
    ("+", "-"),
    ("-", "+"),
];

/// Node kinds that hold types or names of modules, so nothing in them can be planted.
const SKIPPED: [&str; 7] = [
    "literal_type",
    "type_annotation",
    "type_alias_declaration",
    "interface_declaration",
    "type_arguments",
    "ambient_declaration",
    "import_statement",
];

const FUNCTIONS: [&str; 6] = [
    "function_declaration",
    "function_expression",
    "generator_function",
    "generator_function_declaration",
    "arrow_function",
    "method_definition",
];

/// The order of the kinds of fault at one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Swap,
    Boolean,
    Returned,
    Call,
    Negated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub name: String,
    pub line: u32,
    pub column: u32,
    pub range: Range<usize>,
    pub replacement: String,
    /// Where the function around the fault starts, plus 1; 0 for a fault outside each function.
    pub function: usize,
}

impl Fault {
    /// The source with the fault. `None`: the range is not of this source.
    pub fn planted(&self, source: &str) -> Option<String> {
        let before = source.get(..self.range.start)?;
        let after = source.get(self.range.end..)?;
        Some([before, &self.replacement, after].concat())
    }
}

struct Candidate {
    kind: Kind,
    name: String,
    /// The changed lines that count for the fault.
    touched: (usize, usize),
    at: tree_sitter::Point,
    range: Range<usize>,
    replacement: String,
    function: usize,
}

/// The faults that can be planted in the lines `lines` of a source file, ordered by place and kind.
pub fn faults(file: &str, source: &str, lines: &BTreeSet<u32>) -> Result<Vec<Fault>, NotParsed> {
    if !can_hold_faults(file, source) {
        return Ok(Vec::new());
    }
    let tree = parsed(file, source)?;
    let mut found = Vec::new();
    let mut waiting = vec![(tree.root_node(), 0)];
    while let Some((node, function)) = waiting.pop() {
        if SKIPPED.contains(&node.kind()) {
            continue;
        }
        let function = if FUNCTIONS.contains(&node.kind()) {
            node.start_byte() + 1
        } else {
            function
        };
        candidates(file, source, node, function, &mut found);
        let mut cursor = node.walk();
        waiting.extend(node.children(&mut cursor).map(|child| (child, function)));
    }
    found.sort_by_key(|one| (one.range.start, one.kind, one.range.end));
    let touches = |one: &Candidate| {
        let (first, last) = one.touched;
        let number = |row: usize| u32::try_from(row + 1).unwrap_or(u32::MAX);
        lines.range(number(first)..=number(last)).next().is_some()
    };
    Ok(found
        .into_iter()
        .filter(touches)
        .filter_map(|one| {
            let fault = Fault {
                name: one.name,
                line: u32::try_from(one.at.row + 1).ok()?,
                column: u32::try_from(one.at.column + 1).ok()?,
                range: one.range,
                replacement: one.replacement,
                function: one.function,
            };
            parsed(file, &fault.planted(source)?).ok()?;
            Some(fault)
        })
        .collect())
}

fn can_hold_faults(file: &str, source: &str) -> bool {
    crate::tsc::is_source(file)
        && ![".d.ts", ".d.mts", ".d.cts"]
            .iter()
            .any(|ending| file.ends_with(ending))
        && !crate::verify::is_test_file(file)
        && !crate::work::has_modules_folder(file)
        && !crate::rules::is_generated(file, source)
}

fn candidates(
    file: &str,
    source: &str,
    node: Node<'_>,
    function: usize,
    found: &mut Vec<Candidate>,
) {
    let mut add = |kind, name: String, whole: Node<'_>, place: Node<'_>, replacement: String| {
        found.push(Candidate {
            kind,
            name,
            touched: (whole.start_position().row, whole.end_position().row),
            at: place.start_position(),
            range: place.byte_range(),
            replacement,
            function,
        });
    };
    let text = |node: Node<'_>| source.get(node.byte_range()).unwrap_or_default();
    match node.kind() {
        "binary_expression" => {
            if let Some((operator, other)) = swapped(file, source, node) {
                let name = format!("`{}` becomes `{other}`", text(operator));
                add(Kind::Swap, name, node, operator, other.to_owned());
            }
        }
        "true" | "false" => {
            let other = if node.kind() == "true" {
                "false"
            } else {
                "true"
            };
            let name = format!("`{}` becomes `{other}`", node.kind());
            add(Kind::Boolean, name, node, node, other.to_owned());
        }
        "return_statement" | "arrow_function" => {
            if let Some(value) = returned(node).filter(|value| !is_nothing(text(*value))) {
                let name = "the returned value becomes undefined".to_owned();
                add(Kind::Returned, name, node, value, "undefined".to_owned());
            }
        }
        "expression_statement" => {
            if lone_call(source, node) {
                let name = "the call is removed".to_owned();
                add(Kind::Call, name, node, node, ";".to_owned());
            }
        }
        "if_statement" | "while_statement" | "do_statement" | "for_statement"
        | "ternary_expression" => {
            if let Some(condition) = condition(node) {
                let name = "the condition is negated".to_owned();
                let replacement = format!("!({})", text(condition));
                add(Kind::Negated, name, condition, condition, replacement);
            }
        }
        _ => {}
    }
}

fn swapped<'a>(file: &str, source: &str, node: Node<'a>) -> Option<(Node<'a>, &'static str)> {
    let operator = node.child_by_field_name("operator")?;
    let (from, to) = SWAPS.iter().find(|(from, _)| *from == operator.kind())?;
    if matches!(*from, "+" | "-") {
        let typed = file.ends_with("ts") || file.ends_with("tsx");
        let numbers = Numbers { source, typed };
        for side in ["left", "right"] {
            if !numbers.sure(node.child_by_field_name(side)?, 0) {
                return None;
            }
        }
    }
    Some((operator, to))
}

/// Says whether an expression is a number for sure, so that `+` with it joins no text.
struct Numbers<'a> {
    source: &'a str,
    typed: bool,
}

impl Numbers<'_> {
    fn sure(&self, node: Node<'_>, depth: u8) -> bool {
        if depth > 8 {
            return false;
        }
        let next = |child: Option<Node<'_>>| child.is_some_and(|one| self.sure(one, depth + 1));
        match node.kind() {
            "number" | "update_expression" => true,
            "parenthesized_expression" => next(node.named_child(0)),
            "unary_expression" => node
                .child_by_field_name("operator")
                .is_some_and(|one| matches!(one.kind(), "-" | "+" | "~")),
            "binary_expression" => match node.child_by_field_name("operator").map(|one| one.kind())
            {
                Some("-" | "*" | "/" | "%" | "**" | "<<" | ">>" | ">>>" | "&" | "|" | "^") => true,
                Some("+") => {
                    next(node.child_by_field_name("left"))
                        && next(node.child_by_field_name("right"))
                }
                _ => false,
            },
            "ternary_expression" => {
                next(node.child_by_field_name("consequence"))
                    && next(node.child_by_field_name("alternative"))
            }
            "member_expression" => self.field(node, "property") == Some("length"),
            "call_expression" => self.field(node, "function").is_some_and(|name| {
                matches!(name, "Number" | "parseInt" | "parseFloat") || name.starts_with("Math.")
            }),
            "identifier" => self
                .source
                .get(node.byte_range())
                .is_some_and(|name| self.declared(node, name, depth)),
            _ => false,
        }
    }

    fn field<'b>(&'b self, node: Node<'_>, field: &str) -> Option<&'b str> {
        self.source
            .get(node.child_by_field_name(field)?.byte_range())
    }

    /// Whether the nearest declaration of the name says that it holds a number.
    fn declared(&self, used: Node<'_>, name: &str, depth: u8) -> bool {
        let mut scope = used.parent();
        while let Some(node) = scope {
            if let Some(sure) = self.declared_in(node, name, depth) {
                return sure;
            }
            scope = node.parent();
        }
        false
    }

    /// `None`: this node declares no such name.
    fn declared_in(&self, node: Node<'_>, name: &str, depth: u8) -> Option<bool> {
        if FUNCTIONS.contains(&node.kind()) {
            return self.parameter(node, name);
        }
        let mut cursor = node.walk();
        match node.kind() {
            "statement_block" | "program" | "switch_case" | "switch_default" => node
                .named_children(&mut cursor)
                .find_map(|child| self.declaration(child, name, depth)),
            "for_statement" => {
                self.declaration(node.child_by_field_name("initializer")?, name, depth)
            }
            "for_in_statement" => self
                .binds(node.child_by_field_name("left")?, name)
                .then_some(false),
            "catch_clause" => self
                .binds(node.child_by_field_name("parameter")?, name)
                .then_some(false),
            _ => None,
        }
    }

    fn declaration(&self, node: Node<'_>, name: &str, depth: u8) -> Option<bool> {
        let node = if node.kind() == "export_statement" {
            node.child_by_field_name("declaration")?
        } else {
            node
        };
        if !matches!(node.kind(), "lexical_declaration" | "variable_declaration") {
            return None;
        }
        let constant = node.child(0).is_some_and(|word| word.kind() == "const");
        let mut cursor = node.walk();
        let declarator = node.named_children(&mut cursor).find(|one| {
            one.child_by_field_name("name")
                .is_some_and(|pattern| self.binds(pattern, name))
        })?;
        if declarator.child_by_field_name("name")?.kind() != "identifier" {
            return Some(false);
        }
        if let Some(kind) = declarator.child_by_field_name("type") {
            return Some(self.is_number_type(kind));
        }
        // In TypeScript a `let` keeps the type of its first value.
        let holds = constant || self.typed;
        let value = declarator.child_by_field_name("value");
        Some(holds && value.is_some_and(|value| self.sure(value, depth + 1)))
    }

    fn parameter(&self, function: Node<'_>, name: &str) -> Option<bool> {
        if let Some(only) = function.child_by_field_name("parameter") {
            return self.binds(only, name).then_some(false);
        }
        let parameters = function.child_by_field_name("parameters")?;
        let mut cursor = parameters.walk();
        let found = parameters.named_children(&mut cursor).find(|one| {
            let pattern = one.child_by_field_name("pattern").unwrap_or(*one);
            self.binds(pattern, name)
        })?;
        let plain = found
            .child_by_field_name("pattern")
            .is_some_and(|pattern| pattern.kind() == "identifier");
        let number = found
            .child_by_field_name("type")
            .is_some_and(|kind| self.is_number_type(kind));
        Some(plain && number)
    }

    fn is_number_type(&self, annotation: Node<'_>) -> bool {
        annotation
            .named_child(0)
            .and_then(|kind| self.source.get(kind.byte_range()))
            == Some("number")
    }

    fn binds(&self, pattern: Node<'_>, name: &str) -> bool {
        let mut waiting = vec![pattern];
        while let Some(node) = waiting.pop() {
            let is_name = matches!(
                node.kind(),
                "identifier" | "shorthand_property_identifier_pattern"
            );
            if is_name && self.source.get(node.byte_range()) == Some(name) {
                return true;
            }
            let mut cursor = node.walk();
            waiting.extend(node.named_children(&mut cursor));
        }
        false
    }
}

/// The value that a `return`, or an arrow function with no block, gives back.
fn returned(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() == "arrow_function" {
        return node
            .child_by_field_name("body")
            .filter(|body| body.kind() != "statement_block");
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .find(|child| child.kind() != "comment")
}

fn is_nothing(value: &str) -> bool {
    matches!(value, "undefined" | "void 0")
}

/// A statement that is one call, which loads no module.
fn lone_call(source: &str, statement: Node<'_>) -> bool {
    let Some(mut call) = statement.named_child(0) else {
        return false;
    };
    if call.kind() == "await_expression" {
        let Some(inner) = call.named_child(0) else {
            return false;
        };
        call = inner;
    }
    call.kind() == "call_expression"
        && call
            .child_by_field_name("function")
            .and_then(|callee| source.get(callee.byte_range()))
            .is_some_and(|callee| !matches!(callee, "require" | "import"))
}

/// The condition that a negation can be planted in. A lone `===`, `!==`, `true` or `false` has a fault that does the same.
fn condition(node: Node<'_>) -> Option<Node<'_>> {
    let mut found = node.child_by_field_name("condition")?;
    if found.kind() == "expression_statement" {
        found = found.named_child(0)?;
    }
    if found.kind() == "parenthesized_expression" {
        found = found.named_child(0)?;
    }
    let same = match found.kind() {
        "true" | "false" | "empty_statement" => true,
        "binary_expression" => found
            .child_by_field_name("operator")
            .is_some_and(|one| matches!(one.kind(), "===" | "!==")),
        _ => false,
    };
    (!same).then_some(found)
}

/// At most `CAP` faults, taken in turns from each function, and the number that is left out.
pub fn capped(all: Vec<(String, Fault)>) -> (Vec<(String, Fault)>, usize) {
    let mut groups: BTreeMap<(&str, usize), Vec<usize>> = BTreeMap::new();
    for (index, (file, fault)) in all.iter().enumerate() {
        groups
            .entry((file, fault.function))
            .or_default()
            .push(index);
    }
    let deepest = groups.values().map(Vec::len).max().unwrap_or(0);
    let taken: BTreeSet<usize> = (0..deepest)
        .flat_map(|turn| groups.values().filter_map(move |group| group.get(turn)))
        .take(CAP)
        .copied()
        .collect();
    let left = all.len() - taken.len();
    let kept = all
        .into_iter()
        .enumerate()
        .filter(|(index, _)| taken.contains(index))
        .map(|(_, one)| one)
        .collect();
    (kept, left)
}
