//! Whether what hard-eng starts walks the whole project and names no folder of it, so it reads each file.

use crate::covered::project_path;
use crate::graph::{self, ONE_PACKAGE};
use crate::{languages, tsc, work};
use std::collections::{BTreeMap, BTreeSet};

/// Words that mean the folder where a program starts, or one above it.
const ALL: [&str; 11] = [
    ".", "./", "./*", "*", "**", "**/*", ":/", "..", "$PWD", "${PWD}", "$(pwd)",
];

/// Whether a command of a started script, or a script file that it leads to, takes the whole project.
pub(super) fn is_read(loaded: &work::Loaded, all: &BTreeSet<String>) -> bool {
    let mut dirs = all.clone();
    dirs.insert(ONE_PACKAGE.to_owned());
    let (_, started) = super::started_scripts(&loaded.root, &dirs);
    let mut files = Vec::new();
    for key in &started {
        let folder = if key.0 == ONE_PACKAGE { "" } else { key.0 };
        let manifest = super::manifest(&loaded.root, key.0).unwrap_or_default();
        let text = manifest["scripts"][&key.1].as_str().unwrap_or_default();
        let words = flat(programs(text));
        if words.iter().any(|words| walks(words, folder.is_empty())) {
            return true;
        }
        files.extend(named(loaded, &words, &[folder]));
    }
    let mut seen = BTreeMap::new();
    while let Some((file, from)) = files.pop() {
        if seen.insert(file.clone(), ()).is_some() {
            continue;
        }
        let own = graph::folder_of(&file);
        let text = loaded.text(&file).unwrap_or_default();
        if languages::is_shell(&loaded.root, &file) {
            let words = flat(programs(&text));
            // A script of the shell counts as one that stands at the top.
            if words.iter().any(|words| walks(words, true)) {
                return true;
            }
            files.extend(named(loaded, &words, &[own, &from]));
        } else if tsc::is_source(&file) || file.ends_with(".py") {
            if code_walks(&text) {
                return true;
            }
            let quoted: Vec<String> = graph::quoted(&text)
                .map(|(_, named)| named.to_owned())
                .collect();
            let imports = quoted
                .iter()
                .filter_map(|spec| graph::relative(&loaded.listed, &file, spec));
            files.extend(imports.flatten().map(|one| (one, from.clone())));
            files.extend(named(loaded, &[quoted], &[own, &from]));
        }
    }
    false
}

/// The programs of a text. The working folder by its variable is read as `.`, which it means.
fn programs(text: &str) -> Vec<Vec<String>> {
    let mut plain = text.replace("$(pwd)", ".").replace("${PWD}", ".");
    let ends = |at: usize, text: &str| {
        let after = text.get(at + "$PWD".len()..).unwrap_or_default();
        !after.starts_with(|sign: char| sign.is_alphanumeric() || sign == '_')
    };
    let found: Vec<usize> = plain.match_indices("$PWD").map(|(at, _)| at).collect();
    for at in found.into_iter().rev() {
        if ends(at, &plain) {
            plain.replace_range(at..at + "$PWD".len(), ".");
        }
    }
    super::programs(&plain)
}

/// The programs, with those of each word that is a whole command, as `concurrently` takes them.
fn flat(mut found: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let commands: Vec<Vec<String>> = found
        .iter()
        .flatten()
        .filter(|word| word.contains(' '))
        .flat_map(|word| programs(word))
        .collect();
    if !commands.is_empty() {
        found.extend(flat(commands));
    }
    found
}

/// The files of the project that the words name, from one of these folders or one that a `cd` goes to, each with the
/// folder where it starts.
fn named(
    loaded: &work::Loaded,
    programs: &[Vec<String>],
    folders: &[&str],
) -> Vec<(String, String)> {
    let mut places: Vec<String> = folders.iter().map(|one| (*one).to_owned()).collect();
    for words in programs {
        if let [first, to, ..] = words.as_slice()
            && first == "cd"
        {
            let more: Vec<String> = places
                .iter()
                .filter_map(|from| project_path(from, to))
                .collect();
            places.extend(more);
        }
    }
    let words = programs.iter().flatten();
    let words = words.flat_map(|word| word.split('='));
    words
        .flat_map(|word| places.iter().map(move |from| (from, word)))
        .filter_map(|(from, word)| {
            let file = project_path(from, word)?;
            loaded.listed.contains(&file).then(|| (file, from.clone()))
        })
        .collect()
}

fn last(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

/// Whether the words of a program take the whole project. In a package, `.` and `*` mean that package alone.
fn walks(words: &[String], is_top: bool) -> bool {
    let leads_up =
        |word: &String| word == ":/" || ["..", "../", "../*"].iter().any(|end| word.ends_with(end));
    if words.iter().any(leads_up) {
        return true;
    }
    if !is_top {
        return false;
    }
    let Some((first, rest)) = words.split_first() else {
        return false;
    };
    let is_git = last(first) == "git"
        && rest
            .iter()
            .any(|word| ["grep", "ls-files", "archive"].contains(&word.as_str()));
    let is_tsc = words.iter().any(|word| last(word) == "tsc");
    let befores = std::iter::once("").chain(words.iter().map(String::as_str));
    let names_all = words.iter().zip(befores).any(|(word, before)| {
        // `cd .` and `tsc -p .` read no other file, and `.` as a program reads the one that it names.
        let is_plain = word == "."
            && (before.is_empty()
                || before == "cd"
                || is_tsc && ["-p", "--project"].contains(&before));
        ALL.contains(&word.as_str()) && !is_plain
    });
    is_git || names_all || searches_all(last(first), rest)
}

/// Whether `find`, `rg` or a recursive `grep` gets no path, so it starts where it stands.
fn searches_all(program: &str, rest: &[String]) -> bool {
    const VALUED: [&str; 15] = [
        "-e",
        "-f",
        "-g",
        "-t",
        "-T",
        "-A",
        "-B",
        "-C",
        "-m",
        "-j",
        "--regexp",
        "--file",
        "--glob",
        "--type",
        "--max-count",
    ];
    if program == "find" {
        let mut rest = rest
            .iter()
            .skip_while(|word| ["-H", "-L", "-P"].contains(&word.as_str()));
        return rest
            .next()
            .is_none_or(|word| word.starts_with(['-', '(', '!']));
    }
    let is_recursive = |word: &String| {
        word == "--recursive"
            || word.starts_with('-') && !word.starts_with("--") && word.contains(['r', 'R'])
    };
    if !(program == "rg" || program == "grep" && rest.iter().any(is_recursive)) {
        return false;
    }
    let (mut paths_and_pattern, mut wanted) = (0, 1);
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        if ["-e", "-f", "--regexp", "--file", "--files"].contains(&word.as_str()) {
            wanted = 0;
        }
        if VALUED.contains(&word.as_str()) {
            words.next();
        } else if !word.starts_with('-') {
            paths_and_pattern += 1;
        }
    }
    paths_and_pattern <= wanted
}

/// The same for a script of JavaScript, TypeScript or Python.
fn code_walks(text: &str) -> bool {
    let quoted: BTreeSet<&str> = graph::quoted(text).map(|(_, named)| named).collect();
    let is_all = |named: &&str| {
        ALL.contains(named)
            || named.starts_with("**/")
            || ["/..", "../", "/../*"]
                .iter()
                .any(|end| named.ends_with(end))
    };
    let lists = quoted.contains("ls-files") || quoted.contains("grep");
    quoted.iter().any(is_all)
        || text.contains("git ls-files")
        || text.contains("git grep")
        || quoted.contains("git") && lists
        || text.contains("process.cwd()") && text.contains("readdir")
}
