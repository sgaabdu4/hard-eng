use crate::git::{self, Added};
use crate::report::{self, LcovError, Location, Outcome};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::{Node, Parser, Tree};

const UNCOVERED: &str = "no test reaches this line";
const NOT_LOADED: &str = "no test loads this file";
const OUTSIDE: &str = "coverage lists only files under lib/, so no test can show this file";
const UNKNOWN: &str = "git cannot show the changed lines of this file";
const HIDDEN: &str = "a coverage:ignore comment hides lines from the coverage report";
const TEST_FOLDERS: [&str; 3] = ["test/", "integration_test/", "test_driver/"];
const DIRECTIVES: [&str; 7] = [
    "annotation",
    "import_or_export",
    "library_name",
    "part_directive",
    "part_of_directive",
    "script_tag",
    "type_alias",
];
const SIGNATURES: [&str; 5] = [
    "function_signature",
    "getter_signature",
    "setter_signature",
    "operator_signature",
    "type",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    pub uncovered: BTreeMap<String, Vec<u32>>,
    pub absent: BTreeSet<String>,
    pub outcome: Outcome,
}

fn in_package<'a>(packages: &BTreeSet<String>, path: &'a str) -> Option<&'a str> {
    packages
        .iter()
        .filter_map(|folder| {
            if folder.is_empty() {
                Some(path)
            } else {
                path.strip_prefix(folder.as_str())?.strip_prefix('/')
            }
        })
        .min_by_key(|rest| rest.len())
}

pub fn counted(packages: &BTreeSet<String>, path: &str) -> bool {
    path.ends_with(".dart")
        && in_package(packages, path)
            .is_some_and(|rest| !TEST_FOLDERS.iter().any(|folder| rest.starts_with(folder)))
}

pub fn judge(
    root: &Path,
    packages: &BTreeSet<String>,
    added: &Added,
    reports: &[(&str, &[u8])],
) -> Coverage {
    let mut changed: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for line in &added.lines {
        if counted(packages, &line.path) {
            changed.entry(&line.path).or_default().push(line.line);
        }
    }
    let unknown: BTreeSet<&str> = added
        .unknown
        .iter()
        .map(String::as_str)
        .filter(|path| counted(packages, path))
        .collect();
    let mut coverage = Coverage {
        uncovered: BTreeMap::new(),
        absent: BTreeSet::new(),
        outcome: Outcome::Pass,
    };
    if changed.is_empty() && unknown.is_empty() {
        return coverage;
    }
    let expected = changed.keys().map(|path| (*path).to_owned()).collect();
    let listed = match listed(root, reports, &expected) {
        Ok(listed) => listed,
        Err(why) => {
            coverage.outcome = Outcome::Invalid(why);
            return coverage;
        }
    };
    let mut findings = Vec::new();
    let mut find = |file: &str, line: u32, rule: &str| {
        findings.push(Location {
            file: file.to_owned(),
            line: Some(line),
            rule: Some(rule.to_owned()),
        });
    };
    for path in unknown {
        find(path, 1, UNKNOWN);
    }
    for (path, lines) in changed {
        let source = git::read_project_file(root, path)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .and_then(|text| parse(&text).map(|tree| (text, tree)));
        let Some((text, tree)) = source else {
            find(path, 1, UNKNOWN);
            continue;
        };
        for (number, _) in (1..)
            .zip(text.lines())
            .filter(|(_, line)| line.contains("coverage:ignore"))
        {
            find(path, number, HIDDEN);
        }
        let Some(hits) = listed.get(path) else {
            if !holds_no_code(&tree) {
                let in_lib =
                    in_package(packages, path).is_some_and(|rest| rest.starts_with("lib/"));
                let rule = if in_lib { NOT_LOADED } else { OUTSIDE };
                find(path, lines.first().copied().unwrap_or(1), rule);
                coverage.absent.insert(path.to_owned());
            }
            continue;
        };
        let dead = never_ran(&tree, &text, hits);
        let missed: Vec<u32> = lines
            .into_iter()
            .filter(|line| match hits.get(line) {
                Some(count) => *count == 0,
                None => dead.contains(line),
            })
            .collect();
        for line in &missed {
            find(path, *line, UNCOVERED);
        }
        if !missed.is_empty() {
            coverage.uncovered.insert(path.to_owned(), missed);
        }
    }
    if !findings.is_empty() {
        coverage.outcome = Outcome::Findings {
            count: findings.len(),
            locations: findings,
        };
    }
    coverage
}

