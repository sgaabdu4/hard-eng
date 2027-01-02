//! Only the library styles its parts: a rule outside it that changes how a part looks blocks.

use crate::design_imports::{ALL, Module, Target, Tree};
use crate::design_library::under;
use crate::design_parts::{self as parts, ending, grammar, line, nodes, parse, script, text};
use crate::git::{self, Change};
use crate::git_renames::Renames;
use crate::report::Location;
use crate::work::CheckError;
use ast_grep_language::SupportLang;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::Node;

const RULE: &str = "part-style";
const REMEDY: &str =
    "Only the library styles its parts: add a kind to the part, or use a kind that exists";
/// Parts whose job is the place of other parts, so a style on them is layout.
const LAYOUT: [&str; 17] = [
    "Box",
    "Center",
    "Col",
    "Column",
    "Container",
    "Flex",
    "Grid",
    "Group",
    "HStack",
    "Inline",
    "Layout",
    "Row",
    "Section",
    "Spacer",
    "Stack",
    "VStack",
    "View",
];
const JOINERS: [&str; 5] = ["cn", "clsx", "cva", "cx", "classNames"];
const MARKUP: [&str; 4] = ["vue", "svelte", "astro", "html"];

/// Whether a property changes how a part looks, and not only where it stands.
fn is_paint(property: &str) -> bool {
    let mut name = String::new();
    for letter in property.chars() {
        if letter.is_ascii_uppercase() {
            name.push('-');
        }
        name.push(letter.to_ascii_lowercase());
    }
    let families = [
        "background",
        "padding",
        "border",
        "outline",
        "font-",
        "text-decoration",
    ];
    let single = [
        "color",
        "font",
        "letter-spacing",
        "line-height",
        "text-transform",
        "box-shadow",
        "text-shadow",
    ];
    single.contains(&name.as_str())
        || families.iter().any(|family| name.starts_with(family))
            && !matches!(name.as_str(), "border-collapse" | "border-spacing")
}

fn listed(properties: &BTreeSet<String>) -> String {
    let mut shown: Vec<&str> = properties.iter().take(3).map(String::as_str).collect();
    if properties.len() > shown.len() {
        shown.push("more");
    }
    shown.join(", ")
}

/// One rule of a style sheet, for each class that it styles.
struct Painted {
    class: String,
    /// Each property that changes the look, with its line.
    declarations: Vec<(String, u32)>,
}

/// The classes of the element that a selector styles.
fn subject<'a>(source: &'a str, node: Node<'_>, found: &mut Vec<&'a str>) {
    let mut cursor = node.walk();
    let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
    match node.kind() {
        "class_selector" => {
            for child in children {
                if child.kind() == "class_name" {
                    found.push(text(source, child));
                } else {
                    subject(source, child, found);
                }
            }
        }
        "pseudo_class_selector"
        | "pseudo_element_selector"
        | "attribute_selector"
        | "id_selector" => {
            if let Some(first) = children.first()
                && first.kind().ends_with("_selector")
            {
                subject(source, *first, found);
            }
        }
        "descendant_selector"
        | "child_selector"
        | "sibling_selector"
        | "adjacent_sibling_selector" => {
            if let Some(last) = children.last() {
                subject(source, *last, found);
            }
        }
        _ => {}
    }
}

/// The rules of a style sheet that change a look, and whether the sheet is read in full.
fn painted(source: &str) -> (Vec<Painted>, bool) {
    let Some(tree) = parse(source, &grammar(SupportLang::Css)) else {
        return (Vec::new(), false);
    };
    let is_whole = !tree.root_node().has_error();
    let mut found = Vec::new();
    for rule in nodes(tree.root_node()) {
        // A rule around a fault can hold other rules, so only the rule with the fault is left out.
        let is_broken = || {
            let mut cursor = rule.walk();
            let mut parts = rule.named_children(&mut cursor);
            parts.any(|part| part.kind() != "block" && part.has_error())
        };
        if rule.kind() != "rule_set" || is_broken() {
            continue;
        }
        let mut cursor = rule.walk();
        let children: Vec<Node<'_>> = rule.named_children(&mut cursor).collect();
        let mut declarations = Vec::new();
        for block in children.iter().filter(|child| child.kind() == "block") {
            let mut inner = block.walk();
            for one in block.named_children(&mut inner) {
                let property = (one.kind() == "declaration")
                    .then(|| one.named_child(0))
                    .flatten()
                    .map(|name| text(source, name));
                if let Some(property) = property.filter(|name| is_paint(name)) {
                    declarations.push((property.to_owned(), line(one)));
                }
            }
        }
        if declarations.is_empty() {
            continue;
        }
        let mut classes = Vec::new();
        for list in children.iter().filter(|child| child.kind() == "selectors") {
            let mut inner = list.walk();
            for selector in list.named_children(&mut inner) {
                subject(source, selector, &mut classes);
            }
        }
        classes.sort_unstable();
        classes.dedup();
        found.extend(classes.into_iter().map(|class| Painted {
            class: class.to_owned(),
            declarations: declarations.clone(),
        }));
    }
    (found, is_whole)
}

