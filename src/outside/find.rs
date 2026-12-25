//! The calls of one script that reach an outside service, by facts in its syntax tree.

use super::address::{Address, Values};
use super::scope::Scopes;
use super::tree::{
    Chain, LINKS, Nodes, Walked, arguments, bare, chain, field, is_awaited, is_inner, long_chains,
    package, required, text, words,
};
use crate::git;
use crate::graph::{is_script, literal, relative};
use crate::test_calls;
use crate::tools::sha256_hex;
use serde::Deserialize;
use std::cell::{Cell, RefCell};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::Path;
use tree_sitter::Node;

/// A script that is longer is not read.
pub(super) const MOST_BYTES: usize = 1_000_000;
/// The nodes that the words of all calls of one file may hold.
const WORDS: usize = 2_000_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Table {
    /// Packages that send a request to the address that they are given.
    addresses: BTreeSet<String>,
    sends: BTreeSet<String>,
    /// Packages whose job is an outside service. `name/*` is each package of a scope.
    services: BTreeSet<String>,
    /// Of these packages, only the named calls send something.
    only: BTreeMap<String, BTreeSet<String>>,
    /// Calls on an import that make a client or a value.
    builds: BTreeSet<String>,
    /// Calls that name a thing and send nothing, while nothing waits for them.
    refers: BTreeSet<String>,
    local: BTreeSet<String>,
    /// Exports whose members make a value and send nothing.
    helpers: BTreeSet<String>,
}

impl Table {
    pub fn embedded() -> Result<Table, String> {
        serde_json::from_str(include_str!("packages.json"))
            .map_err(|error| format!("the table of packages is not in form: {error}"))
    }

    /// The name of the package of an import, and its entry of `services`.
    fn service(&self, spec: &str) -> Option<(String, &str)> {
        let name = package(spec)?;
        let scope = name
            .split_once('/')
            .filter(|(scope, _)| scope.starts_with('@'))
            .map(|(scope, _)| format!("{scope}/*"));
        let entry = self
            .services
            .get(&name)
            .or_else(|| self.services.get(&scope?))?;
        Some((name, entry))
    }

    fn sends_nothing(&self, name: &str) -> bool {
        self.builds.contains(name) || self.refers.contains(name) || self.local.contains(name)
    }
}

pub(super) struct Call {
    pub line: u32,
    pub end: u32,
    /// The package or the address. `None`: the address cannot be read.
    pub target: Option<String>,
    pub callee: String,
    /// The words of the call and of the constants that it reads, so a moved call is known.
    pub words: String,
}

/// The first and the last line of a node.
type Lines = (u32, u32);

fn lines_of(node: Node<'_>) -> Lines {
    let line = |row: usize| u32::try_from(row + 1).unwrap_or(u32::MAX);
    (
        line(node.start_position().row),
        line(node.end_position().row),
    )
}

pub(super) struct Read {
    pub calls: Vec<Call>,
    /// Where a call or a value is built too deep to read.
    pub deep: BTreeSet<Lines>,
}

#[derive(Clone, PartialEq)]
enum Bound {
    /// A namespace, a default import or a whole `require` of a package of services.
    Whole(String),
    /// The package, and the name of the export.
    Named(String, String),
    /// A value that a package of services made.
    Client(String),
    /// A function or an object of a package that takes an address.
    Sender(String, String),
    /// A sender with a base address of its own.
    Instance(Option<Address>),
    /// A value that is built too deep to tell whether it is a client.
    Deep,
}

type Names = BTreeMap<String, Bound>;

/// Whether the options of a new client can give it a base address.
fn can_hold_base<'a>(options: Node<'a>, values: &Values<'a>) -> bool {
    let mut cursor = options.walk();
    let is_spread = options
        .named_children(&mut cursor)
        .any(|child| child.kind() == "spread_element");
    let key = |name| values.key(options, name).is_some();
    options.kind() != "object" || is_spread || ["baseURL", "prefixUrl", "url"].into_iter().any(key)
}