type Hits = BTreeMap<u32, u64>;

fn listed(
    root: &Path,
    reports: &[(&str, &[u8])],
    expected: &BTreeSet<String>,
) -> Result<BTreeMap<String, Hits>, String> {
    let parts = reports
        .iter()
        .copied()
        .filter(|(_, bytes)| !bytes.is_empty());
    let records = match report::lcov_files(root, parts, expected) {
        Ok(records) | Err(LcovError::Missing { records, .. }) => records,
        Err(LcovError::Invalid(why)) => {
            return Err(format!("the coverage report cannot be trusted: {why}"));
        }
    };
    let mut listed: BTreeMap<String, Hits> = BTreeMap::new();
    for record in records {
        let Some(path) = record.project_path.filter(|_| !record.lines.is_empty()) else {
            continue;
        };
        let slot = listed.entry(path).or_default();
        for (number, hits) in record.lines {
            let known = slot.entry(number).or_default();
            *known = known.saturating_add(hits);
        }
    }
    Ok(listed)
}

fn parse(text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_dart::LANGUAGE.into())
        .ok()?;
    parser.parse(text, None)
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

fn line_of(row: usize) -> u32 {
    u32::try_from(row).map_or(u32::MAX, |row| row.saturating_add(1))
}

fn never_ran(tree: &Tree, text: &str, hits: &Hits) -> BTreeSet<u32> {
    let mut bodies = Vec::new();
    let mut words = BTreeSet::new();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        if node.kind().contains("comment") {
            continue;
        }
        if matches!(node.kind(), "function_body" | "function_expression_body")
            && let Some(whole) = node.parent()
        {
            bodies.push(line_of(whole.start_position().row)..=line_of(whole.end_position().row));
        }
        let inner = children(node);
        if inner.is_empty()
            && text
                .get(node.byte_range())
                .is_some_and(|word| word.contains(|c: char| c.is_alphanumeric() || c == '\''))
        {
            words.extend(line_of(node.start_position().row)..=line_of(node.end_position().row));
        }
        pending.extend(inner);
    }
    words
        .into_iter()
        .filter(|line| {
            let innermost = bodies
                .iter()
                .filter(|body| body.contains(line))
                .min_by_key(|body| body.end() - body.start());
            innermost.is_some_and(|body| {
                let mut known = hits.range(body.clone()).peekable();
                known.peek().is_some() && known.all(|(_, count)| *count == 0)
            })
        })
        .collect()
}

fn holds_no_code(tree: &Tree) -> bool {
    let root = tree.root_node();
    !root.has_error() && children(root).into_iter().all(inert)
}

fn inert(node: Node<'_>) -> bool {
    let kind = node.kind();
    if kind == ";" || kind.contains("comment") || DIRECTIVES.contains(&kind) {
        return true;
    }
    let inner = children(node);
    let constant = inner.iter().any(|child| child.kind() == "const");
    match kind {
        "top_level_variable_declaration" => constant,
        "class_declaration" | "mixin_declaration" | "enum_declaration" => inner
            .into_iter()
            .filter(|child| matches!(child.kind(), "class_body" | "enum_body"))
            .flat_map(children)
            .all(|member| match member.kind() {
                "enum_entry" => children(member)
                    .iter()
                    .all(|part| part.kind() != "arguments"),
                "member_declaration" => children(member).into_iter().all(inert),
                other => other.contains("comment") || !member.is_named(),
            }),
        "declaration" => inner.into_iter().all(|part| match part.kind() {
            "static_final_declaration_list" => constant,
            "initialized_identifier_list" => children(part)
                .into_iter()
                .all(|name| name.child_by_field_name("value").is_none()),
            other => SIGNATURES.contains(&other) || !part.is_named() || other.contains("comment"),
        }),
        _ => false,
    }
}
