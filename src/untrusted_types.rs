//! The old version of Hard Eng kept one type file in its own folder, which goes away with that version. It gives text from outside the type `unknown`.

use crate::git;
use crate::setup::Change;
use crate::tsc::is_settings;
use crate::work::{CheckError, has_modules_folder};
use std::collections::BTreeMap;
use std::path::Path;
use tree_sitter::Parser;

const TEXT: &str = include_str!("../text/untrusted-input.d.ts");
const OLD: &str = ".hooks/untrusted-input.d.ts";
const NEW: &str = "untrusted-input.d.ts";

/// The file as the program or its old version wrote it, also after a formatter of the project.
pub(crate) fn is_own(path: &str, text: &str) -> bool {
    [OLD, NEW].contains(&path) && said(text).is_some_and(|said_now| Some(said_now) == said(TEXT))
}

/// The syntax tree without what a formatter chooses: separators, quotes, parentheses around a type and
/// a first `|` or `&`. Each node has its depth. `None` for a text that the parser cannot read in full.
fn said(text: &str) -> Option<Vec<(usize, u16, &str)>> {
    const CHOSEN: [&str; 8] = [";", ",", "|", "&", "(", ")", "\"", "'"];
    const JOINED: [&str; 2] = ["union_type", "intersection_type"];
    let mut parser = Parser::new();
    let grammar = tree_sitter_typescript::LANGUAGE_TYPESCRIPT;
    parser.set_language(&grammar.into()).ok()?;
    let tree = parser.parse(text, None)?;
    if tree.root_node().has_error() {
        return None;
    }
    let mut found = Vec::new();
    let mut open = vec![(tree.root_node(), 0, "")];
    while let Some((node, depth, above)) = open.pop() {
        let kind = node.kind();
        if !node.is_named() && CHOSEN.contains(&kind) {
            continue;
        }
        let is_left = kind == "parenthesized_type" || kind == above && JOINED.contains(&kind);
        let (below, of) = if is_left {
            (depth, above)
        } else {
            let leaf = match node.child_count() {
                0 => text.get(node.byte_range())?,
                _ => "",
            };
            found.push((depth, node.kind_id(), leaf));
            (depth + 1, kind)
        };
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();
        open.extend(children.into_iter().rev().map(|child| (child, below, of)));
    }
    Some(found)
}

/// The place of the file, when it lies there as the program wrote it.
pub(crate) fn place(root: &Path) -> Option<&'static str> {
    let text = String::from_utf8(git::read_project_file(root, NEW)?).ok()?;
    is_own(NEW, &text).then_some(NEW)
}

/// Puts the file into the top folder of the project, and names it there in each settings file that reads it.
pub(crate) fn repair(
    root: &Path,
    changes: &mut BTreeMap<String, Change>,
    lines: &mut Vec<String>,
) -> Result<(), CheckError> {
    let files = git::tree_files(root, "")?;
    let settings = files
        .iter()
        .filter(|file| is_settings(file) && !has_modules_folder(file));
    let mut readers = Vec::new();
    for file in settings {
        let Some(old) = git::read_project_file(root, file) else {
            continue;
        };
        let Ok(text) = std::str::from_utf8(&old) else {
            continue;
        };
        let up = "../".repeat(file.matches('/').count());
        let new = text
            .replace(&format!("\"{up}{OLD}\""), &format!("\"{up}{NEW}\""))
            .replace(&format!("\"./{up}{OLD}\""), &format!("\"./{up}{NEW}\""));
        if new != text {
            let new = new.into_bytes();
            let old = Some(old);
            changes.insert(file.clone(), Change { old, new });
            readers.push(file.as_str());
        }
    }
    if readers.is_empty() {
        return Ok(());
    }
    lines.push(format!(
        "{NEW}: the types for text from outside, in place of {OLD}, for {}",
        readers.join(", ")
    ));
    if root.join(NEW).symlink_metadata().is_err() {
        let new = TEXT.as_bytes().to_vec();
        changes.insert(NEW.into(), Change { old: None, new });
    }
    Ok(())
}