fn is_module_sheet(path: &str) -> bool {
    path.ends_with(".module.css")
}

fn is_tsx(path: &str) -> bool {
    matches!(ending(path), "tsx" | "jsx" | "js") && !parts::is_aside(path)
}

/// The attribute of an element, as its name and its value.
fn attributes<'a, 't>(source: &'a str, element: Node<'t>) -> Vec<(&'a str, Node<'t>)> {
    let mut cursor = element.walk();
    element
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "jsx_attribute")
        .filter_map(|child| {
            let name = text(source, child.named_child(0)?);
            let mut value = child.named_child(1)?;
            if value.kind() == "jsx_expression" {
                value = value.named_child(0)?;
            }
            Some((name, value))
        })
        .collect()
}

fn elements<'t>(root: Node<'t>) -> impl Iterator<Item = Node<'t>> {
    nodes(root).into_iter().filter(|node| {
        matches!(
            node.kind(),
            "jsx_opening_element" | "jsx_self_closing_element"
        )
    })
}

/// The class names that are written out in a value.
fn words<'a>(source: &'a str, value: Node<'_>) -> Vec<&'a str> {
    nodes(value)
        .into_iter()
        .filter(|node| node.kind() == "string_fragment")
        .flat_map(|node| text(source, node).split_whitespace())
        .collect()
}

/// The class names that the elements and the joiners of one script file write out.
fn classes_of(path: &str, source: &str, on_host_only: bool) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let Some(tree) = script(path).and_then(|grammar| parse(source, &grammar)) else {
        return found;
    };
    for element in elements(tree.root_node()) {
        let name = element
            .child_by_field_name("name")
            .map_or("", |name| text(source, name));
        let is_host = name.starts_with(|c: char| c.is_ascii_lowercase()) && !name.contains('.');
        if on_host_only && !is_host {
            continue;
        }
        for (attribute, value) in attributes(source, element) {
            if attribute == "className" || attribute == "class" {
                found.extend(words(source, value).into_iter().map(str::to_owned));
            }
        }
    }
    if on_host_only {
        return found;
    }
    for call in nodes(tree.root_node()) {
        let callee = call.child_by_field_name("function");
        if call.kind() == "call_expression"
            && callee.is_some_and(|callee| JOINERS.contains(&text(source, callee)))
        {
            found.extend(words(source, call).into_iter().map(str::to_owned));
        }
    }
    found
}

/// The class names on the elements of a markup file.
fn markup_classes(source: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let Some(tree) = parse(source, &grammar(SupportLang::Html)) else {
        return found;
    };
    for node in nodes(tree.root_node()) {
        if node.kind() != "attribute" {
            continue;
        }
        let parts = nodes(node);
        let is_class = parts
            .iter()
            .any(|part| part.kind() == "attribute_name" && text(source, *part) == "class");
        if is_class {
            found.extend(
                parts
                    .iter()
                    .filter(|part| part.kind() == "attribute_value")
                    .flat_map(|part| text(source, *part).split_whitespace())
                    .map(str::to_owned),
            );
        }
    }
    found
}

struct Judge<'a, 't> {
    tree: &'a Tree<'t>,
    library: &'a [String],
    added: BTreeMap<String, BTreeSet<u32>>,
    findings: Vec<Location>,
    /// The notes of what is not judged.
    notes: BTreeSet<String>,
    /// The module sheets and classes that have their finding.
    reported: BTreeSet<(String, String)>,
}

