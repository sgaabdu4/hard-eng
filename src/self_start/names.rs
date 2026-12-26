//! What each name of the code holds, read from where it is used: the inner function first, then the file, then the other files.

use super::code::{Node, bare, literal, parts};
use crate::covered::walked;
use crate::graph::folder_of;
use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::ops::Range;

const FUNCTIONS: [&str; 12] = [
    "arrow_function",
    "function",
    "function_declaration",
    "function_definition",
    "function_expression",
    "generator_function",
    "generator_function_declaration",
    "lambda",
    "local_function_declaration",
    "method_declaration",
    "method_definition",
    "program",
];

struct Binding<'a> {
    /// The function that the name stands in. `None`: the whole file.
    scope: Option<Range<usize>>,
    /// The text of a fixed name.
    value: Option<String>,
    /// What the name is made from, or the function of that name.
    from: Option<Node<'a>>,
    /// The other file that gives it.
    import: Option<Import>,
}

/// Where a name comes from that another file gives.
struct Import {
    /// The path of that file after a `/`, or the end of its path when only that is known. Both without its ending.
    file: String,
    /// Its name there. `None`: the name stands for the whole file.
    name: Option<String>,
    /// The name stands for the one object that the file gives, whose keys can have other names there.
    is_object: bool,
}

/// The names of one file.
pub(super) struct Names<'a> {
    path: &'a str,
    /// The files whose names this one hands on as its own.
    handed: Vec<String>,
    /// The keys of its objects that do not stand for the name of the same letters.
    keys: BTreeSet<String>,
    /// Its text holds the address of a row.
    pub(super) holds_address: bool,
    bound: BTreeMap<String, Vec<Binding<'a>>>,
    at: Option<Node<'a>>,
}

fn scope_of(node: &Node<'_>) -> Option<Range<usize>> {
    iter::once(node.clone())
        .chain(node.ancestors())
        .find(|above| FUNCTIONS.contains(&above.kind().as_ref()))
        .filter(|above| above.kind() != "program")
        .map(|above| above.range())
}

/// In place of a file: what the machine gives, such as the variables of the environment.
const SETTINGS: &str = ":settings";
const ENDINGS: [&str; 9] = [
    ".js", ".mjs", ".cjs", ".ts", ".mts", ".cts", ".jsx", ".tsx", ".py",
];

fn without_ending(path: &str) -> &str {
    let mut names = ENDINGS.iter().filter_map(|end| path.strip_suffix(end));
    names.next().unwrap_or(path)
}

