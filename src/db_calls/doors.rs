//! Which calls of a package ask its database. The package of the database is named by few files. The types that these
//! files fulfil, or the classes that they hold, are the doors, and a call on a name of such a type is a call.

use crate::code::{self, below, children, field};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Tree};

/// What a file that talks to a database itself holds.
const SIGNS: [&str; 22] = [
    "package:dart_appwrite/",
    "package:appwrite/",
    "/tablesdb",
    "\"node-appwrite\"",
    "'node-appwrite'",
    "\"appwrite\"",
    "'appwrite'",
    "@supabase/",
    "package:supabase",
    "package:postgres/",
    "package:cloud_firestore/",
    "package:drift/",
    "package:sqflite",
    "package:sqlite3/",
    "\"pg\"",
    "'pg'",
    "\"postgres\"",
    "\"mysql2",
    "\"bun:sqlite\"",
    "\"drizzle-orm",
    "\"@prisma/client\"",
    "\"firebase-admin",
];
const DECLARED: [&str; 6] = [
    "interface_declaration",
    "type_alias_declaration",
    "class_declaration",
    "abstract_class_declaration",
    "class_definition",
    "mixin_declaration",
];
/// What stands between a type and the name that has it.
const AROUND_TYPE: [&str; 7] = [
    "type",
    "type_arguments",
    "generic_type",
    "union_type",
    "parenthesized_type",
    "readonly_type",
    "nullable_type",
];
/// The first word of a method that changes something.
const CHANGES: [&str; 40] = [
    "add",
    "adjust",
    "apply",
    "audit",
    "cancel",
    "claim",
    "clear",
    "commit",
    "create",
    "decrement",
    "delete",
    "disable",
    "enable",
    "end",
    "execute",
    "increment",
    "insert",
    "mark",
    "merge",
    "next",
    "patch",
    "preserve",
    "publish",
    "push",
    "put",
    "record",
    "remove",
    "revoke",
    "run",
    "save",
    "send",
    "set",
    "stage",
    "store",
    "take",
    "transact",
    "transaction",
    "update",
    "upload",
    "upsert",
];

pub(super) type Texts = BTreeMap<String, String>;

/// One file with its syntax. `None`: the grammar does not read it in full.
#[derive(Clone)]
pub(super) struct Read {
    pub(super) text: String,
    pub(super) tree: Option<Tree>,
}

pub(super) type Files = BTreeMap<String, Read>;

pub(super) fn read_all(texts: Texts) -> Files {
    let read = |(file, text): &(String, String)| {
        let tree = code::tree(file, text);
        let text = text.clone();
        Some((file.clone(), Read { text, tree }))
    };
    let texts: Vec<(String, String)> = texts.into_iter().collect();
    at_once(&texts, read).into_iter().collect()
}

/// The answers for all of these, with a share for each processor.
pub(super) fn at_once<T: Sync, A: Send>(
    all: &[T],
    answer: impl Fn(&T) -> Option<A> + Sync,
) -> Vec<A> {
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let size = all.len().div_ceil(workers).max(1);
    let answer = &answer;
    std::thread::scope(|scope| {
        let share = |part: &'_ [T]| part.iter().filter_map(answer).collect::<Vec<_>>();
        let parts: Vec<_> = all
            .chunks(size)
            .map(|part| scope.spawn(move || share(part)))
            .collect();
        parts
            .into_iter()
            .filter_map(|part| part.join().ok())
            .flatten()
            .collect()
    })
}

pub(super) fn has_sign(text: &str) -> bool {
    SIGNS.iter().any(|sign| text.contains(sign))
}

#[derive(Default)]
struct Declared {
    parents: BTreeSet<String>,
    /// Each method that answers later, and whether its answer holds something.
    methods: BTreeMap<String, bool>,
    is_class: bool,
    is_near: bool,
}

/// The call of a door.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Asked {
    pub(super) method: String,
    pub(super) is_read: bool,
}

#[derive(Default)]
pub(super) struct Doors {
    near: BTreeSet<String>,
    types: BTreeMap<String, BTreeMap<String, bool>>,
    /// The types of each name.
    names: BTreeMap<String, BTreeSet<String>>,
    /// In each file the names that have only another type there.
    others: BTreeMap<String, BTreeSet<String>>,
}

