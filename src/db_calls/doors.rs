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
/// The first word of a method that only reads. After each other call an answer that is known can be an old one.
const READS: [&str; 26] = [
    "all", "by", "count", "current", "exact", "fetch", "find", "first", "get", "inspect", "last",
    "latest", "list", "load", "look", "lookup", "page", "peek", "query", "read", "scan", "search",
    "select", "show", "total", "view",
];
/// The first word of a method that changes something, in whatever store. A word that no list has can be a change of
/// its own store only.
const CHANGES: [&str; 84] = [
    "accept",
    "add",
    "adjust",
    "append",
    "apply",
    "approve",
    "archive",
    "assign",
    "attach",
    "audit",
    "book",
    "bump",
    "call",
    "cancel",
    "change",
    "claim",
    "clear",
    "close",
    "commit",
    "complete",
    "confirm",
    "create",
    "decrement",
    "delete",
    "detach",
    "disable",
    "edit",
    "enable",
    "end",
    "enqueue",
    "execute",
    "finish",
    "grant",
    "import",
    "increment",
    "insert",
    "invite",
    "issue",
    "link",
    "lock",
    "make",
    "mark",
    "merge",
    "move",
    "next",
    "open",
    "patch",
    "pay",
    "perform",
    "preserve",
    "process",
    "publish",
    "purge",
    "push",
    "put",
    "record",
    "refund",
    "register",
    "reject",
    "release",
    "remove",
    "rename",
    "replace",
    "reserve",
    "reset",
    "restore",
    "revoke",
    "run",
    "save",
    "send",
    "set",
    "settle",
    "start",
    "stop",
    "store",
    "submit",
    "sync",
    "transact",
    "transaction",
    "unlink",
    "update",
    "upsert",
    "with",
    "write",
];
/// `getOrCreate` reads and changes.
const JOINS: [&str; 2] = ["or", "and"];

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

/// How the copy of the code tells a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// With its arguments and its answer: it asks something.
    Asks,
    /// Only that it began and ended: what is known can be old after it.
    Changes,
    /// Only that it begins, because its answer has no type that Dart can hand on.
    Begins,
}

pub(super) struct Told<'t> {
    pub(super) way: Way,
    pub(super) method: String,
    pub(super) is_read: bool,
    /// The groups of doors that it belongs to. None: a change of all of them.
    pub(super) groups: BTreeSet<usize>,
    /// What is told: the call, or the chain with `?.` that it lies in, or the receiver.
    pub(super) part: Node<'t>,
}

#[derive(Default)]
pub(super) struct Doors {
    near: BTreeSet<String>,
    types: BTreeMap<String, BTreeMap<String, bool>>,
    /// Types that take their methods from each other are one group.
    groups: BTreeMap<String, usize>,
    /// The types of each name.
    names: BTreeMap<String, BTreeSet<String>>,
    /// In each file the names that have only another type there.
    others: BTreeMap<String, BTreeSet<String>>,
    /// The functions of the files beside the database that change something, and whether each answers later.
    writers: BTreeMap<String, bool>,
    /// The functions of other files that each script takes.
    taken: BTreeMap<String, BTreeSet<String>>,
    /// The methods that change something and answer later.
    changing: BTreeSet<String>,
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
        let all: Vec<(&String, &Read)> = files.iter().collect();
        let read = |(file, Read { text, tree }): &(&String, &Read)| {
            let tree = tree.as_ref()?;
            let mut declared: BTreeMap<String, Declared> = BTreeMap::new();
            let mut fulfilled = BTreeSet::new();
            let is_near = near.contains(*file);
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
            Some((declared, fulfilled))
        };
        let mut declared: BTreeMap<String, Declared> = BTreeMap::new();
        let mut fulfilled = BTreeSet::new();
        for (own, types) in at_once(&all, read) {
            fulfilled.extend(types);
            for (name, more) in own {
                let one = declared.entry(name).or_default();
                one.parents.extend(more.parents);
                one.methods.extend(more.methods);
                one.is_class |= more.is_class;
                one.is_near |= more.is_near;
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
            groups: groups(&declared, &types),
            types: types.iter().map(methods).collect(),
            ..Doors::default()
        };
        for file in &doors.near {
            let Some(Read {
                text,
                tree: Some(tree),
            }) = files.get(file)
            else {
                continue;
            };
            for node in below(tree.root_node()) {
                let Some((name, is_later)) = function(node, text).filter(|one| !reads(one.0))
                else {
                    continue;
                };
                *doors.writers.entry(name.to_owned()).or_default() |= is_later;
            }
        }
        let near = declared.values().filter(|one| one.is_near);
        let methods = near.flat_map(|one| &one.methods);
        let methods = methods.chain(doors.types.values().flatten());
        let methods = methods.map(|(method, _)| method).filter(|one| !reads(one));
        doors.changing = methods.cloned().collect();
        doors.name(files);
        doors
    }

