//! What the names in a Python file stand for, where the pinned type checker cannot tell what happens at the start.

use super::python_types::Found;
use super::text_of;
use crate::report::Location;
use ast_grep_core::AstGrep;
use ast_grep_language::SupportLang;
use std::path::{Path, PathBuf};

const GENERIC: &str = "implicit-any-type-argument";
const NOT_FOUND: &str = "missing-import";
/// Pyrefly holds their types itself, and no Python brings them along.
const OWN_STUBS: [&str; 2] = ["typing_extensions", "_typeshed"];
/// The program that builds a package installs this one for the start of `setup.py`.
const BUILDS: (&str, &str) = ("setup.py", "Cannot find module `setuptools");

type Node<'r> = ast_grep_core::Node<'r, ast_grep_core::tree_sitter::StrDoc<SupportLang>>;

fn top(module: &str) -> &str {
    module.split('.').next().unwrap_or(module).trim()
}

/// The module on top of each import that a statement makes, with the name that it gets in the file.
fn imports(statement: &Node<'_>) -> Vec<(String, String)> {
    let from = statement
        .field("module_name")
        .map(|module| top(&module.text()).to_owned());
    let named = statement.children().filter(|child| {
        ["dotted_name", "aliased_import"].contains(&child.kind().as_ref())
            && statement
                .field("module_name")
                .is_none_or(|module| module.range() != child.range())
    });
    named
        .map(|child| {
            let full = child.field("name").map(|name| name.text().into_owned());
            let full = full.unwrap_or_else(|| child.text().into_owned());
            let alias = child.field("alias").map(|alias| alias.text().into_owned());
            let module = from.clone().unwrap_or_else(|| top(&full).to_owned());
            (alias.unwrap_or_else(|| top(&full).to_owned()), module)
        })
        .collect()
}

fn is_import(node: &Node<'_>) -> bool {
    ["import_statement", "import_from_statement"].contains(&node.kind().as_ref())
}

/// The types of a package come from a stub, so its class can lack the `[...]` that the stub has.
fn is_stubbed(packages: &[PathBuf], module: &str) -> bool {
    let holds = |name: String| packages.iter().any(|folder| folder.join(&name).exists());
    let is_there = holds(module.to_owned()) || holds(format!("{module}.py"));
    let has_own_types =
        holds(format!("{module}/py.typed")) && !holds(format!("{module}/__init__.pyi"));
    is_there && (!has_own_types || holds(format!("{module}-stubs")))
}

/// The finding is about a parent class of a package whose types are a stub.
fn is_stubbed_parent(root: &Path, packages: &[PathBuf], one: &Found) -> bool {
    let Some(text) = text_of(root, &one.path) else {
        return false;
    };
    let tree = AstGrep::new(text, SupportLang::Python);
    let start = tree.root();
    let mut nodes = start.dfs();
    let is_at = |node: &Node<'_>| {
        let place = node.start_pos();
        (place.line() + 1, place.column(node) + 1) == (one.line as usize, one.column as usize)
    };
    let parent = nodes.find(|node| {
        is_at(node)
            && node.parent().is_some_and(|list| {
                list.kind() == "argument_list"
                    && list
                        .parent()
                        .is_some_and(|class| class.kind() == "class_definition")
            })
    });
    let Some(parent) = parent else {
        return false;
    };
    let name = top(&parent.text()).to_owned();
    start
        .dfs()
        .filter(is_import)
        .flat_map(|statement| imports(&statement))
        .any(|(own, module)| own == name && is_stubbed(packages, &module))
}

/// The answer of the type checker is right by its stubs, and what it asks for cannot run.
pub(super) fn is_left_out(root: &Path, packages: &[PathBuf], one: &Found) -> bool {
    let name = one.path.rsplit('/').next().unwrap_or(&one.path);
    let is_build =
        one.name == NOT_FOUND && name == BUILDS.0 && one.concise_description.starts_with(BUILDS.1);
    is_build || one.name == GENERIC && is_stubbed_parent(root, packages, one)
}

/// Python runs the import only when it is there, or not at all.
fn is_guarded(statement: &Node<'_>) -> bool {
    let is_checking = |above: &Node<'_>| {
        let asks = above.field("condition").is_some_and(|asked| {
            asked.text().ends_with("TYPE_CHECKING") && !asked.text().starts_with("not ")
        });
        let body = above.field("consequence").map(|body| body.range());
        asks && body.is_some_and(|body| body.contains(&statement.range().start))
    };
    statement.ancestors().any(|above| {
        above.kind() == "try_statement" || above.kind() == "if_statement" && is_checking(&above)
    })
}

/// Imports of modules that only the type checker has.
pub(super) fn not_installed(
    root: &Path,
    packages: &[PathBuf],
    sources: &[String],
) -> Vec<Location> {
    let is_there = |module: &str| {
        packages.iter().any(|folder| {
            folder.join(format!("{module}.py")).is_file() || folder.join(module).is_dir()
        })
    };
    let wanted: Vec<&str> = OWN_STUBS.into_iter().filter(|one| !is_there(one)).collect();
    let mut found = Vec::new();
    for file in sources.iter().filter(|path| !path.ends_with(".pyi")) {
        let text = text_of(root, file).unwrap_or_default();
        if !wanted.iter().any(|module| text.contains(module)) {
            continue;
        }
        let tree = AstGrep::new(text, SupportLang::Python);
        for statement in tree.root().dfs().filter(is_import) {
            let named = imports(&statement).into_iter().map(|(_, module)| module);
            let missing = named.into_iter().find(|one| wanted.contains(&one.as_str()));
            let Some(module) = missing.filter(|_| !is_guarded(&statement)) else {
                continue;
            };
            found.push(Location {
                file: file.clone(),
                line: u32::try_from(statement.start_pos().line() + 1).ok(),
                rule: Some(NOT_FOUND.to_owned()),
                message: Some(format!(
                    "{module} is not among the installed packages, so Python ends at this line. Add it to the packages of the project and install them"
                )),
            });
        }
    }
    found
}
