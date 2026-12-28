//! A page uses the dialog and the frame that the library holds, and draws none itself.

use crate::design_imports::Tree;
use crate::design_library::under;
use crate::design_parts::{self as parts, Lang, ending, grammar, line, nodes, parse, script, text};
use crate::git::{self, Change};
use crate::report::Location;
use crate::work::CheckError;
use ast_grep_language::SupportLang;
use std::collections::BTreeMap;
use std::path::Path;
use tree_sitter::Node;

const DIALOG_RULE: &str = "own-dialog";
const FRAME_RULE: &str = "own-frame";
pub(crate) const FLUTTER_DIALOGS: [&str; 5] = [
    "AboutDialog",
    "AlertDialog",
    "CupertinoAlertDialog",
    "Dialog",
    "SimpleDialog",
];
pub(crate) const FLUTTER_FRAMES: [&str; 2] = ["CupertinoPageScaffold", "Scaffold"];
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
        // `DialogButton` and `DialogActions` hold no dialog.
        let is_dialog = |name: &str| name.ends_with("Dialog") || name.ends_with("Modal");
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

/// A dialog or a frame that a file draws itself.
pub(crate) struct Drawn {
    pub line: u32,
    /// The words of its tag or its name, so that an old one is known again on another line.
    pub words: String,
}

/// The dialogs that a file draws from plain elements.
fn web_dialogs(path: &str, source: &str) -> Vec<Drawn> {
    let markup = MARKUP.contains(&ending(path));
    let language = if markup {
        Some(grammar(SupportLang::Html))
    } else {
        script(path)
    };
    let language = language.filter(|_| source.contains("dialog"));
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
    let is_dialog = |tag: &Node<'_>| {
        let Some(name) = tag.named_child(0).map(|name| text(source, name)) else {
            return false;
        };
        if name == "dialog" {
            return true;
        }
        if !name.starts_with(|c: char| c.is_ascii_lowercase()) || name.contains('.') {
            return false;
        }
        let mut cursor = tag.walk();
        tag.named_children(&mut cursor).any(|child| {
            let set = text(source, child).split_once('=');
            child.kind() == attribute
                && set.is_some_and(|(name, value)| {
                    let value = value.trim().trim_matches(['"', '\'', '{', '}', ' ']);
                    name.trim() == "role" && matches!(value, "dialog" | "alertdialog")
                })
        })
    };
    let tags = nodes(tree.root_node()).into_iter();
    tags.filter(|node| kinds.contains(&node.kind()) && is_dialog(node))
        .map(|tag| Drawn {
            line: line(tag),
            words: folded(text(source, tag)),
        })
        .collect()
}

/// Each start tag of a Vue, Svelte or Astro file with its name.
pub(crate) fn tags_of(path: &str, source: &str) -> Vec<(String, Drawn)> {
    if !MARKUP.contains(&ending(path)) {
        return Vec::new();
    }
    let Some(tree) = parse(source, &grammar(SupportLang::Html)) else {
        return Vec::new();
    };
    let tags = nodes(tree.root_node()).into_iter();
    tags.filter(|node| matches!(node.kind(), "start_tag" | "self_closing_tag"))
        .filter_map(|tag| {
            let name = text(source, tag.named_child(0)?).to_owned();
            let drawn = Drawn {
                line: line(tag),
                words: folded(text(source, tag)),
            };
            Some((name, drawn))
        })
        .collect()
}

fn folded(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The widgets of these names that a file builds, also with one of the named constructors.
pub(crate) fn dart_calls(source: &str, names: &[&str], constructors: &[&str]) -> Vec<Drawn> {
    if !names.iter().any(|name| source.contains(name)) {
        return Vec::new();
    }
    let Some(tree) = parse(source, &tree_sitter_dart::LANGUAGE.into()) else {
        return Vec::new();
    };
    let is_built = |node: &Node<'_>| {
        let after = source.get(node.end_byte()..).unwrap_or_default();
        let after = after.trim_start();
        let named = after.strip_prefix('.').and_then(|rest| {
            let own = constructors.iter();
            own.filter_map(|name| rest.strip_prefix(name)).next()
        });
        named.unwrap_or(after).trim_start().starts_with('(')
    };
    // A class can declare a constructor with one of these names, and a pattern only reads an object.
    let is_told = |node: &Node<'_>| {
        std::iter::successors(node.parent(), Node::parent)
            .take(2)
            .any(|outer| outer.kind().contains("signature") || outer.kind().contains("pattern"))
    };
    let found = nodes(tree.root_node()).into_iter().filter(|node| {
        node.child_count() == 0
            && matches!(node.kind(), "identifier" | "type_identifier")
            && names.contains(&text(source, *node))
            && is_built(node)
            && !is_told(node)
    });
    found
        .map(|node| Drawn {
            line: line(node),
            words: text(source, node).to_owned(),
        })
        .collect()
}

