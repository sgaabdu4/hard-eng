//! Files that a text of the project starts, and no import: a command in a compose file, an entry of a bundler, a worker.

use crate::git;
use crate::graph::walk;
use crate::test_calls::parsed;
use crate::tsc;
use crate::work::{base_name, has_modules_folder};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;
use tree_sitter::{Node, Tree};

/// Texts with commands or entries. A guide only talks about a file.
const ENDINGS: [&str; 23] = [
    "bash",
    "bat",
    "cfg",
    "cmd",
    "conf",
    "gradle",
    "html",
    "ini",
    "json",
    "jsonc",
    "nix",
    "plist",
    "ps1",
    "py",
    "rb",
    "service",
    "sh",
    "tf",
    "toml",
    "webmanifest",
    "yaml",
    "yml",
    "zsh",
];
const NAMES: [&str; 7] = [
    "containerfile",
    "crontab",
    "dockerfile",
    "justfile",
    "makefile",
    "procfile",
    "vagrantfile",
];
/// These name files to judge them or to leave them out, or a tool wrote them.
const OF_CHECKS: [&str; 18] = [
    ".eslintrc",
    ".fallowrc",
    ".jscpd",
    ".oxfmtrc",
    ".oxlintrc",
    ".pre-commit-config",
    ".prettierrc",
    ".swcrc",
    "biome",
    "codecov",
    "cspell",
    "hard-eng",
    "jsconfig",
    "knip",
    "package",
    "pnpm-lock",
    "sonar",
    "tsconfig",
];
/// The folders whose files a server gives out from its root.
const SERVED: [&str; 3] = ["public", "static", "www"];
/// The programs that run a file or bundle it.
const RUNNERS: [&str; 10] = [
    "bun",
    "deno",
    "esbuild",
    "node",
    "nodemon",
    "pm2",
    "ts-node",
    "tsx",
    "vite-node",
    "swc-node",
];
/// The words of a runner that lead to the file. `bun test` runs only tests, and `bun run lint` runs a script.
const STEPS: [&str; 7] = ["build", "exec", "run", "serve", "start", "watch", "x"];
/// How many words before a path the runner can stand.
const REACH: usize = 8;
/// The keys of a settings file that name an entry.
const ENTRY_KEYS: [&str; 9] = [
    "entry",
    "entrypoint",
    "entrypoints",
    "entry_point",
    "main",
    "script",
    "service_worker",
    "serviceWorker",
    "src",
];
const CODE_KEYS: [&str; 5] = ["cmd", "entryPoints", "entrypoints", "entry", "script"];
/// The calls that start a file, by their last name.
const STARTS: [&str; 7] = [
    "SharedWorker",
    "Worker",
    "execFile",
    "execFileSync",
    "fork",
    "spawn",
    "spawnSync",
];
const MOST: usize = 1 << 20;

fn is_read(file: &str) -> bool {
    let name = base_name(file).to_lowercase();
    if has_modules_folder(file) || OF_CHECKS.iter().any(|start| name.starts_with(start)) {
        return false;
    }
    if tsc::is_source(file) {
        // The settings of a linter or a test runner are no start, and Fallow reads those of the bundlers.
        return !name.contains(".config.") || name.starts_with("ecosystem.");
    }
    let is_named = |one: &&str| {
        let rest = name.strip_prefix(*one);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    NAMES.iter().any(is_named)
        || name.ends_with(".dockerfile")
        || name
            .rsplit_once('.')
            .is_some_and(|(_, end)| ENDINGS.contains(&end))
        || !name.contains('.') && file.contains('/')
}

/// The files of `unused` that a tracked text starts, each with that text. `all` are the tracked files.
pub(crate) fn started(
    root: &Path,
    all: &BTreeSet<String>,
    unused: &BTreeSet<String>,
) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let mut left = unused.clone();
    let mut texts: Vec<String> = all.difference(unused).cloned().collect();
    // A file that is started can start others. Two that only name each other stay unused.
    while let Some(file) = texts.pop() {
        let Some(text) = read(root, &file) else {
            continue;
        };
        // Many files can have one name, and the text is parsed one time for all of them.
        let tree = OnceCell::new();
        let mut by_name: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
        for wanted in &left {
            by_name.entry(base_name(wanted)).or_default().push(wanted);
        }
        let mut new = Vec::new();
        for (name, wanted) in by_name {
            let paths = named(&file, &text, name, &tree);
            let is_wanted = |wanted: &&&String| {
                let mut paths = paths.iter();
                paths.any(|path| leads(all, &file, path, wanted))
            };
            new.extend(wanted.iter().filter(is_wanted).map(|one| (*one).clone()));
        }
        for one in new {
            left.remove(&one);
            found.insert(one.clone(), file.clone());
            texts.push(one);
        }
    }
    found
}

