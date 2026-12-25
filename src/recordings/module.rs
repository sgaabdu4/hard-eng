//! What the exported value of a settings file is, read from the text and never run.

use super::value::{Field, Js, Map};
use super::{Project, joined, parent};
use tree_sitter::{Node, Parser, Tree};

pub(super) const DEPTH: usize = 12;
const PLAYWRIGHT: [&str; 2] = ["@playwright/test", "playwright/test"];

pub(super) struct Module<'p> {
    project: &'p Project<'p>,
    path: String,
    text: String,
    pub(super) tree: Tree,
    /// How many steps lead here from the settings file, which is step 0.
    depth: usize,
}

pub(super) fn open<'p>(project: &'p Project<'p>, path: &str, depth: usize) -> Option<Module<'p>> {
    let text = project.text(path)?;
    let grammar = if path.ends_with("sx") {
        tree_sitter_typescript::LANGUAGE_TSX
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    };
    let mut parser = Parser::new();
    parser.set_language(&grammar.into()).ok()?;
    let tree = parser.parse(&text, None)?;
    Some(Module {
        project,
        path: path.to_owned(),
        text,
        tree,
        depth,
    })
}

pub(super) fn parts(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    let named = node.named_children(&mut cursor);
    named.filter(|part| part.kind() != "comment").collect()
}

impl<'p> Module<'p> {
    pub(super) fn has_error(&self) -> bool {
        self.tree.root_node().has_error()
    }

    pub(super) fn of(&self, node: Node<'_>) -> &str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    pub(super) fn line(&self, node: Node<'_>) -> u32 {
        if self.depth > 0 {
            return 0;
        }
        u32::try_from(node.start_position().row + 1).unwrap_or(u32::MAX)
    }

    pub(super) fn unread(&self, node: Node<'_>) -> Js {
        let words: Vec<&str> = self.of(node).split_whitespace().collect();
        let text = words.join(" ");
        let end = text.floor_char_boundary(60);
        Js::Unread(text.get(..end).unwrap_or_default().to_owned())
    }

