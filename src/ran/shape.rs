//! What a script does when it loads, apart from what each of its functions does when it is called.

use super::functions::is_function;
use super::uses::{Use, Uses};
use crate::code::{all_children, below, children, field, tree};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use tree_sitter::Node;

type Words = BTreeSet<String>;

/// Syntax that is gone before the code runs.
const TYPES: [&str; 13] = [
    "abstract_method_signature",
    "ambient_declaration",
    "asserts_annotation",
    "function_signature",
    "implements_clause",
    "index_signature",
    "interface_declaration",
    "method_signature",
    "type_alias_declaration",
    "type_annotation",
    "type_arguments",
    "type_parameters",
    "type_predicate_annotation",
];
/// Syntax whose spaces and line ends are part of the value.
const EXACT: [&str; 5] = [
    "string",
    "template_string",
    "jsx_text",
    "regex",
    "html_character_reference",
];

const IMPORT: &str = "import_statement\u{2}";

/// Code with a hole for the body of each function in it.
#[derive(Debug, Default)]
struct Code {
    text: String,
    /// The first and the last line of each token.
    rows: Vec<(u32, u32)>,
    bodies: Vec<Body>,
    looks: Vec<Look>,
}

/// A file that the code asks for by its name when it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Look {
    Named(String),
    /// As such a name, and its file runs.
    Loads(String),
    /// A name that starts so.
    Starts(String),
    Any,
}

#[derive(Debug)]
struct Body {
    /// The first byte, with the bracket.
    place: usize,
    /// Its statements, without the brackets around them.
    bytes: Range<usize>,
    code: Code,
}

#[derive(Debug)]
struct Statement {
    code: Code,
    /// The names, when it only makes functions, which do nothing before a call.
    makes: Option<String>,
    is_exported: bool,
    /// An import that is not there only for what its file does.
    takes_names: bool,
}

#[derive(Debug)]
pub(super) struct Shape {
    statements: Vec<Statement>,
    words: Words,
    /// What each imported name stands for: the file as it is named, and the name there.
    taken: BTreeMap<String, String>,
    /// Whether an edit of a function can make Bun leave out an import, or take one back.
    is_unsure: bool,
    /// Where the text names a file only to import it.
    imports: Vec<Range<usize>>,
}

/// What an edit did to a script whose load does the same as before.
#[derive(Debug, Default)]
pub(super) struct Edit {
    /// The place of each function body that is another one now, in the old text.
    pub(super) bodies: Vec<usize>,
    /// The old place of each function body, or of the changed one around it, by its place in the new text.
    pub(super) places: BTreeMap<usize, usize>,
    pub(super) has_new_export: bool,
    /// A line that stayed has another number.
    pub(super) has_shift: bool,
    /// It takes one more name from a file that it imported before.
    pub(super) has_new_import: bool,
    /// The old lines of each line of the new text that stayed.
    pub(super) lines: BTreeMap<u32, BTreeSet<u32>>,
}

fn row(at: usize) -> u32 {
    u32::try_from(at + 1).unwrap_or(u32::MAX)
}

fn is_word(sign: char) -> bool {
    sign.is_alphanumeric() || matches!(sign, '_' | '$')
}

fn words(text: &str) -> Words {
    let words = text.split(|sign| !is_word(sign));
    words
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

struct Reader<'t> {
    text: &'t str,
    /// A tool can hand the types of a decorated class on to the code.
    keeps_types: bool,
}

