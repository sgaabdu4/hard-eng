//! The added Dart lines that owe a test: a line that only the format moved or split holds no new token,
//! and in a file that no test loads, a directive, an annotation or a renamed name runs nothing new.

use crate::git::{self, Added, Change, GitError};
use similar::{Algorithm, DiffOp, TextDiff, capture_diff_slices};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::{Node, Parser};

/// No test run shows that one of these works, and a file that no test loads owes nothing for it.
const SILENT: [&str; 5] = [
    "import_or_export",
    "part_directive",
    "part_of_directive",
    "library_name",
    "annotation",
];
/// The name of one of these is a declaration.
const DECLARING: [&str; 16] = [
    "class_declaration",
    "mixin_declaration",
    "mixin_application_class",
    "enum_declaration",
    "enum_entry",
    "extension_declaration",
    "extension_type_declaration",
    "function_signature",
    "getter_signature",
    "setter_signature",
    "initialized_identifier",
    "initialized_variable_declaration",
    "static_final_declaration",
    "formal_parameter",
    "type_alias",
    "variable_pattern",
];
/// How many later hunks can close a move of the format tool that one hunk alone does not.
const REACH: usize = 50;

struct Token {
    text: String,
    rows: (usize, usize),
    is_trailing: bool,
    is_silent: bool,
    is_name: bool,
    is_declared: bool,
}

/// An old name and the new one at the same place.
type Pair = (String, String);

/// What one file changed, by rows of the new text.
#[derive(Default)]
struct Diffed {
    rows: BTreeSet<usize>,
    owing: BTreeSet<usize>,
    renamed: Vec<(usize, Pair, bool)>,
}

pub(crate) struct Narrowed {
    pub(crate) added: Added,
    /// The lines that owe nothing while no test loads their file.
    pub(crate) quiet: BTreeMap<String, BTreeSet<u32>>,
}

/// The comments that change what a run or its report does.
fn is_word_comment(text: &str) -> bool {
    text.contains("coverage:ignore") || text.starts_with("// @dart")
}

fn push(node: Node<'_>, from: usize, to: usize, text: &str, found: &mut Vec<Token>) {
    let Some(word) = text.get(from..to).filter(|word| !word.is_empty()) else {
        return;
    };
    found.push(Token {
        text: word.to_owned(),
        rows: (node.start_position().row, node.end_position().row),
        is_trailing: node.kind() == "," && is_trailing(node),
        is_silent: is_silent(node),
        is_name: node.kind().contains("identifier"),
        is_declared: is_declared(node),
    });
}

fn is_silent(node: Node<'_>) -> bool {
    std::iter::successors(Some(node), Node::parent).any(|one| SILENT.contains(&one.kind()))
}

fn is_declared(node: Node<'_>) -> bool {
    let is_name = |one: &Node<'_>| one.kind().ends_with("identifier");
    let Some(parent) = node.parent().filter(|_| is_name(&node)) else {
        return false;
    };
    let mut cursor = parent.walk();
    let name = parent.child_by_field_name("name");
    let name = name.or_else(|| parent.children(&mut cursor).find(is_name));
    DECLARING.contains(&parent.kind()) && name == Some(node)
}

fn walk(node: Node<'_>, text: &str, found: &mut Vec<Token>) {
    let (start, end) = (node.start_byte(), node.end_byte());
    if node.kind().ends_with("comment") {
        if text.get(start..end).is_some_and(is_word_comment) {
            push(node, start, end, text, found);
        }
        return;
    }
    if node.child_count() == 0 {
        return push(node, start, end, text, found);
    }
    // The parser can skip the blank at the start of a string, which is no matter of the format.
    let is_string = node.kind().starts_with("string_literal_");
    let mut held = start;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if is_string {
            push(node, held, child.start_byte(), text, found);
            held = child.end_byte();
        }
        walk(child, text, found);
    }
}

/// A comma that the format tool adds or takes away. The one of a record with one field makes the record.
fn is_trailing(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let mut cursor = parent.walk();
    let commas = parent.children(&mut cursor).filter(|one| one.kind() == ",");
    !(parent.kind().starts_with("record_") && commas.count() == 1)
}