fn read(root: &Path, file: &str) -> Option<String> {
    if !is_read(file) {
        return None;
    }
    let bytes = git::read_project_file(root, file).filter(|bytes| bytes.len() <= MOST)?;
    let text = String::from_utf8(bytes).ok()?;
    let is_plain = !base_name(file).contains('.') && !is_known_name(file);
    (!is_plain || text.starts_with("#!")).then_some(text)
}

fn is_known_name(file: &str) -> bool {
    NAMES.contains(&base_name(file).to_lowercase().as_str())
}

/// Each place of a path in the text that ends with this name.
fn places<'t>(text: &'t str, name: &'t str) -> impl Iterator<Item = Range<usize>> + 't {
    let is_part = |letter: char| letter.is_alphanumeric() || "-_./@+[]()".contains(letter);
    text.match_indices(name).filter_map(move |(at, _)| {
        let end = at + name.len();
        let (before, after) = (text.get(..at)?, text.get(end..)?);
        let next = after.chars().next();
        if next.is_some_and(|letter| letter.is_alphanumeric() || "-_/".contains(letter)) {
            return None;
        }
        // `mail.ts.bak` is another file, and the point at the end of a sentence is none.
        let is_longer = after
            .strip_prefix('.')
            .is_some_and(|rest| rest.starts_with(char::is_alphanumeric));
        let start = before.trim_end_matches(is_part).len();
        (!is_longer).then_some(start..end)
    })
}

/// Each path in the text that ends with this name and that the text starts. `tree` keeps the parsed text for the next name.
fn named<'t>(
    file: &str,
    text: &'t str,
    name: &str,
    tree: &OnceCell<Option<Tree>>,
) -> BTreeSet<&'t str> {
    let mut places = places(text, name).peekable();
    if places.peek().is_none() {
        return BTreeSet::new();
    }
    let is_source = tsc::is_source(file);
    let is_start = |place: &Range<usize>| {
        if is_source {
            tree.get_or_init(|| parsed(file, text).ok())
                .as_ref()
                .is_some_and(|tree| starts_in_code(text, tree.root_node(), place))
        } else {
            let parts = (text.get(..place.start), text.get(place.clone()));
            matches!(parts, (Some(before), Some(path)) if starts_in_settings(before, path))
        }
    };
    places
        .filter(is_start)
        .filter_map(|place| {
            let path = text.get(place.clone())?;
            // `$PROJECT_DIR/src/run.ts`: the variable holds a folder.
            let is_variable = text.get(..place.start)?.ends_with('$');
            let rest = path.find('/').and_then(|at| path.get(at..));
            Some(rest.filter(|_| is_variable).unwrap_or(path))
        })
        .collect()
}

fn is_comment(line: &str) -> bool {
    let start = line.trim_start();
    let marks = ["#", "//", "<!--"];
    marks.iter().any(|mark| start.starts_with(mark)) || line.contains(" #")
}

