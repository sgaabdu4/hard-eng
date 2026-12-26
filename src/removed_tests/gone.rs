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

/// The files that a relative import can mean. A file goes before the index of a folder with its name.
fn meant(files: &Paths, file: &str, spec: &str) -> Option<Paths> {
    let all = graph::relative(files, file, spec)?;
    let is_index = |path: &String| work::base_name(path).starts_with("index.");
    let (indexes, own): (Paths, Paths) = all.into_iter().partition(is_index);
    Some(if own.is_empty() { indexes } else { own })
}

/// The path from one file to another, as an import writes it.
fn path_to(file: &str, module: &str) -> Option<String> {
    let mut from: Vec<&str> = file.split('/').collect();
    from.pop();
    let to: Vec<&str> = module.split('/').collect();
    let shared = from
        .iter()
        .zip(&to)
        .take_while(|(one, other)| one == other)
        .count();
    let up = "../".repeat(from.len() - shared);
    let down = to.get(shared..)?.join("/");
    Some(if up.is_empty() {
        format!("./{down}")
    } else {
        format!("{up}{down}")
    })
}

pub(super) fn shim(old: &str, new: &str, source: Option<&str>) -> Option<String> {
    let spec = path_to(old, new)?;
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

/// What an import still brings.
#[derive(Default)]
struct Brought {
    kept: Vec<String>,
    lost: Vec<String>,
    /// The specifier of each name that another module exports now, and that module.
    moved: Vec<(String, String)>,
}

fn bindings(
    source: &str,
    clause: Node<'_>,
    is_gone: &dyn Fn(&str) -> bool,
    is_no_module: bool,
    moved_to: &dyn Fn(&str) -> Option<(String, String)>,
) -> Brought {
    let text = |node: Node<'_>| source.get(node.byte_range()).unwrap_or_default().to_owned();
    let (mut kept, mut lost, mut named) = (Vec::new(), Vec::new(), Vec::new());
    let mut moved = Vec::new();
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
                    let name_there = text(name);
                    if !is_gone(&name_there) {
                        named.push(text(one));
                    } else if let Some((module, there)) = moved_to(&name_there) {
                        let local = text(one.child_by_field_name("alias").unwrap_or(name));
                        let spec = if there == name_there {
                            text(one)
                        } else {
                            format!("{there} as {local}")
                        };
                        moved.push((spec, module));
                    } else {
                        lost.push(text(one.child_by_field_name("alias").unwrap_or(name)));
                    }
                }
            }
            _ => {}
        }
    }
    if !named.is_empty() {
        kept.push(format!("{{ {} }}", named.join(", ")));
    }
    Brought { kept, lost, moved }
}

#[derive(Default)]
pub(super) struct Arrived {
    /// The one module that exports each name since the change.
    one: BTreeMap<String, String>,
    /// A line that gave a name of a module another name and is gone: its file and that other name.
    renamed: BTreeMap<(String, String), (String, String)>,
}

/// Each name that a module exports. With a module of the project and the name there when it only passes the name on.
type Given = BTreeMap<String, Option<(String, String)>>;

fn given(
    files: &Paths,
    read: &dyn Fn(&str) -> Option<String>,
    file: &str,
    source: &str,
) -> Option<Given> {
    let tree = parsed(file, source).ok()?;
    let imported = links(files, file, source);
    let text = |node: Node<'_>| source.get(node.byte_range()).unwrap_or_default().to_owned();
    let mut found = Given::new();
    let root = tree.root_node();
    let mut cursor = root.walk();
    for statement in root.named_children(&mut cursor) {
        if statement.kind() != "export_statement" {
            continue;
        }
        let from = statement
            .child_by_field_name("source")
            .and_then(|node| literal(node, source))
            .map(|spec| module_of(files, file, spec));
        let mut names = Names::new();
        let is_listed = exported(source, statement, &mut names)?;
        found.extend(names.into_iter().map(|name| (name, None)));
        if let (false, Some(module)) = (is_listed, &from) {
            // `export *` passes on each name but the default one, and a name of the file itself goes before it.
            let all = exports(files, read, module, 0).unwrap_or_default();
            for name in all.into_iter().filter(|name| name != "default") {
                let origin = Some((module.clone(), name.clone()));
                found.entry(name).or_insert(origin);
            }
        }
        let mut inner = statement.walk();
        let clause = statement
            .named_children(&mut inner)
            .find(|part| part.kind() == "export_clause");
        let mut inner = statement.walk();
        for one in clause
            .into_iter()
            .flat_map(|clause| clause.named_children(&mut inner).collect::<Vec<_>>())
        {
            let Some(local) = one.child_by_field_name("name") else {
                continue;
            };
            let name = text(one.child_by_field_name("alias").unwrap_or(local));
            let origin = match &from {
                Some(module) => Some((module.clone(), text(local))),
                None => imported.get(&text(local)).cloned(),
            };
            found.insert(name, origin);
        }
    }
    Some(found)
}