impl Doors {
    pub(super) fn read(files: &Files) -> Doors {
        let near: BTreeSet<String> = files
            .iter()
            .filter(|(_, one)| has_sign(&one.text))
            .map(|(file, _)| file.clone())
            .collect();
        if near.is_empty() {
            return Doors::default();
        }
        let mut declared: BTreeMap<String, Declared> = BTreeMap::new();
        let mut fulfilled = BTreeSet::new();
        for (file, Read { text, tree }) in files {
            let Some(tree) = tree else {
                continue;
            };
            let is_near = near.contains(file);
            for node in below(tree.root_node()) {
                if DECLARED.contains(&node.kind()) {
                    let said = |node: Node<'_>| said(node, text);
                    if let Some(name) = field(node, "name") {
                        let one = declared.entry(said(name).to_owned()).or_default();
                        read_type(node, text, one);
                        one.is_near |= is_near;
                    }
                    if is_near {
                        fulfilled.extend(implemented(node, text));
                    }
                } else if is_near && matches!(node.kind(), "type_annotation") {
                    let types = below(node);
                    let types = types.iter().filter(|one| one.kind() == "type_identifier");
                    fulfilled.extend(types.map(|one| said(*one, text).to_owned()));
                }
            }
        }
        let answers = |name: &String| {
            declared
                .get(name)
                .is_some_and(|one| !one.methods.is_empty())
        };
        let mut types: BTreeSet<String> = fulfilled
            .into_iter()
            .filter(|name| {
                answers(name)
                    && !declared
                        .get(name)
                        .is_some_and(|one| one.is_near && one.is_class)
            })
            .collect();
        if types.is_empty() {
            let own = declared
                .iter()
                .filter(|(_, one)| one.is_class && one.is_near);
            types = own.map(|(name, _)| name.clone()).filter(answers).collect();
        }
        spread(&declared, &mut types);
        let methods = |name: &String| (name.clone(), all_methods(&declared, name));
        let mut doors = Doors {
            near,
            types: types.iter().map(methods).collect(),
            ..Doors::default()
        };
        doors.name(files);
        doors
    }

    /// What a call asks, when it is made on a name of a door.
    pub(super) fn asked(&self, file: &str, call: Node<'_>, text: &str) -> Option<Asked> {
        if self.near.contains(file) || !matches!(call.kind(), "call_expression") {
            return None;
        }
        let function = field(call, "function").filter(|one| one.kind() == "member_expression")?;
        if field(function, "optional_chain").is_some() {
            return None;
        }
        let method = said(field(function, "property")?, text);
        let name = said(last_name(field(function, "object")?)?, text);
        if self
            .others
            .get(file)
            .is_some_and(|others| others.contains(name))
        {
            return None;
        }
        let types = self.names.get(name)?;
        let answers = types
            .iter()
            .find_map(|one| self.types.get(one)?.get(method))?;
        Some(Asked {
            method: method.to_owned(),
            is_read: *answers && !changes(method),
        })
    }

    fn name(&mut self, files: &Files) {
        for (file, Read { text, tree }) in files {
            let Some(tree) = tree else {
                continue;
            };
            let (mut doors, mut others) = (BTreeSet::new(), BTreeSet::new());
            for node in below(tree.root_node()) {
                if node.kind() != "type_identifier" {
                    continue;
                }
                let kind = said(node, text);
                for name in names_of(node) {
                    let name = said(name, text).to_owned();
                    if self.types.contains_key(kind) {
                        let types = self.names.entry(name.clone()).or_default();
                        types.insert(kind.to_owned());
                        doors.insert(name);
                    } else {
                        others.insert(name);
                    }
                }
            }
            let left = others.difference(&doors).cloned().collect();
            self.others.insert(file.clone(), left);
        }
    }
}

pub(super) fn said<'t>(node: Node<'_>, text: &'t str) -> &'t str {
    text.get(node.byte_range()).unwrap_or_default()
}

