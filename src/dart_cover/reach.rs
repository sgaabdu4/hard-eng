use super::arms::{arm_row, counts_default, element_row, is_null_aware};
use crate::code::all_children;
use crate::dart_names::OWNERS;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Tree, TreeCursor};

pub const UNCOVERED: &str = "no test reaches this line";
pub const UNLISTED: &str =
    "the coverage report does not list this code, so it does not show that a test reaches it";
pub const CROWDED: &str = "a test reaches only some of the callbacks and branches that start on one line with this one, and the coverage report does not say which";
pub const NO_MAKER: &str = "coverage never lists this initializer: give the class a constructor or a method that a test runs";

pub const SKIPPED: [&str; 3] = ["annotation", "comment", "documentation_comment"];
const FUNCTIONS: [&str; 7] = [
    "function_declaration",
    "getter_declaration",
    "setter_declaration",
    "external_function_declaration",
    "external_getter_declaration",
    "external_setter_declaration",
    "local_function_declaration",
];
const JUMPS: [&str; 4] = [
    "return_statement",
    "break_statement",
    "continue_statement",
    "rethrow_statement",
];
const LAZY: [&str; 7] = [
    "assert_statement",
    "conditional_expression",
    "do_statement",
    "if_null_expression",
    "logical_and_expression",
    "logical_or_expression",
    "try_statement",
];
const LITERALS: [&str; 6] = [
    "null_literal",
    "true",
    "false",
    "decimal_integer_literal",
    "hex_integer_literal",
    "decimal_floating_point_literal",
];

#[derive(Default)]
pub struct Listed {
    pub lines: BTreeMap<u32, u64>,
    pub branches: BTreeMap<u32, u64>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    #[default]
    Nothing,
    Never,
    /// A constructor of constants: its count depends on the test files that run with it, and it can hold no statement.
    Constant,
    Region(usize),
    Field {
        class: usize,
        plain: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Function,
    Block,
    Arm,
    Chained,
    Late,
    Step { last: u32, before: Option<usize> },
    Lazy,
    Label,
}

struct Region {
    row: u32,
    kind: Kind,
    outer: Owner,
    choice: Option<usize>,
}

#[derive(Default)]
struct Class {
    constant: bool,
    /// Each value of its fields is a constant, so no line of them runs.
    is_fixed: bool,
    header: Owner,
    makers: Vec<u32>,
    members: Vec<u32>,
    callbacks: Vec<u32>,
}

#[derive(Default)]
pub struct Reach {
    regions: Vec<Region>,
    classes: Vec<Class>,
    crowd: BTreeMap<u32, Vec<usize>>,
    words: BTreeMap<u32, BTreeSet<Owner>>,
    marks: BTreeMap<u32, BTreeSet<Owner>>,
    callbacks: BTreeSet<u32>,
    pub always_listed: bool,
}

pub fn holds(node: Node<'_>, kind: &str) -> bool {
    all_children(node).iter().any(|child| child.kind() == kind)
}

pub fn line_of(row: usize) -> u32 {
    u32::try_from(row).map_or(u32::MAX, |row| row.saturating_add(1))
}

pub fn start(node: Node<'_>) -> u32 {
    line_of(node.start_position().row)
}

fn named_at(node: Node<'_>) -> u32 {
    start(node.child_by_field_name("name").unwrap_or(node))
}

fn makes_constants(class: Node<'_>) -> bool {
    let mut open = vec![class];
    while let Some(node) = open.pop() {
        match node.kind() {
            "constant_constructor_signature" => return true,
            "function_body" => {}
            _ => open.extend(all_children(node)),
        }
    }
    false
}

fn is_jump(node: Node<'_>) -> bool {
    JUMPS.contains(&node.kind())
        || node.kind() == "expression_statement" && holds(node, "throw_expression")
}

fn is_lazy(node: Node<'_>) -> bool {
    match node.kind() {
        "for_statement" | "for_element" => !holds(node, "in"),
        "if_statement" => holds(node, "case"),
        kind => LAZY.contains(&kind),
    }
}

fn is_plain_text(node: Node<'_>) -> bool {
    node.kind() == "string_literal"
        && !all_children(node)
            .into_iter()
            .any(|part| holds(part, "template_substitution"))
}

fn is_silent(value: Node<'_>) -> bool {
    match value.kind() {
        "parenthesized_expression" => value.named_child(0).is_some_and(is_silent),
        "string_literal" => value.child_count() == 1 && is_plain_text(value),
        kind => LITERALS.contains(&kind),
    }
}

fn is_plain(value: Node<'_>) -> bool {
    let parts = || {
        all_children(value)
            .into_iter()
            .filter(|part| part.is_named() && !matches!(part.kind(), "type_arguments" | "label"))
    };
    match value.kind() {
        "symbol_literal" | "const_object_expression" | "function_expression" | "comment" => true,
        "list_literal" | "set_or_map_literal" | "record_literal" => {
            holds(value, "const") || parts().all(is_plain)
        }
        "map_element" | "record_field" | "parenthesized_expression" => parts().all(is_plain),
        "unary_expression" => {
            holds(value, "prefix_operator") && value.named_child(1).is_some_and(is_silent)
        }
        _ => is_silent(value) || is_plain_text(value),
    }
}

struct Walk<'t> {
    reach: Reach,
    pending: Vec<(Node<'t>, Owner, Option<usize>)>,
}

impl<'t> Walk<'t> {
    fn all(
        &mut self,
        nodes: impl IntoIterator<Item = Node<'t>>,
        owner: Owner,
        class: Option<usize>,
    ) {
        self.pending
            .extend(nodes.into_iter().map(|node| (node, owner, class)));
    }