/// The names that a changed module exports and did not at the base, and those that it passed on at the base and no
/// longer does, also under another name. A name that leads to two modules leads nowhere, but an index and the module behind it are one.
pub(super) fn arrived<'f>(
    files: &Paths,
    changed: impl Iterator<Item = &'f str>,
    before: &dyn Fn(&str) -> Option<String>,
    now: &dyn Fn(&str) -> Option<String>,
) -> Arrived {
    let mut found: BTreeMap<String, Given> = BTreeMap::new();
    let mut passed = BTreeMap::new();
    let mut renamed = BTreeMap::new();
    for file in changed.filter(|file| is_code(file)) {
        let names = |read: &dyn Fn(&str) -> Option<String>| given(files, read, file, &read(file)?);
        let old = names(before).unwrap_or_default();
        let new = names(now).unwrap_or_default();
        for (name, origin) in &old {
            if let (false, Some((module, there))) = (new.contains_key(name), origin) {
                if name == there {
                    passed.insert(name.clone(), module.clone());
                } else {
                    let line = (file.to_owned(), name.clone());
                    renamed.insert(line, (module.clone(), there.clone()));
                }
            }
        }
        for (name, origin) in new {
            if !old.contains_key(&name) {
                found
                    .entry(name)
                    .or_default()
                    .insert(file.to_owned(), origin);
            }
        }
    }
    let is_there = |module: &str, name: &str| {
        now(module)
            .and_then(|text| given(files, now, module, &text))
            .is_some_and(|names| names.contains_key(name))
    };
    let mut one: BTreeMap<String, String> = found
        .into_iter()
        .filter_map(|(name, modules)| Some((name.clone(), first_of(files, now, &name, &modules)?)))
        .collect();
    for (name, module) in passed {
        if is_there(&module, &name) {
            one.entry(name).or_insert(module);
        }
    }
    one.remove("default");
    renamed.retain(|_, (module, there)| is_there(module, there));
    Arrived { one, renamed }
}

/// The module that the others take the name from, or the first one of those that pass on the same thing.
fn first_of(
    files: &Paths,
    now: &dyn Fn(&str) -> Option<String>,
    name: &str,
    modules: &Given,
) -> Option<String> {
    let takes = |file: &String, origin: &Option<(String, String)>| {
        let is_other = |(module, there): &(String, String)| {
            // A module often exports one thing by its name and as the default.
            (there == name || there == "default") && module != file && modules.contains_key(module)
        };
        match origin {
            Some(origin) => is_other(origin),
            // `export const rate = inner`
            None => now(file).is_some_and(|text| links(files, file, &text).values().any(is_other)),
        }
    };
    let mut left = modules.iter().filter(|(file, origin)| !takes(file, origin));
    let (first, origin) = left.next()?;
    left.all(|(_, other)| origin.is_some() && other == origin)
        .then(|| first.clone())
}

fn module_of(files: &Paths, file: &str, spec: &str) -> String {
    let module = meant(files, file, spec).and_then(|all| all.into_iter().next());
    module.unwrap_or_else(|| spec.to_owned())
}

