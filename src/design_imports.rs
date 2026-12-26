//! What one source file of an app imports and draws, and which files an import names.

use crate::design_parts::{ending, grammar, nodes, parse, parse_script, script, text};
use ast_grep_language::SupportLang;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

pub(crate) const ALL: &str = "*";
const DEFAULT: &str = "default";
const ENDINGS: [&str; 11] = [
    "tsx", "ts", "jsx", "js", "mts", "mjs", "cjs", "cts", "svelte", "astro", "vue",
];
const ASSETS: [&str; 17] = [
    "css", "scss", "sass", "less", "svg", "png", "jpg", "jpeg", "webp", "gif", "ico", "avif",
    "json", "woff", "woff2", "ttf", "mp4",
];
/// Names that a host or a runtime gives, so no file of the project stands behind them.
const GIVEN: [&str; 22] = [
    "react",
    "react-dom",
    "next",
    "$app",
    "$env",
    "$service-worker",
    "assert",
    "buffer",
    "child_process",
    "crypto",
    "events",
    "fs",
    "http",
    "https",
    "net",
    "os",
    "path",
    "stream",
    "url",
    "util",
    "zlib",
    "querystring",
];
/// Elements that show nothing by themselves.
const QUIET: [&str; 10] = [
    "html", "head", "body", "meta", "link", "title", "base", "script", "style", "slot",
];

pub(crate) struct Import {
    pub local: String,
    pub name: String,
    pub spec: String,
}

#[derive(Default)]
pub(crate) struct Module {
    pub imports: Vec<Import>,
    /// Sources that are loaded for what they do, or by a call with their name.
    pub effects: Vec<String>,
    /// The name that is handed on, the name in the source, and the source.
    pub handed: Vec<(String, String, String)>,
    pub stars: Vec<String>,
    pub declared: BTreeSet<String>,
    pub used: BTreeSet<String>,
    /// Whether an element of the host, such as `div`, is in the file.
    pub draws: bool,
    /// The names of the parts that stand as elements.
    pub rendered: BTreeSet<String>,
    pub unread: Option<String>,
}

fn unquoted(text: &str) -> String {
    text.trim_matches(['"', '\'', '`']).to_owned()
}

fn has_word(node: Node<'_>, word: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|child| child.kind() == word)
}

fn field<'a>(source: &'a str, node: Node<'_>, name: &str) -> Option<&'a str> {
    node.child_by_field_name(name).map(|it| text(source, it))
}

impl Module {
    fn element(&mut self, name: &str) {
        let root = name.split('.').next().unwrap_or(name);
        if name.contains(':') || root.is_empty() {
        } else if name.contains('.') || root.starts_with(|c: char| c.is_uppercase()) {
            if root != "Fragment" {
                self.rendered.insert(root.to_owned());
                self.used.insert(root.to_owned());
            }
        } else if !QUIET.contains(&name) && name != "template" {
            self.draws = true;
        }
    }

    fn import(&mut self, source: &str, statement: Node<'_>) {
        let Some(spec) = field(source, statement, "source").map(unquoted) else {
            self.unread = Some("an import in a form that is not read".into());
            return;
        };
        if has_word(statement, "type") {
            return;
        }
        let before = self.imports.len();
        let mut add = |local: &str, name: &str| {
            self.imports.push(Import {
                local: local.to_owned(),
                name: name.to_owned(),
                spec: spec.clone(),
            });
        };
        let mut is_only_types = false;
        for node in nodes(statement) {
            match node.kind() {
                "import_clause" => {
                    let mut cursor = node.walk();
                    for child in node.named_children(&mut cursor) {
                        if child.kind() == "identifier" {
                            add(text(source, child), DEFAULT);
                        }
                    }
                }
                "namespace_import" => {
                    if let Some(local) = node.named_child(0) {
                        add(text(source, local), ALL);
                    }
                }
                "import_specifier" => {
                    if has_word(node, "type") {
                        is_only_types = true;
                    } else if let Some(name) = field(source, node, "name") {
                        let local = field(source, node, "alias").unwrap_or(name);
                        add(local, &unquoted(name));
                    }
                }
                _ => {}
            }
        }
        if self.imports.len() == before && !is_only_types {
            self.effects.push(spec);
        }
    }