/// The words of `loadStaffRow` are `load`, `staff` and `row`.
pub(super) fn words(name: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut was_small = false;
    for letter in name.chars() {
        let is_start = letter.is_uppercase() && was_small || letter == '_' || words.is_empty();
        if is_start {
            words.push(String::new());
        }
        was_small = letter.is_lowercase() || letter.is_ascii_digit();
        if let (Some(word), true) = (words.last_mut(), letter.is_alphanumeric()) {
            word.extend(letter.to_lowercase());
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

fn changes(method: &str) -> bool {
    let words = words(method);
    let first = words.first().map(String::as_str).unwrap_or_default();
    CHANGES.contains(&first)
}

fn types_below(node: Node<'_>, text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut open = vec![node];
    while let Some(node) = open.pop() {
        match node.kind() {
            "type_arguments" | "object_type" | "interface_body" | "function_type" => {}
            "type_identifier" | "identifier" => {
                found.insert(said(node, text).to_owned());
            }
            _ => open.extend(children(node)),
        }
    }
    found
}

fn implemented(node: Node<'_>, text: &str) -> BTreeSet<String> {
    let clauses = below(node);
    let clauses = clauses
        .into_iter()
        .filter(|one| matches!(one.kind(), "implements_clause" | "interfaces"));
    clauses.flat_map(|one| types_below(one, text)).collect()
}

fn read_type(node: Node<'_>, text: &str, one: &mut Declared) {
    one.is_class |= node.kind().contains("class");
    for part in children(node) {
        let is_above = matches!(
            part.kind(),
            "class_heritage" | "extends_type_clause" | "superclass" | "interfaces" | "mixins"
        );
        if is_above {
            for clause in children(part) {
                let inner = types_below(clause, text);
                one.parents.extend(inner);
            }
        }
    }
    if let Some(value) = field(node, "value") {
        one.parents.extend(types_below(value, text));
    }
    let bodies = field(node, "body").into_iter().chain(field(node, "value"));
    for body in bodies {
        one.methods.extend(methods_in(body, text));
    }
}

/// The methods whose answer comes later, as each one of a database does.
fn methods_in(body: Node<'_>, text: &str) -> BTreeMap<String, bool> {
    let mut found = BTreeMap::new();
    let mut open = vec![body];
    while let Some(node) = open.pop() {
        let answer = match node.kind() {
            "method_signature"
            | "abstract_method_signature"
            | "method_definition"
            | "function_signature" => field(node, "return_type"),
            "property_signature" => field(node, "type"),
            "statement_block" | "block" | "function_body" | "arguments" => continue,
            _ => None,
        };
        let is_async = node.kind() == "method_definition" && said(node, text).contains("async ");
        let answer = answer.map(|one| said(one, text)).unwrap_or_default();
        if let Some(name) = field(node, "name")
            && (["Promise<", "Future<"]
                .iter()
                .any(|later| answer.contains(later))
                || is_async)
        {
            let is_empty = answer.contains("Promise<void>") || answer.contains("Future<void>");
            found.insert(said(name, text).to_owned(), !is_empty);
        } else {
            open.extend(children(node));
        }
    }
    found
}

/// A type that takes its methods from a door is one too, and so is the type that a door takes its methods from.
fn spread(declared: &BTreeMap<String, Declared>, types: &mut BTreeSet<String>) {
    loop {
        let mut more = BTreeSet::new();
        for (name, one) in declared {
            let is_door = types.contains(name);
            for parent in &one.parents {
                if is_door
                    && declared
                        .get(parent)
                        .is_some_and(|one| !one.methods.is_empty())
                {
                    more.insert(parent.clone());
                }
                if types.contains(parent) {
                    more.insert(name.clone());
                }
            }
        }
        let before = types.len();
        types.extend(more);
        if types.len() == before {
            return;
        }
    }
}

fn all_methods(declared: &BTreeMap<String, Declared>, name: &str) -> BTreeMap<String, bool> {
    let mut methods = BTreeMap::new();
    let mut open = vec![name];
    let mut seen = BTreeSet::new();
    while let Some(name) = open.pop() {
        if let (true, Some(one)) = (seen.insert(name), declared.get(name)) {
            methods.extend(
                one.methods
                    .iter()
                    .map(|(name, holds)| (name.clone(), *holds)),
            );
            open.extend(one.parents.iter().map(String::as_str));
        }
    }
    methods
}

/// The names that the declaration around this type gives.
fn names_of(kind: Node<'_>) -> Vec<Node<'_>> {
    let mut node = kind;
    let mut is_inside = false;
    while let Some(outer) = node.parent() {
        // A list of stores is no store, and what a function takes is not what it is.
        is_inside |= outer.kind() == "type_arguments";
        if !AROUND_TYPE.contains(&outer.kind()) {
            break;
        }
        node = outer;
    }
    let is_awaited = |node: Node<'_>| {
        let name = node.named_child(0).map(|one| one.byte_range().len());
        name.is_some_and(|size| size == "Promise".len() || size == "Future".len())
    };
    if is_inside && !is_awaited(node) {
        return Vec::new();
    }
    let Some(mut holder) = node.parent() else {
        return Vec::new();
    };
    if holder.kind() == "type_annotation"
        && let Some(outer) = holder.parent()
    {
        holder = outer;
    }
    let is_name = |one: &Node<'_>| {
        matches!(
            one.kind(),
            "identifier" | "property_identifier" | "private_property_identifier"
        )
    };
    let direct = ["name", "pattern"]
        .iter()
        .find_map(|name| field(holder, name));
    if matches!(
        holder.kind(),
        "class_heritage" | "implements_clause" | "extends_type_clause"
    ) {
        return Vec::new();
    }
    let mut names: Vec<Node<'_>> = direct.into_iter().filter(is_name).collect();
    if names.is_empty() {
        let lists = children(holder).into_iter().filter(|one| {
            matches!(
                one.kind(),
                "initialized_identifier_list"
                    | "initialized_variable_declaration"
                    | "static_final_declaration_list"
            )
        });
        names = lists
            .flat_map(|one| std::iter::once(one).chain(children(one)))
            .filter_map(|one| field(one, "name"))
            .collect();
    }
    names
}

/// The name that a receiver ends with: `billing` in `this.billing!`, `_store` in `_store()`.
fn last_name(receiver: Node<'_>) -> Option<Node<'_>> {
    let mut node = receiver;
    loop {
        node = match node.kind() {
            "identifier" | "property_identifier" | "private_property_identifier" => {
                return Some(node);
            }
            "member_expression" => field(node, "property")?,
            "call_expression" => field(node, "function")?,
            "non_null_expression"
            | "parenthesized_expression"
            | "null_assertion_expression"
            | "await_expression"
            | "unary_expression" => node.named_child(0)?,
            _ => return None,
        };
    }
}
