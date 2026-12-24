use crate::git;
use crate::graph;
use crate::test_calls::{MODIFIERS, literal, parsed};
use crate::verify::{self, is_test_file};
use crate::work::{self, CheckError};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use tree_sitter::Node;

#[derive(Debug, Clone)]
pub(super) struct Case {
    pub(super) file: String,
    pub(super) title: String,
    key: String,
    /// The titles of the groups around it, which can have another start for equal cases.
    groups: String,
    body: String,
    /// Each row of its `each` table.
    rows: Vec<String>,
    pub(super) line: u32,
    range: Range<usize>,
    pub(super) uses: BTreeSet<String>,
}

/// The lines of the test cases in each test file.
pub(super) type Written = BTreeMap<String, BTreeSet<u32>>;

/// The cases that the change removes, and those that it writes or changes.
pub(super) fn removed(loaded: &work::Loaded) -> Result<(Vec<Case>, Written), CheckError> {
    let changed: Vec<&str> = loaded
        .changes
        .iter()
        .map(|change| change.path.as_str())
        .filter(|file| is_test_file(file) && !work::has_modules_folder(file))
        .collect();
    if changed.is_empty() {
        return Ok((Vec::new(), Written::new()));
    }
    let skipped = |packages: &BTreeSet<String>, file: &str| {
        graph::owner(packages.iter(), file)
            .is_none_or(|package| work::has_dot_folder(package, file))
    };
    let played_before = verify::played_at_base(loaded);
    let played = loaded.played(loaded.listed.iter().filter(|file| is_test_file(file)));
    let base_files: BTreeSet<&str> = loaded.base_files.iter().map(String::as_str).collect();
    let is_judged = |file: &&str| {
        base_files.contains(file)
            && !played_before.contains(*file)
            && !skipped(&loaded.base_packages, file)
    };
    let olds: Vec<&str> = changed.iter().copied().filter(is_judged).collect();
    let texts = git::bytes_at(&loaded.root, &loaded.base, &olds)?;
    let (mut before, mut now) = (Vec::new(), Vec::new());
    for (file, bytes) in olds.into_iter().zip(texts) {
        if let Ok(source) = String::from_utf8(bytes) {
            before.extend(cases(file, &source));
        }
    }
    for file in changed {
        if loaded.listed.contains(file)
            && !played.contains(file)
            && !skipped(&loaded.head_packages, file)
            && let Some(source) = loaded.text(file)
        {
            now.extend(cases(file, &source));
        }
    }
    let mut written = Written::new();
    for new in &now {
        // A new title or a row that left makes no new test.
        let is_same =
            |old: &Case| old.body == new.body && new.rows.iter().all(|row| old.rows.contains(row));
        if !before.iter().any(is_same) {
            let lines = written.entry(new.file.clone()).or_default();
            lines.insert(new.line);
        }
    }
    Ok((unmatched(before, &now), written))
}

fn unmatched(mut before: Vec<Case>, now: &[Case]) -> Vec<Case> {
    let mut used = vec![false; now.len()];
    let same_file = |old: &Case, new: &Case| old.file == new.file && old.key == new.key;
    let unchanged = |old: &Case, new: &Case| same_file(old, new) && old.body == new.body;
    let untouched = |old: &Case, new: &Case| unchanged(old, new) && old.groups == new.groups;
    let moved = |old: &Case, new: &Case| old.key == new.key && old.body == new.body;
    for matches in [
        &untouched as &dyn Fn(&Case, &Case) -> bool,
        &unchanged,
        &same_file,
        &moved,
    ] {
        before.retain(|old| {
            let found = now
                .iter()
                .zip(&mut used)
                .find(|(new, used)| !**used && matches(old, new));
            match found {
                Some((_, used)) => {
                    *used = true;
                    false
                }
                None => true,
            }
        });
    }
    before
}

/// A file that does not parse holds no case, because no runner can start one from it.
fn cases(file: &str, source: &str) -> Vec<Case> {
    let Ok(tree) = parsed(file, source) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut waiting = vec![tree.root_node()];
    while let Some(node) = waiting.pop() {
        found.extend(case(file, source, node));
        let mut cursor = node.walk();
        waiting.extend(node.named_children(&mut cursor));
    }
    found.sort_by_key(|one| one.range.start);
    found
}

