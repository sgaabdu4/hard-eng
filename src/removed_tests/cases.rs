use super::form::form;
use crate::git;
use crate::graph;
use crate::plan_run;
use crate::test_calls::{self, Calls, MODIFIERS, literal, parsed};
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
    /// What each `expect` of it asks for: the code after `expect(...)`.
    expects: Vec<String>,
    /// Each row of its `each` table.
    rows: Vec<String>,
    pub(super) line: u32,
    last: u32,
    range: Range<usize>,
    pub(super) uses: BTreeSet<String>,
    /// It stands under a condition, in a loop or in a function that is no group, so a run can leave it out.
    is_guarded: bool,
    /// What each imported name that it uses means: the module and the name there.
    links: BTreeMap<String, (String, String)>,
    /// The id of a criterion, in a plan that the change leaves as it is, whose proof is this case of the base.
    pub(super) promise: Option<String>,
}

/// The lines of the cases that the run of the tests reports, for each test file that ran.
pub(crate) type Reported = BTreeMap<String, BTreeSet<u32>>;

/// The lines of the test cases in each test file.
pub(super) type Written = BTreeMap<String, BTreeSet<u32>>;

#[derive(Default)]
pub(super) struct Removed {
    /// The cases that the change removes.
    pub(super) cases: Vec<Case>,
    /// Those that it writes or changes.
    pub(super) written: Written,
    /// The changed test files whose base text the program cannot read.
    pub(super) unread: Vec<String>,
}