/// The module and the name there of each imported name. A module of the project is its path.
pub(super) fn links(files: &Paths, file: &str, source: &str) -> BTreeMap<String, (String, String)> {
    let mut found = BTreeMap::new();
    let Ok(tree) = parsed(file, source) else {
        return found;
    };
    let text = |node: Node<'_>| source.get(node.byte_range()).unwrap_or_default().to_owned();
    let root = tree.root_node();
    let mut cursor = root.walk();
    for statement in root.named_children(&mut cursor) {
        let Some((spec, Some(clause))) = value_import(source, statement) else {
            continue;
        };
        let module = module_of(files, file, spec);
        walk(clause, |node| {
            let (local, name) = match node.kind() {
                "import_specifier" => {
                    let Some(name) = node.child_by_field_name("name") else {
                        return;
                    };
                    let local = node.child_by_field_name("alias").unwrap_or(name);
                    (text(local), text(name))
                }
                "namespace_import" => match node.named_child(0) {
                    Some(local) => (text(local), "*".to_owned()),
                    None => return,
                },
                "identifier" if node.parent() == Some(clause) => (text(node), "default".to_owned()),
                _ => return,
            };
            found.insert(local, (module.clone(), name));
        });
    }
    found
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
    arrived: &Arrived,
) -> (String, BTreeSet<String>) {
    let mut gone = BTreeSet::new();
    let Ok(tree) = parsed(file, source) else {
        return (source.to_owned(), gone);
    };
    let mut edits = Vec::new();
    let mut with_lines = universe.clone();
    with_lines.extend(arrived.renamed.keys().map(|(line, _)| line.clone()));
    let root = tree.root_node();
    let mut cursor = root.walk();
    for statement in root.named_children(&mut cursor) {
        let Some((spec, clause)) = value_import(source, statement) else {
            continue;
        };
        let Some(targets) = meant(universe, file, spec) else {
            continue;
        };
        let exports = targets.iter().try_fold(Names::new(), |mut all, target| {
            all.extend(exports(universe, read, target, 0)?);
            Some(all)
        });
        let is_gone = |name: &str| {
            targets.is_empty() || exports.as_ref().is_some_and(|known| !known.contains(name))
        };
        // The file with the gone line can be gone too.
        let lines = meant(&with_lines, file, spec).unwrap_or_default();
        let moved_to = |name: &str| {
            let by_name = arrived.one.get(name);
            let by_name = by_name.map(|module| (module.clone(), name.to_owned()));
            by_name.or_else(|| {
                let mut lines = lines.iter();
                let line = |line: &String| (line.clone(), name.to_owned());
                lines.find_map(|one| arrived.renamed.get(&line(one)).cloned())
            })
        };
        let brought = clause.map_or_else(Brought::default, |clause| {
            bindings(source, clause, &is_gone, targets.is_empty(), &moved_to)
        });
        let Brought { kept, lost, moved } = brought;
        if lost.is_empty() && moved.is_empty() && !targets.is_empty() {
            continue;
        }
        gone.extend(lost);
        let with_moved = moved.into_iter().filter_map(|(one, module)| {
            let spec = path_to(file, &module)?;
            Some(format!(" import {{ {one} }} from \"{spec}\";"))
        });
        let with_moved: String = with_moved.collect();
        let with = if targets.is_empty() {
            String::new()
        } else {
            let side = format!("import \"{spec}\";");
            kept.into_iter()
                .map(|one| format!(" import {one} from \"{spec}\";"))
                .fold(side, |all, one| all + &one)
        };
        edits.push((statement.byte_range(), with + &with_moved));
    }
    (replaced(source, edits), gone)
}

/// The names that the file itself exports. `None`: the program cannot tell.
pub(crate) fn exported_names(file: &str, source: &str) -> Option<Names> {
    let tree = parsed(file, source).ok()?;
    let mut names = Names::new();
    let root = tree.root_node();
    let mut cursor = root.walk();
    let statements = root.named_children(&mut cursor);
    for statement in statements.filter(|one| one.kind() == "export_statement") {
        exported(source, statement, &mut names)?;
    }
    Some(names)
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
            let targets = meant(universe, module, spec)?;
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
