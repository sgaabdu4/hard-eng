use super::cases::{replaced, walk};
use crate::graph::{self, Edges};
use crate::test_calls::{literal, parsed};
use crate::verify::is_test_file;
use crate::work;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::Node;

type Paths = BTreeSet<String>;
type Names = BTreeSet<String>;
pub(super) type Dropped = BTreeMap<String, Names>;

pub(super) fn is_code(file: &str) -> bool {
    crate::tsc::is_source(file) && !is_test_file(file)
}

const HELPERS: [&str; 10] = [
    "__fixtures__",
    "__mocks__",
    "__tests__",
    "fixtures",
    "helpers",
    "mocks",
    "test",
    "test-utils",
    "testing",
    "tests",
];
const WORDS: [&str; 6] = ["fixture", "fixtures", "helper", "helpers", "mock", "mocks"];

fn is_named_as_helper(file: &str) -> bool {
    let mut parts = file.rsplit('/');
    let name = parts.next().unwrap_or(file);
    parts.any(|folder| HELPERS.contains(&folder))
        || name
            .split(['.', '-', '_'])
            .any(|word| WORDS.contains(&word))
}

/// For each package of the base, what its manifest or that of the root named and neither names now. `old` is a checkout of the base.
pub(super) fn dropped(old: &Path, packages: &Names, loaded: &work::Loaded) -> Dropped {
    let named = |root: &Path, package: &str| -> Names {
        let both = [package, ""].into_iter();
        both.flat_map(|one| graph::dependencies(root, one))
            .collect()
    };
    let all = packages.iter().map(String::as_str).chain([""]);
    let gone = all.map(|package| {
        let now = named(&loaded.root, package);
        let before = named(old, package);
        (
            package.to_owned(),
            before.difference(&now).cloned().collect(),
        )
    });
    gone.filter(|(_, names): &(String, Names)| !names.is_empty())
        .collect()
}

/// The source holds one of the packages in quotes, alone or with a path in it.
pub(super) fn names(source: &str, packages: &Names) -> bool {
    packages.iter().any(|package| {
        source.match_indices(package.as_str()).any(|(at, _)| {
            let is_quote = |letter: char| matches!(letter, '"' | '\'' | '`');
            let rest = source.get(at + package.len()..).unwrap_or_default();
            source
                .get(..at)
                .is_some_and(|start| start.ends_with(is_quote))
                && (rest.starts_with(is_quote) || rest.starts_with('/'))
        })
    })
}