impl Judge<'_, '_> {
    fn is_added(&self, file: &str, at: u32) -> bool {
        self.added
            .get(file)
            .is_some_and(|lines| lines.contains(&at))
    }

    fn find(&mut self, file: &str, at: u32, message: String) {
        self.findings.push(Location {
            file: file.to_owned(),
            line: Some(at),
            rule: Some(RULE.to_owned()),
            message: Some(message),
        });
    }

    fn sheet(&mut self, file: &str) -> Vec<Painted> {
        let read = (self.tree.read)(file).map(|source| painted(&source));
        let (found, is_whole) = read.unwrap_or_default();
        if !is_whole {
            self.notes
                .insert(format!("{file} (the style sheet is not read in full)"));
        }
        found
    }

    /// The name of the part, when the element is one of the library.
    fn part<'n>(&self, path: &str, module: &'n Module, element: &'n str) -> Option<&'n str> {
        let (root, member) = element.split_once('.').unwrap_or((element, ""));
        let import = module.imports.iter().find(|import| import.local == root)?;
        let Target::Files(files) = self.tree.target(path, &import.spec) else {
            return None;
        };
        if !files.iter().any(|file| under(self.library, file)) {
            return None;
        }
        let name = match import.name.as_str() {
            ALL if !member.is_empty() => member,
            ALL | "default" => root,
            name => name,
        };
        (name.starts_with(|c: char| c.is_ascii_uppercase()) && !LAYOUT.contains(&name))
            .then_some(name)
    }

    fn inline(&mut self, path: &str, source: &str, part: &str, value: Node<'_>) {
        if value.kind() != "object" {
            if self.is_added(path, line(value)) {
                self.notes.insert(format!(
                    "{path}:{} (the style of the part {part} is not written out)",
                    line(value)
                ));
            }
            return;
        }
        let mut cursor = value.walk();
        let mut changed = BTreeSet::new();
        let mut first = None;
        for one in value.named_children(&mut cursor) {
            let key = match one.kind() {
                "pair" => one.child_by_field_name("key"),
                "shorthand_property_identifier" => Some(one),
                _ => None,
            };
            let Some(key) = key else {
                continue;
            };
            let key = text(source, key).trim_matches(['"', '\'']);
            if is_paint(key) && self.is_added(path, line(one)) {
                changed.insert(key.to_owned());
                first.get_or_insert(line(one));
            }
        }
        if let Some(at) = first {
            let changed = listed(&changed);
            let message = format!("this style changes {changed} of the part {part}. {REMEDY}");
            self.find(path, at, message);
        }
    }

    /// A class of a module sheet that is handed to a part.
    fn handed(&mut self, path: &str, module: &Module, source: &str, part: &str, value: Node<'_>) {
        for node in nodes(value) {
            let (field, is_named) = match node.kind() {
                "member_expression" => ("property", true),
                "subscript_expression" => ("index", false),
                _ => continue,
            };
            let object = node.child_by_field_name("object");
            let Some(object) = object.map(|object| text(source, object)) else {
                continue;
            };
            let Some(key) = node.child_by_field_name(field) else {
                continue;
            };
            if !is_named && key.kind() != "string" {
                continue;
            }
            let class = text(source, key).trim_matches(['"', '\'']);
            let Some(import) = module.imports.iter().find(|import| import.local == object) else {
                continue;
            };
            let spec = &import.spec;
            if !spec.ends_with(".css") && !spec.ends_with(".scss") {
                continue;
            }
            let found = self.sheet_of(path, spec);
            let Some(sheet) = found.filter(|sheet| is_module_sheet(sheet)) else {
                if self.is_added(path, line(node)) {
                    self.notes
                        .insert(format!("{spec} of {path} (the style sheet is not read)"));
                }
                continue;
            };
            self.module_class(path, line(node), part, &sheet, class);
        }
    }

    /// The style sheet that an import of a script names.
    fn sheet_of(&self, path: &str, spec: &str) -> Option<String> {
        if spec.starts_with('.') {
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            let found = crate::covered::walked(folder, spec)?;
            return self.tree.files.contains(&found).then_some(found);
        }
        let end = spec.split_once('/').map_or(spec, |(_, end)| end);
        let end = format!("/{end}");
        let mut found = self.tree.files.iter().filter(|file| file.ends_with(&end));
        let one = found.next()?;
        found.next().is_none().then(|| one.clone())
    }