/// The base addresses that are set on a client after it is made, by its name.
type Defaults = BTreeMap<String, Address>;

/// The digest and the names of each `const`, read one time, so that many calls cost no more.
type Constants<'a> = HashMap<usize, Option<(String, Vec<Node<'a>>)>>;

/// The words of a call, and the digest of each constant that it reads, also through another one.
fn identity<'a>(
    source: &str,
    values: &Values<'a>,
    node: Node<'a>,
    left: &Cell<usize>,
    constants: &mut Constants<'a>,
) -> Option<String> {
    let found = words(source, node, left)?;
    let mut text = found.text;
    let mut waiting = VecDeque::from(found.names);
    let mut seen = HashSet::new();
    let mut read = 0;
    while let Some(name) = waiting.pop_front().filter(|_| read < LINKS) {
        read += 1;
        let word = super::tree::text(source, name);
        let Some(value) = values.names.constant(word, name) else {
            continue;
        };
        if !seen.insert(value.id()) {
            continue;
        }
        let constant = constants.entry(value.id()).or_insert_with(|| {
            let found = words(source, value, left).filter(|found| !found.is_computed)?;
            Some((sha256_hex(found.text.as_bytes()), found.names))
        });
        if let Some((digest, names)) = constant {
            text.push('\u{2}');
            text.push_str(digest);
            waiting.extend(names.iter().take(LINKS));
        }
    }
    Some(text)
}

pub(super) struct Reader<'a> {
    root: &'a Path,
    table: &'a Table,
    files: &'a BTreeSet<String>,
    clients_of: RefCell<BTreeMap<String, Names>>,
}

impl<'a> Reader<'a> {
    pub fn new(root: &'a Path, table: &'a Table, files: &'a BTreeSet<String>) -> Self {
        Self {
            root,
            table,
            files,
            clients_of: RefCell::default(),
        }
    }

    fn imported(&self, spec: &str, name: Option<&str>) -> Option<Bound> {
        let address = package(spec).filter(|found| self.table.addresses.contains(found));
        if let Some(address) = address {
            let name = name.unwrap_or(&address).to_owned();
            return Some(Bound::Sender(address, name));
        }
        let (package, _) = self.table.service(spec)?;
        Some(match name {
            Some(name) if name != "default" => Bound::Named(package, name.to_owned()),
            _ => Bound::Whole(package),
        })
    }

    /// The clients that a file of the project exports. A default export is `default`.
    fn exported(&self, from: &str, spec: &str) -> Names {
        let mut found = Names::new();
        let candidates = relative(self.files, from, spec).unwrap_or_default();
        for file in candidates.iter().filter(|file| is_script(file)) {
            let known = self.clients_of.borrow().get(file).cloned();
            let clients = known.unwrap_or_else(|| {
                let clients = self.clients_of_file(file);
                self.clients_of
                    .borrow_mut()
                    .insert(file.clone(), clients.clone());
                clients
            });
            found.extend(clients);
        }
        found
    }