    fn region(&mut self, row: u32, kind: Kind, outer: Owner) -> Owner {
        let index = self.reach.regions.len();
        self.reach.regions.push(Region {
            row,
            kind,
            outer,
            choice: None,
        });
        if !matches!(kind, Kind::Step { .. } | Kind::Lazy | Kind::Label) {
            self.reach.crowd.entry(row).or_default().push(index);
        }
        Owner::Region(index)
    }

    fn arm(&mut self, row: u32, kind: Kind, outer: Owner, choice: Option<Node<'t>>) -> Owner {
        let own = self.region(row, kind, outer);
        if let Some(region) = self.reach.regions.last_mut() {
            region.choice = choice.map(|node| node.id());
        }
        own
    }

    fn is_label(&self, owner: Owner) -> bool {
        matches!(owner, Owner::Region(index)
            if self.reach.regions.get(index).is_some_and(|region| region.kind == Kind::Label))
    }

    fn lazy(&mut self, node: Node<'t>, owner: Owner) -> Owner {
        match owner {
            Owner::Region(index)
                if self
                    .reach
                    .regions
                    .get(index)
                    .is_some_and(|region| matches!(region.kind, Kind::Step { .. })) =>
            {
                self.region(start(node), Kind::Lazy, owner)
            }
            _ => owner,
        }
    }

    fn function(&mut self, row: u32, outer: Owner) -> Owner {
        self.reach.always_listed = true;
        self.region(row, Kind::Function, outer)
    }

    fn visit(&mut self, node: Node<'t>, owner: Owner, class: Option<usize>, text: &str) {
        let kind = node.kind();
        if SKIPPED.contains(&kind) {
            return;
        }
        let owner = if is_lazy(node) {
            self.lazy(node, owner)
        } else {
            owner
        };
        if OWNERS.contains(&kind) {
            return self.class(node);
        }
        if FUNCTIONS.contains(&kind) {
            let own = self.function(start(node), owner);
            return self.all(all_children(node), own, class);
        }
        match kind {
            "member_declaration" => self.member(node, class),
            "top_level_variable_declaration" => self.variables(node, None),
            "function_expression" => {
                self.reach.callbacks.insert(start(node));
                if let (Owner::Field { class, .. }, row) = (owner, start(node))
                    && let Some(class) = self.reach.classes.get_mut(class)
                {
                    class.callbacks.push(row);
                }
                let own = self.region(start(node), Kind::Function, owner);
                self.all(all_children(node), own, class);
            }
            "block" => self.sequence(all_children(node), owner, class, text),
            "switch_block" => self.cases(node, owner, class, text),
            "switch_expression_case" => {
                let mut own = self.region(start(node), Kind::Label, owner);
                for part in all_children(node) {
                    self.pending.push((part, own, class));
                    if part.kind() == "=>" {
                        own = self.arm(start(part), Kind::Arm, owner, node.parent());
                    }
                }
            }
            "if_statement" | "if_element" | "for_statement" | "while_statement"
            | "do_statement" | "try_statement" | "finally_clause" | "for_element" => {
                self.branches(node, owner, class, text);
            }
            "catch_clause" => {
                let own = self.region(start(node), Kind::Label, owner);
                self.all(all_children(node), own, class);
            }
            _ if is_null_aware(node) => {
                if let Some(row) = element_row(node) {
                    self.region(row, Kind::Arm, owner);
                }
                self.all(all_children(node), owner, class);
            }
            _ if node.child_count() > 0 => self.all(all_children(node), owner, class),
            _ => {
                let word = text
                    .get(node.byte_range())
                    .is_some_and(|word| word.contains(|c: char| c.is_alphanumeric() || c == '\''));
                if word {
                    let rows = if node.is_named() && !self.is_label(owner) {
                        &mut self.reach.words
                    } else {
                        &mut self.reach.marks
                    };
                    for row in start(node)..=line_of(node.end_position().row) {
                        rows.entry(row).or_default().insert(owner);
                    }
                }
            }
        }
    }