    /// What the copy tells about a call: a question of a door, or a change that ends what is known.
    pub(super) fn told<'t>(&self, file: &str, call: Node<'t>, text: &str) -> Option<Told<'t>> {
        if self.near.contains(file) || call.kind() != "call_expression" {
            return None;
        }
        let is_dart = file.ends_with(".dart");
        let mut function = field(call, "function")?;
        if function.kind() == "instantiation_expression" {
            function = field(function, "function")?;
        }
        let change = |way, method: &str, part, groups| {
            Some(Told {
                way,
                method: method.to_owned(),
                is_read: false,
                groups: if changes(method) {
                    BTreeSet::new()
                } else {
                    groups
                },
                part,
            })
        };
        if function.kind() == "identifier" {
            let method = said(function, text);
            let is_later = *self.writers.get(method)?;
            let is_taken = self.taken.get(file).is_some_and(|all| all.contains(method));
            let is_told = if is_dart { is_later } else { is_taken };
            return change(Way::Changes, method, call, BTreeSet::new()).filter(|_| is_told);
        }
        if !function.kind().ends_with("member_expression") || is_decorator(call) {
            return None;
        }
        let object = field(function, "object")?;
        let method = said(field(function, "property")?, text);
        let (is_optional, chain) = (has_optional(function), chain_of(call));
        let Some(types) = self.types_of(file, object, text) else {
            let is_change = self.changing.contains(method) && is_awaited(chain, is_dart);
            let with_it = self
                .types
                .iter()
                .filter(|(_, all)| all.contains_key(method));
            let groups = with_it.filter_map(|(one, _)| self.groups.get(one).copied());
            return change(Way::Changes, method, chain, groups.collect()).filter(|_| is_change);
        };
        let answers = types
            .iter()
            .find_map(|one| self.types.get(one)?.get(method));
        let with_it = types.iter().filter(|one| {
            self.types
                .get(*one)
                .is_some_and(|all| all.contains_key(method))
        });
        let groups: BTreeSet<usize> = with_it
            .filter_map(|one| self.groups.get(one).copied())
            .collect();
        let is_read = reads(method) && answers != Some(&false);
        match answers {
            _ if is_read && (is_optional || answers.is_none()) => None,
            Some(_) if !is_optional => Some(Told {
                way: Way::Asks,
                method: method.to_owned(),
                groups: if is_read || !changes(method) {
                    groups
                } else {
                    BTreeSet::new()
                },
                is_read,
                part: call,
            }),
            None if is_dart && has_optional(object) => None,
            None if is_dart => change(Way::Begins, method, object, groups),
            _ => change(Way::Changes, method, chain, groups),
        }
    }

    fn types_of(&self, file: &str, object: Node<'_>, text: &str) -> Option<&BTreeSet<String>> {
        let name = said(last_name(object)?, text);
        let others = self.others.get(file);
        if others.is_some_and(|others| others.contains(name)) {
            return None;
        }
        self.names.get(name)
    }

    fn name(&mut self, files: &Files) {
        let all: Vec<(&String, &Read)> = files.iter().collect();
        let types = &self.types;
        let read = |(file, Read { text, tree }): &(&String, &Read)| {
            // Each name with its type, and the names that have another type.
            let (mut doors, mut others) = (BTreeSet::new(), BTreeSet::new());
            let mut taken = BTreeSet::new();
            for node in below(tree.as_ref()?.root_node()) {
                if let Some(name) = holds_plain_value(node, text) {
                    others.insert(said(name, text).to_owned());
                }
                if node.kind() == "import_specifier" {
                    let name = field(node, "alias").or_else(|| field(node, "name"));
                    taken.extend(name.map(|one| said(one, text).to_owned()));
                }
                if node.kind() != "type_identifier" {
                    continue;
                }
                let kind = said(node, text);
                let is_door = types.contains_key(kind);
                for name in names_of(node) {
                    let name = said(name, text).to_owned();
                    if is_door {
                        doors.insert((name, kind.to_owned()));
                    } else {
                        others.insert(name);
                    }
                }
            }
            Some(((*file).clone(), doors, others, taken))
        };
        for (file, doors, mut others, taken) in at_once(&all, read) {
            for (name, kind) in doors {
                others.remove(&name);
                self.names.entry(name).or_default().insert(kind);
            }
            self.taken.insert(file.clone(), taken);
            self.others.insert(file, others);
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
    words
        .first()
        .is_some_and(|word| CHANGES.contains(&word.as_str()))
}

fn reads(method: &str) -> bool {
    let words = words(method);
    let is =
        |list: &[&str], word: Option<&String>| word.is_some_and(|one| list.contains(&one.as_str()));
    // `has` and `exists` ask, and so does the name of many things: `ordersOf`.
    let is_many = |word: &String| word.ends_with('s') && !word.ends_with("ss");
    let is_read = words.first().is_some_and(is_many) || is(&READS, words.first());
    let mut pairs = words.windows(2);
    is_read && !pairs.any(|two| is(&JOINS, two.first()) && is(&CHANGES, two.last()))
}

/// The name of a function with no class around it, and whether it answers later.
fn function<'t>(node: Node<'_>, text: &'t str) -> Option<(&'t str, bool)> {
    let is_function = match node.kind() {
        "function_declaration" | "function_signature" => true,
        "variable_declarator" => {
            field(node, "value").is_some_and(|value| value.kind() == "arrow_function")
        }
        _ => false,
    };
    let name = field(node, "name").or_else(|| {
        let signature = field(node, "signature")?;
        field(signature, "name")
    });
    let name = name.filter(|_| is_function)?;
    let head = text.get(node.start_byte()..)?;
    let head = head.split('{').next().unwrap_or(head);
    let is_later = ["Future<", "Promise<", "async"]
        .iter()
        .any(|word| head.contains(word));
    Some((said(name, text), is_later))
}