/// `None` for a text that the parser cannot read in full, so that each of its lines stays added.
fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_dart::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(text, None)?;
    if tree.root_node().has_error() {
        return None;
    }
    let mut found = Vec::new();
    walk(tree.root_node(), text, &mut found);
    let mut kept: Vec<Token> = Vec::new();
    for token in found {
        let closes = matches!(token.text.as_str(), ")" | "]" | "}" | ">" | ";");
        if closes && kept.last().is_some_and(|last| last.is_trailing) {
            kept.pop();
        }
        kept.push(token);
    }
    Some(kept)
}

fn between(tokens: &[Token], rows: (usize, usize)) -> (usize, Vec<&str>) {
    let from = tokens.partition_point(|token| token.rows.1 < rows.0);
    let to = tokens.partition_point(|token| token.rows.0 < rows.1);
    let words = tokens.get(from..to.max(from)).unwrap_or_default();
    (
        from,
        words.iter().map(|token| token.text.as_str()).collect(),
    )
}

impl Diffed {
    fn mark(&mut self, token: &Token, is_silent: bool) {
        self.rows.extend(token.rows.0..=token.rows.1);
        if !is_silent {
            self.owing.extend(token.rows.0..=token.rows.1);
        }
    }

    /// One change of a run of tokens. `old` and `new` are the tokens of the two sides.
    fn take(&mut self, old: &[Token], new: &[Token], op: &DiffOp, first: (usize, usize)) {
        let gone = old
            .get(first.0 + op.old_range().start..first.0 + op.old_range().end)
            .unwrap_or_default();
        let at = first.1 + op.new_range().start;
        let came = new
            .get(at..first.1 + op.new_range().end)
            .unwrap_or_default();
        let is_all_silent = gone.iter().all(|token| token.is_silent);
        match op {
            DiffOp::Equal { .. } => {}
            // What went away changed the lines on both sides of its place.
            DiffOp::Delete { .. } => {
                let sides = new.get(at.saturating_sub(1)..(at + 1).min(new.len()));
                for token in sides.unwrap_or_default() {
                    self.mark(token, is_all_silent);
                }
            }
            DiffOp::Insert { .. } => {
                for token in came {
                    self.mark(token, token.is_silent);
                }
            }
            DiffOp::Replace { .. } => {
                let pairs = || gone.iter().zip(came);
                let is_renaming = gone.len() == came.len()
                    && pairs().all(|(one, two)| one.text == two.text || one.is_name && two.is_name);
                for (number, token) in came.iter().enumerate() {
                    let was = gone.get(number).filter(|_| is_renaming);
                    match was {
                        Some(was) if was.text != token.text => {
                            self.mark(token, true);
                            let pair = (was.text.clone(), token.text.clone());
                            let is_declaration = was.is_declared && token.is_declared;
                            self.renamed.push((token.rows.0, pair, is_declaration));
                        }
                        Some(_) => {}
                        None => self.mark(token, is_all_silent && token.is_silent),
                    }
                }
            }
        }
    }
}

/// The rows of the new text that hold a token which the old one has not at this place.
fn diffed(old: &str, new: &str) -> Option<Diffed> {
    let (old, new) = (&old.replace("\r\n", "\n"), &new.replace("\r\n", "\n"));
    let (old_tokens, new_tokens) = (tokens(old)?, tokens(new)?);
    let lines = TextDiff::from_lines(old, new);
    let hunks: Vec<(usize, usize, usize, usize)> = lines
        .ops()
        .iter()
        .filter(|op| !matches!(op, DiffOp::Equal { .. }))
        .map(|op| {
            let (old, new) = (op.old_range(), op.new_range());
            (old.start, old.end, new.start, new.end)
        })
        .collect();
    let mut found = Diffed::default();
    let mut at = 0;
    while let Some(&(old_from, old_to, new_from, new_to)) = hunks.get(at) {
        let same = hunks
            .iter()
            .enumerate()
            .skip(at)
            .take(REACH)
            .find(|(_, end)| {
                between(&old_tokens, (old_from, end.1)).1
                    == between(&new_tokens, (new_from, end.3)).1
            });
        if let Some((last, _)) = same {
            at = last + 1;
            continue;
        }
        at += 1;
        let (old_first, before) = between(&old_tokens, (old_from, old_to));
        let (new_first, after) = between(&new_tokens, (new_from, new_to));
        for op in capture_diff_slices(Algorithm::Myers, &before, &after) {
            found.take(&old_tokens, &new_tokens, &op, (old_first, new_first));
        }
    }
    Some(found)
}