/// A module that only its tests import yet is code, so one that stays also needs a helper's name.
pub(super) fn support(loaded: &work::Loaded, now: &BTreeSet<String>, base: &Edges) -> Paths {
    let mut found = Paths::new();
    let changed: BTreeSet<&str> = loaded
        .changes
        .iter()
        .map(|change| change.path.as_str())
        .collect();
    let candidates: Vec<&String> = loaded
        .base_files
        .iter()
        .filter(|file| {
            is_code(file)
                && changed.contains(file.as_str())
                && (!now.contains(*file) || is_named_as_helper(file))
        })
        .collect();
    loop {
        let before = found.len();
        for &file in &candidates {
            let mut users = base
                .imports
                .iter()
                .filter(|(from, to)| to == file && from != file)
                .peekable();
            if users.peek().is_some()
                && users.all(|(from, _)| is_test_file(from) || found.contains(from))
            {
                found.insert(file.clone());
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

pub(super) fn shim(old: &str, new: &str, source: Option<&str>) -> Option<String> {
    let mut from: Vec<&str> = old.split('/').collect();
    from.pop();
    let to: Vec<&str> = new.split('/').collect();
    let shared = from
        .iter()
        .zip(&to)
        .take_while(|(one, other)| one == other)
        .count();
    let up = "../".repeat(from.len() - shared);
    let down = to.get(shared..)?.join("/");
    let spec = if up.is_empty() {
        format!("./{down}")
    } else {
        format!("{up}{down}")
    };
    let all = format!("export * from \"{spec}\";\n");
    let has_default = source?.contains("export default");
    Some(if has_default {
        format!("{all}export {{ default }} from \"{spec}\";\n")
    } else {
        all
    })
}

fn value_import<'a, 'tree>(
    source: &'a str,
    statement: Node<'tree>,
) -> Option<(&'a str, Option<Node<'tree>>)> {
    if statement.kind() != "import_statement" {
        return None;
    }
    let mut cursor = statement.walk();
    let clause = statement
        .children(&mut cursor)
        .find(|child| child.kind() == "import_clause");
    let spec = literal(statement.child_by_field_name("source")?, source)?;
    Some((spec, clause))
}

fn bindings(
    source: &str,
    clause: Node<'_>,
    is_gone: &dyn Fn(&str) -> bool,
    is_no_module: bool,
) -> (Vec<String>, Vec<String>) {
    let text = |node: Node<'_>| source.get(node.byte_range()).unwrap_or_default().to_owned();
    let (mut kept, mut lost, mut named) = (Vec::new(), Vec::new(), Vec::new());
    let mut cursor = clause.walk();
    for part in clause.named_children(&mut cursor) {
        match part.kind() {
            "identifier" if is_gone("default") => lost.push(text(part)),
            "identifier" => kept.push(text(part)),
            "namespace_import" if is_no_module => {
                lost.extend(part.named_child(0).map(text));
            }
            "namespace_import" => kept.push(text(part)),
            "named_imports" => {
                let mut inner = part.walk();
                for one in part.named_children(&mut inner) {
                    let Some(name) = one.child_by_field_name("name") else {
                        continue;
                    };
                    if is_gone(&text(name)) {
                        lost.push(text(one.child_by_field_name("alias").unwrap_or(name)));
                    } else {
                        named.push(text(one));
                    }
                }
            }
            _ => {}
        }
    }
    if !named.is_empty() {
        kept.push(format!("{{ {} }}", named.join(", ")));
    }
    (kept, lost)
}

/// `Some(false)`: all names of the module that it names. `None`: the program cannot tell.
fn exported(source: &str, statement: Node<'_>, names: &mut Names) -> Option<bool> {
    let text = |node: Node<'_>| source.get(node.byte_range()).map(str::to_owned);
    let mut cursor = statement.walk();
    let parts: Vec<Node<'_>> = statement.children(&mut cursor).collect();
    if parts.iter().any(|part| part.kind() == "default") {
        names.insert("default".to_owned());
        return Some(true);
    }
    if let Some(declaration) = statement.child_by_field_name("declaration") {
        if let Some(name) = declaration.child_by_field_name("name") {
            names.insert(text(name)?);
            return Some(true);
        }
        let mut cursor = declaration.walk();
        for one in declaration.named_children(&mut cursor) {
            let pattern = one.child_by_field_name("name")?;
            walk(pattern, |inner| {
                if matches!(
                    inner.kind(),
                    "identifier" | "shorthand_property_identifier_pattern"
                ) {
                    names.extend(text(inner));
                }
            });
        }
        return Some(true);
    }
    for part in &parts {
        let mut cursor = part.walk();
        match part.kind() {
            "export_clause" => {
                for one in part.named_children(&mut cursor) {
                    let name = one
                        .child_by_field_name("alias")
                        .or_else(|| one.child_by_field_name("name"))?;
                    names.insert(text(name)?);
                }
                return Some(true);
            }
            "namespace_export" => {
                names.insert(text(part.named_child(0)?)?);
                return Some(true);
            }
            "*" => return Some(false),
            _ => {}
        }
    }
    None
}

pub(super) fn without_gone_imports(
    universe: &Paths,
    read: &dyn Fn(&str) -> Option<String>,
    file: &str,
    source: &str,
) -> (String, BTreeSet<String>) {
    let mut gone = BTreeSet::new();
    let Ok(tree) = parsed(file, source) else {
        return (source.to_owned(), gone);
    };
    let mut edits = Vec::new();
    let root = tree.root_node();
    let mut cursor = root.walk();
    for statement in root.named_children(&mut cursor) {
        let Some((spec, clause)) = value_import(source, statement) else {
            continue;
        };
        let Some(targets) = graph::relative(universe, file, spec) else {
            continue;
        };
        let exports = targets.iter().try_fold(Names::new(), |mut all, target| {
            all.extend(exports(universe, read, target, 0)?);
            Some(all)
        });
        let is_gone = |name: &str| {
            targets.is_empty() || exports.as_ref().is_some_and(|known| !known.contains(name))
        };
        let (kept, lost) = clause.map_or_else(Default::default, |clause| {
            bindings(source, clause, &is_gone, targets.is_empty())
        });
        if lost.is_empty() && !targets.is_empty() {
            continue;
        }
        gone.extend(lost);
        let with = if targets.is_empty() {
            String::new()
        } else {
            let side = format!("import \"{spec}\";");
            kept.into_iter()
                .map(|one| format!(" import {one} from \"{spec}\";"))
                .fold(side, |all, one| all + &one)
        };
        edits.push((statement.byte_range(), with));
    }
    (replaced(source, edits), gone)
}

/// `None`: the program cannot tell.
fn exports(
    universe: &Paths,
    read: &dyn Fn(&str) -> Option<String>,
    module: &str,
    depth: u8,
) -> Option<Names> {
    if depth > 8 || !crate::tsc::is_source(module) {
        return None;
    }
    let text = read(module)?;
    if text.contains("module.exports") || text.contains("exports.") {
        return None;
    }
    let tree = parsed(module, &text).ok()?;
    let mut names = Names::new();
    let root = tree.root_node();
    let mut cursor = root.walk();
    for statement in root.named_children(&mut cursor) {
        if statement.kind() != "export_statement" {
            continue;
        }
        let from = statement
            .child_by_field_name("source")
            .and_then(|node| literal(node, &text));
        let listed = exported(&text, statement, &mut names)?;
        if let (false, Some(spec)) = (listed, from) {
            let targets = graph::relative(universe, module, spec)?;
            if targets.is_empty() {
                return None;
            }
            for target in targets {
                names.extend(exports(universe, read, &target, depth + 1)?);
            }
        }
    }
    Some(names)
}