fn case(file: &str, source: &str, node: Node<'_>) -> Option<Case> {
    if node.kind() != "call_expression" {
        return None;
    }
    let is_factory = node.parent().is_some_and(|parent| {
        parent.kind() == "call_expression" && parent.child_by_field_name("function") == Some(node)
    });
    if is_factory {
        return None;
    }
    let table = table_of(source, node.child_by_field_name("function")?)?;
    let arguments = node.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let mut parts = arguments
        .named_children(&mut cursor)
        .filter(|child| child.kind() != "comment");
    let title_node = parts.next()?;
    let title = literal(title_node, source)
        .or_else(|| source.get(title_node.byte_range()))?
        .to_owned();
    let body: String = parts.map(|part| tokens(source, part)).collect();
    let rows = table.map_or_else(Vec::new, |table| rows(source, table));
    let table = table.map_or_else(String::new, |table| tokens(source, table));
    let mut uses = BTreeSet::new();
    walk(node, |inner| {
        if matches!(inner.kind(), "identifier" | "shorthand_property_identifier") {
            uses.extend(source.get(inner.byte_range()).map(str::to_owned));
        }
    });
    Some(Case {
        file: file.to_owned(),
        key: format!("{title}\u{1}{table}"),
        groups: groups(source, node),
        title,
        body,
        rows,
        line: u32::try_from(title_node.start_position().row + 1).ok()?,
        range: node.byte_range(),
        uses,
    })
}

fn rows(source: &str, table: Node<'_>) -> Vec<String> {
    let whole = table.named_child(0).filter(|one| one.kind() == "array");
    let Some(array) = whole else {
        return vec![tokens(source, table)];
    };
    let mut cursor = array.walk();
    let rows = array.named_children(&mut cursor);
    rows.filter(|row| row.kind() != "comment")
        .map(|row| tokens(source, row))
        .collect()
}

fn groups(source: &str, node: Node<'_>) -> String {
    let above = std::iter::successors(node.parent(), Node::parent);
    let titles = above
        .filter(|one| one.kind() == "call_expression")
        .filter_map(|one| {
            let title = one.child_by_field_name("arguments")?.named_child(0)?;
            source.get(title.byte_range())
        });
    titles.flat_map(|title| [title, "\u{1}"]).collect()
}

/// The `each` table of the callee of a test call. `None`: no test call.
fn table_of<'tree>(source: &str, callee: Node<'tree>) -> Option<Option<Node<'tree>>> {
    let text = |node: Node<'_>| source.get(node.byte_range());
    let mut callee = callee;
    let mut table = None;
    let mut arguments = None;
    loop {
        callee = match callee.kind() {
            "identifier" => {
                return matches!(text(callee)?, "test" | "it" | "xtest" | "xit").then_some(table);
            }
            "member_expression" => {
                let word = text(callee.child_by_field_name("property")?)?;
                if word == "each" {
                    table = arguments;
                } else if !MODIFIERS.contains(&word) {
                    return None;
                }
                callee.child_by_field_name("object")?
            }
            "call_expression" => {
                arguments = callee.child_by_field_name("arguments");
                callee.child_by_field_name("function")?
            }
            _ => return None,
        };
    }
}

pub(super) fn walk<'tree>(node: Node<'tree>, mut visit: impl FnMut(Node<'tree>)) {
    let mut waiting = vec![node];
    while let Some(node) = waiting.pop() {
        visit(node);
        let mut cursor = node.walk();
        waiting.extend(node.children(&mut cursor));
    }
}

/// Only the words of the code, so that a move to another depth changes nothing.
fn tokens(source: &str, node: Node<'_>) -> String {
    let mut leaves = Vec::new();
    walk(node, |inner| {
        if inner.child_count() == 0 && inner.kind() != "comment" {
            leaves.push(inner.byte_range());
        }
    });
    leaves.sort_by_key(|range| range.start);
    leaves
        .into_iter()
        .filter_map(|range| source.get(range))
        .flat_map(|leaf| [leaf, "\u{1}"])
        .collect()
}

/// Keeps the number of lines, so that each other case stays on its line.
pub(super) fn replaced(source: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut text = source.to_owned();
    for (range, with) in edits {
        let lines = |part: &str| part.matches('\n').count();
        let lost = source
            .get(range.clone())
            .map_or(0, |old| lines(old).saturating_sub(lines(&with)));
        text.replace_range(range, &(with + &"\n".repeat(lost)));
    }
    text
}

pub(super) fn only(file: &str, source: &str, lines: &BTreeSet<u32>) -> String {
    let cut = cases(file, source)
        .into_iter()
        .filter(|case| !lines.contains(&case.line))
        .map(|case| (case.range, "void 0".to_owned()))
        .collect();
    replaced(source, cut)
}
