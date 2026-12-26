use crate::verify::is_test_file;
use ast_grep_language::{LanguageExt, SupportLang};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser, Tree};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Lang {
    Web,
    Dart,
    Swift,
}

pub(crate) struct Part {
    pub name: String,
    pub lang: Lang,
    pub line: u32,
    /// The first line of the comment above the declaration.
    pub use_line: String,
    /// Whether this file declares the part, and does not only hand it on.
    pub is_declared: bool,
    /// Where a part with no declaration here comes from.
    pub from: Option<Origin>,
}

/// The file or package of an import, and the name there: `default`, or `*` for all of it.
#[derive(Clone)]
pub(crate) struct Origin {
    pub spec: String,
    pub name: String,
}

/// The variants of each list of one file, by the name of the constant that holds the list, with the line of the call.
pub(crate) type Lists = BTreeMap<String, (BTreeSet<String>, u32)>;

#[derive(Default)]
pub(crate) struct Read {
    pub parts: Vec<Part>,
    /// Why the file may hold parts that are not listed.
    pub unread: Option<&'static str>,
    /// The sources of the `export * from` lines.
    pub stars: Vec<String>,
    /// Whether the default export of the file is a part.
    pub has_default: bool,
    /// Each `group=key` of the variants that `cva` and `tv` get in this file.
    pub variants: Lists,
}

const BROKEN: &str = "not read in full, with syntax that the grammar cannot read";
const LANGUAGE: &str = "not read, because no parser for its language is built in";
const COMMON_JS: &str = "not read, because CommonJS exports are not read";

pub(crate) fn ending(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, end)| end)
}

/// The grammar of a JavaScript or TypeScript file, and nothing for another file.
pub(crate) fn script(path: &str) -> Option<tree_sitter::Language> {
    match ending(path) {
        "ts" | "mts" | "cts" => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        "tsx" | "jsx" | "js" | "mjs" | "cjs" => Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
        _ => None,
    }
}

pub(crate) fn parse(source: &str, grammar: &tree_sitter::Language) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(grammar).ok()?;
    parser.parse(source, None)
}

/// The tree of a script, read once more when only its grammar can be wrong about it.
pub(crate) fn parse_script(source: &str, grammar: &tree_sitter::Language) -> Option<Tree> {
    let tree = parse(source, grammar)?;
    if !tree.root_node().has_error() {
        return Some(tree);
    }
    Some(crate::test_calls::reread(grammar, source).unwrap_or(tree))
}

pub(crate) fn grammar(language: SupportLang) -> tree_sitter::Language {
    language.get_ts_language()
}

/// Each node below `node`, itself included, in the order of the source.
pub(crate) fn nodes<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut open = vec![node];
    while let Some(node) = open.pop() {
        found.push(node);
        let mut cursor = node.walk();
        let children: Vec<Node<'t>> = node.children(&mut cursor).collect();
        open.extend(children.into_iter().rev());
    }
    found
}

pub(crate) fn text<'a>(source: &'a str, node: Node<'_>) -> &'a str {
    source.get(node.byte_range()).unwrap_or_default()
}

pub(crate) fn line(node: Node<'_>) -> u32 {
    u32::try_from(node.start_position().row + 1).unwrap_or(u32::MAX)
}

/// Endings of the Dart files that a generator writes.
const WRITTEN: [&str; 5] = [
    ".g.dart",
    ".freezed.dart",
    ".gr.dart",
    ".mocks.dart",
    ".config.dart",
];

/// Whether the file helps the tests or shows the app to its makers. Below the folder of the source such a folder is a page with that name.
fn is_beside_the_app(path: &str) -> bool {
    let folders = path.rsplit_once('/').map_or("", |(folders, _)| folders);
    let (sources, beside): (&[&str], &[&str]) = if path.ends_with(".dart") {
        let beside = &[
            "test",
            "integration_test",
            "test_driver",
            "example",
            "widgetbook",
        ];
        (&["lib"], beside)
    } else {
        let sources = &["src", "app", "pages", "routes", "components"];
        (sources, &["test", "tests", "e2e"])
    };
    let mut named = folders
        .split('/')
        .filter(|part| sources.contains(part) || beside.contains(part));
    named.next().is_some_and(|first| beside.contains(&first))
}