    fn clients_of_file(&self, file: &str) -> Names {
        let mut found = Names::new();
        let bytes = git::read_project_file(self.root, file);
        let Some(source) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) else {
            return found;
        };
        if source.len() > MOST_BYTES {
            return found;
        }
        let Ok(tree) = test_calls::parsed(file, &source) else {
            return found;
        };
        let nodes = Nodes::of(&tree);
        let values = Values::new(&source, Scopes::of(&source, &nodes));
        let mut names = self.imports(None, &source, &nodes.all);
        self.clients(&source, &nodes, &values, &mut names, &mut BTreeSet::new());
        for (name, base) in defaults(&source, &nodes.all, &values, &names) {
            names.insert(name, Bound::Instance(Some(base)));
        }
        let mut export = |local: &str, as_name: &str| {
            let kept = names.get(local);
            if let Some(bound @ (Bound::Client(_) | Bound::Instance(_) | Bound::Deep)) = kept {
                found.insert(as_name.to_owned(), bound.clone());
            }
        };
        for &node in &nodes.all {
            match node.kind() {
                "export_specifier" => {
                    let local = field(&source, node, "name").unwrap_or_default();
                    export(local, field(&source, node, "alias").unwrap_or(local));
                }
                "variable_declarator"
                    if nodes
                        .parent(node)
                        .and_then(|list| nodes.parent(list))
                        .is_some_and(|one| one.kind() == "export_statement") =>
                {
                    let name = field(&source, node, "name").unwrap_or_default();
                    export(name, name);
                }
                "export_statement" => {
                    if let Some(value) = field(&source, node, "value") {
                        export(value, "default");
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// The names that the imports and `require` calls of a file bind. `from` follows its own files.
    fn imports(&self, from: Option<&str>, source: &str, nodes: &[Node<'_>]) -> Names {
        let mut names = Names::new();
        for &node in nodes {
            match node.kind() {
                "import_statement" => self.import(from, source, node, &mut names),
                "variable_declarator" => self.require(source, node, &mut names),
                _ => {}
            }
        }
        names
    }

    fn import(&self, from: Option<&str>, source: &str, node: Node<'_>, names: &mut Names) {
        let Some(spec) = field(source, node, "source").and_then(literal) else {
            return;
        };
        let own = match from {
            Some(from) if spec.starts_with('.') => self.exported(from, spec),
            _ => Names::new(),
        };
        let mut cursor = node.walk();
        let clauses = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "import_clause");
        for clause in clauses {
            let mut cursor = clause.walk();
            for part in clause.named_children(&mut cursor) {
                let mut bind = |local: &str, name: Option<&str>| {
                    let bound = match own.get(name.unwrap_or("*")) {
                        Some(bound) => Some(bound.clone()),
                        None => self.imported(spec, name.filter(|name| *name != "default")),
                    };
                    if let Some(bound) = bound {
                        names.insert(local.to_owned(), bound);
                    }
                };
                match part.kind() {
                    "identifier" => bind(text(source, part), Some("default")),
                    "namespace_import" => {
                        if let Some(name) = part.named_child(0) {
                            bind(text(source, name), None);
                        }
                    }
                    "named_imports" => {
                        let mut cursor = part.walk();
                        for one in part.named_children(&mut cursor) {
                            let name = field(source, one, "name");
                            let local = field(source, one, "alias").or(name);
                            if let (Some(name), Some(local)) = (name, local) {
                                bind(local, Some(name));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn require(&self, source: &str, node: Node<'_>, names: &mut Names) {
        let (Some(name), Some(value)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("value"),
        ) else {
            return;
        };
        let (mut value, _) = bare(value);
        let mut member = None;
        if value.kind() == "member_expression"
            && let Some(object) = value.child_by_field_name("object")
        {
            member = field(source, value, "property");
            value = bare(object).0;
        }
        let Some(spec) = required(source, value) else {
            return;
        };
        let member = member.filter(|member| *member != "default");
        let mut bind = |local: &str, exported: Option<&str>| {
            if let Some(bound) = self.imported(spec, exported) {
                names.insert(local.to_owned(), bound);
            }
        };
        match name.kind() {
            "identifier" => bind(text(source, name), member),
            "object_pattern" if member.is_none() => {
                let mut cursor = name.walk();
                for one in name.named_children(&mut cursor) {
                    match one.kind() {
                        "shorthand_property_identifier_pattern" => {
                            bind(text(source, one), Some(text(source, one)));
                        }
                        "pair_pattern" => {
                            let key = field(source, one, "key");
                            if let Some(local) = field(source, one, "value") {
                                bind(local, key);
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    /// What a call or a `new` makes, when it is a client. `wanted` gets the name that decides it.
    fn made_by(
        &self,
        source: &str,
        value: Node<'_>,
        is_waited: bool,
        names: &Names,
        wanted: &mut Vec<String>,
    ) -> Result<Option<Bound>, ()> {
        let part = if value.kind() == "new_expression" {
            "constructor"
        } else {
            "function"
        };
        let Some(part) = value.child_by_field_name(part) else {
            return Ok(None);
        };
        let called = match chain(source, part) {
            Walked::Chain(called) => called,
            Walked::Other => return Ok(None),
            Walked::TooDeep => return Err(()),
        };
        wanted.push(called.root.clone());
        if value.kind() == "new_expression" {
            return Ok(match names.get(&called.root) {
                Some(Bound::Whole(package) | Bound::Named(package, _) | Bound::Client(package)) => {
                    Some(Bound::Client(package.clone()))
                }
                Some(Bound::Sender(..) | Bound::Instance(_) | Bound::Deep) | None => None,
            });
        }
        let bound = match &called.required {
            Some(module) => self.imported(module, None),
            None => names.get(&called.root).cloned(),
        };
        let Some(bound) = bound else {
            return Ok(None);
        };
        let last = called.members.last().map(String::as_str);
        let builds =
            |name: &str| self.table.builds.contains(name) || self.table.refers.contains(name);
        Ok(match bound {
            // A setting of a new client gives the client back.
            Bound::Whole(package) | Bound::Named(package, _)
                if called.is_made && last.is_some_and(|last| self.table.local.contains(last)) =>
            {
                Some(Bound::Client(package))
            }
            Bound::Whole(package) => last.is_none_or(builds).then_some(Bound::Client(package)),
            Bound::Named(package, name) => {
                builds(last.unwrap_or(&name)).then_some(Bound::Client(package))
            }
            Bound::Client(package) => last
                .is_some_and(|last| !is_waited && self.table.refers.contains(last))
                .then_some(Bound::Client(package)),
            Bound::Sender(..) => {
                matches!(last, Some("create" | "extend")).then_some(Bound::Instance(None))
            }
            Bound::Instance(_) | Bound::Deep => None,
        })
    }

    /// The first client that a value can be, and the call that makes it. `Err`: the value is too deep.
    fn made<'t>(
        &self,
        source: &str,
        value: Node<'t>,
        names: &Names,
        wanted: &mut Vec<String>,
    ) -> Result<Option<(Bound, Node<'t>)>, ()> {
        let mut waiting = vec![value];
        let mut steps = 0;
        while let Some(value) = waiting.pop() {
            steps += 1;
            if steps > LINKS {
                return Err(());
            }
            let (value, is_waited) = bare(value);
            let sides = match value.kind() {
                "ternary_expression" => ["alternative", "consequence"],
                "binary_expression"
                    if matches!(field(source, value, "operator"), Some("||" | "??" | "&&")) =>
                {
                    ["right", "left"]
                }
                "new_expression" | "call_expression" => {
                    if let Some(bound) = self.made_by(source, value, is_waited, names, wanted)? {
                        return Ok(Some((bound, value)));
                    }
                    continue;
                }
                _ => continue,
            };
            waiting.extend(
                sides
                    .iter()
                    .filter_map(|side| value.child_by_field_name(side)),
            );
        }
        Ok(None)
    }

    /// A node is read again only when a name that it waits for is found, so no order of the file is slow.
    fn clients<'t>(
        &self,
        source: &'t str,
        nodes: &Nodes<'t>,
        values: &Values<'t>,
        names: &mut Names,
        deep: &mut BTreeSet<Lines>,
    ) {
        let mut queue: VecDeque<Node<'t>> = nodes.all.iter().copied().collect();
        let mut waiting: HashMap<String, Vec<Node<'t>>> = HashMap::new();
        // A node waits one time for each name, else the queue can grow without end.
        let mut has_waited = HashSet::new();
        while let Some(node) = queue.pop_front() {
            let mut wanted = Vec::new();
            let found = self.named_by(source, node, names, values, (&mut wanted, deep));
            if found.is_empty() {
                if has_waited.insert(node.id()) {
                    for name in wanted {
                        if !names.contains_key(&name) {
                            waiting.entry(name).or_default().push(node);
                        }
                    }
                }
                continue;
            }
            for (name, bound) in found {
                if let Entry::Vacant(place) = names.entry(name) {
                    queue.extend(waiting.remove(place.key()).unwrap_or_default());
                    place.insert(bound);
                }
            }
        }
    }

    fn named_by<'t>(
        &self,
        source: &'t str,
        node: Node<'t>,
        names: &Names,
        values: &Values<'t>,
        (wanted, deep): (&mut Vec<String>, &mut BTreeSet<Lines>),
    ) -> Vec<(String, Bound)> {
        let (name, value) = match node.kind() {
            "variable_declarator" => (field(source, node, "name"), "value"),
            "public_field_definition" => (field(source, node, "name"), "value"),
            "assignment_expression" => (field(source, node, "left"), "right"),
            "required_parameter" | "optional_parameter" => {
                (field(source, node, "pattern"), "value")
            }
            _ => return Vec::new(),
        };
        let Some(name) = name else {
            return Vec::new();
        };
        let made = node.child_by_field_name(value).and_then(|value| {
            let made = self.made(source, value, names, wanted);
            let Ok(made) = made else {
                deep.insert(lines_of(value));
                return Some(Bound::Deep);
            };
            let (bound, call) = made?;
            Some(match bound {
                Bound::Instance(_) => {
                    let options = arguments(call).first().copied();
                    let options = options.filter(|one| can_hold_base(*one, values));
                    Bound::Instance(options.map(|one| values.read(one)))
                }
                other => other,
            })
        });
        let bound = made.or_else(|| {
            let typed = node.child_by_field_name("type")?.named_child(0)?;
            let typed = typed.child_by_field_name("name").unwrap_or(typed);
            let kind = text(source, typed);
            wanted.push(kind.to_owned());
            match names.get(kind)? {
                Bound::Whole(package) => Some(Bound::Client(package.clone())),
                Bound::Named(package, _) if kind.ends_with("Client") => {
                    Some(Bound::Client(package.clone()))
                }
                _ => None,
            }
        });
        let Some(bound) = bound else {
            return Vec::new();
        };
        let is_field = node.kind() == "public_field_definition"
            || node
                .children(&mut node.walk())
                .any(|child| child.kind() == "accessibility_modifier");
        let mut found = vec![(name.to_owned(), bound.clone())];
        if is_field {
            found.push((format!("this.{name}"), bound));
        }
        found
    }

    /// The calls of a script, in the order of the file. `None`: it cannot be parsed.
    pub fn calls(&self, file: &str, source: &str) -> Option<Read> {
        let tree = test_calls::parsed(file, source).ok()?;
        let nodes = Nodes::of(&tree);
        let values = Values::new(source, Scopes::of(source, &nodes));
        let mut deep = BTreeSet::new();
        let mut names = self.imports(Some(file), source, &nodes.all);
        self.clients(source, &nodes, &values, &mut names, &mut deep);
        let at = File {
            source,
            nodes: &nodes,
            values: &values,
            defaults: defaults(source, &nodes.all, &values, &names),
            names,
            wrappers: RefCell::default(),
        };
        let left = Cell::new(WORDS);
        let long = long_chains(&nodes);
        let mut constants = Constants::new();
        let mut calls = Vec::new();
        for &node in &nodes.all {
            if node.kind() != "call_expression" {
                continue;
            }
            let Some(function) = node.child_by_field_name("function") else {
                continue;
            };
            let walked = if long.contains(&function.id()) {
                Walked::TooDeep
            } else {
                chain(source, function)
            };
            let called = match walked {
                Walked::Chain(called) => called,
                Walked::Other => continue,
                Walked::TooDeep => {
                    deep.insert(lines_of(node));
                    continue;
                }
            };
            let target = match self.sent(&at, node, &called) {
                Some(Sent::Address(Address::Outside(name))) => Some(name),
                Some(Sent::Address(Address::Unread)) => None,
                Some(Sent::Package(package)) if !is_inner(source, &nodes, node) => Some(package),
                Some(Sent::Deep) => {
                    deep.insert(lines_of(node));
                    continue;
                }
                _ => continue,
            };
            let Some(words) = identity(source, &values, node, &left, &mut constants) else {
                deep.insert(lines_of(node));
                continue;
            };
            let (line, end) = lines_of(node);
            calls.push(Call {
                line,
                end,
                target,
                callee: called.shown,
                words,
            });
        }
        calls.sort_by_key(|call| call.line);
        Some(Read { calls, deep })
    }

    /// Whether a value of this file loads a package that sends to the address that it is given.
    fn loads_sender(&self, at: &File<'_, '_>, value: Node<'_>) -> bool {
        if let Some(&found) = at.wrappers.borrow().get(&value.id()) {
            return found;
        }
        let mut waiting = vec![value];
        let mut found = false;
        while let Some(node) = waiting.pop().filter(|_| !found && !at.values.is_spent()) {
            at.values.spend(1);
            let loaded = (node.kind() == "call_expression")
                .then(|| required(at.source, node).and_then(package))
                .flatten();
            found = loaded.is_some_and(|name| self.table.addresses.contains(&name));
            let mut cursor = node.walk();
            waiting.extend(node.named_children(&mut cursor));
        }
        at.wrappers.borrow_mut().insert(value.id(), found);
        found
    }

    /// Where the call of an address leads. `options` tells that a later object can hold its base.
    fn address<'t>(
        at: &File<'_, 't>,
        node: Node<'t>,
        base: Option<&Address>,
        options: Option<usize>,
    ) -> Address {
        let given = arguments(node);
        let first = given.first();
        let found = first.map_or(Address::Path, |first| at.values.read(*first));
        let own = options.and_then(|from| {
            given
                .iter()
                .skip(from)
                .filter(|one| one.kind() == "object")
                .find_map(|one| {
                    let key = |name| at.values.key(*one, name);
                    key("baseURL").or_else(|| key("prefixUrl"))
                })
        });
        let base = own.map(|own| at.values.read(own)).or_else(|| base.cloned());
        match (found, base) {
            _ if at.values.is_spent() => Address::Unread,
            // A path that the text does not show still goes to the base of its client.
            (Address::Path | Address::Unread, Some(base)) => base,
            (found, _) => found,
        }
    }

    /// A call of `fetch` or `$fetch` that no import of a package binds.
    fn global<'t>(&self, at: &File<'_, 't>, node: Node<'t>, called: &Chain) -> Option<Sent> {
        let members: Vec<&str> = called.members.iter().map(String::as_str).collect();
        let (name, options) = match (called.root.as_str(), members.as_slice()) {
            ("fetch", []) => ("fetch", None),
            ("$fetch", []) => ("$fetch", Some(1)),
            ("window" | "globalThis" | "self" | "global", ["fetch"]) => ("", None),
            _ => return None,
        };
        let is_own = at.values.names.given(name, node).is_some_and(|given| {
            let mut values = given.iter().flatten();
            !values.any(|value| self.loads_sender(at, *value))
        });
        let found = Self::address(at, node, None, options);
        // A `fetch` that the file gives its own meaning counts only with an outside address.
        (!is_own || matches!(found, Address::Outside(_))).then_some(Sent::Address(found))
    }

    fn sent<'t>(&self, at: &File<'_, 't>, node: Node<'t>, called: &Chain) -> Option<Sent> {
        let members: Vec<&str> = called.members.iter().map(String::as_str).collect();
        let is_send = |name: &str| self.table.sends.contains(name);
        let bound = match &called.required {
            Some(module) => self.imported(module, None),
            None => at.names.get(&called.root).cloned(),
        };
        let bound = match bound {
            Some(Bound::Named(_, name)) if self.table.helpers.contains(&name) => return None,
            Some(Bound::Whole(package) | Bound::Named(package, _)) if called.is_made => {
                Some(Bound::Client(package))
            }
            bound => bound,
        };
        let options = match members.last() {
            Some(&("post" | "put" | "patch")) => 2,
            _ => 1,
        };
        let send = |base: Option<&Address>| {
            let base = at.defaults.get(&called.root).or(base);
            Some(Sent::Address(Self::address(at, node, base, Some(options))))
        };
        let package = match bound {
            None => return self.global(at, node, called),
            Some(Bound::Deep) => return Some(Sent::Deep),
            Some(Bound::Sender(package, name)) => {
                let is_sent = match members.as_slice() {
                    [] => name == package || is_send(&name),
                    [member] => is_send(member),
                    _ => false,
                };
                return is_sent.then(|| send(None))?;
            }
            Some(Bound::Instance(base)) => {
                let is_sent = match members.as_slice() {
                    [] => true,
                    [member] => is_send(member),
                    _ => false,
                };
                return is_sent.then(|| send(base.as_ref()))?;
            }
            Some(Bound::Whole(package)) => {
                let last = members.last()?;
                (!self.table.sends_nothing(last)).then_some((package, (*last).to_owned()))?
            }
            Some(Bound::Named(package, name)) => {
                let last = members.last().copied().unwrap_or(&name);
                (!self.table.sends_nothing(last)).then_some((package, last.to_owned()))?
            }
            Some(Bound::Client(package)) => {
                let last = members.last().copied().unwrap_or(&called.root);
                let is_named_only = !is_awaited(at.nodes, node) && self.table.refers.contains(last);
                (!is_named_only && !self.table.local.contains(last))
                    .then_some((package, last.to_owned()))?
            }
        };
        let (package, last) = package;
        if matches!(last.as_str(), "then" | "catch" | "finally") {
            return None;
        }
        let (_, entry) = self.table.service(&package)?;
        let only = self.table.only.get(entry);
        only.is_none_or(|only| only.contains(&last))
            .then_some(Sent::Package(package))
    }
}

/// What the reading of one file knows.
struct File<'f, 't> {
    source: &'f str,
    nodes: &'f Nodes<'t>,
    values: &'f Values<'t>,
    names: Names,
    defaults: Defaults,
    /// Which values load a sender, read one time each.
    wrappers: RefCell<HashMap<usize, bool>>,
}

/// The assignments of `<client>.defaults.baseURL`.
fn defaults<'t>(source: &str, nodes: &[Node<'t>], values: &Values<'t>, names: &Names) -> Defaults {
    let mut found = Defaults::new();
    for node in nodes {
        if node.kind() != "assignment_expression" {
            continue;
        }
        let part = |of: Node<'t>, name: &str| of.child_by_field_name(name);
        let (Some(left), Some(value)) = (part(*node, "left"), part(*node, "right")) else {
            continue;
        };
        if !matches!(
            field(source, left, "property"),
            Some("baseURL" | "prefixUrl")
        ) {
            continue;
        }
        let Some(holder) = part(left, "object") else {
            continue;
        };
        if field(source, holder, "property") != Some("defaults") {
            continue;
        }
        let Some(client) = field(source, holder, "object") else {
            continue;
        };
        if matches!(
            names.get(client),
            Some(Bound::Sender(..) | Bound::Instance(_))
        ) {
            found.insert(client.to_owned(), values.read(value));
        }
    }
    found
}

enum Sent {
    Address(Address),
    Package(String),
    /// A call on a value that was too deep to read.
    Deep,
}

#[cfg(test)]
mod tests {
    use super::Table;

    #[test]
    fn the_table_is_in_form_and_each_limit_is_of_a_listed_package() -> Result<(), String> {
        let table = Table::embedded()?;
        for name in table.only.keys() {
            assert!(table.services.contains(name), "{name}");
        }
        assert!(table.services.is_disjoint(&table.addresses));
        Ok(())
    }
}