impl<'t> Reader<'t> {
    fn said(&self, node: Node<'_>) -> &'t str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    fn is_left_out(&self, node: Node<'_>) -> bool {
        if node.kind() == "comment" {
            return !["@jsx", "@bun", "__PURE__", "__NO_SIDE_EFFECTS__"]
                .iter()
                .any(|word| self.said(node).contains(word));
        }
        if self.keeps_types {
            return false;
        }
        let is_type = |at: u32| node.child(at).is_some_and(|word| word.kind() == "type");
        match node.kind() {
            "import_statement" => is_type(1),
            "import_specifier" => is_type(0),
            "export_statement" => {
                is_type(1)
                    || field(node, "declaration").is_some_and(|made| TYPES.contains(&made.kind()))
            }
            "," => node
                .parent()
                .is_some_and(|list| list.kind() == "named_imports"),
            kind => TYPES.contains(&kind),
        }
    }

    fn token(&self, text: &str, node: Node<'_>, code: &mut Code) {
        code.text.push_str(text);
        code.text.push('\u{1}');
        code.rows
            .push((row(node.start_position().row), row(node.end_position().row)));
    }

    fn read(&self, node: Node<'_>, code: &mut Code) {
        if self.is_left_out(node) {
            return;
        }
        if !self.keeps_types
            && matches!(
                node.kind(),
                "as_expression" | "satisfies_expression" | "non_null_expression"
            )
        {
            if let Some(value) = node.named_child(0) {
                self.read(value, code);
            }
            return;
        }
        let children = all_children(node);
        if children.is_empty() {
            return self.token(self.said(node), node, code);
        }
        code.looks.extend(self.look(node));
        let body = is_function(node).then(|| field(node, "body")).flatten();
        code.text.push_str(node.kind());
        code.text.push('\u{2}');
        let mut at = node.start_byte();
        for child in children {
            self.gap(node, at..child.start_byte(), code);
            at = child.end_byte();
            if Some(child) == body {
                code.text.push('\u{3}');
                code.bodies.push(self.body(child));
            } else {
                self.read(child, code);
            }
        }
        self.gap(node, at..node.end_byte(), code);
        code.text.push('\u{4}');
    }

    /// Text that the grammar gives to no part of the node.
    fn gap(&self, node: Node<'_>, gap: Range<usize>, code: &mut Code) {
        let text = self.text.get(gap).unwrap_or_default();
        if !text.trim().is_empty() || EXACT.contains(&node.kind()) && !text.is_empty() {
            self.token(text, node, code);
        }
    }

    fn body(&self, node: Node<'_>) -> Body {
        let mut code = Code::default();
        self.read(node, &mut code);
        let inside: Vec<Node<'_>> = match node.kind() {
            "statement_block" => {
                let parts = all_children(node).into_iter();
                parts
                    .filter(|part| part.is_named() && !self.is_left_out(*part))
                    .collect()
            }
            _ => vec![node],
        };
        let first = inside.first().unwrap_or(&node);
        let last = inside.last().unwrap_or(&node);
        Body {
            place: node.start_byte(),
            bytes: first.start_byte()..last.end_byte(),
            code,
        }
    }

    fn statement(&self, node: Node<'_>) -> Statement {
        let mut code = Code::default();
        self.read(node, &mut code);
        let is_exported = node.kind() == "export_statement";
        let made = if is_exported {
            field(node, "declaration")
        } else {
            Some(node)
        };
        let is_plain = !all_children(node)
            .iter()
            .any(|part| matches!(part.kind(), "default" | "decorator"));
        Statement {
            makes: made.filter(|_| is_plain).and_then(|made| self.names(made)),
            code,
            is_exported,
            takes_names: false,
        }
    }

    fn look(&self, node: Node<'_>) -> Option<Look> {
        const CALLS: [&str; 8] = [
            "import",
            "require",
            "module.require",
            "require.resolve",
            "import.meta.resolve",
            "import.meta.resolveSync",
            "Bun.resolve",
            "Bun.resolveSync",
        ];
        if node.kind() == "export_statement" {
            let named = self.said(field(node, "source")?);
            return Some(Look::Named(named.trim_matches(['"', '\'']).to_owned()));
        }
        if node.kind() != "call_expression" {
            return None;
        }
        let called = field(node, "function").map(|called| self.said(called))?;
        if !CALLS.contains(&called) {
            return None;
        }
        let named = children(field(node, "arguments")?).first().copied()?;
        let said = self.said(named).trim_matches(['"', '\'', '`']);
        Some(match (named.kind(), said.split_once("${")) {
            ("string", _) | ("template_string", None) => match called {
                "import" | "require" | "module.require" => Look::Loads(said.to_owned()),
                _ => Look::Named(said.to_owned()),
            },
            ("template_string", Some((start, _))) => Look::Starts(start.to_owned()),
            _ => Look::Any,
        })
    }