/// Whether the path is one of a test, of a story, of a generator or of types only, which hold no part of the design.
pub(crate) fn is_aside(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    is_test_file(path)
        || name.ends_with("_test.dart")
        || name.contains(".stories.")
        || name.contains(".story.")
        || name.contains(".cy.")
        || name.contains(".figma.")
        || matches!(name.split('.').next(), Some("test-utils" | "test_utils"))
        || name.ends_with(".d.ts")
        || WRITTEN.iter().any(|ending| name.ends_with(ending))
        || is_beside_the_app(path)
        || path
            .split('/')
            .any(|part| matches!(part, "__tests__" | "__mocks__" | "__fixtures__"))
}

/// The name of a part that is a whole file, such as `lone-card.tsx` for `LoneCard`.
pub(crate) fn file_name_of(path: &str) -> String {
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or(path);
    let mut stem = name.split('.').next().unwrap_or(name);
    if stem == "index" {
        stem = parts.next().unwrap_or(stem);
    }
    stem.split(['-', '_'])
        .map(|word| {
            let mut letters = word.chars();
            let first = letters.next().map(|one| one.to_ascii_uppercase());
            first.into_iter().chain(letters).collect::<String>()
        })
        .collect()
}

fn is_capital(name: &str) -> bool {
    name.starts_with(|c: char| c.is_uppercase())
}

/// `Button` and `FAB` are names of parts, `SIZES` and `MAX_WIDTH` are not.
fn is_mixed(name: &str) -> bool {
    is_capital(name) && name.contains(|c: char| c.is_lowercase())
}

/// The parts of one file of a library folder, and nothing for a file that is no code.
pub(crate) fn read(path: &str, source: &str) -> Option<Read> {
    if is_aside(path) {
        return None;
    }
    let file_part = || {
        let name = file_name_of(path);
        let is_route = path
            .rsplit('/')
            .next()
            .is_some_and(|it| it.starts_with('+'));
        let parts = (!is_route).then(|| Part {
            name,
            lang: Lang::Web,
            line: 1,
            use_line: markup_use(source),
            is_declared: true,
            from: None,
        });
        Read {
            parts: parts.into_iter().collect(),
            has_default: true,
            ..Read::default()
        }
    };
    Some(match ending(path) {
        "vue" | "svelte" | "astro" => file_part(),
        "dart" => dart(source),
        "swift" => swift(source),
        "kt" | "java" | "rs" | "py" | "go" | "rb" | "php" | "m" | "mm" | "cs" => Read {
            unread: Some(LANGUAGE),
            ..Read::default()
        },
        _ => web(path, source, &script(path)?),
    })
}

/// The text of the `@component` comment of a Svelte file, or of a first HTML comment.
fn markup_use(source: &str) -> String {
    let after = source.split_once("<!--").map(|(_, rest)| rest);
    let body = after.and_then(|rest| rest.split_once("-->")).map(|it| it.0);
    first_line(
        body.unwrap_or_default()
            .trim()
            .trim_start_matches("@component"),
    )
}

fn first_line(comment: &str) -> String {
    let lines = comment.lines().map(|line| {
        line.trim()
            .trim_start_matches("/**")
            .trim_start_matches("/*")
            .trim_start_matches("///")
            .trim_start_matches("//")
            .trim_start_matches('*')
            .trim_end_matches("*/")
            .trim()
    });
    let mut lines = lines.filter(|line| !line.is_empty() && !line.starts_with('@'));
    lines.next().unwrap_or_default().to_owned()
}