impl<'a> Names<'a> {
    pub(super) fn new(path: &'a str) -> Names<'a> {
        Names {
            path,
            handed: Vec::new(),
            keys: BTreeSet::new(),
            holds_address: false,
            bound: BTreeMap::new(),
            at: None,
        }
    }

    /// Whether an import of `file` can mean this file.
    fn is_file(&self, file: &str) -> bool {
        let own = without_ending(self.path);
        let is_same = |path: &str| match file.strip_prefix('/') {
            Some(file) => path == file,
            None => {
                let before = path.strip_suffix(file).filter(|_| !file.is_empty());
                before.is_some_and(|before| before.is_empty() || before.ends_with('/'))
            }
        };
        let folder = own
            .strip_suffix("/index")
            .or_else(|| own.strip_suffix("/__init__"));
        is_same(own) || folder.is_some_and(is_same)
    }

    /// The file that the text of an import in this file means. Empty for a package, whose code is not read.
    fn target(&self, text: &str) -> String {
        if matches!(text, "process" | "node:process") {
            return SETTINGS.to_owned();
        }
        if text.starts_with('.') {
            let path = walked(folder_of(self.path), text).unwrap_or_default();
            return format!("/{}", without_ending(&path));
        }
        // The top folder of the code, as the settings of TypeScript name it.
        let below = ["@/", "~/"].iter().find_map(|top| text.strip_prefix(top));
        let path = below.or_else(|| text.starts_with("src/").then_some(text));
        without_ending(path.unwrap_or_default()).to_owned()
    }

    /// The file of a Python module such as `ids`, `shared.ids` or `..ids`.
    fn module(&self, text: &str) -> String {
        let name = text.trim_start_matches('.');
        let path = name.replace('.', "/");
        match text.len() - name.len() {
            0 if text == "os" => SETTINGS.to_owned(),
            0 => path,
            dots => self.target(&format!("./{}{path}", "../".repeat(dots - 1))),
        }
    }

    fn import(&mut self, name: &Node<'a>, file: &str, there: Option<&Node<'a>>) {
        let import = Import {
            file: file.to_owned(),
            name: there.map(|it| it.text().into_owned()),
            is_object: self.at.as_ref().is_some_and(|at| {
                let is_all = |it: Node<'_>| it.kind() == "namespace_import";
                !at.kind().starts_with("import") || at.dfs().all(|it| !is_all(it))
            }),
        };
        self.push(name.text(), None, None, Some(import));
    }

    fn push(
        &mut self,
        name: impl Into<String>,
        value: Option<String>,
        from: Option<Node<'a>>,
        import: Option<Import>,
    ) {
        let binding = Binding {
            scope: self.at.as_ref().and_then(scope_of),
            value,
            from,
            import,
        };
        self.bound.entry(name.into()).or_default().push(binding);
    }

    fn bind(&mut self, name: impl Into<String>, value: Option<String>, from: Option<Node<'a>>) {
        self.push(name, value, from, None);
    }

    fn fixed(&mut self, name: impl Into<String>, held: Option<Node<'a>>) {
        let value = held.as_ref().and_then(|it| literal(&bare(it.clone())));
        self.bind(name, value, held);
    }

    fn pattern(&mut self, pattern: &Node<'a>) {
        for node in pattern.dfs() {
            let kind = node.kind();
            if kind == "identifier" || kind == "shorthand_property_identifier_pattern" {
                self.bind(node.text(), None, None);
            }
        }
    }

    /// The fields of an object with a name, also of the objects in it.
    fn fields(&mut self, name: &str, object: &Node<'a>) {
        for pair in parts(object) {
            if let (Some(key), Some(inner)) = (pair.field("key"), pair.field("value")) {
                let key = literal(&key).unwrap_or_else(|| key.text().into_owned());
                let (name, inner) = (format!("{name}.{key}"), bare(inner));
                if inner.kind() == "object" {
                    self.fields(&name, &inner);
                }
                self.fixed(name, Some(inner));
            }
        }
    }

    /// Adds what one node binds.
    pub(super) fn add(&mut self, node: &Node<'a>) {
        self.at = Some(node.clone());
        bound(node, self);
    }

    /// The bindings of the innermost place that has the name.
    fn inner(&self, name: &str, at: usize) -> Vec<&Binding<'a>> {
        let all = self.bound.get(name).map_or(&[][..], Vec::as_slice);
        let seen = || {
            all.iter()
                .filter(|one| one.scope.as_ref().is_none_or(|scope| scope.contains(&at)))
        };
        let size = |one: &Binding<'_>| {
            one.scope
                .as_ref()
                .map_or(usize::MAX, ExactSizeIterator::len)
        };
        let least = seen().map(size).min();
        seen().filter(|one| Some(size(one)) == least).collect()
    }
}

/// How many files a name can go through until the one that holds it.
const FILES: usize = 4;

/// The names of all files, as the code of one file sees them.
#[derive(Clone, Copy)]
pub(super) struct Seen<'n, 'a> {
    pub(super) own: &'n Names<'a>,
    pub(super) all: &'n [Names<'a>],
}

/// A binding and the names of the file that it stands in.
type Held<'n, 'a> = (&'n Names<'a>, &'n Binding<'a>);

impl<'n, 'a> Seen<'n, 'a> {
    /// What the name is bound to, in this file or in the file that an import names. Empty: it is not known.
    fn bindings(&self, name: &str, at: usize) -> Vec<Held<'n, 'a>> {
        let own = self.own.inner(name, at);
        let owner = name.split('.').next().filter(|_| own.is_empty());
        match self.own.inner(owner.unwrap_or(name), at).as_slice() {
            // Dart gives the names of another file with no word of it here.
            [] => self.top(None, name),
            [only] if only.import.is_some() => self.given(only, name, FILES),
            several if several.iter().any(|one| one.import.is_some()) => Vec::new(),
            _ => own.into_iter().map(|one| (self.own, one)).collect(),
        }
    }