    fn export(&mut self, source: &str, statement: Node<'_>, listed: &mut Vec<(String, String)>) {
        if has_word(statement, "type") {
            return;
        }
        let spec = field(source, statement, "source").map(unquoted);
        if has_word(statement, "default") {
            self.declared.insert(DEFAULT.to_owned());
        }
        if let Some(declaration) = statement.child_by_field_name("declaration") {
            let mut names = vec![declaration];
            let mut cursor = declaration.walk();
            names.extend(declaration.named_children(&mut cursor));
            let names = names
                .into_iter()
                .filter_map(|one| field(source, one, "name"));
            self.declared.extend(names.map(str::to_owned));
        }
        if let Some(value) = statement.child_by_field_name("value")
            && value.kind() == "identifier"
        {
            listed.push((DEFAULT.to_owned(), text(source, value).to_owned()));
        }
        let mut cursor = statement.walk();
        for child in statement.named_children(&mut cursor) {
            match child.kind() {
                "export_clause" => {
                    let mut inner = child.walk();
                    for one in child.named_children(&mut inner) {
                        let Some(name) = field(source, one, "name").map(unquoted) else {
                            continue;
                        };
                        let shown = field(source, one, "alias").map(unquoted);
                        let shown = shown.unwrap_or_else(|| name.clone());
                        match &spec {
                            Some(spec) => self.handed.push((shown, name, spec.clone())),
                            None => listed.push((shown, name)),
                        }
                    }
                }
                "namespace_export" => {
                    if let (Some(name), Some(spec)) = (child.named_child(0), &spec) {
                        let name = unquoted(text(source, name));
                        self.handed.push((name, ALL.to_owned(), spec.clone()));
                    }
                }
                _ => {}
            }
        }
        if has_word(statement, "*")
            && let Some(spec) = spec
        {
            self.stars.push(spec);
        }
    }

    fn call(&mut self, source: &str, call: Node<'_>) {
        let callee = field(source, call, "function").unwrap_or_default();
        let given = call.child_by_field_name("arguments");
        let first = given.and_then(|it| it.named_child(0));
        let literal = first
            .filter(|it| {
                it.kind() == "string"
                    || it.kind() == "template_string" && !text(source, *it).contains("${")
            })
            .map(|it| unquoted(text(source, it)));
        match (callee, literal) {
            ("import" | "require", Some(spec)) => self.effects.push(spec),
            ("import" | "require", None) => {
                self.unread = Some("an import with a computed path".into());
            }
            ("import.meta.glob" | "require.context", _) => {
                self.unread = Some(format!("`{callee}`, which loads files by a pattern"));
            }
            (callee, Some(_)) if callee.ends_with("createElement") => self.draws = true,
            _ => {}
        }
    }

    fn script(&mut self, source: &str, grammar: &tree_sitter::Language) {
        let Some(tree) = parse_script(source, grammar) else {
            self.unread = Some("syntax that the grammar cannot read".into());
            return;
        };
        let root = tree.root_node();
        if root.has_error() {
            self.unread = Some("syntax that the grammar cannot read".into());
        }
        let mut listed = Vec::new();
        // The parts that the file makes from an element of the host, such as styled.main`...`.
        let mut made = Vec::new();
        let mut open = vec![root];
        while let Some(node) = open.pop() {
            match node.kind() {
                "import_statement" => {
                    self.import(source, node);
                    continue;
                }
                "export_statement" => self.export(source, node, &mut listed),
                "call_expression" => self.call(source, node),
                "jsx_opening_element" | "jsx_self_closing_element" => {
                    if let Some(name) = field(source, node, "name") {
                        self.element(name);
                    }
                }
                "variable_declarator" => {
                    let value = field(source, node, "value").unwrap_or_default();
                    let starts = ["styled.", "styled(\"", "styled('"];
                    if starts.iter().any(|start| value.starts_with(start)) {
                        made.extend(field(source, node, "name"));
                    }
                }
                "identifier" | "shorthand_property_identifier" => {
                    self.used.insert(text(source, node).to_owned());
                }
                _ => {}
            }
            let mut cursor = node.walk();
            open.extend(node.children(&mut cursor));
        }
        self.draws |= made.iter().any(|name| self.rendered.contains(*name));
        for (shown, local) in listed {
            match self.imports.iter().find(|import| import.local == local) {
                Some(import) => {
                    let step = (shown, import.name.clone(), import.spec.clone());
                    self.handed.push(step);
                }
                None => {
                    self.declared.insert(shown);
                }
            }
        }
    }