/// The comment that stands right above a node.
fn comment_above(source: &str, node: Node<'_>) -> String {
    let mut found = Vec::new();
    let mut at = node;
    while let Some(before) = at.prev_sibling() {
        if !before.kind().ends_with("comment")
            || before.end_position().row + 1 < at.start_position().row
        {
            break;
        }
        found.push(text(source, before));
        at = before;
    }
    found.reverse();
    first_line(&found.join("\n"))
}

#[derive(Clone, Copy, PartialEq)]
enum Value {
    /// A function, a class or a call that makes a component.
    Makes,
    /// A name or a member of another value, such as `Primitive.Root`, a call that is no known wrapper, or an object of parts.
    Names,
    Other,
}

struct Local {
    line: u32,
    use_line: String,
    value: Value,
    is_imported: bool,
    from: Option<Origin>,
}

/// A wrapper that makes a component, also in a file that holds no markup.
fn is_wrapper(callee: &str) -> bool {
    let name = callee.strip_prefix("React.").unwrap_or(callee);
    matches!(name, "forwardRef" | "memo" | "lazy") || callee.starts_with("styled")
}

pub(crate) fn unwrapped(mut node: Node<'_>) -> Node<'_> {
    while matches!(
        node.kind(),
        "as_expression"
            | "satisfies_expression"
            | "parenthesized_expression"
            | "non_null_expression"
    ) {
        let Some(inner) = node.named_child(0) else {
            break;
        };
        node = inner;
    }
    node
}

/// What gives a plain value or a schema, and never a component.
const NO_PARTS: [&str; 9] = [
    "Array", "JSON", "Math", "Number", "Object", "String", "Symbol", "yup", "z",
];

/// Whether an object holds a component under the name of a part, such as `{ Root, Header }`.
fn holds_a_part(source: &str, object: Node<'_>) -> bool {
    let mut cursor = object.walk();
    object
        .named_children(&mut cursor)
        .any(|member| match member.kind() {
            "shorthand_property_identifier" => is_mixed(text(source, member)),
            "pair" => {
                let part = |field: &str| member.child_by_field_name(field).map(unwrapped);
                let named = part("key").is_some_and(|key| is_mixed(unquoted(text(source, key))));
                named
                    && part("value").is_some_and(|value| match value.kind() {
                        "identifier" => is_mixed(text(source, value)),
                        "member_expression" => true,
                        _ => value_of(source, value, false) == Value::Makes,
                    })
            }
            _ => false,
        })
}

fn value_of(source: &str, node: Node<'_>, is_plain: bool) -> Value {
    let node = unwrapped(node);
    match node.kind() {
        "class" if !is_part_class(source, node) => Value::Other,
        "arrow_function" | "function_expression" if gives_a_value(source, node) => Value::Other,
        "arrow_function" | "function_expression" | "generator_function" | "class" if !is_plain => {
            Value::Makes
        }
        "call_expression" => {
            let callee = node.child_by_field_name("function");
            let callee = callee.map_or("", |callee| text(source, callee));
            let is_context = callee.ends_with("createContext");
            let owner = callee.split('.').next().unwrap_or(callee);
            let first = node.child_by_field_name("arguments");
            let first = first.and_then(|all| all.named_child(0)).map(unwrapped);
            // `Object.assign(Root, { Body })` gives the root its pieces.
            let is_joined = callee == "Object.assign"
                && first.is_some_and(|first| value_of(source, first, false) != Value::Other);
            let is_value = callee != owner && NO_PARTS.contains(&owner) && !is_joined;
            if is_wrapper(callee) {
                Value::Makes
            } else if is_plain || is_context || is_value {
                Value::Other
            } else {
                Value::Names
            }
        }
        "object" if !is_plain && holds_a_part(source, node) => Value::Names,
        "identifier" | "member_expression" | "ternary_expression" if !is_plain => Value::Names,
        _ => Value::Other,
    }
}

fn is_part(name: &str, value: Value) -> bool {
    match value {
        Value::Makes => is_capital(name),
        Value::Names => is_mixed(name),
        Value::Other => false,
    }
}

/// A component that is a class has a class above it, and that is no error.
fn is_part_class(source: &str, node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    let heritage = node
        .children(&mut cursor)
        .find(|one| one.kind() == "class_heritage");
    let above = heritage.and_then(|heritage| {
        let mut cursor = heritage.walk();
        heritage
            .children(&mut cursor)
            .find(|one| one.kind() == "extends_clause")
    });
    above.is_some_and(|clause| !text(source, clause).trim_end().ends_with("Error"))
}

/// Whether the declared result of a function is one that shows nothing.
fn gives_a_value(source: &str, node: Node<'_>) -> bool {
    let given = node.child_by_field_name("return_type");
    let given = given.map(|it| text(source, it).trim_start_matches(':').trim());
    given.is_some_and(|given| matches!(given, "number" | "boolean" | "bigint" | "void" | "never"))
}

/// The names that one statement declares, with what each one holds.
fn declared<'a>(source: &'a str, node: Node<'_>, is_plain: bool) -> Vec<(&'a str, Value)> {
    let name = |node: Node<'_>| node.child_by_field_name("name").map(|it| text(source, it));
    match node.kind() {
        "function_declaration" | "generator_function_declaration" => {
            let is_other = is_plain || gives_a_value(source, node);
            let value = if is_other { Value::Other } else { Value::Makes };
            name(node).map(|name| (name, value)).into_iter().collect()
        }
        "class_declaration" | "abstract_class_declaration" => {
            let is_other = is_plain || !is_part_class(source, node);
            let value = if is_other { Value::Other } else { Value::Makes };
            name(node).map(|name| (name, value)).into_iter().collect()
        }
        "lexical_declaration" | "variable_declaration" => {
            let mut found = Vec::new();
            let mut cursor = node.walk();
            for one in node.named_children(&mut cursor) {
                let Some(target) = one.child_by_field_name("name") else {
                    continue;
                };
                if target.kind() == "identifier" {
                    let value = one.child_by_field_name("value");
                    let value = value.map_or(Value::Other, |it| value_of(source, it, is_plain));
                    found.push((text(source, target), value));
                    continue;
                }
                let taken = nodes(target).into_iter().filter(|it| {
                    matches!(
                        it.kind(),
                        "shorthand_property_identifier_pattern" | "identifier"
                    )
                });
                let value = if is_plain { Value::Other } else { Value::Names };
                found.extend(taken.map(|it| (text(source, it), value)));
            }
            found
        }
        _ => Vec::new(),
    }
}

