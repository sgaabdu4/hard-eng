//! A file that is not read as commands: what it names that can start a backend, and the files of
//! the repository that it names. Nothing that is found here counts as a start.
use super::commands::{DEPTH, STARTS, Shell, names};
use super::paths::{self, PYTHON_END, SCRIPT_ENDS, join};
use crate::stack::find::split;
use crate::test_calls;
use tree_sitter::{Node, Parser};

/// The names under which a path with no ending can be a file.
const ENDINGS: [&str; 9] = [
    "",
    ".ts",
    ".js",
    ".mjs",
    ".mts",
    ".cjs",
    ".tsx",
    "/index.ts",
    "/index.js",
];

fn literals(root: Node<'_>, source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut open = vec![root];
    while let Some(node) = open.pop() {
        if matches!(node.kind(), "string" | "template_string") {
            let mut text = String::new();
            for part in node.named_children(&mut node.walk()) {
                if matches!(part.kind(), "string_fragment" | "string_content") {
                    text.push_str(source.get(part.byte_range()).unwrap_or_default());
                } else if matches!(part.kind(), "template_substitution" | "interpolation") {
                    text.push('\u{e000}');
                }
            }
            found.push(text);
        }
        let from = open.len();
        open.extend(node.named_children(&mut node.walk()));
        open.get_mut(from..).unwrap_or_default().reverse();
    }
    found
}

/// The literal texts of a script; none for a language that has no reader here.
fn parsed(path: &str, text: &str) -> Option<Result<Vec<String>, ()>> {
    if path.ends_with(PYTHON_END) {
        let mut parser = Parser::new();
        let tree = parser
            .set_language(&tree_sitter_python::LANGUAGE.into())
            .ok()
            .and_then(|()| parser.parse(text, None))
            .filter(|tree| !tree.root_node().has_error());
        return Some(tree.map(|tree| literals(tree.root_node(), text)).ok_or(()));
    }
    if !SCRIPT_ENDS.iter().any(|end| path.ends_with(end)) {
        return None;
    }
    let tree = test_calls::parsed(path, text);
    Some(
        tree.map(|tree| literals(tree.root_node(), text))
            .map_err(drop),
    )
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
            Some(Ok(literals)) => {
                if starts_across(&literals) {
                    self.named(path);
                }
                for literal in &literals {
                    if literal.contains(char::is_whitespace) {
                        self.probe(literal, dir, path, depth);
                    }
                    for word in literal.split_whitespace() {
                        self.follow(word, path, dir, depth);
                    }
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

    /// Reads the file of the repository that a word of `from` can mean.
    fn follow(&mut self, word: &str, from: &str, dir: &Option<String>, depth: u32) {
        if paths::is_outside(word) {
            return;
        }
        let beside = join(split(from).0, word);
        let below = dir.as_ref().and_then(|dir| join(dir, word));
        for base in beside.into_iter().chain(below) {
            let typed = base.strip_suffix(".js").map(|stem| format!("{stem}.ts"));
            let mut candidates = ENDINGS
                .iter()
                .map(|end| format!("{base}{end}"))
                .chain(typed);
            let found = candidates.find(|path| self.has(path) && paths::is_script(path));
            let Some(path) = found else { continue };
            let Some(text) = self.read(&path) else {
                return self.unknown(&path);
            };
            if paths::is_script(&path) && parsed(&path, "").is_none() {
                self.probe(&paths::with_own_folder(&text, &path), dir, &path, depth);
            } else {
                self.source(&path, &text, dir, depth + 1);
            }
        }
    }
}