    fn module_class(&mut self, path: &str, used: u32, part: &str, sheet: &str, class: &str) {
        if under(self.library, sheet) {
            return;
        }
        let key = (sheet.to_owned(), class.to_owned());
        let rules = self.sheet(sheet);
        for rule in rules.iter().filter(|rule| rule.class == class) {
            let new: Vec<&(String, u32)> = rule
                .declarations
                .iter()
                .filter(|(_, at)| self.is_added(sheet, *at))
                .collect();
            let (file, at) = match new.first() {
                Some((_, at)) => (sheet, *at),
                None if self.is_added(path, used) => (path, used),
                None => continue,
            };
            if !self.reported.insert(key.clone()) {
                return;
            }
            let properties = rule.declarations.iter().map(|(name, _)| name.clone());
            let changed = listed(&properties.collect());
            let message = format!(
                "the style {class} changes {changed} of the part {part} in {path}. {REMEDY}"
            );
            self.find(file, at, message);
            return;
        }
    }

    fn script_file(&mut self, path: &str) {
        let home = self.tree.home(path);
        let package = self.tree.packages.get(home);
        if package.is_some_and(|package| package.needs.contains_key("react-native")) {
            return;
        }
        let Some(source) = (self.tree.read)(path) else {
            return;
        };
        let Some(tree) = script(path).and_then(|grammar| parse(&source, &grammar)) else {
            return;
        };
        let module = Module::read(path, &source);
        for element in elements(tree.root_node()) {
            let Some(name) = element.child_by_field_name("name") else {
                continue;
            };
            let Some(part) = self.part(path, &module, text(&source, name)) else {
                continue;
            };
            for (attribute, value) in attributes(&source, element) {
                match attribute {
                    "style" => self.inline(path, &source, part, value),
                    "className" => self.handed(path, &module, &source, part, value),
                    _ => {}
                }
            }
        }
    }

    /// Each class that a sheet of the library styles and a part of the library puts on an element.
    fn owned(&mut self) -> BTreeMap<String, (String, String)> {
        let files: Vec<String> = self
            .tree
            .files
            .iter()
            .filter(|file| under(self.library, file))
            .cloned()
            .collect();
        let mut styled = BTreeSet::new();
        for file in files.iter().filter(|file| ending(file) == "css") {
            if !is_module_sheet(file) {
                styled.extend(self.sheet(file).into_iter().map(|rule| rule.class));
            }
        }
        let mut owned = BTreeMap::new();
        if styled.is_empty() {
            return owned;
        }
        for file in files.iter().filter(|file| is_tsx(file)) {
            let Some(source) = (self.tree.read)(file) else {
                continue;
            };
            let read = parts::read(file, &source);
            let first = read.and_then(|read| read.parts.into_iter().next());
            let Some(part) = first else {
                continue;
            };
            for class in classes_of(file, &source, false) {
                if styled.contains(&class) {
                    owned.insert(class, (part.name.clone(), file.clone()));
                }
            }
        }
        owned
    }

    /// The file outside the library that puts the class on an element of its own.
    fn own_use(&self, class: &str) -> Option<String> {
        let outside = self.tree.files.iter();
        let found = outside
            .filter(|file| !under(self.library, file))
            .filter(|file| is_tsx(file) || MARKUP.contains(&ending(file)))
            .find(|file| {
                let Some(source) = (self.tree.read)(file) else {
                    return false;
                };
                source.contains(class)
                    && if is_tsx(file) {
                        classes_of(file, &source, true).contains(class)
                    } else {
                        markup_classes(&source).contains(class)
                    }
            });
        found.cloned()
    }