fn has_word(node: Node<'_>, word: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|child| child.kind() == word)
}

fn unquoted(text: &str) -> &str {
    text.trim_matches(['"', '\''])
}

/// What `export default <value>` hands out: a name of the file, a part with no name, or nothing.
enum Default<'a> {
    Named(&'a str),
    Unnamed,
    Nothing,
}

fn default_of<'a>(source: &'a str, node: Node<'_>) -> Default<'a> {
    let node = unwrapped(node);
    match node.kind() {
        "identifier" => Default::Named(text(source, node)),
        "arrow_function" | "function_expression" | "generator_function" | "class" => {
            let name = node.child_by_field_name("name");
            name.map_or(Default::Unnamed, |it| Default::Named(text(source, it)))
        }
        "call_expression" => {
            let callee = node.child_by_field_name("function");
            if callee.is_some_and(|it| text(source, it).ends_with("createContext")) {
                return Default::Nothing;
            }
            let given = node.child_by_field_name("arguments");
            match given.and_then(|it| it.named_child(0)) {
                Some(first) if first.kind() != "object" => default_of(source, first),
                _ => Default::Unnamed,
            }
        }
        _ => Default::Nothing,
    }
}

/// The name that an import has in its own file.
fn imported_name(source: &str, name: Node<'_>) -> String {
    let holder = name.parent();
    match holder.map(|holder| holder.kind()) {
        Some("import_specifier") => holder
            .and_then(|holder| holder.child_by_field_name("name"))
            .map_or("", |own| text(source, own))
            .to_owned(),
        Some("namespace_import") => "*".to_owned(),
        _ => "default".to_owned(),
    }
}