/// The parts of one kind that a file has more of than at the base, those with new words first.
pub(crate) fn more(now: Vec<Drawn>, before: &[Drawn]) -> Vec<Drawn> {
    let count = now.len().saturating_sub(before.len());
    let mut old: BTreeMap<&str, usize> = BTreeMap::new();
    for one in before {
        *old.entry(&one.words).or_default() += 1;
    }
    let (known, mut new): (Vec<_>, Vec<_>) =
        now.into_iter()
            .partition(|one| match old.get_mut(one.words.as_str()) {
                Some(left) if *left > 0 => {
                    *left -= 1;
                    true
                }
                _ => false,
            });
    new.extend(known.into_iter().rev());
    new.truncate(count);
    new
}

/// What the change adds outside the library although the library holds a part for it.
pub(crate) fn judge(
    root: &Path,
    base: &str,
    changes: &[Change],
    library: &[String],
    owned: &Owned,
    alone: &BTreeMap<String, String>,
    tree: &Tree<'_>,
) -> Result<Vec<Location>, CheckError> {
    let read = tree.read;
    let is_dart = |path: &str| ending(path) == "dart";
    let is_judged = |path: &str| {
        let is_wanted = is_dart(path)
            || owned.web_dialog.is_some()
                && (matches!(ending(path), "tsx" | "jsx" | "js") || MARKUP.contains(&ending(path)));
        is_wanted && !alone.contains_key(path) && !under(library, path) && !parts::is_aside(path)
    };
    let drawn = |path: &str, source: &str| -> [Vec<Drawn>; 2] {
        if !is_dart(path) {
            return [web_dialogs(path, source), Vec::new()];
        }
        let dialogs = owned.dart_dialog.as_ref().map_or(Vec::new(), |_| {
            dart_calls(source, &FLUTTER_DIALOGS, &["adaptive", "fullscreen"])
        });
        [dialogs, dart_calls(source, &FLUTTER_FRAMES, &[])]
    };
    let judged = changes.iter().filter(|change| is_judged(&change.path));
    let judged: Vec<&Change> = judged.collect();
    let mut now = Vec::new();
    for change in judged.iter().filter(|change| !change.deleted) {
        if let Some(source) = read(&change.path) {
            now.push((change.path.as_str(), drawn(&change.path, &source)));
        }
    }
    if now.iter().all(|(_, kinds)| kinds.iter().all(Vec::is_empty)) {
        return Ok(Vec::new());
    }
    let paths: Vec<String> = judged.iter().map(|change| change.path.clone()).collect();
    let mut before = BTreeMap::new();
    for (path, bytes) in git::texts_at(root, base, &paths)? {
        let source = String::from_utf8(bytes).unwrap_or_default();
        before.insert(path.clone(), drawn(&path, &source));
    }
    // What a changed file lost can stand in another file now. Each language has its own.
    let mut lost: BTreeMap<(bool, usize), usize> = BTreeMap::new();
    for (path, kinds) in &before {
        let own = now.iter().find(|(own, _)| own == path);
        for (kind, old) in kinds.iter().enumerate() {
            let left = own
                .and_then(|(_, kinds)| kinds.get(kind))
                .map_or(0, Vec::len);
            *lost.entry((is_dart(path), kind)).or_default() += old.len().saturating_sub(left);
        }
    }
    // One page alone shares its frame with nobody.
    let has_frames = || {
        let all = tree
            .files
            .iter()
            .filter(|path| is_dart(path) && is_judged(path));
        let framed = all.filter(|path| {
            read(path).is_some_and(|text| !dart_calls(&text, &FLUTTER_FRAMES, &[]).is_empty())
        });
        framed.take(2).count() == 2
    };
    let mut is_shared = None;
    let mut found = Vec::new();
    for (path, kinds) in now {
        let parts = if is_dart(path) {
            [&owned.dart_dialog, &owned.dart_frame]
        } else {
            [&owned.web_dialog, &None]
        };
        let rules = [(DIALOG_RULE, "a dialog"), (FRAME_RULE, "a page frame")];
        for (kind, ((own, part), (rule, what))) in
            kinds.into_iter().zip(parts).zip(rules).enumerate()
        {
            let old = before.get(path).and_then(|kinds| kinds.get(kind));
            let moved = lost.entry((is_dart(path), kind)).or_default();
            for one in more(own, old.map_or(&[], Vec::as_slice)) {
                if *moved > 0 {
                    *moved -= 1;
                    continue;
                }
                let message = match part {
                    Some(part) => format!(
                        "{what} outside the library. Use {part}, or give that part the kind that this page needs"
                    ),
                    None if *is_shared.get_or_insert_with(has_frames) => format!(
                        "{what} outside the library, and the library holds none. Make one, such as AppScaffold, and use it on each page"
                    ),
                    None => continue,
                };
                found.push(Location {
                    file: path.to_owned(),
                    line: Some(one.line),
                    rule: Some(rule.to_owned()),
                    message: Some(message),
                });
            }
        }
    }
    found.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    Ok(found)
}