    fn class(&mut self, node: Node<'t>) {
        let constant = node.kind() == "enum_declaration";
        let index = self.reach.classes.len();
        let header = all_children(node).into_iter().find(|part| {
            matches!(
                part.kind(),
                "primary_constructor" | "extension_type_representation"
            )
        });
        let is_const = header.is_some_and(|part| holds(node, "const") || holds(part, "const"));
        let mut class = Class {
            constant,
            is_fixed: constant || is_const || makes_constants(node),
            ..Class::default()
        };
        let mut own = Owner::Nothing;
        if header.is_some() && !constant {
            if is_const {
                self.reach.always_listed = true;
                own = Owner::Constant;
            } else {
                let row = named_at(node);
                own = self.function(row, Owner::Nothing);
                class.makers.push(row);
            }
        }
        class.header = own;
        self.reach.classes.push(class);
        for part in all_children(node) {
            let owner = if Some(part) == header {
                own
            } else {
                Owner::Nothing
            };
            self.pending.push((part, owner, Some(index)));
        }
    }

    fn member(&mut self, node: Node<'t>, class: Option<usize>) {
        let parts = all_children(node);
        let Some(inner) = parts
            .iter()
            .copied()
            .find(|part| matches!(part.kind(), "method_declaration" | "declaration"))
        else {
            return self.all(parts, Owner::Nothing, class);
        };
        let Some((index, known)) =
            class.and_then(|index| Some((index, self.reach.classes.get(index)?)))
        else {
            return self.all(all_children(inner), Owner::Nothing, class);
        };
        let (constant, header) = (known.constant, known.header);
        let signature = all_children(inner)
            .into_iter()
            .find(|part| part.kind() == "method_signature")
            .unwrap_or(inner);
        let is_constant = holds(signature, "constant_constructor_signature");
        let makes = holds(signature, "constructor_signature") || is_constant;
        let row = start(node);
        let own = if holds(signature, "primary_constructor_body_signature") {
            header
        } else if constant && makes || holds(signature, "redirecting_factory_constructor_signature")
        {
            Owner::Nothing
        } else if holds(inner, "static_final_declaration_list")
            || holds(inner, "initialized_identifier_list")
        {
            return self.variables(inner, class);
        } else if is_constant {
            self.reach.always_listed = true;
            Owner::Constant
        } else if makes || signature != inner {
            let own = self.function(row, Owner::Nothing);
            if let Some(known) = self.reach.classes.get_mut(index) {
                if makes {
                    known.makers.push(row);
                } else if !holds(signature, "static")
                    && !holds(signature, "factory_constructor_signature")
                {
                    known.members.push(row);
                }
            }
            own
        } else {
            Owner::Nothing
        };
        self.all(all_children(inner), own, class);
    }

    fn variables(&mut self, node: Node<'t>, class: Option<usize>) {
        let shared = class.is_none() || holds(node, "static");
        let late = holds(node, "late");
        let constant = holds(node, "const");
        for part in all_children(node) {
            if !matches!(
                part.kind(),
                "static_final_declaration_list" | "initialized_identifier_list"
            ) {
                self.pending.push((part, Owner::Nothing, class));
                continue;
            }
            for variable in all_children(part) {
                let row = named_at(variable);
                let value = variable.child_by_field_name("value").filter(|_| !constant);
                let own = match (value, class) {
                    (Some(value), _) if shared && !is_silent(value) => {
                        let read = self.function(row, Owner::Nothing);
                        self.region(row, Kind::Function, read)
                    }
                    (Some(value), Some(index)) if !shared => self.instance(value, index, row, late),
                    _ => Owner::Nothing,
                };
                self.all(all_children(variable), own, class);
            }
        }
    }

