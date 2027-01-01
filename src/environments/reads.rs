//! Rule `settings-read`: an added line of code reads an environment variable outside the files of `settings_owners`.

use crate::project::{self, Project};
use crate::recordings::Finding;
use crate::{added_places, design_library, git};
use ast_grep_core::tree_sitter::LanguageExt as _;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const RULE: &str = "settings-read";
/// Each read as its tokens, so a comment or the text of a string is none.
const READS: [&[&str]; 11] = [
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

/// The list of the base, so a change cannot add its own file. A file that cannot be read there names none.
fn owners_at(root: &Path, base: &str) -> Vec<String> {
    let text = git::blob_at(root, base, project::FILE).ok();
    let read = text.and_then(|bytes| Project::partial(str::from_utf8(&bytes).ok()?).ok());
    read.map(|one| one.settings_owners).unwrap_or_default()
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
        let mut lines = BTreeSet::new();
        for read in READS {
            for (at, run) in words.windows(read.len()).enumerate() {
                if run.iter().zip(read).all(|(word, want)| word == want) {
                    let line = tokens[at + read.len() - 1].start_pos().line();
                    lines.insert(u32::try_from(line + 1).unwrap_or(u32::MAX));
                }
            }
        }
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