struct Script<'a> {
    source: &'a str,
    path: &'a str,
    /// A file that holds no markup, where only a wrapper makes a component.
    is_plain: bool,
    /// The statement at hand is the default export.
    is_default: bool,
    locals: BTreeMap<&'a str, Local>,
    read: Read,
}

impl<'a> Script<'a> {
    fn add(&mut self, name: &str, line: u32, use_line: String, is_declared: bool) {
        self.add_from(name, line, use_line, is_declared, None);
    }

    fn add_from(
        &mut self,
        name: &str,
        line: u32,
        use_line: String,
        is_declared: bool,
        from: Option<Origin>,
    ) {
        self.read.has_default |= self.is_default;
        if self.read.parts.iter().any(|part| part.name == name) {
            return;
        }
        self.read.parts.push(Part {
            name: name.to_owned(),
            lang: Lang::Web,
            line,
            use_line,
            is_declared,
            from,
        });
    }

    /// Adds a name of this file that an export hands out as `shown`.
    fn add_local(&mut self, name: &str, shown: &str, at: u32) {
        let from = self.locals.get(name).and_then(|local| local.from.clone());
        let (line, use_line, is_declared, holds) = match self.locals.get(name) {
            Some(local) if local.is_imported => (at, String::new(), false, is_mixed(shown)),
            Some(local) => {
                let holds = is_part(shown, local.value);
                (local.line, local.use_line.clone(), true, holds)
            }
            None => (at, String::new(), false, is_mixed(shown)),
        };
        if holds {
            self.add_from(shown, line, use_line, is_declared, from);
        }
    }

    fn learn(&mut self, statement: Node<'_>) {
        let source = self.source;
        if statement.kind() == "import_statement" {
            let from = statement
                .child_by_field_name("source")
                .map(|it| unquoted(text(source, it)).to_owned());
            let named = nodes(statement)
                .into_iter()
                .filter(|one| one.kind() == "identifier");
            for name in named {
                let local = Local {
                    line: line(statement),
                    use_line: String::new(),
                    value: Value::Names,
                    is_imported: true,
                    from: from.clone().map(|spec| Origin {
                        spec,
                        name: imported_name(source, name),
                    }),
                };
                self.locals.insert(text(source, name), local);
            }
            return;
        }
        let declaration = statement.child_by_field_name("declaration");
        let node = declaration.unwrap_or(statement);
        for (name, value) in declared(source, node, self.is_plain) {
            let local = Local {
                line: line(statement),
                use_line: comment_above(source, statement),
                value,
                is_imported: false,
                from: None,
            };
            self.locals.insert(name, local);
        }
    }

    fn listed(&mut self, statement: Node<'_>, clause: Node<'_>) {
        let source = self.source;
        let handed = statement
            .child_by_field_name("source")
            .map(|it| unquoted(text(source, it)).to_owned());
        let mut cursor = clause.walk();
        for one in clause.named_children(&mut cursor) {
            if one.kind() != "export_specifier" || has_word(one, "type") {
                continue;
            }
            let name = one
                .child_by_field_name("name")
                .map(|it| unquoted(text(source, it)));
            let alias = one
                .child_by_field_name("alias")
                .map(|it| unquoted(text(source, it)));
            let Some(name) = name else { continue };
            let shown = alias.unwrap_or(name);
            if handed.is_some() {
                if is_mixed(shown) && !shown.ends_with("Props") {
                    let from = handed.clone().map(|spec| Origin {
                        spec,
                        name: name.to_owned(),
                    });
                    self.add_from(shown, line(one), String::new(), false, from);
                }
            } else if shown == "default" {
                let holds = self.locals.get(name);
                if holds.is_some_and(|local| local.is_imported || is_part(name, local.value)) {
                    self.is_default = true;
                    self.add_local(name, name, line(one));
                    self.is_default = false;
                }
            } else if !shown.ends_with("Props") {
                self.add_local(name, shown, line(one));
            }
        }
    }

