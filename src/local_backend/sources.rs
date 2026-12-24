//! A file that is not read as commands: what it names that can start a backend, and the files of
//! the repository that it names. Nothing that is found here counts as a start.
use super::commands::{DEPTH, STARTS, Shell, is_shell, names};
use super::paths::{self, PYTHON_END, SCRIPT_ENDS, join};
use crate::stack::find::{joined, split, upward};
use crate::test_calls;
use std::ops::Range;
use tree_sitter::{Node, Parser};

/// The names under which a path with no ending can be a file.
const ENDINGS: [&str; 11] = [
    "",
    ".ts",
    ".js",
    ".mjs",
    ".mts",
    ".cjs",
    ".tsx",
    "/index.ts",
    "/index.js",
    ".py",
    "/__init__.py",
];

/// What a script holds that can lead to a start.
#[derive(Default)]
pub(super) struct Script {
    pub(super) literals: Vec<String>,
    pub(super) comments: Vec<Range<usize>>,
    /// The modules that it imports, as paths or as the names of packages.
    imports: Vec<String>,
    /// True when it imports a module whose name is built at run time.
    has_built_import: bool,
}

fn text_of(node: Node<'_>, source: &str) -> String {
    let mut text = String::new();
    for part in node.named_children(&mut node.walk()) {
        if matches!(part.kind(), "string_fragment" | "string_content") {
            text.push_str(source.get(part.byte_range()).unwrap_or_default());
        } else if matches!(part.kind(), "template_substitution" | "interpolation") {
            text.push('\u{e000}');
        }
    }
    text
}

/// `.a.b` and `a.b` of Python as the path of a file beside the importer.
fn module_path(name: &str) -> String {
    let below = name.trim_start_matches('.');
    let up = (name.len() - below.len()).saturating_sub(1);
    let start = if up == 0 {
        "./".to_owned()
    } else {
        "../".repeat(up)
    };
    format!("{start}{}", below.replace('.', "/"))
}

impl Script {
    fn visit(&mut self, node: Node<'_>, source: &str) {
        let slice = |node: Node<'_>| source.get(node.byte_range()).unwrap_or_default();
        match node.kind() {
            "comment" => self.comments.push(node.byte_range()),
            "string" | "template_string" => self.literals.push(text_of(node, source)),
            "import_statement" | "export_statement" => {
                if let Some(from) = node.child_by_field_name("source") {
                    self.imports.push(text_of(from, source));
                }
                if let Some(name) = node.child_by_field_name("name") {
                    self.imports.push(module_path(slice(name)));
                }
            }
            "import_from_statement" => {
                let Some(module) = node.child_by_field_name("module_name") else {
                    return;
                };
                let module = module_path(slice(module));
                for name in node.children_by_field_name("name", &mut node.walk()) {
                    let below = slice(name).replace('.', "/");
                    let folder = module.trim_end_matches('/');
                    self.imports.push(format!("{folder}/{below}"));
                }
                self.imports.push(module);
            }
            "call_expression" => {
                let function = node.child_by_field_name("function").map(slice);
                if !matches!(function, Some("import" | "require")) {
                    return;
                }
                let first = node
                    .child_by_field_name("arguments")
                    .and_then(|arguments| arguments.named_child(0));
                match first {
                    Some(first) if first.kind() == "string" => {
                        self.imports.push(text_of(first, source));
                    }
                    _ => self.has_built_import = true,
                }
            }
            _ => {}
        }
    }
}

fn script(root: Node<'_>, source: &str) -> Script {
    let mut found = Script::default();
    let mut open = vec![root];
    while let Some(node) = open.pop() {
        found.visit(node, source);
        let from = open.len();
        open.extend(node.named_children(&mut node.walk()));
        open.get_mut(from..).unwrap_or_default().reverse();
    }
    found
}

/// What a script holds; none for a language that has no reader here.
pub(super) fn parsed(path: &str, text: &str) -> Option<Result<Script, ()>> {
    let tree = if path.ends_with(PYTHON_END) {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_python::LANGUAGE.into())
            .ok()
            .and_then(|()| parser.parse(text, None))
            .filter(|tree| !tree.root_node().has_error())
    } else if SCRIPT_ENDS.iter().any(|end| path.ends_with(end)) {
        test_calls::parsed(path, text).ok()
    } else {
        return None;
    };
    Some(tree.map(|tree| script(tree.root_node(), text)).ok_or(()))
}

/// True when one text is a tool and another one holds its verb, on any line and in any order.
fn starts_across(literals: &[String]) -> bool {
    STARTS.iter().any(|(tool, verb)| {
        let is_tool = |text: &String| text.rsplit('/').next() == Some(*tool);
        literals.iter().any(is_tool) && literals.iter().any(|text| names(text, verb))
    })
}