    fn instance(&mut self, value: Node<'t>, index: usize, row: u32, late: bool) -> Owner {
        let Some(class) = self.reach.classes.get_mut(index) else {
            return Owner::Nothing;
        };
        if class.is_fixed {
            return Owner::Nothing;
        }
        if late {
            class.members.push(row);
            return self.region(row, Kind::Late, Owner::Nothing);
        }
        Owner::Field {
            class: index,
            plain: is_plain(value),
        }
    }

    fn branches(&mut self, node: Node<'t>, owner: Owner, class: Option<usize>, text: &str) {
        let mut cursor: TreeCursor<'t> = node.walk();
        let choice = node.kind().starts_with("if_").then_some(node);
        let mut more = cursor.goto_first_child();
        while more {
            let part = cursor.node();
            let taken = match cursor.field_name() {
                Some("consequence" | "alternative" | "body") => true,
                _ => part.kind() == "block",
            };
            let row = taken.then(|| arm_row(node, part, text)).flatten();
            let own = if let Some(row) = row {
                let kind = match (part.kind(), cursor.field_name()) {
                    ("block", _) => Kind::Block,
                    ("if_statement", Some("alternative")) => Kind::Chained,
                    _ => Kind::Arm,
                };
                self.arm(row, kind, owner, choice)
            } else {
                owner
            };
            self.pending.push((part, own, class));
            more = cursor.goto_next_sibling();
        }
    }

    fn cases(&mut self, node: Node<'t>, owner: Owner, class: Option<usize>, text: &str) {
        let mut group = None;
        let cases = all_children(node);
        let default_counts = counts_default(&cases);
        for case in cases {
            if !matches!(
                case.kind(),
                "switch_statement_case" | "switch_statement_default"
            ) {
                self.pending.push((case, owner, class));
                continue;
            }
            let is_default = case.kind() == "switch_statement_default";
            let (row, is_counted) =
                *group.get_or_insert((start(case), !is_default || default_counts));
            let label = self.region(row, Kind::Label, owner);
            let mut parts = all_children(case).into_iter();
            for part in parts.by_ref() {
                self.pending.push((part, label, class));
                if part.kind() == ":" {
                    break;
                }
            }
            let body: Vec<Node<'t>> = parts.collect();
            if body.iter().any(Node::is_named) {
                let own = if is_counted {
                    self.arm(row, Kind::Arm, owner, Some(node))
                } else {
                    owner
                };
                self.sequence(body, own, class, text);
                group = None;
            }
        }
    }

    fn sequence(
        &mut self,
        statements: Vec<Node<'t>>,
        owner: Owner,
        class: Option<usize>,
        text: &str,
    ) {
        let mut before = None;
        let mut over = false;
        for statement in statements {
            if !statement.is_named() || SKIPPED.contains(&statement.kind()) {
                continue;
            }
            if over {
                self.pending.push((statement, Owner::Never, class));
                continue;
            }
            let index = self.reach.regions.len();
            let last = line_of(statement.end_position().row);
            let mut own = self.region(start(statement), Kind::Step { last, before }, owner);
            before = Some(index);
            let source = text.get(statement.byte_range()).unwrap_or_default();
            if source.contains("?.") || source.contains("?[") {
                own = self.lazy(statement, own);
            }
            self.pending.push((statement, own, class));
            over = is_jump(statement);
        }
    }
}

impl Reach {
    pub fn of(tree: &Tree, text: &str) -> Reach {
        let mut walk = Walk {
            reach: Reach::default(),
            pending: vec![(tree.root_node(), Owner::Nothing, None)],
        };
        while let Some((node, owner, class)) = walk.pending.pop() {
            walk.visit(node, owner, class, text);
        }
        walk.reach
    }

    pub fn has_words(&self, row: u32) -> bool {
        self.words.contains_key(&row) || self.marks.contains_key(&row)
    }

    /// The report may list this line without a hit although a test makes the object.
    pub fn is_constant(&self, row: u32) -> bool {
        let owners = || {
            [&self.words, &self.marks]
                .into_iter()
                .filter_map(|rows| rows.get(&row))
                .flatten()
        };
        owners().any(|owner| *owner == Owner::Constant)
            && owners().all(|owner| matches!(owner, Owner::Constant | Owner::Nothing))
    }