    fn export(&mut self, statement: Node<'_>) {
        let source = self.source;
        if has_word(statement, "type") {
            return;
        }
        let is_default = has_word(statement, "default");
        self.is_default = is_default;
        let at = line(statement);
        let doc = comment_above(source, statement);
        let mut cursor = statement.walk();
        let children: Vec<Node<'_>> = statement.named_children(&mut cursor).collect();
        if let Some(node) = statement.child_by_field_name("declaration") {
            let found = declared(source, node, self.is_plain);
            for (name, value) in &found {
                if is_part(name, *value) {
                    self.add(name, at, doc.clone(), true);
                }
            }
            if is_default && found.is_empty() && !self.is_plain {
                self.add(&file_name_of(self.path), at, doc, true);
            }
            return;
        }
        if let Some(value) = statement.child_by_field_name("value") {
            if !is_default {
                return;
            }
            match default_of(source, value) {
                Default::Named(name) if self.locals.contains_key(name) => {
                    let holds = self.locals.get(name).map(|local| local.value);
                    let is_imported = self.locals.get(name).is_some_and(|it| it.is_imported);
                    if is_imported || holds.is_some_and(|value| is_part(name, value)) {
                        self.add_local(name, name, at);
                    }
                }
                Default::Named(name) => {
                    if is_mixed(name) && !self.is_plain {
                        self.add(name, at, doc, true);
                    }
                }
                Default::Unnamed => {
                    if !self.is_plain {
                        self.add(&file_name_of(self.path), at, doc, true);
                    }
                }
                Default::Nothing => {}
            }
            return;
        }
        let handed = statement.child_by_field_name("source");
        for child in &children {
            match child.kind() {
                "export_clause" => self.listed(statement, *child),
                "namespace_export" => {
                    let name = child.named_child(0).map(|it| unquoted(text(source, it)));
                    if let Some(name) = name.filter(|name| is_mixed(name)) {
                        self.add(name, at, String::new(), false);
                    }
                }
                _ => {}
            }
        }
        if has_word(statement, "*")
            && let Some(from) = handed
        {
            self.read
                .stars
                .push(unquoted(text(source, from)).to_owned());
        }
    }
}

fn pairs<'t>(source: &str, object: Node<'t>) -> Vec<(String, Node<'t>)> {
    let mut cursor = object.walk();
    let pairs = object
        .named_children(&mut cursor)
        .filter(|one| one.kind() == "pair");
    pairs
        .filter_map(|pair| {
            let key = pair.child_by_field_name("key")?;
            let value = pair.child_by_field_name("value")?;
            Some((unquoted(text(source, key)).to_owned(), unwrapped(value)))
        })
        .collect()
}

/// The variants that one call of `cva` or `tv` writes out, and nothing for another node.
fn variants_of(source: &str, node: Node<'_>) -> BTreeSet<String> {
    let callee = node
        .child_by_field_name("function")
        .filter(|_| node.kind() == "call_expression");
    if !callee.is_some_and(|it| matches!(text(source, it), "cva" | "tv")) {
        return BTreeSet::new();
    }
    let given = node.child_by_field_name("arguments");
    let mut cursor = node.walk();
    let groups = given
        .into_iter()
        .flat_map(|given| given.named_children(&mut cursor).collect::<Vec<_>>())
        .flat_map(|one| pairs(source, unwrapped(one)))
        .filter(|(name, _)| name == "variants")
        .flat_map(|(_, groups)| pairs(source, groups));
    groups
        .flat_map(|(group, keys)| {
            let keys = pairs(source, keys).into_iter();
            keys.map(move |(key, _)| format!("{group}={key}"))
        })
        .collect()
}