/// Whether the text at `base` of a Dart file declares `name`, or may do so.
fn is_declared_at_base(
    root: &Path,
    base: &str,
    names: &BTreeSet<&str>,
) -> Result<BTreeSet<String>, GitError> {
    let mut found = BTreeSet::new();
    let mut files = git::files_at(root, base, ".")?;
    files.retain(|file| file.ends_with(".dart"));
    for part in files.chunks(500) {
        for (_, bytes) in git::texts_at(root, base, part)? {
            // The tool of Dart reads no file that is not UTF-8.
            let Ok(text) = String::from_utf8(bytes) else {
                continue;
            };
            let held: Vec<&str> = names
                .iter()
                .copied()
                .filter(|name| text.contains(name))
                .collect();
            if held.is_empty() {
                continue;
            }
            let tokens = tokens(&text);
            let declares = |name: &&str| {
                tokens.as_ref().is_none_or(|tokens| {
                    tokens
                        .iter()
                        .any(|token| token.is_declared && token.text == *name)
                })
            };
            found.extend(held.into_iter().filter(declares).map(str::to_owned));
        }
    }
    Ok(found)
}

/// The names that the whole change renamed, their declaration included. A name that was declared
/// before is another thing that exists, so a change to it is a swap.
fn renames(
    root: &Path,
    base: &str,
    files: &BTreeMap<&str, Diffed>,
) -> Result<BTreeSet<Pair>, GitError> {
    let every = || files.values().flat_map(|file| &file.renamed);
    let is_one =
        |pair: &Pair| every().all(|(_, other, _)| (other.0 == pair.0) == (other.1 == pair.1));
    let mut found: BTreeSet<Pair> = every()
        .filter(|(_, pair, is_declaration)| *is_declaration && is_one(pair))
        .map(|(_, pair, _)| pair.clone())
        .collect();
    if !found.is_empty() {
        let names = found.iter().map(|pair| pair.1.as_str()).collect();
        let old = is_declared_at_base(root, base, &names)?;
        found.retain(|pair| !old.contains(&pair.1));
    }
    Ok(found)
}

/// The text at the base of each file, also of one that moved, as long as each test moved or stayed.
fn olds(
    root: &Path,
    base: &str,
    changes: &[Change],
    wanted: &BTreeSet<&str>,
) -> Result<BTreeMap<String, String>, GitError> {
    let mut found = git::modified_texts(root, base, wanted)?;
    found.extend(git::moved_texts_beside_their_tests(
        root, base, changes, wanted,
    )?);
    Ok(found)
}

pub(crate) fn narrowed(
    root: &Path,
    base: &str,
    changes: &[Change],
    added: &Added,
) -> Result<Narrowed, GitError> {
    // A test file can hold the declaration that was renamed.
    let changed = changes
        .iter()
        .filter(|change| !change.deleted && change.path.ends_with(".dart"));
    let lines = added.lines.iter().map(|line| line.path.as_str());
    let wanted: BTreeSet<&str> = changed
        .map(|change| change.path.as_str())
        .chain(lines)
        .collect();
    let olds = olds(root, base, changes, &wanted)?;
    let mut files = BTreeMap::new();
    for path in wanted {
        let now =
            git::read_project_file(root, path).and_then(|bytes| String::from_utf8(bytes).ok());
        let old = olds.get(path).map_or("", String::as_str);
        if let Some(found) = now.and_then(|now| diffed(old, &now)) {
            files.insert(path, found);
        }
    }
    let renames = renames(root, base, &files)?;
    let mut kept = Vec::new();
    let mut quiet: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    for line in &added.lines {
        let Some(file) = files.get(line.path.as_str()) else {
            kept.push(line.clone());
            continue;
        };
        let row = usize::try_from(line.line).map_or(usize::MAX, |line| line.saturating_sub(1));
        if !file.rows.contains(&row) {
            continue;
        }
        let mut here = file.renamed.iter().filter(|(at, ..)| *at == row);
        if !file.owing.contains(&row) && here.all(|(_, pair, _)| renames.contains(pair)) {
            quiet
                .entry(line.path.clone())
                .or_default()
                .insert(line.line);
        }
        kept.push(line.clone());
    }
    Ok(Narrowed {
        added: Added {
            lines: kept,
            unknown: added.unknown.clone(),
        },
        quiet,
    })
}