/// Whether a command before the path runs it, over the ends of lines too, or a key says that it is an entry.
fn starts_in_settings(before: &str, path: &str) -> bool {
    // `${PROJECT_DIR}/src/run.ts`
    let before = match before.strip_suffix('}').and_then(|rest| rest.rfind("${")) {
        Some(at) => before.get(..at).unwrap_or(before),
        None => before,
    };
    let line = before.rsplit('\n').next().unwrap_or(before);
    if is_comment(line) {
        return false;
    }
    if path.starts_with("./") && matches!(line.trim(), "" | "@" | "run:" | "- run:") {
        return true;
    }
    let is_end = |letter: char| letter.is_whitespace() || ",\"'`[](){}<>".contains(letter);
    let lines = before.rsplit('\n').filter(|line| !is_comment(line));
    let words = lines.flat_map(|line| line.rsplit(is_end));
    let mut words = words
        .filter(|word| !matches!(*word, "" | "-" | "\\"))
        .take(REACH)
        .peekable();
    while let Some(word) = words.next() {
        // `command=bun src/run.ts`
        let program = word.rsplit('=').next().unwrap_or(word);
        if RUNNERS.contains(&base_name(program)) {
            return true;
        }
        let key = word.trim_end_matches([':', '=']);
        if key.is_empty() {
            return words.next().is_some_and(|key| ENTRY_KEYS.contains(&key));
        }
        if key.len() < word.len() {
            return ENTRY_KEYS.contains(&key);
        }
        let is_value = words.peek().is_some_and(|before| before.starts_with('-'));
        let is_part = word.starts_with('-') || word.contains(['.', '/', '=', '$']);
        if word.ends_with(';') || !is_part && !is_value && !STEPS.contains(&word) {
            return false;
        }
    }
    false
}

/// Whether the whole string at `place` is an argument of a call that starts files, or the value of a key for one.
/// It can stand in a constant first.
fn starts_in_code(text: &str, root: Node<'_>, place: &Range<usize>) -> bool {
    let Some(mut node) = root.descendant_for_byte_range(place.start, place.end) else {
        return false;
    };
    while !matches!(node.kind(), "string" | "template_string") {
        let Some(parent) = node.parent() else {
            return false;
        };
        node = parent;
    }
    let is_whole = node.byte_range() == (place.start - 1..place.end + 1);
    if !is_whole && !is_after_folder(text, node, place) {
        return false;
    }
    match use_of(text, node) {
        Use::Start => true,
        Use::Nothing => false,
        Use::Named(name) => {
            let mut is_started = false;
            let read = walk(root, &mut |node| {
                let is_name = matches!(node.kind(), "identifier" | "shorthand_property_identifier")
                    && text.get(node.byte_range()) == Some(name);
                is_started |= is_name && matches!(use_of(text, node), Use::Start);
                Some(())
            });
            read.is_some() && is_started
        }
    }
}

/// `${import.meta.dir}/run.ts`: only the folder of the file stands before the path.
fn is_after_folder(text: &str, node: Node<'_>, place: &Range<usize>) -> bool {
    const FOLDERS: [&str; 4] = [
        "import.meta.dir",
        "import.meta.dirname",
        "__dirname",
        "process.cwd()",
    ];
    let before = text.get(node.start_byte()..place.start);
    let folder = before
        .and_then(|before| before.strip_prefix("`${"))
        .and_then(|before| before.strip_suffix('}'));
    node.kind() == "template_string"
        && node.end_byte() == place.end + 1
        && folder.is_some_and(|folder| FOLDERS.contains(&folder))
}

enum Use<'t> {
    Start,
    /// The value of a constant with this name.
    Named(&'t str),
    Nothing,
}