fn names_on_one_line(text: &str) -> bool {
    let starts = |line: &str| {
        STARTS
            .iter()
            .any(|(tool, verb)| names(line, tool) && names(line, verb))
    };
    text.lines().any(starts)
}

impl Shell<'_> {
    pub(super) fn named(&mut self, path: &str) {
        self.started.named = true;
        self.unknown(path);
    }

    /// Reads a shell text that can run, and names `from` when it would start a backend.
    pub(super) fn probe(&mut self, text: &str, dir: &Option<String>, from: &str, depth: u32) {
        let mut probe = self.fresh();
        probe.run(text, dir.clone(), from, depth + 1);
        let started = probe.started;
        self.started.runs |= started.runs;
        if started.supabase || started.appwrite || started.named {
            self.named(from);
        }
    }

    /// A file that a command runs, or that such a file names.
    pub(super) fn source(&mut self, path: &str, text: &str, dir: &Option<String>, depth: u32) {
        if !self.sources.insert(path.to_owned()) {
            return;
        }
        if depth > DEPTH {
            return self.unknown(path);
        }
        if names_on_one_line(text) {
            self.named(path);
        }
        match parsed(path, text) {
            Some(Ok(script)) => {
                if starts_across(&script.literals) {
                    self.named(path);
                }
                if script.has_built_import {
                    self.unknown(path);
                }
                for literal in &script.literals {
                    if literal.contains(char::is_whitespace) {
                        self.probe(literal, dir, path, depth);
                    }
                    for word in literal.split_whitespace() {
                        self.follow(word, path, dir, depth);
                    }
                }
                for module in &script.imports {
                    self.import(module, path, dir, depth);
                }
            }
            Some(Err(())) => self.unknown(path),
            // A language with no reader here: the tool and the verb anywhere can be a start.
            None => {
                let anywhere = |(tool, verb): &(&str, &str)| names(text, tool) && names(text, verb);
                if STARTS.iter().any(anywhere) {
                    self.named(path);
                }
            }
        }
    }

    /// A module that `from` imports. One of the project by another name is read or named.
    fn import(&mut self, module: &str, from: &str, dir: &Option<String>, depth: u32) {
        if module.starts_with('.') {
            self.follow(module, from, dir, depth);
        } else if let Some(below) = module
            .strip_prefix("@/")
            .or_else(|| module.strip_prefix("~/"))
        {
            let found = upward(split(from).0).any(|at| {
                let typed = [joined(at, below), joined(&joined(at, "src"), below)];
                typed
                    .iter()
                    .any(|path| self.follow(&format!("./{path}"), "", dir, depth))
            });
            if !found {
                self.unknown(from);
            }
        } else if module.starts_with('#') || self.is_local_package(module) {
            self.unknown(from);
        }
    }

    /// True for the name of a package of this repository, whose entry is not read.
    fn is_local_package(&self, module: &str) -> bool {
        let is_it = |name: &String| {
            let rest = module.strip_prefix(name.as_str());
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        self.packages().iter().any(is_it)
    }

    fn packages(&self) -> &[String] {
        self.packages.get_or_init(|| {
            let manifests = self
                .files
                .iter()
                .filter(|path| split(path).1 == "package.json" && !split(path).0.is_empty());
            manifests
                .filter_map(|path| {
                    let manifest: serde_json::Value =
                        serde_json::from_str(&self.read(path)?).ok()?;
                    Some(manifest.get("name")?.as_str()?.to_owned())
                })
                .collect()
        })
    }

    /// Reads the file of the repository that a word of `from` can mean; false when there is none.
    fn follow(&mut self, word: &str, from: &str, dir: &Option<String>, depth: u32) -> bool {
        if paths::is_outside(word) {
            return false;
        }
        let beside = join(split(from).0, word);
        let below = dir.as_ref().and_then(|dir| join(dir, word));
        let mut is_found = false;
        for base in beside.into_iter().chain(below) {
            let typed = base.strip_suffix(".js").map(|stem| format!("{stem}.ts"));
            let mut candidates = ENDINGS
                .iter()
                .map(|end| format!("{base}{end}"))
                .chain(typed);
            let Some(path) = candidates.find(|path| self.has(path)) else {
                continue;
            };
            let Some(text) = self.read(&path) else {
                // Not text: a picture or a program, unless its name says that it is a script.
                if paths::is_script(&path) {
                    self.unknown(&path);
                }
                continue;
            };
            is_found = true;
            if is_shell(&path, &text) {
                self.probe(&paths::with_own_folder(&text, &path), dir, &path, depth);
            } else if paths::is_script(&path) {
                self.source(&path, &text, dir, depth + 1);
            }
        }
        is_found
    }
}