    /// An import by the file that it loads, and what each of its names stands for.
    fn import(&self, node: Node<'_>) -> (Statement, BTreeMap<String, String>) {
        let mut code = Code::default();
        code.text.push_str(IMPORT);
        let mut taken = BTreeMap::new();
        let source = field(node, "source").map_or("", |source| self.said(source));
        let named = source.trim_matches(['"', '\'']);
        if !named.starts_with('.') {
            code.looks.push(Look::Named(named.to_owned()));
        }
        for part in children(node) {
            if part.kind() != "import_clause" {
                self.read(part, &mut code);
                continue;
            }
            for one in below(part) {
                let named = |name: &str| field(one, name).map(|name| self.said(name));
                let (name, there) = match one.kind() {
                    _ if self.is_left_out(one) => continue,
                    "import_specifier" => (named("alias").or(named("name")), named("name")),
                    "namespace_import" => {
                        (one.named_child(0).map(|name| self.said(name)), Some("*"))
                    }
                    "identifier" if one.parent() == Some(part) => {
                        (Some(self.said(one)), Some("default"))
                    }
                    _ => continue,
                };
                if let Some((name, there)) = name.zip(there) {
                    taken.insert(name.to_owned(), format!("{there} {source}"));
                }
            }
        }
        code.rows = vec![(row(node.start_position().row), row(node.end_position().row))];
        let import = Statement {
            code,
            makes: None,
            is_exported: false,
            takes_names: children(node)
                .iter()
                .any(|part| part.kind() != "string" && part.kind() != "import_attribute"),
        };
        (import, taken)
    }

    fn names(&self, node: Node<'_>) -> Option<String> {
        if matches!(
            node.kind(),
            "function_declaration" | "generator_function_declaration"
        ) {
            return Some(self.said(field(node, "name")?).to_owned());
        }
        if node.kind() != "lexical_declaration" {
            return None;
        }
        let parts = all_children(node).into_iter();
        let made = parts.filter(|part| part.kind() == "variable_declarator");
        let names: Vec<&str> = made
            .map(|made| {
                let name = field(made, "name").filter(|name| name.kind() == "identifier")?;
                field(made, "value").filter(|value| is_function(*value))?;
                Some(self.said(name))
            })
            .collect::<Option<_>>()?;
        (!names.is_empty()).then(|| names.join(" "))
    }
}

/// The name of a file in an import that runs it as code. One with attributes can take it as a text.
fn import(node: Node<'_>) -> Option<Range<usize>> {
    let named = match node.kind() {
        "import_statement" | "export_statement" => {
            let is_plain = !children(node)
                .iter()
                .any(|part| part.kind() == "import_attribute");
            field(node, "source").filter(|_| is_plain)?
        }
        "call_expression" => {
            field(node, "function").filter(|called| called.kind() == "import")?;
            let given = children(field(node, "arguments")?);
            let [named] = given.as_slice() else {
                return None;
            };
            Some(*named).filter(|named| named.kind() == "string")?
        }
        _ => return None,
    };
    Some(named.byte_range())
}

fn without(text: &str, mut gone: Vec<Range<usize>>) -> String {
    gone.sort_by_key(|range| range.start);
    let mut left = String::with_capacity(text.len());
    let mut at = 0;
    for range in gone {
        left.push_str(text.get(at..range.start).unwrap_or_default());
        let lines = text.get(range.start.max(at)..range.end).unwrap_or_default();
        left.extend(lines.chars().filter(|sign| *sign == '\n'));
        left.push(' ');
        at = at.max(range.end);
    }
    left.push_str(text.get(at..).unwrap_or_default());
    left
}

impl Shape {
    /// `None`: the grammar does not read the whole file.
    pub(super) fn read(file: &str, text: &str) -> Option<Shape> {
        let tree = tree(file, text)?;
        let root = tree.root_node();
        let reader = Reader {
            text,
            keeps_types: below(root).iter().any(|node| node.kind() == "decorator"),
        };
        let parts = all_children(root).into_iter();
        let (mut statements, mut imports) = (Vec::new(), Vec::new());
        for part in parts.filter(|part| !reader.is_left_out(*part)) {
            if part.kind() == "import_statement" {
                let (import, taken) = reader.import(part);
                imports.push((statements.len(), taken));
                statements.push(import);
            } else {
                statements.push(reader.statement(part));
            }
        }
        let is_left_out = |node: Node<'_>| reader.is_left_out(node);
        let uses = Uses::read(root, text, &is_left_out);
        // What a decorator hands on of the types is a use too.
        let mut is_unsure = reader.keeps_types && !imports.is_empty();
        for (place, taken) in &imports {
            let clause = statements.get_mut(*place).filter(|one| one.takes_names);
            let used = taken.keys().map(|name| uses.of(name)).max();
            if let Some(import) = clause {
                let used = used.unwrap_or(Use::None);
                is_unsure |= used == Use::Unsure;
                import.code.text.push_str(&format!("{used:?}"));
            }
        }
        statements.retain(|one| !one.code.text.is_empty());
        Some(Shape {
            statements,
            words: words(text),
            is_unsure,
            taken: imports.into_iter().flat_map(|(_, taken)| taken).collect(),
            imports: below(root).into_iter().filter_map(import).collect(),
        })
    }

