//! A page uses the dialog and the frame that the library holds, and draws none itself.

use crate::design_parts::{self as parts, Lang, ending, grammar, line, nodes, parse, script, text};
use crate::git::{self, Change};
use crate::report::Location;
use crate::work::CheckError;
use ast_grep_language::SupportLang;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::Node;

const DIALOG_RULE: &str = "own-dialog";
const FRAME_RULE: &str = "own-frame";
const FLUTTER_DIALOGS: [&str; 5] = [
    "AboutDialog",
    "AlertDialog",
    "CupertinoAlertDialog",
    "Dialog",
    "SimpleDialog",
];
const FLUTTER_FRAMES: [&str; 2] = ["CupertinoPageScaffold", "Scaffold"];
const MARKUP: [&str; 3] = ["vue", "svelte", "astro"];

/// The parts of the library that a page takes in place of its own.
#[derive(Default)]
pub(crate) struct Owned {
    web_dialog: Option<String>,
    dart_dialog: Option<String>,
    dart_frame: Option<String>,
}

impl Owned {
    /// The parts with their language, name and file. A shorter name stands for the more common part.
    pub(crate) fn of<'a>(library: impl Iterator<Item = (Lang, &'a str, &'a str)>) -> Owned {
        let mut all: Vec<_> = library.collect();
        all.sort_by_key(|(_, name, file)| (name.len(), *name, *file));
        let first = |lang: Lang, wanted: &dyn Fn(&str) -> bool| {
            let mut own = all.iter().filter(|(kind, ..)| *kind == lang);
            own.find(|(_, name, _)| wanted(name))
                .map(|(_, name, file)| format!("{name} ({file})"))
        };
        let is_dialog = |name: &str| name.contains("Dialog") || name.contains("Modal");
        let is_frame = |name: &str| {
            let ends = ["Scaffold", "PageFrame", "PageShell", "PageLayout"];
            ends.iter().any(|end| name.ends_with(end)) || name == "AppShell"
        };
        Owned {
            web_dialog: first(Lang::Web, &is_dialog),
            dart_dialog: first(Lang::Dart, &is_dialog),
            dart_frame: first(Lang::Dart, &is_frame),
        }
    }
}

/// The lines of the tag and of the role of each dialog that a file draws from plain elements.
fn web_dialogs(path: &str, source: &str) -> Vec<Vec<u32>> {
    let markup = MARKUP.contains(&ending(path));
    let language = if markup {
        Some(grammar(SupportLang::Html))
    } else {
        script(path)
    };
    let Some(tree) = language.and_then(|language| parse(source, &language)) else {
        return Vec::new();
    };
    let (kinds, attribute) = if markup {
        (["start_tag", "self_closing_tag"], "attribute")
    } else {
        (
            ["jsx_opening_element", "jsx_self_closing_element"],
            "jsx_attribute",
        )
    };
    let is_tag = |node: &Node<'_>| kinds.contains(&node.kind());
    let tags = nodes(tree.root_node()).into_iter().filter(is_tag);
    tags.filter_map(|tag| {
        let name = text(source, tag.named_child(0)?);
        if name == "dialog" {
            return Some(vec![line(tag)]);
        }
        if !name.starts_with(|c: char| c.is_ascii_lowercase()) || name.contains('.') {
            return None;
        }
        let mut cursor = tag.walk();
        let mut own = tag.named_children(&mut cursor);
        let role = own.find(|child| {
            let set = text(source, *child).split_once('=');
            child.kind() == attribute
                && set.is_some_and(|(name, value)| {
                    let value = value.trim().trim_matches(['"', '\'', '{', '}', ' ']);
                    name.trim() == "role" && matches!(value, "dialog" | "alertdialog")
                })
        })?;
        Some(vec![line(tag), line(role)])
    })
    .collect()
}

/// The widgets of these names that a file builds, with their line.
fn dart_calls(source: &str, names: &[&str]) -> Vec<u32> {
    let Some(tree) = parse(source, &tree_sitter_dart::LANGUAGE.into()) else {
        return Vec::new();
    };
    let found = nodes(tree.root_node()).into_iter().filter(|node| {
        let after = source.get(node.end_byte()..).unwrap_or_default();
        node.child_count() == 0
            && matches!(node.kind(), "identifier" | "type_identifier")
            && names.contains(&text(source, *node))
            && after.trim_start().starts_with('(')
    });
    found.map(line).collect()
}

/// What the change adds outside the library although the library holds a part for it.
pub(crate) fn judge(
    root: &Path,
    base: &str,
    changes: &[Change],
    library: &[String],
    owned: &Owned,
    read: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<Location>, CheckError> {
    let is_inside = |path: &str| {
        library.iter().any(|folder| {
            path.strip_prefix(folder.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
        })
    };
    let is_dart = |path: &str| ending(path) == "dart";
    let is_judged = |path: &str| {
        let is_wanted = if is_dart(path) {
            owned.dart_dialog.is_some() || owned.dart_frame.is_some()
        } else {
            owned.web_dialog.is_some()
                && (matches!(ending(path), "tsx" | "jsx" | "js") || MARKUP.contains(&ending(path)))
        };
        is_wanted && !is_inside(path) && !parts::is_aside(path)
    };
    let mut added: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    for one in git::added_lines_matching(root, base, changes, is_judged)?.lines {
        added.entry(one.path).or_default().insert(one.line);
    }
    let mut found = Vec::new();
    for (path, lines) in &added {
        let Some(source) = read(path) else {
            continue;
        };
        let mut find = |all: Vec<Vec<u32>>, rule: &str, what: &str, part: &Option<String>| {
            let Some(part) = part else { return };
            let new = all
                .iter()
                .filter(|own| own.iter().any(|at| lines.contains(at)));
            found.extend(new.map(|own| Location {
                file: path.clone(),
                line: own.first().copied(),
                rule: Some(rule.to_owned()),
                message: Some(format!(
                    "{what} outside the library. Use {part}, or give that part the kind that this page needs"
                )),
            }));
        };
        if is_dart(path) {
            let calls = |names: &[&str]| {
                let calls = dart_calls(&source, names).into_iter();
                calls.map(|at| vec![at]).collect()
            };
            let frames = calls(&FLUTTER_FRAMES);
            find(frames, FRAME_RULE, "a page frame", &owned.dart_frame);
            let dialogs = calls(&FLUTTER_DIALOGS);
            find(dialogs, DIALOG_RULE, "a dialog", &owned.dart_dialog);
        } else {
            let dialogs = web_dialogs(path, &source);
            find(dialogs, DIALOG_RULE, "a dialog", &owned.web_dialog);
        }
    }
    Ok(found)
}