    /// What a name, or the field of a name, is in the file that its import means.
    fn given(&self, held: &Binding<'a>, name: &str, left: usize) -> Vec<Held<'n, 'a>> {
        let Some(import) = &held.import else {
            return Vec::new();
        };
        let rest = name.split_once('.').map(|(_, rest)| rest);
        let there = match (&import.name, rest) {
            (Some(there), Some(rest)) => format!("{there}.{rest}"),
            (Some(there), None) => there.clone(),
            (None, _) => name.to_owned(),
        };
        let found = self.file(&import.file, &there, left);
        let is_other = |rest: &&str| {
            let mut files = self.all.iter().filter(|names| names.is_file(&import.file));
            import.is_object && files.any(|names| names.keys.contains(*rest))
        };
        let rest = rest.filter(|rest| !is_other(rest));
        match rest.filter(|_| found.is_empty() && import.name.is_none()) {
            Some(rest) => self.file(&import.file, rest, left),
            None => found,
        }
    }

    /// What the name is in one file, also when that file only hands it on from another one.
    fn file(&self, file: &str, name: &str, left: usize) -> Vec<Held<'n, 'a>> {
        let Some(left) = left.checked_sub(1) else {
            return Vec::new();
        };
        let found = self.top(Some(file), name);
        match found.as_slice() {
            [] => {}
            [(_, only)] if only.import.is_some() => return self.given(only, name, left),
            _ => return found,
        }
        let owner = name.split('.').next().unwrap_or(name);
        match self.top(Some(file), owner).as_slice() {
            [] => {
                let files = self.all.iter().filter(|names| names.is_file(file));
                let handed = files.flat_map(|names| &names.handed);
                handed
                    .flat_map(|next| self.file(next, name, left))
                    .collect()
            }
            [(_, only)] => self.given(only, name, left),
            _ => Vec::new(),
        }
    }

    /// What the name is at the top of a file, or of all files.
    fn top(&self, file: Option<&str>, name: &str) -> Vec<Held<'n, 'a>> {
        let mut found = Vec::new();
        for names in self.all {
            if file.is_none_or(|file| names.is_file(file)) {
                let held = names.bound.get(name).into_iter().flatten();
                let held = held.filter(|one| one.scope.is_none());
                found.extend(held.map(|one| (names, one)));
            }
        }
        found
    }

    fn get(&self, name: &str, at: usize) -> Option<String> {
        let found = self.bindings(name, at);
        let values: BTreeSet<Option<&String>> =
            found.iter().map(|(_, one)| one.value.as_ref()).collect();
        values.first().filter(|_| values.len() == 1)?.cloned()
    }

    /// What a name is made from, when one place alone makes it, and the names as that place sees them.
    pub(super) fn made(&self, name: &str, at: usize) -> Option<(Node<'a>, Seen<'n, 'a>)> {
        match self.bindings(name, at).as_slice() {
            [(names, only)] => {
                let all = self.all;
                Some((only.from.clone()?, Seen { own: names, all }))
            }
            _ => None,
        }
    }

    /// Whether the name, or the field of a name, comes from an import that leads to nothing here.
    pub(super) fn is_lost(&self, node: &Node<'a>) -> bool {
        let Some(name) = dotted(node) else {
            return false;
        };
        let at = node.range().start;
        let owner = name.split('.').next().unwrap_or(&name);
        let owners = self.own.inner(owner, at);
        let is_import = |one: &&Binding<'_>| {
            let import = one.import.as_ref();
            import.is_some_and(|it| it.file != SETTINGS)
        };
        owners.iter().any(is_import) && self.bindings(&name, at).is_empty()
    }

    pub(super) fn is_same_file(&self, other: &Seen<'_, '_>) -> bool {
        self.own.path == other.own.path
    }

    pub(super) fn value(&self, node: &Node<'a>) -> Option<String> {
        let node = bare(node.clone());
        let at = node.range().start;
        match node.kind().as_ref() {
            "identifier" | "shorthand_property_identifier" => self.get(&node.text(), at),
            "member_expression" | "attribute" => self.get(&dotted(&node)?, at),
            _ => literal(&node),
        }
    }
}

fn dotted(node: &Node<'_>) -> Option<String> {
    match node.kind().as_ref() {
        "identifier" => Some(node.text().into_owned()),
        "member_expression" | "attribute" => match parts(node).as_slice() {
            [owner, name] => Some(format!("{}.{}", dotted(owner)?, name.text())),
            _ => None,
        },
        _ => None,
    }
}

/// The name of the class or enum around a node.
fn owner(node: &Node<'_>, kinds: &[&str]) -> Option<String> {
    let found = node
        .ancestors()
        .find(|above| kinds.contains(&above.kind().as_ref()))?;
    let name = parts(&found)
        .into_iter()
        .find(|part| part.kind().ends_with("identifier"))?;
    Some(name.text().into_owned())
}