    pub fn unlisted(&self, row: u32, listed: &Listed) -> Option<&'static str> {
        let rules = |rows: &BTreeMap<u32, BTreeSet<Owner>>| -> Vec<Option<&'static str>> {
            let owners = rows.get(&row).into_iter().flatten();
            owners
                .filter(|owner| **owner != Owner::Nothing)
                .map(|owner| self.missed(*owner, listed))
                .collect()
        };
        let words = rules(&self.words);
        if words.is_empty() {
            return rules(&self.marks).into_iter().flatten().next();
        }
        if words.iter().any(Option::is_none) {
            return None;
        }
        words.into_iter().flatten().next()
    }

    fn missed(&self, owner: Owner, listed: &Listed) -> Option<&'static str> {
        let index = match owner {
            Owner::Nothing | Owner::Constant => return None,
            Owner::Never => return Some(UNCOVERED),
            Owner::Field { class, plain } => {
                return missed_field(self.classes.get(class)?, plain, listed);
            }
            Owner::Region(index) => index,
        };
        let region = self.regions.get(index)?;
        if let Kind::Step { last, mut before } = region.kind {
            let mut step = self.started(index, region.row, last, listed);
            while let (None, Some(index)) = (step, before) {
                let region = self.regions.get(index)?;
                let Kind::Step { last, before: next } = region.kind else {
                    break;
                };
                step = self.started(index, region.row, last, listed);
                before = next;
            }
            return match step {
                Some(true) => None,
                Some(false) => Some(UNCOVERED),
                None => self.missed(region.outer, listed),
            };
        }
        if matches!(region.kind, Kind::Lazy | Kind::Label) {
            return self.missed(region.outer, listed);
        }
        let line = listed.lines.get(&region.row).copied();
        let Some(count) = listed.branches.get(&region.row) else {
            return match region.kind {
                Kind::Arm | Kind::Chained | Kind::Step { .. } | Kind::Lazy | Kind::Label => {
                    self.missed(region.outer, listed)
                }
                Kind::Late => (line.unwrap_or(0) == 0).then_some(UNCOVERED),
                Kind::Function if line == Some(0) => Some(UNCOVERED),
                Kind::Function | Kind::Block => {
                    self.missed(region.outer, listed).or(Some(UNLISTED))
                }
            };
        };
        if *count == 0 {
            return Some(UNCOVERED);
        }
        let crowd = self.crowd.get(&region.row)?;
        let holds_all = || crowd.iter().all(|other| self.is_inside(*other, index));
        let short = u64::try_from(self.starts(crowd)).is_ok_and(|starts| *count < starts);
        (short && !holds_all()).then_some(CROWDED)
    }

    fn starts(&self, crowd: &[usize]) -> usize {
        let regions = || crowd.iter().filter_map(|index| self.regions.get(*index));
        let is_arm = |region: &&Region| region.kind == Kind::Arm && region.choice.is_some();
        let bodies: Vec<_> = regions().filter(|region| !is_arm(region)).collect();
        let arms: BTreeSet<_> = regions()
            .filter(is_arm)
            .map(|region| region.choice)
            .filter(|choice| bodies.iter().all(|body| body.choice != *choice))
            .collect();
        bodies.len() + arms.len()
    }

    fn started(&self, index: usize, first: u32, last: u32, listed: &Listed) -> Option<bool> {
        let own = Owner::Region(index);
        let mut counts = listed
            .lines
            .range(first..=last)
            .filter(|(row, _)| {
                let mut owners = [&self.words, &self.marks]
                    .into_iter()
                    .filter_map(|rows| rows.get(row))
                    .flatten()
                    .peekable();
                owners.peek().is_some()
                    && owners.all(|owner| *owner == own)
                    && !self.callbacks.contains(row)
            })
            .map(|(_, count)| *count)
            .peekable();
        counts.peek()?;
        Some(counts.any(|count| count > 0))
    }

    fn is_inside(&self, mut inner: usize, outer: usize) -> bool {
        while inner != outer {
            match self.regions.get(inner).map(|region| region.outer) {
                Some(Owner::Region(next)) => inner = next,
                _ => return false,
            }
        }
        true
    }
}

fn missed_field(class: &Class, plain: bool, listed: &Listed) -> Option<&'static str> {
    let count = |row: &u32| listed.lines.get(row).copied();
    let ran = |row: &u32| count(row) > Some(0);
    if class.makers.iter().chain(&class.members).any(ran) {
        return None;
    }
    if !class.makers.is_empty() {
        let dead = class.makers.iter().all(|row| count(row).is_some());
        return Some(if dead { UNCOVERED } else { UNLISTED });
    }
    if plain || class.callbacks.iter().any(|row| count(row).is_some()) {
        return None;
    }
    Some(NO_MAKER)
}
