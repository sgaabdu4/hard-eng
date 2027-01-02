//! Rule `settings-read`: an added line of code reads an environment variable outside the files of `settings_owners`.

use crate::project::{self, Project};
use crate::recordings::Finding;
use crate::{added_places, design_library};
use ast_grep_core::tree_sitter::LanguageExt as _;
use ast_grep_core::{Doc, Node};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) const RULE: &str = "settings-read";
/// Each read as its tokens, so a comment or the text of a string is none.
const READS: [&[&str]; 13] = [
    &["process", "[", "\"", "env", "\"", "]"],
    &["process", "[", "'", "env", "'", "]"],
    &["process", ".", "env"],
    &["process", "?.", "env"],
    &["import", ".", "meta", ".", "env"],
    &["Deno", ".", "env"],
    &["Bun", ".", "env"],
    &["os", ".", "environ"],
    &["os", ".", "getenv"],
    &["Platform", ".", "environment"],
    &["String", ".", "fromEnvironment"],
    &["bool", ".", "fromEnvironment"],
    &["int", ".", "fromEnvironment"],
];
/// A line without one of these as a whole word holds no read.
const WORDS: [&str; 5] = ["env", "environ", "getenv", "environment", "fromEnvironment"];

/// A read by a bare name: `getenv` or `environ` of an `os` import, or `env` in braces of `process`.
fn is_bare(words: &[Cow<'_, str>], at: usize, is_os: bool) -> bool {
    let word = |at: usize| words.get(at).map_or("", |word| &**word);
    let is_own = at > 0 && matches!(word(at - 1), "." | "def");
    match word(at) {
        "getenv" => is_os && !is_own && word(at + 1) == "(",
        "environ" => is_os && !is_own && matches!(word(at + 1), "[" | "."),
        "env" => {
            let open = words[..at]
                .iter()
                .rfind(|word| *word == "{" || *word == "}");
            let close = words[at..].iter().position(|word| word == "}");
            let end = close.filter(|_| open.is_some_and(|word| word == "{"));
            end.is_some_and(|end| match (word(at + end + 1), word(at + end + 2)) {
                ("=", "process") => !matches!(word(at + end + 3), "." | "["),
                ("from", _) => matches!(word(at + end + 3), "process" | "node:process"),
                _ => false,
            })
        }
        _ => false,
    }
}

/// Whether a `from os import` takes `getenv` or `environ`, by name or by `*`.
fn imports_environment<D: Doc>(root: Node<'_, D>) -> bool {
    let imports = root
        .dfs()
        .filter(|node| node.kind() == "import_from_statement")
        .filter(|node| {
            node.field("module_name")
                .is_some_and(|name| name.text() == "os")
        });
    let mut parts = imports.flat_map(|node| node.children().collect::<Vec<_>>());
    parts.any(|part| {
        // The name of an `as` import is in front of the `as`.
        let name = part
            .field("name")
            .map_or_else(|| part.text(), |name| name.text());
        part.kind() == "wildcard_import" || matches!(&*name, "getenv" | "environ")
    })
}

/// The list of the base, so a change cannot add its own file. A file that cannot be read there names none.
fn owners_at(root: &Path, base: &str) -> Vec<String> {
    Project::settings_owners_at(root, base)
}

fn is_owner(owners: &[String], path: &str) -> bool {
    let folders: Vec<String> = owners
        .iter()
        .filter_map(|one| one.strip_suffix('/').map(str::to_owned))
        .collect();
    owners.iter().any(|one| one == path) || design_library::under(&folders, path)
}

pub(crate) fn reads_outside(
    root: &Path,
    base: &str,
    base_files: &[String],
    texts: &BTreeMap<String, String>,
    is_fresh: impl Fn(&str, u32) -> bool,
) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut owners = None;
    for (path, text) in texts {
        let name = crate::work::base_name(path);
        let Some(language) = added_places::language(path).filter(|_| !name.contains(".config."))
        else {
            continue;
        };
        // Only a file with such a word on an added line is parsed.
        let may_read = (1..).zip(text.lines()).any(|(number, line)| {
            let mut words = line.split(|sign: char| !sign.is_alphanumeric() && sign != '_');
            is_fresh(path, number) && words.any(|word| WORDS.contains(&word))
        });
        if !may_read {
            continue;
        }
        let owners = owners.get_or_insert_with(|| {
            let is_held = base_files.iter().any(|file| file == project::FILE);
            if is_held {
                owners_at(root, base)
            } else {
                Vec::new()
            }
        });
        if owners.is_empty() {
            break;
        }
        if is_owner(owners, path) {
            continue;
        }
        let tree = language.ast_grep(text);
        let tokens: Vec<_> = tree.root().dfs().filter(|node| node.is_leaf()).collect();
        let words: Vec<_> = tokens.iter().map(|node| node.text()).collect();
        let is_os = path.ends_with(".py") && imports_environment(tree.root());
        let mut places: Vec<usize> = (0..words.len())
            .filter(|at| is_bare(&words, *at, is_os))
            .collect();
        for read in READS {
            for (at, run) in words.windows(read.len()).enumerate() {
                if run.iter().zip(read).all(|(word, want)| word == want) {
                    places.push(at + read.len() - 1);
                }
            }
        }
        let lines: BTreeSet<u32> = places
            .into_iter()
            .map(|at| u32::try_from(tokens[at].start_pos().line() + 1).unwrap_or(u32::MAX))
            .collect();
        found.extend(lines.into_iter().filter(|line| is_fresh(path, *line)).map(
            |line| Finding {
                file: path.clone(),
                line,
                rule: RULE,
                message: "reads an environment variable outside the settings files (settings_owners in hard-eng.json); read it through them.".to_owned(),
            },
        ));
    }
    found
}