fn web(path: &str, source: &str, grammar: &tree_sitter::Language) -> Read {
    let Some(tree) = parse_script(source, grammar) else {
        return Read {
            unread: Some(BROKEN),
            ..Read::default()
        };
    };
    let root = tree.root_node();
    let mut script = Script {
        source,
        path,
        is_plain: matches!(ending(path), "ts" | "mts" | "cts"),
        is_default: false,
        locals: BTreeMap::new(),
        read: Read::default(),
    };
    let mut cursor = root.walk();
    let statements: Vec<Node<'_>> = root.named_children(&mut cursor).collect();
    for statement in &statements {
        script.learn(*statement);
    }
    for statement in &statements {
        if statement.kind() == "export_statement" {
            script.export(*statement);
        }
    }
    for node in nodes(root) {
        let found = variants_of(source, node);
        if !found.is_empty() {
            let holder = std::iter::successors(node.parent(), Node::parent)
                .find(|outer| outer.kind() == "variable_declarator")
                .and_then(|outer| outer.child_by_field_name("name"));
            let name = holder.map_or("", |it| text(source, it)).to_owned();
            let lists = &mut script.read.variants;
            let list = lists.entry(name).or_insert((BTreeSet::new(), line(node)));
            list.0.extend(found);
        }
    }
    let is_common = |node: &Node<'_>| {
        node.kind() == "member_expression" && matches!(text(source, *node), "module.exports")
    };
    if root.has_error() {
        script.read.unread = Some(BROKEN);
    } else if script.read.parts.is_empty() && nodes(root).iter().any(is_common) {
        script.read.unread = Some(COMMON_JS);
    }
    script.read
}

fn tree_parts(
    source: &str,
    grammar: &tree_sitter::Language,
    lang: Lang,
    part: impl Fn(Node<'_>) -> Option<(String, u32, String)>,
) -> Read {
    let Some(tree) = parse(source, grammar) else {
        return Read {
            unread: Some(BROKEN),
            ..Read::default()
        };
    };
    let parts = nodes(tree.root_node()).into_iter().filter_map(part);
    let parts = parts.map(|(name, line, use_line)| Part {
        name,
        lang,
        line,
        use_line,
        is_declared: true,
        from: None,
    });
    Read {
        parts: parts.collect(),
        unread: tree.root_node().has_error().then_some(BROKEN),
        ..Read::default()
    }
}

/// A public class whose superclass is a widget.
fn dart(source: &str) -> Read {
    tree_parts(
        source,
        &tree_sitter_dart::LANGUAGE.into(),
        Lang::Dart,
        |node| {
            if node.kind() != "class_declaration" {
                return None;
            }
            let name = text(source, node.child_by_field_name("name")?);
            let above = node.child_by_field_name("superclass")?;
            let widget = above.child_by_field_name("type")?;
            let widget = text(source, widget).split('<').next().unwrap_or_default();
            (!name.starts_with('_') && widget.trim_end().ends_with("Widget"))
                .then(|| (name.to_owned(), line(node), comment_above(source, node)))
        },
    )
}

/// A struct that conforms to `View`.
fn swift(source: &str) -> Read {
    tree_parts(source, &grammar(SupportLang::Swift), Lang::Swift, |node| {
        if node.kind() != "class_declaration" || !has_word(node, "struct") {
            return None;
        }
        let name = text(source, node.child_by_field_name("name")?);
        let mut cursor = node.walk();
        let is_view = node
            .named_children(&mut cursor)
            .any(|child| child.kind() == "inheritance_specifier" && text(source, child) == "View");
        let mut cursor = node.walk();
        let is_private = node
            .named_children(&mut cursor)
            .any(|child| child.kind() == "modifiers" && text(source, child).contains("private"));
        (is_view && !is_private).then(|| (name.to_owned(), line(node), comment_above(source, node)))
    })
}
