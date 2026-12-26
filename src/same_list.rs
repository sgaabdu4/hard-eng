//! Rule `same-list`: a fixed list of words, such as the states of an order, stands in one file of a package.

use crate::added_places::language;
use crate::git::{self, Change, GitError};
use crate::recordings::{Finding, Found};
use crate::{foreign, tool_output};
use ast_grep_language::LanguageExt;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::{Node, Parser};

pub(crate) const RULE: &str = "same-list";
/// Shorter lists, such as yes, no and unknown, are often equal by chance.
const LEAST: usize = 4;
const PACKAGES: [&str; 4] = [
    "package.json",
    "pubspec.yaml",
    "pyproject.toml",
    "requirements.txt",
];
/// Nodes between a file and the value of a constant or a type.
const WAY: &[&str] = &[
    "program",
    "module",
    "source_file",
    "export_statement",
    "lexical_declaration",
    "type_alias_declaration",
    "variable_declarator",
    "as_expression",
    "satisfies_expression",
    "parenthesized_expression",
    "type_assertion",
    "variable_declaration",
    "public_field_definition",
    "arguments",
    "expression_statement",
    "assignment",
    "argument_list",
    "top_level_variable_declaration",
    "static_final_declaration_list",
    "static_final_declaration",
    "initialized_identifier_list",
    "initialized_identifier",
    "class_declaration",
    "class_body",
    "member_declaration",
    "declaration",
];
const NAMED: [&str; 6] = [
    "type_alias_declaration",
    "variable_declarator",
    "static_final_declaration",
    "initialized_identifier",
    "public_field_definition",
    "assignment",
];
const LISTS: [&str; 7] = [
    "array",
    "list",
    "tuple",
    "set",
    "list_literal",
    "set_or_map_literal",
    "union_type",
];
/// Calls that only wrap a list.
const WRAPS: [&str; 6] = ["Set", "Object.freeze", "set", "frozenset", "tuple", "list"];
const LITERALS: [&str; 2] = ["Literal", "typing.Literal"];
/// The names that a Python file gives on. Another file can give on the same ones.
const EXPORTS: &str = "__all__";

type Words = BTreeSet<String>;

struct List {
    name: String,
    words: Words,
    /// The first and the last line.
    lines: (u32, u32),
}

fn line(row: usize) -> u32 {
    u32::try_from(row + 1).unwrap_or(u32::MAX)
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

/// `None` when the list holds anything but words.
fn words(list: Node<'_>, text: &str) -> Option<Words> {
    let mut found = Words::new();
    let mut open = children(list);
    if list.kind() == "subscript" {
        open.remove(0);
    }
    while let Some(node) = open.pop() {
        match node.kind() {
            "comment" | "type_arguments" => {}
            "union_type" | "literal_type" => open.extend(children(node)),
            "string" | "string_literal" => {
                let quoted = text.get(node.byte_range())?;
                let quote = quoted.chars().next().filter(|one| "\"'".contains(*one))?;
                let word = quoted.strip_prefix(quote)?.strip_suffix(quote)?;
                if word.len() < 2 || word.parse::<f64>().is_ok() {
                    return None;
                }
                found.insert(word.to_owned());
            }
            _ => return None,
        }
    }
    (found.len() >= LEAST).then_some(found)
}

fn lists(path: &str, text: &str) -> Vec<List> {
    let mut parser = Parser::new();
    let is_set = language(path)
        .is_some_and(|language| parser.set_language(&language.get_ts_language()).is_ok());
    let Some(tree) = is_set.then(|| parser.parse(text, None)).flatten() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut open = vec![(tree.root_node(), "")];
    while let Some((node, name)) = open.pop() {
        let first = |node: Node<'_>| {
            let child = node.named_child(0);
            child.and_then(|child| text.get(child.byte_range()))
        };
        let kind = node.kind();
        let is_literal =
            kind == "subscript" && first(node).is_some_and(|name| LITERALS.contains(&name));
        if LISTS.contains(&kind) || is_literal {
            found.extend(words(node, text).map(|words| List {
                name: name.to_owned(),
                words,
                lines: (
                    line(node.start_position().row),
                    line(node.end_position().row),
                ),
            }));
            continue;
        }
        let is_call = ["new_expression", "call_expression", "call"].contains(&kind);
        let wraps = is_call && first(node).is_some_and(|called| WRAPS.contains(&called));
        if wraps || !is_call && WAY.contains(&kind) {
            let own = node.child_by_field_name("name");
            let own = own.map_or_else(|| first(node), |own| text.get(own.byte_range()));
            let name = own.filter(|_| NAMED.contains(&kind)).unwrap_or(name);
            open.extend(children(node).into_iter().map(|child| (child, name)));
        }
    }
    found.retain(|list: &List| list.name != EXPORTS);
    found.sort_by_key(|list| list.lines);
    found
}

