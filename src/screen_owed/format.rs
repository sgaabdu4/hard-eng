//! A change of a script that only gives it another form, such as the work of a formatter.

use super::parsed;
use crate::graph::script_grammar;
use tree_sitter::Node;

/// Words of a comment that a bundler reads.
const READ: [&str; 3] = ["@", "webpack", "turbopack"];

/// Whether both texts of a script are the same code, whatever its spaces, line ends, quotes, `;` and last commas.
pub(super) fn is_same_code(path: &str, before: &[u8], now: &[u8]) -> bool {
    let grammar = if path.ends_with("ts") {
        script_grammar(path)
    } else {
        script_grammar("x.tsx")
    };
    let read = |bytes: &[u8]| {
        let source = std::str::from_utf8(bytes).ok()?;
        let tree = parsed(source, grammar.clone())?;
        let mut words = Vec::new();
        collect(tree.root_node(), source, &mut words)?;
        Some(words)
    };
    read(before).is_some_and(|before| read(now) == Some(before))
}

/// The words of a node in their order, each group between two marks, so that the form of the tree counts too.
fn collect(node: Node<'_>, source: &str, words: &mut Vec<String>) -> Option<()> {
    let text = source.get(node.byte_range())?;
    match node.kind() {
        "comment" => {
            if READ.iter().any(|word| text.contains(word)) {
                words.push(text.to_owned());
            }
            return Some(());
        }
        "jsx_text" => {
            words.extend(shown(text));
            return Some(());
        }
        "string" => {
            words.push(format!("'{}'", text.get(1..text.len() - 1)?));
            return Some(());
        }
        // The first `|` of a type on more lines makes a group of one.
        "parenthesized_expression" | "union_type" | "intersection_type"
            if node.named_child_count() == 1 && !ends_a_chain(node, text) =>
        {
            return collect(node.named_child(0)?, source, words);
        }
        _ if node.child_count() == 0 => {
            let mut last = node.prev_sibling();
            while let Some(note) = last.filter(|last| last.kind() == "comment") {
                last = note.prev_sibling();
            }
            let last = last.map(|last| last.kind());
            let is_form = match node.kind() {
                ";" => true,
                // `[, a]` and `[a, , b]` have a hole.
                "," => !matches!(last, Some("," | "[")),
                _ => false,
            };
            if !is_form {
                words.push(text.to_owned());
            }
            return Some(());
        }
        kind => words.push(format!("({kind}")),
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect(child, source, words)?;
    }
    words.push(")".to_owned());
    Some(())
}

/// `(a?.b).c` fails when `a` is missing, and `a?.b.c` gives nothing.
fn ends_a_chain(group: Node<'_>, text: &str) -> bool {
    let steps = [
        "call_expression",
        "member_expression",
        "non_null_expression",
        "subscript_expression",
    ];
    let above = group.parent();
    let is_step = above.is_some_and(|above| steps.contains(&above.kind()));
    is_step && text.contains("?.")
}

/// JSX leaves out each line end with the spaces and tabs around it. A hard space stays.
fn shown(text: &str) -> Option<String> {
    const SPACES: [char; 3] = [' ', '\t', '\r'];
    let last = text.split('\n').count() - 1;
    let lines = text.split('\n').enumerate().map(|(at, line)| {
        let line = if at > 0 {
            line.trim_start_matches(SPACES)
        } else {
            line
        };
        if at < last {
            line.trim_end_matches(SPACES)
        } else {
            line
        }
    });
    let lines: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
    (!lines.is_empty()).then(|| lines.join(" "))
}