    /// What the edit did, or `None` when the load of the script can do something else now.
    pub(super) fn edit(&self, now: &Shape) -> Option<Edit> {
        let mut edit = Edit::default();
        // A name that stands for something else now, or that stood for something else before it was imported.
        let is_other = |(name, there): (&String, &String)| match self.taken.get(name) {
            Some(before) => before != there,
            None => self.words.contains(name),
        };
        let is_gone = |name: &String| !now.taken.contains_key(name) && now.words.contains(name);
        if now.taken.iter().any(is_other) || self.taken.keys().any(is_gone) {
            return None;
        }
        edit.has_new_import = now.taken.keys().any(|name| !self.taken.contains_key(name));
        let mut before: BTreeMap<&str, (usize, &Statement)> = BTreeMap::new();
        let mut place = 0;
        for one in &self.statements {
            match &one.makes {
                Some(names) => {
                    if before.insert(names, (place, one)).is_some() {
                        return None;
                    }
                }
                None => place += 1,
            }
        }
        let mut fixed = self.statements.iter().filter(|one| one.makes.is_none());
        let mut place = 0;
        for one in &now.statements {
            let Some(names) = &one.makes else {
                place += 1;
                let old = fixed.next().filter(|old| old.code.text == one.code.text)?;
                old.code.compare(&one.code, &mut edit);
                continue;
            };
            let Some((old_place, old)) = before.remove(names.as_str()) else {
                // A name that stood here before meant something else then.
                if names.split(' ').any(|name| self.words.contains(name)) {
                    return None;
                }
                edit.has_new_export |= one.is_exported;
                continue;
            };
            if old.code.text != one.code.text || old_place != place {
                return None;
            }
            old.code.compare(&one.code, &mut edit);
        }
        let is_missed = |(names, (_, old)): (&&str, &(usize, &Statement))| {
            old.is_exported || names.split(' ').any(|name| now.words.contains(name))
        };
        if fixed.next().is_some() || before.iter().any(is_missed) {
            return None;
        }
        let is_changed = !edit.bodies.is_empty() || edit.has_new_import;
        edit.has_shift = edit.lines.iter().any(|(new, old)| !old.contains(new));
        (!(is_changed && (self.is_unsure || now.is_unsure))).then_some(edit)
    }

    /// The files that the code asks for by name, without that of each function body that `ran` refuses.
    pub(super) fn looks(&self, ran: &dyn Fn(usize) -> bool) -> Vec<&Look> {
        let mut found = Vec::new();
        for one in &self.statements {
            one.code.find_looks(ran, &mut found);
        }
        found
    }

    /// The text without each function body that `ran` refuses, and the same without the names in its imports.
    pub(super) fn left(&self, text: &str, ran: &dyn Fn(usize) -> bool) -> (String, String) {
        let mut gone = Vec::new();
        for one in &self.statements {
            one.code.gone(ran, &mut gone);
        }
        let named = gone.iter().chain(&self.imports).cloned().collect();
        (without(text, gone), without(text, named))
    }
}