/// The names that `const ... = require(...)` takes from a file.
fn required<'a>(taken: &Node<'a>, file: &str, names: &mut Names<'a>) {
    if taken.kind() == "identifier" {
        names.import(taken, file, None);
    }
    for part in taken.dfs() {
        match part.kind().as_ref() {
            "shorthand_property_identifier_pattern" => names.import(&part, file, Some(&part)),
            "pair_pattern" => {
                if let (Some(there), Some(name)) = (part.field("key"), part.field("value")) {
                    names.import(&name, file, Some(&there));
                }
            }
            _ => {}
        }
    }
}

/// The names that an import of JavaScript or Python takes from a file.
fn imported<'a>(node: &Node<'a>, names: &mut Names<'a>) {
    let source = node.field("source").and_then(|it| literal(&it));
    let module = node.field("module_name");
    let from = source.map(|it| names.target(&it));
    let from = from.or_else(|| module.as_ref().map(|it| names.module(&it.text())));
    let file = from.as_deref();
    for part in node.dfs() {
        let is_name = module.as_ref().is_none_or(|it| it.range() != part.range());
        match (part.kind().as_ref(), file) {
            ("import_specifier", Some(file)) => {
                if let Some(there) = part.field("name") {
                    let name = part.field("alias").unwrap_or(there.clone());
                    names.import(&name, file, Some(&there));
                }
            }
            ("namespace_import" | "import_clause", Some(file)) => {
                let name = parts(&part).into_iter().next();
                if let Some(name) = name.filter(|it| it.kind() == "identifier") {
                    names.import(&name, file, None);
                }
            }
            // `import ids as other`, and in `from ids import LOG as TABLE` a name of that file.
            ("aliased_import", _) => {
                if let (Some(there), Some(name)) = (part.field("name"), part.field("alias")) {
                    match file {
                        Some(file) => names.import(&name, file, Some(&there)),
                        None => names.import(&name, &names.module(&there.text()), None),
                    }
                }
            }
            ("dotted_name", _) if is_name => {
                let is_aliased = part
                    .parent()
                    .is_some_and(|it| it.kind() == "aliased_import");
                match file {
                    _ if is_aliased => {}
                    Some(file) => names.import(&part, file, Some(&part)),
                    None => names.import(&part, &names.module(&part.text()), None),
                }
            }
            _ => {}
        }
    }
}

/// A JavaScript `const`, also the fields of an object that it holds.
fn declared<'a>(node: &Node<'a>, names: &mut Names<'a>) {
    let (Some(name), held) = (node.field("name"), node.field("value")) else {
        return;
    };
    let mut held = held.map(bare);
    if let Some(call) = held.as_ref().filter(|one| one.kind() == "call_expression") {
        let callee = call.field("function").map(|it| it.text().into_owned());
        match callee.as_deref() {
            Some("require" | "import") => {
                let given = call.field("arguments").map(|it| parts(&it));
                let file = given.and_then(|all| all.first().and_then(literal));
                let file = names.target(&file.unwrap_or_default());
                required(&name, &file, names);
                return;
            }
            Some("Object.freeze") => {
                let arguments = call.field("arguments").map(|it| parts(&it));
                held = arguments.and_then(|all| all.into_iter().next()).map(bare);
            }
            _ => {}
        }
    }
    if name.kind() != "identifier" {
        names.pattern(&name);
        return;
    }
    let is_const = node
        .parent()
        .and_then(|above| above.child(0))
        .is_some_and(|word| word.kind() == "const");
    let value = held.as_ref().filter(|_| is_const).and_then(literal);
    if let Some(object) = held.as_ref().filter(|_| is_const) {
        names.fields(&name.text(), object);
    }
    names.bind(name.text(), value, held);
}