/// The name in `const store = new Map()`, which is no door though another file calls its door so.
fn holds_plain_value<'t>(node: Node<'t>, text: &str) -> Option<Node<'t>> {
    const PLAIN: [&str; 10] = [
        "Map",
        "Set",
        "WeakMap",
        "WeakSet",
        "Array",
        "Headers",
        "FormData",
        "URLSearchParams",
        "List",
        "Object",
    ];
    let value = field(node, "value").filter(|_| {
        matches!(
            node.kind(),
            "variable_declarator"
                | "initialized_identifier"
                | "initialized_variable_declaration"
                | "public_field_definition"
        )
    })?;
    let is_plain = match value.kind() {
        "new_expression" => {
            field(value, "constructor").is_some_and(|name| PLAIN.contains(&said(name, text)))
        }
        "call_expression" => {
            let name = said(field(value, "function")?, text);
            PLAIN.contains(&name.split(['.', '<']).next().unwrap_or_default())
        }
        kind => {
            kind == "array" || kind == "string" || kind == "number" || kind.ends_with("_literal")
        }
    };
    field(node, "name").filter(|_| is_plain)
}

fn is_decorator(call: Node<'_>) -> bool {
    call.parent()
        .is_some_and(|outer| outer.kind() == "decorator")
}

/// `box?.store.get` asks nothing when there is no box.
fn has_optional(node: Node<'_>) -> bool {
    let mut node = Some(node);
    while let Some(one) = node {
        if field(one, "optional_chain").is_some() || one.kind().starts_with("null_aware") {
            return true;
        }
        node = ["object", "function", "value"]
            .iter()
            .find_map(|name| field(one, name));
        if node.is_none() && one.kind() == "non_null_expression" {
            node = one.named_child(0);
        }
    }
    false
}

/// The whole chain of a call with `?.` before it: to end it early leaves out the rest too.
fn chain_of(call: Node<'_>) -> Node<'_> {
    let mut node = call;
    while has_optional(call)
        && let Some(outer) = node.parent()
        && ["object", "function", "value"]
            .iter()
            .any(|name| field(outer, name) == Some(node))
        && (outer.kind().ends_with("member_expression")
            || outer.kind().ends_with("call_expression")
            || outer.kind().ends_with("index_expression")
            || outer.kind() == "subscript_expression")
    {
        node = outer;
    }
    node
}

/// Something waits for the answer. With other calls of this name nothing says that they reach a database.
fn is_awaited(call: Node<'_>, is_dart: bool) -> bool {
    let holder = call.parent().map(|one| one.kind()).unwrap_or_default();
    holder == "await_expression"
        || !is_dart && matches!(holder, "return_statement" | "arrow_function")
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

fn groups(
    declared: &BTreeMap<String, Declared>,
    types: &BTreeSet<String>,
) -> BTreeMap<String, usize> {
    let mut groups: BTreeMap<String, usize> = types
        .iter()
        .enumerate()
        .map(|(at, name)| (name.clone(), at))
        .collect();
    for name in types {
        for parent in declared.get(name).into_iter().flat_map(|one| &one.parents) {
            if let (Some(own), Some(above)) =
                (groups.get(name).copied(), groups.get(parent).copied())
            {
                for group in groups.values_mut().filter(|group| **group == own) {
                    *group = above;
                }
            }
        }
    }
    groups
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