/// `reported`: a case of a file in it that has no line there did not run. Without it the text of the file counts.
pub(super) fn removed(
    loaded: &work::Loaded,
    reported: Option<&Reported>,
) -> Result<Removed, CheckError> {
    let changed: Vec<&str> = loaded
        .changes
        .iter()
        .map(|change| change.path.as_str())
        .filter(|file| is_test_file(file) && !work::has_modules_folder(file))
        .collect();
    if changed.is_empty() {
        return Ok(Removed::default());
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
    let mut unread = Vec::new();
    let old_files: BTreeSet<String> = loaded.base_files.iter().cloned().collect();
    let rows = kept_rows(loaded);
    for (file, bytes) in olds.into_iter().zip(texts) {
        let source = String::from_utf8(bytes).ok();
        let read = source
            .as_deref()
            .and_then(|source| Some((source, linked(file, source, &old_files)?)));
        match read {
            Some((source, mut cases)) => {
                promised(file, source, &rows, &mut cases);
                before.extend(cases);
            }
            None => unread.push(file.to_owned()),
        }
    }
    for file in changed {
        if loaded.listed.contains(file)
            && !played.contains(file)
            && !skipped(&loaded.head_packages, file)
            && let Some(source) = loaded.text(file)
        {
            now.extend(linked(file, &source, &loaded.listed).unwrap_or_default());
        }
    }
    // A case that was guarded before can have been left out before too.
    let was_guarded = |new: &Case| {
        let same = |old: &&Case| old.file == new.file && old.key == new.key;
        before.iter().find(same).is_some_and(|old| old.is_guarded)
    };
    now.retain(|new| {
        let lines = reported.and_then(|reported| reported.get(&new.file));
        lines.is_none_or(|lines| {
            lines
                .range(new.line.min(new.last)..=new.last)
                .next()
                .is_some()
        }) || was_guarded(new)
    });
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
    Ok(Removed {
        cases: unmatched(loaded, before, &now)?,
        written,
        unread,
    })
}

/// The rows of the plans that the change leaves as they were, also in a plan whose other rows change.
fn kept_rows(loaded: &work::Loaded) -> Vec<serde_json::Value> {
    let changed: BTreeSet<&str> = loaded.changes.iter().map(|one| one.path.as_str()).collect();
    let plans = loaded
        .base_files
        .iter()
        .filter(|file| crate::documents::plan_name(file).is_some());
    let mut kept = Vec::new();
    for file in plans {
        let now = loaded
            .text(file)
            .map(|text| plan_run::rows_of(&text))
            .unwrap_or_default();
        if !changed.contains(file.as_str()) {
            kept.extend(now);
            continue;
        }
        let before = loaded
            .base_text(file)
            .map(|text| plan_run::rows_of(&text))
            .unwrap_or_default();
        kept.extend(before.into_iter().filter(|row| now.contains(row)));
    }
    kept
}

/// Marks each case of the base that a row names as its proof.
fn promised(file: &str, source: &str, rows: &[serde_json::Value], cases: &mut [Case]) {
    for row in rows {
        let proof = &row["proof"];
        let (Some(id), Some(name)) = (row["id"].as_str(), proof["test"].as_str()) else {
            continue;
        };
        if proof["file"].as_str() == Some(file)
            && let Ok(Calls::One(text)) = test_calls::named(file, source, name)
        {
            let named = cases
                .iter_mut()
                .filter(|case| source.get(case.range.clone()) == Some(text));
            for case in named {
                case.promise = Some(id.to_owned());
            }
        }
    }
}

fn unmatched(
    loaded: &work::Loaded,
    mut before: Vec<Case>,
    now: &[Case],
) -> Result<Vec<Case>, CheckError> {
    let mut used = vec![false; now.len()];
    let same_file = |old: &Case, new: &Case| old.file == new.file && old.key == new.key;
    let unchanged = |old: &Case, new: &Case| same_file(old, new) && old.body == new.body;
    // A case that a criterion names runs against the new code when what it expects changed,
    // or when either form has no `expect` to compare.
    let renewed = |old: &Case, new: &Case| {
        let same_asked =
            !old.expects.is_empty() && !new.expects.is_empty() && old.expects == new.expects;
        same_file(old, new) && (old.promise.is_none() || same_asked)
    };
    let untouched = |old: &Case, new: &Case| unchanged(old, new) && old.groups == new.groups;
    let mut take = |before: &mut Vec<Case>, matches: &dyn Fn(&Case, &Case) -> bool| {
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
    };
    for matches in [
        &untouched as &dyn Fn(&Case, &Case) -> bool,
        &unchanged,
        &renewed,
    ] {
        take(&mut before, matches);
    }
    let is_same = |old: &Case, new: &Case| old.key == new.key && old.body == new.body;
    if !before
        .iter()
        .any(|old| now.iter().any(|new| is_same(old, new)))
    {
        return Ok(before);
    }
    let tree = git::TreeHasher::new(&loaded.root).hash()?;
    let moves = git::renames(&loaded.root, &loaded.base, &tree)?;
    let moves: BTreeMap<String, String> = moves.into_iter().collect();
    // The same words can test another module from another folder.
    let is_linked = |old: &Case, new: &Case| {
        old.links.iter().all(|(name, (module, export))| {
            let module = moves.get(module).unwrap_or(module);
            let link = new.links.get(name);
            link.is_some_and(|(to, name_there)| to == module && name_there == export)
        })
    };
    take(&mut before, &|old, new| {
        is_same(old, new) && is_linked(old, new)
    });
    Ok(before)
}

/// The cases with what their imports mean among `files`. `None`: the file cannot be read.
fn linked(file: &str, source: &str, files: &BTreeSet<String>) -> Option<Vec<Case>> {
    let mut found = cases(file, source)?;
    let links = super::gone::links(files, file, source);
    for case in &mut found {
        let used = links.iter().filter(|(name, _)| case.uses.contains(*name));
        case.links = used
            .map(|(name, link)| (name.clone(), link.clone()))
            .collect();
    }
    Some(found)
}

fn cases(file: &str, source: &str) -> Option<Vec<Case>> {
    let tree = parsed(file, source).ok()?;
    let mut found = Vec::new();
    let mut waiting = vec![tree.root_node()];
    while let Some(node) = waiting.pop() {
        found.extend(case(file, source, node));
        let mut cursor = node.walk();
        waiting.extend(node.named_children(&mut cursor));
    }
    found.sort_by_key(|one| one.range.start);
    Some(found)
}

fn is_guarded(node: Node<'_>) -> bool {
    let mut inner = node;
    while let Some(outer) = inner.parent() {
        let is_open = match outer.kind() {
            "program"
            | "expression_statement"
            | "statement_block"
            | "arguments"
            | "call_expression" => true,
            "arrow_function" | "function_expression" => {
                outer.parent().is_some_and(|one| one.kind() == "arguments")
            }
            _ => false,
        };
        if !is_open {
            return true;
        }
        inner = outer;
    }
    false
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
    let name = form(source, title_node);
    let body: String = parts.map(|part| form(source, part)).collect();
    let rows = table.map_or_else(Vec::new, |table| rows(source, table));
    let table = table.map_or_else(String::new, |table| form(source, table));
    let mut uses = BTreeSet::new();
    walk(node, |inner| {
        if matches!(inner.kind(), "identifier" | "shorthand_property_identifier") {
            uses.extend(source.get(inner.byte_range()).map(str::to_owned));
        }
    });
    Some(Case {
        file: file.to_owned(),
        key: format!("{name}{table}"),
        groups: groups(source, node),
        title,
        body,
        expects: expects(source, node),
        rows,
        line: u32::try_from(title_node.start_position().row + 1).ok()?,
        last: u32::try_from(node.end_position().row + 1).ok()?,
        range: node.byte_range(),
        uses,
        is_guarded: is_guarded(node),
        links: BTreeMap::new(),
        promise: None,
    })
}

fn expects(source: &str, case: Node<'_>) -> Vec<String> {
    let mut found = Vec::new();
    walk(case, |inner| {
        let name = inner.child_by_field_name("function");
        if inner.kind() != "call_expression"
            || name.and_then(|name| source.get(name.byte_range())) != Some("expect")
        {
            return;
        }
        let mut whole = inner;
        while let Some(outer) = whole.parent()
            && (outer.kind() == "member_expression"
                && outer.child_by_field_name("object") == Some(whole)
                || outer.kind() == "call_expression"
                    && outer.child_by_field_name("function") == Some(whole))
        {
            whole = outer;
        }
        let asked = form(source, whole);
        let asked = asked.strip_prefix(&form(source, inner));
        found.extend(asked.map(str::to_owned));
    });
    found.sort();
    found
}

fn rows(source: &str, table: Node<'_>) -> Vec<String> {
    let whole = table.named_child(0).filter(|one| one.kind() == "array");
    let Some(array) = whole else {
        return vec![form(source, table)];
    };
    let mut cursor = array.walk();
    let rows = array.named_children(&mut cursor);
    rows.filter(|row| row.kind() != "comment")
        .map(|row| form(source, row))
        .collect()
}

fn groups(source: &str, node: Node<'_>) -> String {
    let above = std::iter::successors(node.parent(), Node::parent);
    let titles = above
        .filter(|one| one.kind() == "call_expression")
        .filter_map(|one| {
            let title = one.child_by_field_name("arguments")?.named_child(0)?;
            Some(form(source, title))
        });
    titles.collect()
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
        .unwrap_or_default()
        .into_iter()
        .filter(|case| !lines.contains(&case.line))
        .map(|case| (case.range, "void 0".to_owned()))
        .collect();
    replaced(source, cut)
}

impl super::Judge<'_> {
    /// The words of its criterion did not change, so no other test can take its place.
    pub(super) fn keep_promised(&mut self, failing: &mut Vec<super::Failing>) {
        for one in failing.iter_mut() {
            one.cases.retain(|case| {
                let Some(id) = &case.promise else {
                    return true;
                };
                self.find(case, &format!("criterion {id} promised {}; the old test fails on the new code: change the criterion's text with it, or restore the rule", case.title));
                false
            });
        }
        failing.retain(|one| !one.cases.is_empty());
    }
}