fn bound<'a>(node: &Node<'a>, names: &mut Names<'a>) {
    let all = parts(node);
    let first = all.first();
    let last = all.last().filter(|_| all.len() > 1);
    match node.kind().as_ref() {
        "variable_declarator" => declared(node, names),
        "pair" => {
            if let (Some(key), Some(value)) = (node.field("key"), node.field("value")) {
                let name = literal(&key).unwrap_or_else(|| key.text().into_owned());
                if value.text() != name {
                    names.keys.insert(name);
                }
            }
        }
        "import_statement" | "import_from_statement" => imported(node, names),
        // `export { LOG } from './ids.js'` and `export * from './ids.js'`
        "export_statement" => {
            let source = node.field("source").and_then(|it| literal(&it));
            let Some(file) = source.map(|it| names.target(&it)) else {
                // `export { local as LOG }`: this file gives the name, and what it holds is not followed.
                for part in node.dfs().filter(|part| part.kind() == "export_specifier") {
                    if let Some(name) = part.field("alias") {
                        names.bind(name.text(), None, None);
                    }
                }
                return;
            };
            let is_all = node.children().any(|word| word.kind() == "*");
            for part in node.dfs().filter(|part| part.kind() == "export_specifier") {
                if let Some(there) = part.field("name") {
                    let name = part.field("alias").unwrap_or(there.clone());
                    names.import(&name, &file, Some(&there));
                }
            }
            names.handed.extend(is_all.then_some(file));
        }
        "public_field_definition" | "field_definition" => {
            let is_static = node.children().any(|word| word.kind() == "static");
            let class = owner(node, &["class_declaration", "class"]);
            let name = all.iter().find(|part| part.kind() == "property_identifier");
            if let (true, Some(class), Some(name)) = (is_static, class, name) {
                names.fixed(format!("{class}.{}", name.text()), node.field("value"));
            }
        }
        "enum_assignment" => {
            if let (Some(owner), Some(name)) = (owner(node, &["enum_declaration"]), first) {
                names.fixed(format!("{owner}.{}", name.text()), last.cloned());
            }
        }
        // Dart: `const` and `final` at the top and in a class.
        "static_final_declaration" => {
            if let Some(name) = first {
                if let Some(class) = owner(node, &["class_declaration"]) {
                    names.fixed(format!("{class}.{}", name.text()), last.cloned());
                }
                names.fixed(name.text(), last.cloned());
            }
        }
        "initialized_identifier" | "initialized_variable_declaration" => {
            let is_fixed = node
                .children()
                .any(|word| matches!(word.kind().as_ref(), "const" | "final"));
            if let Some(name) = all.iter().find(|part| part.kind() == "identifier") {
                let value = last.filter(|_| is_fixed).and_then(literal);
                names.bind(name.text(), value, last.cloned());
            }
        }
        "assignment" => {
            let Some(left) = node.field("left") else {
                return;
            };
            if left.kind() != "identifier" {
                if left.kind() != "attribute" {
                    names.pattern(&left);
                }
                return;
            }
            let held = node.field("right");
            let class = node
                .parent()
                .and_then(|statement| statement.parent())
                .and_then(|block| block.parent())
                .filter(|above| above.kind() == "class_definition")
                .and_then(|above| above.field("name"));
            match class {
                Some(class) => names.fixed(format!("{}.{}", class.text(), left.text()), held),
                None => names.fixed(left.text(), held),
            }
        }
        "assignment_expression" | "augmented_assignment" | "augmented_assignment_expression" => {
            let left = first.filter(|left| {
                matches!(left.kind().as_ref(), "identifier" | "assignable_expression")
            });
            if let Some(left) = left {
                names.bind(left.text(), None, None);
            }
        }
        "formal_parameters"
        | "formal_parameter_list"
        | "optional_formal_parameters"
        | "parameters"
        | "lambda_parameters" => {
            for parameter in all {
                let name = match parameter.kind().as_ref() {
                    "identifier" => Some(parameter),
                    "formal_parameter" => parts(&parameter)
                        .into_iter()
                        .rfind(|part| part.kind() == "identifier"),
                    "optional_formal_parameters" => None,
                    "object_pattern" | "array_pattern" => Some(parameter),
                    _ => parts(&parameter).into_iter().next(),
                };
                if let Some(name) = name {
                    names.pattern(&name);
                }
            }
        }
        "arrow_function" | "for_in_statement" | "for_statement" | "for_in_clause" => {
            let held = node.field("parameter").or_else(|| node.field("left"));
            if let Some(name) = held {
                names.pattern(&name);
            }
        }
        "function_declaration" | "function_definition" | "local_function_declaration" => {
            let signature = node
                .children()
                .find(|part| part.kind() == "function_signature");
            if let Some(name) = signature.as_ref().unwrap_or(node).field("name") {
                names.at = node.parent();
                names.bind(name.text(), None, Some(node.clone()));
            }
        }
        _ => {}
    }
}