    /// The new rules of the changed global sheets that style a class of a part.
    fn global(&mut self, sheets: &[String]) {
        let mut new = Vec::new();
        for sheet in sheets {
            for rule in self.sheet(sheet) {
                let first = rule
                    .declarations
                    .iter()
                    .find(|(_, at)| self.is_added(sheet, *at));
                if let Some((_, at)) = first {
                    new.push((sheet, *at, rule));
                }
            }
        }
        if new.is_empty() {
            return;
        }
        let owned = self.owned();
        for (sheet, at, rule) in new {
            let class = &rule.class;
            let Some((part, file)) = owned.get(class) else {
                continue;
            };
            if let Some(user) = self.own_use(class) {
                self.notes.insert(format!(
                    "{sheet}:{at} (the project puts the class {class} on its own elements, as in {user})"
                ));
                continue;
            }
            let properties = rule.declarations.iter().map(|(name, _)| name.clone());
            let changed = listed(&properties.collect());
            let message = format!(
                "the rule for .{class} changes {changed} of the part {part} ({file}). {REMEDY}"
            );
            self.find(sheet, at, message);
        }
    }
}

#[derive(Default)]
pub(crate) struct Styled {
    pub findings: Vec<Location>,
    pub unjudged: Vec<String>,
    /// The base texts of the changed files that were read here.
    pub before: BTreeMap<String, Option<String>>,
}

/// What the change adds to the looks of the parts from outside the library, and what is not judged.
pub(crate) fn judge(
    root: &Path,
    base: &str,
    now: Option<&str>,
    changes: &[Change],
    library: &[String],
    tree: &Tree<'_>,
    renames: &Renames<'_>,
) -> Result<Styled, CheckError> {
    if library.is_empty() {
        return Ok(Styled::default());
    }
    let is_style = |path: &str| {
        !under(library, path) && (is_tsx(path) || matches!(ending(path), "css" | "scss" | "less"))
    };
    let (added, texts) = git::added_lines_keeping(root, base, changes, is_style, |_| true)?;
    let mut lines: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    for one in added.lines {
        lines.entry(one.path).or_default().insert(one.line);
    }
    // A file that only got another path has no new line.
    let new: BTreeSet<&str> = lines.keys().map(String::as_str).collect();
    if let Some(now) = now
        && changes.iter().any(|change| change.deleted)
        && !new.is_empty()
    {
        for (path, (old, before)) in renames.with_texts(now, &new)? {
            // The library may style its parts, so what leaves it is new outside.
            if under(library, &old) {
                continue;
            }
            let Some((before, text)) = before.zip((tree.read)(&path)) else {
                continue;
            };
            let added = git::inserted(&before, &text).into_iter();
            lines.insert(path, added.map(|(line, _)| line).collect());
        }
        lines.retain(|_, added| !added.is_empty());
    }
    let mut judge = Judge {
        tree,
        library,
        added: lines,
        findings: Vec::new(),
        notes: BTreeSet::new(),
        reported: BTreeSet::new(),
    };
    let changed: Vec<String> = judge.added.keys().cloned().collect();
    let mut scripts: BTreeSet<String> = changed
        .iter()
        .filter(|path| is_tsx(path))
        .cloned()
        .collect();
    // A new rule of a module sheet can reach a part from a script that did not change.
    let modules: Vec<&str> = changed
        .iter()
        .filter(|path| is_module_sheet(path))
        .filter_map(|path| path.rsplit('/').next())
        .collect();
    if !modules.is_empty() {
        let users = tree.files.iter().filter(|path| {
            !under(library, path)
                && is_tsx(path)
                && (tree.read)(path)
                    .is_some_and(|source| modules.iter().any(|name| source.contains(name)))
        });
        scripts.extend(users.cloned());
    }
    for path in &scripts {
        judge.script_file(path);
    }
    let sheets: Vec<String> = changed
        .iter()
        .filter(|path| ending(path) == "css" && !is_module_sheet(path))
        .cloned()
        .collect();
    judge.global(&sheets);
    for path in changed
        .iter()
        .filter(|path| matches!(ending(path), "scss" | "less"))
    {
        judge.notes.insert(format!(
            "{path} (no parser for its style language is built in)"
        ));
    }
    judge
        .findings
        .sort_by(|one, two| (&one.file, one.line).cmp(&(&two.file, two.line)));
    let before = texts
        .into_iter()
        .filter_map(|(path, text)| Some((path, Some(text.before?))));
    Ok(Styled {
        findings: judge.findings,
        unjudged: judge.notes.into_iter().collect(),
        before: before.collect(),
    })
}