/// The folder of the nearest package file, whose code can use one list.
fn package<'p>(root: &Path, path: &'p str) -> &'p str {
    let mut folder = path;
    while let Some((above, _)) = folder.rsplit_once('/') {
        folder = above;
        let holds = |file: &str| root.join(folder).join(file).is_file();
        if PACKAGES.iter().any(|file| holds(file)) {
            return folder;
        }
    }
    ""
}

fn is_judged(root: &Path, path: &str, text: &str) -> bool {
    language(path).is_some()
        && !foreign::is_foreign(root, path)
        && !tool_output::is_generated(path, text)
}

/// TypeScript and JavaScript can use a list of each other.
fn ending(path: &str) -> &str {
    match path.rsplit('.').next().unwrap_or(path) {
        "dart" => "dart",
        "py" | "pyi" => "py",
        _ => "ts",
    }
}

fn present(root: &Path, path: &str) -> Vec<List> {
    let bytes = git::read_project_file(root, path);
    let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok());
    let text = text.filter(|text| is_judged(root, path, text));
    text.map_or_else(Vec::new, |text| lists(path, &text))
}

/// A list that the change writes, with the line that is new.
struct New {
    path: String,
    at: u32,
    list: List,
}

/// The new lists, the last file first.
fn written(root: &Path, changes: &[Change], is_new: impl Fn(&str, u32) -> bool) -> Vec<New> {
    let mut found = Vec::new();
    let paths = changes.iter().rev().filter(|change| !change.deleted);
    for path in paths.map(|change| change.path.as_str()) {
        if language(path).is_none() {
            continue;
        }
        for list in present(root, path) {
            let (first, last) = list.lines;
            if let Some(at) = (first..=last).find(|line| is_new(path, *line)) {
                let path = path.to_owned();
                found.push(New { path, at, list });
            }
        }
    }
    found
}

/// The files that can hold one of the lists, each read once.
fn holders(root: &Path, new: &[New]) -> Result<BTreeMap<String, Vec<List>>, GitError> {
    let longest = |one: &New| one.list.words.iter().max_by_key(|word| word.len()).cloned();
    let words: BTreeSet<String> = new.iter().filter_map(longest).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let mut found = BTreeMap::new();
    if words.is_empty() {
        return Ok(found);
    }
    for path in git::paths_with(root, &words)? {
        if language(&path).is_some() {
            let lists = present(root, &path);
            found.insert(path, lists);
        }
    }
    Ok(found)
}

/// The lists of the changed files as they were at the base.
fn before(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<BTreeMap<String, Vec<List>>, GitError> {
    let mut held = BTreeMap::new();
    for change in changes
        .iter()
        .filter(|change| language(&change.path).is_some())
    {
        let bytes = git::file_at(root, base, &change.path)?;
        if let Some(text) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) {
            held.insert(change.path.clone(), lists(&change.path, &text));
        }
    }
    Ok(held)
}

fn named(list: &List) -> &str {
    match list.name.as_str() {
        "" => "the list",
        name => name,
    }
}

pub(crate) fn judge(
    root: &Path,
    base: &str,
    changes: &[Change],
    is_new: impl Fn(&str, u32) -> bool,
) -> Result<Found, GitError> {
    let mut found = Found::default();
    let new = written(root, changes, is_new);
    let holders = holders(root, &new)?;
    let changed: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    let mut held = None;
    let mut told = BTreeSet::new();
    for New { path, at, list } in &new {
        let home = package(root, path);
        let others: Vec<(&String, &List)> = holders
            .iter()
            .filter(|(other, _)| *other != path && ending(other) == ending(path))
            .filter_map(|(other, lists)| {
                let same = lists.iter().find(|one| one.words == list.words)?;
                (package(root, other) == home).then_some((other, same))
            })
            .collect();
        let Some((other, same)) = others.first() else {
            continue;
        };
        if !told.insert((home, &list.words)) {
            continue;
        }
        if held.is_none() {
            held = Some(before(root, base, changes)?);
        }
        let Some(held) = &held else {
            continue;
        };
        let was = |path: &str, name: &str| {
            let lists = held.get(path).map(Vec::as_slice).unwrap_or_default();
            let lists = lists.iter().filter(|list| list.name == name);
            lists.map(|list| &list.words).collect::<BTreeSet<_>>()
        };
        let unchanged = others
            .iter()
            .filter(|(path, _)| !changed.contains(path.as_str()));
        // The package of a file that is gone can have a new place.
        let equal = held.iter().filter(|(path, lists)| {
            let is_near = !root.join(path).exists() || package(root, path) == home;
            is_near && lists.iter().any(|one| one.words == list.words)
        });
        // A list that grew in both places, or a file with a new name, is no new copy.
        let grew = !was(path, &list.name).is_disjoint(&was(other, &same.name));
        if grew || unchanged.count() + equal.count() > others.len() {
            found.old += 1;
            continue;
        }
        found.findings.push(Finding {
            file: path.clone(),
            line: *at,
            rule: RULE,
            message: format!(
                "{} holds the same {} words as {} in line {} of {other}. Keep the list in one of the two files and use it in both",
                named(list),
                list.words.len(),
                named(same),
                same.lines.0,
            ),
        });
    }
    Ok(found)
}