impl Code {
    fn find_looks<'c>(&'c self, ran: &dyn Fn(usize) -> bool, found: &mut Vec<&'c Look>) {
        found.extend(&self.looks);
        for body in self.bodies.iter().filter(|body| ran(body.place)) {
            body.code.find_looks(ran, found);
        }
    }

    /// Both have the same text, so each token has its pair.
    fn compare(&self, now: &Code, edit: &mut Edit) {
        for (old, new) in self.rows.iter().zip(&now.rows) {
            for line in new.0..=new.1 {
                let same = old.0 + (line - new.0);
                edit.lines.entry(line).or_default().insert(same.min(old.1));
            }
        }
        for (old, new) in self.bodies.iter().zip(&now.bodies) {
            edit.places.insert(new.place, old.place);
            if old.code.text == new.code.text {
                old.code.compare(&new.code, edit);
            } else {
                edit.bodies.push(old.place);
                new.code.stand_in(old.place, edit);
            }
        }
    }

    fn stand_in(&self, place: usize, edit: &mut Edit) {
        for body in &self.bodies {
            edit.places.insert(body.place, place);
            body.code.stand_in(place, edit);
        }
    }

    fn gone(&self, ran: &dyn Fn(usize) -> bool, found: &mut Vec<Range<usize>>) {
        for body in &self.bodies {
            if ran(body.place) {
                body.code.gone(ran, found);
            } else {
                found.push(body.bytes.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Shape;

    /// The number of functions that an edit changed, or `None` when the load can do something else.
    fn edited(old: &str, new: &str) -> Option<usize> {
        let read = |text: &str| Shape::read("src/a.ts", text);
        Some(read(old)?.edit(&read(new)?)?.bodies.len())
    }

    #[test]
    fn a_comment_or_a_type_changes_no_code() {
        let old = "import { text } from \"./text.ts\";\n\nexport type Link = { a: string };\n\nexport const linkOf = (value: unknown): Link => {\n  return { a: text(value) };\n};\n";
        assert_eq!(edited(old, &format!("{old}// x\n")), Some(0));
        assert_eq!(
            edited(old, &old.replace("a: string", "a: string; b?: string")),
            Some(0)
        );
        assert_eq!(edited(old, &old.replace("text(value)", "text(1)")), Some(1));
        let call = format!("{old}/* @__PURE__ */ text(1);\n");
        assert_eq!(edited(&call, &call.replace("/* @__PURE__ */ ", "")), None);
        assert_eq!(edited(old, &old.replace("./text.ts", "./other.ts")), None);
    }

    #[test]
    fn a_name_in_an_import_counts_where_a_function_uses_it() {
        let old = "import { one, two } from \"./text.ts\";\n\nexport const f = () => one() + three;\nexport const g = () => two;\n";
        let with = |names: &str| old.replace("one, two", names);
        assert_eq!(edited(old, &with("two, one, four")), Some(0));
        assert_eq!(edited(old, &with("one").replace("=> two", "=> 2")), Some(1));
        assert_eq!(edited(old, &with("one as two, two as one")), None);
        assert_eq!(edited(old, &with("one, two, three")), None);
        assert_eq!(edited(old, &with("one")), None);
        assert_eq!(edited(old, &with("one, type two")), None);
        let unused = old.replace("one()", "1").replace("=> two", "=> 2");
        assert_eq!(edited(old, &unused), None);
        assert_eq!(
            edited(old, &old.replace("one, two }", "one, two }, four")),
            None
        );
    }

    #[test]
    fn an_import_that_bun_can_leave_out_is_a_part_of_the_load() {
        const TAKE: &str = "import { type Kind, mode } from \"./setup.ts\";\n";
        let with = |body: &str| format!("{TAKE}export const f = (o: Kind) => {body};\n");
        let sure = with("mode(o)");
        let types = with("o.a").replace(", mode", "");
        assert_eq!(edited(&sure, &with("mode(o, 1)")), Some(1));
        assert_eq!(edited(&sure, &types), None);
        assert_eq!(edited(&types, &sure), None);
        for body in ["o.mode", "\"mode\"", "((mode: number) => mode)(1)"] {
            assert_eq!(edited(&sure, &with(body)), None, "{body}");
            assert_eq!(edited(&with(body), &with("o.a")), None, "{body}");
        }
        for body in ["(o as typeof mode).a", "(o satisfies mode.Kind)"] {
            assert_eq!(edited(&sure, &with(body)), None, "{body}");
            assert_eq!(edited(&with(body), &with("o.a")), Some(1), "{body}");
        }
        let tag = with("<a />");
        let read = |text: &str| Shape::read("src/a.tsx", text);
        let to_tag = |old: &str, new: &str| Some(read(old)?.edit(&read(new)?).is_some());
        assert_eq!(to_tag(&tag, &with("o.a")), Some(false));
        assert_eq!(
            to_tag(&with("<b>{mode(o)}</b>"), &with("mode(o)")),
            Some(true)
        );
        let both =
            with("{ const go = () => { const mode = 1; return mode; }; return go() + mode(o); }");
        assert_eq!(
            edited(&both, &both.replace("mode = 1", "mode = 2")),
            Some(1)
        );
        assert_eq!(edited(&sure, &format!("// @bun\n{sure}")), None);
    }
}