fn use_of<'t>(text: &'t str, mut node: Node<'_>) -> Use<'t> {
    let field = |node: Node<'_>, name: &str| {
        let part = node.child_by_field_name(name);
        part.and_then(|part| text.get(part.byte_range()))
            .unwrap_or_default()
    };
    let own = text.get(node.byte_range()).unwrap_or_default();
    if node.kind() == "shorthand_property_identifier" && CODE_KEYS.contains(&own) {
        return Use::Start;
    }
    // In an object only a key for a start counts: `entrypoints: { main: "src/run.ts" }`.
    let mut is_in_object = false;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "array" | "arguments" | "parenthesized_expression" | "as_expression" => {}
            "object" => is_in_object = true,
            "pair" => {
                if CODE_KEYS.contains(&field(parent, "key").trim_matches(['"', '\''])) {
                    return Use::Start;
                }
                if is_in_object {
                    return Use::Nothing;
                }
            }
            "variable_declarator" if !is_in_object => {
                let is_value = parent.child_by_field_name("value") == Some(node);
                let is_name = parent
                    .child_by_field_name("name")
                    .is_some_and(|name| name.kind() == "identifier");
                return if is_value && is_name {
                    Use::Named(field(parent, "name"))
                } else {
                    Use::Nothing
                };
            }
            "call_expression" | "new_expression" if !is_in_object => {
                let is_new = parent.kind() == "new_expression";
                let called = field(parent, if is_new { "constructor" } else { "function" });
                let last = called.rsplit('.').next().unwrap_or(called);
                if STARTS.contains(&last) || called.ends_with("serviceWorker.register") {
                    return Use::Start;
                }
                if !["URL", "join", "resolve", "fileURLToPath"].contains(&last) {
                    return Use::Nothing;
                }
            }
            "member_expression" => {}
            _ => return Use::Nothing,
        }
        node = parent;
    }
    Use::Nothing
}

fn is_end(file: &str, path: &str) -> bool {
    file.strip_suffix(path)
        .is_some_and(|start| start.is_empty() || start.ends_with('/'))
}

fn is_one(all: &BTreeSet<String>, path: &str) -> bool {
    all.iter().filter(|file| is_end(file, path)).count() == 1
}