    /// The value that the file gives out under this name, or as its default.
    pub(super) fn exported(&self, name: &str) -> Option<Js> {
        for part in parts(self.tree.root_node()) {
            match part.kind() {
                "export_statement" => {
                    if name == "default" {
                        if let Some(value) = part.child_by_field_name("value") {
                            return Some(self.value(value, 0));
                        }
                        // `export = x`
                        if part.child(1).is_some_and(|sign| sign.kind() == "=")
                            && let Some(value) = parts(part).first()
                        {
                            return Some(self.value(*value, 0));
                        }
                    }
                    if let Some(found) = self.exports(part, name) {
                        return Some(found);
                    }
                }
                "expression_statement" => {
                    let Some(assignment) = parts(part).first().copied() else {
                        continue;
                    };
                    if assignment.kind() != "assignment_expression" {
                        continue;
                    }
                    let left = assignment.child_by_field_name("left")?;
                    let wanted = if name == "default" {
                        matches!(self.of(left), "module.exports" | "exports.default")
                    } else {
                        let left = self.of(left);
                        let short = left.trim_start_matches("module.");
                        short.strip_prefix("exports.") == Some(name)
                    };
                    if wanted {
                        let right = assignment.child_by_field_name("right")?;
                        return Some(self.value(right, 0));
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn exports(&self, statement: Node<'_>, name: &str) -> Option<Js> {
        if let Some(declared) = statement.child_by_field_name("declaration") {
            return self.declared_in(declared, name, 0);
        }
        let clause = parts(statement)
            .into_iter()
            .find(|part| part.kind() == "export_clause")?;
        let source = statement.child_by_field_name("source");
        for one in parts(clause) {
            let own = one.child_by_field_name("name")?;
            let shown = one.child_by_field_name("alias").unwrap_or(own);
            if self.of(shown) != name {
                continue;
            }
            return Some(match source {
                Some(source) => self.imported(source, self.of(own), 0),
                None => self
                    .named(self.of(own), 0)
                    .unwrap_or_else(|| self.unread(one)),
            });
        }
        None
    }

    fn declared_in(&self, declaration: Node<'_>, name: &str, step: usize) -> Option<Js> {
        if !matches!(
            declaration.kind(),
            "lexical_declaration" | "variable_declaration"
        ) {
            return None;
        }
        for declarator in parts(declaration) {
            let Some(target) = declarator.child_by_field_name("name") else {
                continue;
            };
            let value = declarator.child_by_field_name("value");
            if target.kind() == "identifier" && self.of(target) == name {
                return Some(value.map_or(Js::Empty, |value| self.value(value, step + 1)));
            }
            if target.kind() == "object_pattern" {
                for one in parts(target) {
                    let (key, local) = match one.kind() {
                        "pair_pattern" => (
                            one.child_by_field_name("key")?,
                            one.child_by_field_name("value")?,
                        ),
                        _ => (one, one),
                    };
                    if self.of(local) == name {
                        let from = value.map_or(Js::Empty, |value| self.value(value, step + 1));
                        return Some(self.member(from, self.of(key), declarator));
                    }
                }
            }
        }
        None
    }

    /// A name of the top of this file: a variable or an import.
    pub(super) fn named(&self, name: &str, step: usize) -> Option<Js> {
        for part in parts(self.tree.root_node()) {
            let declaration = match part.kind() {
                "export_statement" => part.child_by_field_name("declaration"),
                _ => Some(part),
            };
            if let Some(found) = declaration.and_then(|it| self.declared_in(it, name, step)) {
                return Some(found);
            }
            if part.kind() != "import_statement" {
                continue;
            }
            let Some(source) = part.child_by_field_name("source") else {
                continue;
            };
            let clauses = parts(part)
                .into_iter()
                .filter(|it| it.kind() == "import_clause");
            for one in clauses.flat_map(parts) {
                match one.kind() {
                    "identifier" if self.of(one) == name => {
                        return Some(self.imported(source, "default", step));
                    }
                    "namespace_import" if parts(one).iter().any(|it| self.of(*it) == name) => {
                        return Some(self.imported(source, "*", step));
                    }
                    "named_imports" => {
                        for specifier in parts(one) {
                            let own = specifier.child_by_field_name("name")?;
                            let shown = specifier.child_by_field_name("alias").unwrap_or(own);
                            if self.of(shown) == name {
                                return Some(self.imported(source, self.of(own), step));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }

    pub(super) fn imported(&self, source: Node<'_>, name: &str, step: usize) -> Js {
        let spec = self.of(source).trim_matches(['"', '\'']);
        if PLAYWRIGHT.contains(&spec) {
            return match name {
                "devices" => Js::Devices,
                "*" => {
                    let mut space = Map::default();
                    let devices = Field {
                        value: Js::Devices,
                        line: 0,
                    };
                    space.fields.insert("devices".to_owned(), devices);
                    Js::Map(space)
                }
                _ => Js::Unread(format!("{name} from {spec}")),
            };
        }
        let unread = || Js::Unread(format!("{name} from {spec}"));
        if !spec.starts_with('.') || self.depth + step >= DEPTH {
            return unread();
        }
        let other = self.file(spec);
        let found = other.and_then(|path| open(self.project, &path, self.depth + step + 1));
        let Some(other) = found else {
            return unread();
        };
        match name {
            // CommonJS gives its whole value to `require` and to a default import.
            "*" => other.exported("default").unwrap_or_else(unread),
            _ => other.exported(name).unwrap_or_else(unread),
        }
    }

    fn file(&self, spec: &str) -> Option<String> {
        let path = joined(parent(&self.path), spec)?;
        let stem = path.strip_suffix(".js").unwrap_or(&path);
        let endings = ["ts", "tsx", "js", "mts", "cts", "mjs", "cjs", "json"];
        let guesses = endings
            .iter()
            .flat_map(|end| [format!("{stem}.{end}"), format!("{path}/index.{end}")]);
        std::iter::once(path.clone())
            .chain(guesses)
            .find(|file| self.project.has(file))
    }
}