    /// The markup of a Svelte, Vue or Astro file, with the scripts that stand in it.
    fn markup(&mut self, source: &str, is_svelte: bool) {
        let Some(tree) = parse(source, &grammar(SupportLang::Html)) else {
            self.unread = Some("markup that the grammar cannot read".into());
            return;
        };
        let root = tree.root_node();
        if root.has_error() {
            self.unread = Some("markup that the grammar cannot read".into());
        }
        for node in nodes(root) {
            match node.kind() {
                "script_element" => {
                    let body = nodes(node).into_iter().find(|one| one.kind() == "raw_text");
                    if let Some(body) = body {
                        let language = tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into();
                        self.script(text(source, body), &language);
                    }
                }
                "tag_name" => {
                    let is_end = node.parent().is_some_and(|tag| tag.kind() == "end_tag");
                    let name = text(source, node);
                    if !is_end && !(is_svelte && name.starts_with("svelte:")) {
                        self.element(name);
                    }
                }
                "attribute_value" | "attribute_name" => {
                    let words = text(source, node)
                        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$')));
                    self.used.extend(words.map(str::to_owned));
                }
                _ => {}
            }
        }
    }

    pub(crate) fn read(path: &str, source: &str) -> Module {
        let mut module = Module::default();
        match ending(path) {
            "svelte" | "vue" => {
                module.declared.insert(DEFAULT.to_owned());
                module.markup(source, true);
            }
            "astro" => {
                module.declared.insert(DEFAULT.to_owned());
                let (front, rest) = front_matter(source);
                if let Some(front) = front {
                    module.script(front, &tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into());
                }
                match rest {
                    Some(rest) => module.markup(rest, false),
                    None => module.unread = Some("a front matter that does not end".into()),
                }
            }
            _ => match script(path) {
                Some(grammar) => module.script(source, &grammar),
                None => module.unread = Some("a file of a kind that is not read".into()),
            },
        }
        module
    }
}

/// The script between the two `---` lines of an Astro file, and the markup after it.
fn front_matter(source: &str) -> (Option<&str>, Option<&str>) {
    let trimmed = source.trim_start_matches(['\u{feff}', ' ', '\t', '\r', '\n']);
    let Some(body) = trimmed.strip_prefix("---") else {
        return (None, Some(source));
    };
    let mut at = 0;
    for line in body.split_inclusive('\n') {
        if at > 0 && line.trim_end() == "---" {
            return (body.get(..at), body.get(at + line.len()..));
        }
        at += line.len();
    }
    (None, None)
}

pub(crate) struct Package {
    pub name: String,
    /// The name and the version of each dependency of each kind.
    pub needs: BTreeMap<String, String>,
    manifest: Value,
}

/// The settings of the paths of one `tsconfig.json`, with what it extends.
#[derive(Default, Clone)]
struct Aliases {
    base: Option<String>,
    /// The pattern, and the targets from the folder that holds the settings.
    paths: Vec<(String, Vec<String>)>,
}

/// What an import names.
pub(crate) enum Target {
    Files(Vec<String>),
    /// A package from outside, or a file that holds no part.
    Outside,
    Unknown,
}

pub(crate) struct Tree<'a> {
    pub files: BTreeSet<String>,
    pub read: &'a dyn Fn(&str) -> Option<String>,
    pub packages: BTreeMap<String, Package>,
    aliases: std::cell::RefCell<BTreeMap<String, Aliases>>,
    page_endings: std::cell::RefCell<BTreeMap<String, Option<Vec<String>>>>,
}

/// Each folder above a path, the nearest first and the root, as an empty text, last.
pub(crate) fn folders_of(path: &str) -> Vec<&str> {
    let above = path
        .rmatch_indices('/')
        .filter_map(|(at, _)| path.get(..at));
    let mut found: Vec<&str> = above.collect();
    found.push("");
    found
}