/// Whether `path`, written in the text of `from`, leads to `wanted`.
fn leads(all: &BTreeSet<String>, from: &str, path: &str, wanted: &str) -> bool {
    let is_from_root = path.starts_with('/');
    let mut path = path.trim_start_matches('/');
    let mut folders: Vec<&str> = from.split('/').collect();
    folders.pop();
    while let Some(rest) = path.strip_prefix("./").or_else(|| {
        let rest = path.strip_prefix("../")?;
        folders.pop();
        Some(rest)
    }) {
        path = rest;
    }
    // A path in a container starts with a folder that the project does not know.
    if !is_end(wanted, path) {
        return is_from_root
            && path.match_indices('/').any(|(at, _)| {
                let rest = path.get(at + 1..).unwrap_or_default();
                rest.contains('/') && is_one(all, rest) && is_end(wanted, rest)
            });
    }
    let start = wanted
        .strip_suffix(path)
        .unwrap_or_default()
        .trim_end_matches('/');
    // From the folder of the text, or from one above it, as its package or the root.
    let is_above = (0..=folders.len()).any(|count| {
        folders.iter().take(count).eq(start
            .split('/')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .iter())
    });
    is_above
        || is_from_root && SERVED.contains(&base_name(start))
        || path.contains('/') && is_one(all, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_in_a_text_leads_to_the_file_of_its_folder_or_of_one_above() {
        let all: BTreeSet<String> = [
            "a/src/run.ts",
            "b/src/run.ts",
            "b/public/sw.js",
            "c/src/one.ts",
        ]
        .map(str::to_owned)
        .into();
        let leads = |from: &str, path: &str, wanted: &str| leads(&all, from, path, wanted);
        assert!(leads("a/Dockerfile", "src/run.ts", "a/src/run.ts"));
        assert!(leads("compose.yml", "./a/src/run.ts", "a/src/run.ts"));
        assert!(leads("a/bin/go.sh", "../src/run.ts", "a/src/run.ts"));
        assert!(leads("b/src/main.ts", "/sw.js", "b/public/sw.js"));
        assert!(leads("compose.yml", "src/one.ts", "c/src/one.ts"));
        assert!(leads("Dockerfile", "/app/c/src/one.ts", "c/src/one.ts"));
        assert!(!leads("Dockerfile", "/app/src/run.ts", "a/src/run.ts"));
        assert!(!leads("a/Dockerfile", "src/run.ts", "b/src/run.ts"));
        assert!(!leads("compose.yml", "src/run.ts", "a/src/run.ts"));
        assert!(!leads("b/src/main.ts", "sw.js", "b/public/sw.js"));
    }

    #[test]
    fn only_a_command_or_an_entry_in_settings_starts_a_file() {
        for text in [
            "command: bun src/run.ts",
            "command: [\"bun\", \"run\", \"src/run.ts\"]",
            "command:\n  - bun\n  - --smol\n  - src/run.ts\n",
            "mail:\n\tbun src/run.ts\n",
            "node --import tsx src/run.ts",
            "bun --cwd packages/a src/run.ts",
            "exec /usr/bin/node \\\n  src/run.ts",
            "cd a && deno run --allow-net src/run.ts",
            "main = \"src/run.ts\"",
            "\"service_worker\": \"src/run.ts\"",
            "<script type=\"module\" src=\"/src/run.ts\">",
            "[program:w]\ncommand=bun src/run.ts",
            "* * * * * bun src/run.ts",
            "- run: ./src/run.ts",
            "\"command\": \"bun $PROJECT_DIR/src/run.ts\"",
            "\"command\": \"bun ${PROJECT_DIR}/src/run.ts\"",
            "#!/bin/sh\n./src/run.ts\n",
        ] {
            assert_eq!(
                named("a.yml", text, "run.ts", &OnceCell::new()).len(),
                1,
                "{text}"
            );
        }
        for text in [
            "  # bun src/run.ts",
            "echo hi # bun src/run.ts",
            "bun src/run.ts.bak src/run.tsx a/run.ts/b",
            "\"command\": \"bun test\", \"fixes\": [\"src/run.ts\"]",
            "\"start\": \"bun\",\n\"fixes\": [\"src/run.ts\"]",
            "paths:\n  - ./src/run.ts\n",
            "paths:\n  - src/run.ts\n",
            "app:\n  - src/run.ts\n",
            "bun test src/run.ts",
            "bun run lint src/run.ts",
            "node -v && cp src/run.ts dist",
            "bun install; cp src/run.ts dist",
        ] {
            assert!(
                named("a.yml", text, "run.ts", &OnceCell::new()).is_empty(),
                "{text}"
            );
        }
    }

    #[test]
    fn only_a_call_or_a_key_that_starts_files_does_so_in_code() {
        for text in [
            "Bun.build({ entrypoints: [\"./src/run.ts\"] });",
            "new Worker(new URL(\"./src/run.ts\", import.meta.url));",
            "new Worker(new URL(\"./src/run.ts\", import.meta.url).href);",
            "navigator.serviceWorker.register(\"/run.ts\");",
            "spawn(\"bun\", [\"src/run.ts\"]);",
            "Bun.spawn([\"bun\", \"src/run.ts\"]);",
            "Bun.spawn({ cmd: [\"bun\", \"src/run.ts\"] });",
            "fork(path.join(dir, \"src/run.ts\"));",
            "module.exports = { apps: [{ script: \"src/run.ts\" }] };",
            "const path = \"src/run.ts\";\nBun.spawn([\"bun\", path]);",
            "const entrypoints = [\"src/run.ts\"];\nBun.build({ entrypoints });",
            "const files = [\"src/run.ts\"];\nBun.build({ entrypoints: files });",
            "Bun.build({ entrypoints: { main: \"src/run.ts\" } });",
            "new Worker(`${import.meta.dir}/src/run.ts`);",
        ] {
            assert_eq!(
                named("a.ts", text, "run.ts", &OnceCell::new()).len(),
                1,
                "{text}"
            );
        }
        for text in [
            "const note = \"see src/run.ts there\";",
            "// \"src/run.ts\"",
            "mock.module(\"./src/run.ts\", () => ({}));",
            "const names = [\"src/run.ts\"];",
            "readFileSync(\"src/run.ts\");",
            "const path = \"src/run.ts\";\nreadFileSync(path);\nBun.spawn([\"ls\"]);",
            "const path = { a: \"src/run.ts\" };\nBun.spawn([path]);",
            "new Worker(`see ${name}/src/run.ts`);",
            "spawn(\"cat\", { note: \"src/run.ts\" });",
        ] {
            assert!(
                named("a.ts", text, "run.ts", &OnceCell::new()).is_empty(),
                "{text}"
            );
        }
    }
}