pub(crate) fn join(folder: &str, rest: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in rest.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

/// The file that an entry of `exports` gives under its conditions.
fn chosen(mut entry: &Value) -> &Value {
    while entry.is_object() {
        let next = ["types", "svelte", "import", "default", "require"]
            .iter()
            .map(|one| &entry[*one])
            .find(|one| !one.is_null());
        let Some(next) = next else { break };
        entry = next;
    }
    entry
}

fn jsonc(text: &str) -> Option<Value> {
    jsonc_parser::parse_to_serde_value(text, &Default::default()).ok()
}

impl<'a> Tree<'a> {
    pub(crate) fn new(files: BTreeSet<String>, read: &'a dyn Fn(&str) -> Option<String>) -> Self {
        let mut packages = BTreeMap::new();
        for file in &files {
            let Some(folder) = file.strip_suffix("package.json") else {
                continue;
            };
            if !(folder.is_empty() || folder.ends_with('/')) {
                continue;
            }
            let manifest = read(file).and_then(|text| jsonc(&text)).unwrap_or_default();
            let tables = [
                "dependencies",
                "devDependencies",
                "peerDependencies",
                "optionalDependencies",
            ];
            let needs = tables
                .iter()
                .filter_map(|table| manifest[*table].as_object())
                .flatten()
                .map(|(name, version)| {
                    (
                        name.clone(),
                        version.as_str().unwrap_or_default().to_owned(),
                    )
                })
                .collect();
            let package = Package {
                name: manifest["name"].as_str().unwrap_or_default().to_owned(),
                needs,
                manifest,
            };
            packages.insert(folder.trim_end_matches('/').to_owned(), package);
        }
        Tree {
            files,
            read,
            packages,
            aliases: Default::default(),
            page_endings: Default::default(),
        }
    }

    pub(crate) fn page_endings(&self, folder: &str) -> Option<Vec<String>> {
        let held = self.page_endings.borrow().get(folder).cloned();
        held.unwrap_or_else(|| {
            let read = crate::design_pages::page_endings(self, folder);
            let mut kept = self.page_endings.borrow_mut();
            kept.insert(folder.to_owned(), read.clone());
            read
        })
    }

    /// The folder of the nearest `package.json` above a file.
    pub(crate) fn home<'p>(&self, path: &'p str) -> &'p str {
        let mut folders = folders_of(path).into_iter();
        folders
            .find(|folder| self.packages.contains_key(*folder))
            .unwrap_or("")
    }

    /// The file that a path without an ending, or with the ending of the built file, means.
    fn files_of(&self, path: &str) -> Vec<String> {
        if self.files.contains(path) {
            return vec![path.to_owned()];
        }
        let stem = [".js", ".mjs", ".cjs", ".jsx"]
            .iter()
            .find_map(|end| path.strip_suffix(end));
        let mut tried = Vec::new();
        for stem in [Some(path), stem].into_iter().flatten() {
            tried.extend(ENDINGS.iter().map(|end| format!("{stem}.{end}")));
        }
        let index = if path.is_empty() {
            "index".to_owned()
        } else {
            format!("{path}/index")
        };
        tried.extend(ENDINGS.iter().map(|end| format!("{index}.{end}")));
        tried.retain(|one| self.files.contains(one));
        tried
    }

    fn settings(&self, file: &str, depth: usize) -> Aliases {
        if let Some(found) = self.aliases.borrow().get(file) {
            return found.clone();
        }
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
        let value = (self.read)(file)
            .and_then(|text| jsonc(&text))
            .unwrap_or_default();
        let extends = match &value["extends"] {
            Value::String(one) => vec![one.clone()],
            Value::Array(many) => many
                .iter()
                .filter_map(|one| one.as_str().map(str::to_owned))
                .collect(),
            _ => Vec::new(),
        };
        let mut aliases = Aliases::default();
        for from in extends
            .iter()
            .filter(|one| one.starts_with('.') && depth < 8)
        {
            let Some(path) = join(folder, from) else {
                continue;
            };
            let found = [path.clone(), format!("{path}.json")]
                .into_iter()
                .find(|one| self.files.contains(one));
            if let Some(found) = found {
                let inherited = self.settings(&found, depth + 1);
                if inherited.base.is_some() {
                    aliases.base = inherited.base;
                }
                if !inherited.paths.is_empty() {
                    aliases.paths = inherited.paths;
                }
            }
        }
        let options = &value["compilerOptions"];
        if let Some(base) = options["baseUrl"].as_str() {
            aliases.base = join(folder, base);
        }
        if let Some(paths) = options["paths"].as_object() {
            let from = aliases.base.clone().unwrap_or_else(|| folder.to_owned());
            aliases.paths = paths
                .iter()
                .map(|(pattern, targets)| {
                    let targets = targets.as_array().into_iter().flatten();
                    let targets = targets
                        .filter_map(|one| join(&from, one.as_str()?))
                        .collect();
                    (pattern.clone(), targets)
                })
                .collect();
        }
        self.aliases
            .borrow_mut()
            .insert(file.to_owned(), aliases.clone());
        aliases
    }

    /// The files that the `paths` or the `baseUrl` of the nearest settings file give for a name.
    fn aliased(&self, from: &str, spec: &str) -> Option<Vec<String>> {
        let settings = folders_of(from).into_iter().find_map(|folder| {
            ["tsconfig.json", "jsconfig.json"]
                .iter()
                .filter_map(|name| join(folder, name))
                .find(|file| self.files.contains(file))
        })?;
        let aliases = self.settings(&settings, 0);
        let matched = aliases.paths.iter().filter_map(|(pattern, targets)| {
            let middle = match pattern.split_once('*') {
                Some((start, end)) => spec.strip_prefix(start)?.strip_suffix(end)?,
                None => (pattern == spec).then_some("")?,
            };
            Some((pattern.len(), middle, targets))
        });
        if let Some((_, middle, targets)) = matched.max_by_key(|found| found.0) {
            let targets = targets.iter().map(|target| target.replace('*', middle));
            return Some(targets.flat_map(|target| self.files_of(&target)).collect());
        }
        let found = self.files_of(&join(aliases.base.as_deref()?, spec)?);
        (!found.is_empty()).then_some(found)
    }

    /// The files of a package of this project that an import of its name means.
    fn member(&self, folder: &str, package: &Package, rest: &str) -> Vec<String> {
        let key = if rest.is_empty() {
            ".".to_owned()
        } else {
            format!("./{rest}")
        };
        let exports = &package.manifest["exports"];
        let entry = if exports.is_string() && rest.is_empty() {
            exports
        } else {
            chosen(&exports[&key])
        };
        let mut tried: Vec<String> = entry.as_str().map(str::to_owned).into_iter().collect();
        // A pattern such as "./*": "./src/components/*.tsx". The one with the longest start counts.
        let patterns = exports.as_object().into_iter().flatten();
        let matched = patterns.filter_map(|(pattern, target)| {
            let (start, end) = pattern.split_once('*')?;
            let middle = key.strip_prefix(start)?.strip_suffix(end)?;
            Some((start.len(), middle, target))
        });
        if tried.is_empty()
            && let Some((_, middle, target)) = matched.max_by_key(|found| found.0)
        {
            let target = chosen(target).as_str();
            tried.extend(target.map(|target| target.replace('*', middle)));
        }
        if rest.is_empty() {
            let fields = ["svelte", "types", "module", "main"];
            let named = fields
                .iter()
                .filter_map(|one| package.manifest[*one].as_str());
            tried.extend(named.map(str::to_owned));
            tried.extend(["src/index".to_owned(), "index".to_owned()]);
        } else {
            tried.extend([rest.to_owned(), format!("src/{rest}")]);
        }
        tried
            .iter()
            .filter_map(|one| join(folder, one))
            .map(|path| self.files_of(&path))
            .find(|found| !found.is_empty())
            .unwrap_or_default()
    }

    pub(crate) fn target(&self, from: &str, spec: &str) -> Target {
        let spec = spec.split('?').next().unwrap_or(spec);
        let end = spec.rsplit('/').next().map_or("", ending);
        let virtual_names = ["node:", "bun:", "astro:", "virtual:"];
        if ASSETS.contains(&end) || virtual_names.iter().any(|one| spec.starts_with(one)) {
            return Target::Outside;
        }
        let found = |files: Vec<String>| {
            if files.is_empty() {
                Target::Unknown
            } else {
                Target::Files(files)
            }
        };
        if spec.starts_with('.') {
            let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
            return join(folder, spec).map_or(Target::Unknown, |path| found(self.files_of(&path)));
        }
        if let Some(files) = self.aliased(from, spec) {
            return found(files);
        }
        if let Some(rest) = spec.strip_prefix("$lib")
            && let Some(path) = join(self.home(from), &format!("src/lib{rest}"))
        {
            return found(self.files_of(&path));
        }
        let parts = if spec.starts_with('@') { 2 } else { 1 };
        let name: Vec<&str> = spec.split('/').take(parts).collect();
        let name = name.join("/");
        let own = self
            .packages
            .iter()
            .find(|(_, package)| package.name == name);
        if let Some((folder, package)) = own {
            let rest = spec.strip_prefix(&name).unwrap_or_default();
            return found(self.member(folder, package, rest.trim_start_matches('/')));
        }
        let version = folders_of(from)
            .into_iter()
            .filter_map(|folder| self.packages.get(folder))
            .find_map(|package| package.needs.get(&name));
        let is_local = |version: &String| {
            ["workspace:", "file:", "link:", "portal:"]
                .iter()
                .any(|scheme| version.starts_with(scheme))
        };
        match version {
            Some(version) if !is_local(version) => Target::Outside,
            _ if GIVEN.contains(&name.as_str()) => Target::Outside,
            _ => Target::Unknown,
        }
    }
}
