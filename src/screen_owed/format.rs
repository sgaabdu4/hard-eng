//! A change of a script that only gives it another form, such as the work of a formatter.

use crate::code;
use crate::design_parts;
use crate::graph::script_grammar;
use tree_sitter::Node;

/// Words of a comment that a bundler reads.
const READ: [&str; 3] = ["#__", "webpack", "turbopack"];
/// Marks of a comment that only people and editors read. Each other one counts, such as `@jsx` or `@vite-ignore`.
const FOR_PEOPLE: [&str; 12] = [
    "param",
    "returns",
    "return",
    "see",
    "deprecated",
    "example",
    "throws",
    "template",
    "remarks",
    "internal",
    "link",
    "default",
];

fn is_read(comment: &str) -> bool {
    let mut marks = comment.split('@').skip(1).map(|rest| {
        let end = rest.find(|sign: char| !sign.is_alphanumeric() && sign != '-' && sign != '_');
        rest.get(..end.unwrap_or(rest.len())).unwrap_or_default()
    });
    READ.iter().any(|word| comment.contains(word)) || marks.any(|mark| !FOR_PEOPLE.contains(&mark))
}

/// Whether both texts of a script are the same code, whatever its spaces, line ends, quotes, `;` and last commas.
pub(crate) fn is_same_code(path: &str, before: &[u8], now: &[u8]) -> bool {
    let grammar = if path.ends_with("ts") {
        script_grammar(path)
    } else {
        script_grammar("x.tsx")
    };
    let read = |bytes: &[u8]| {
        let source = std::str::from_utf8(bytes).ok()?;
        let tree = design_parts::parse(source, &grammar)?;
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
            if is_read(text) {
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
            if code::children(node).len() == 1 && !ends_a_chain(node, text) =>
        {
            let mut cursor = node.walk();
            for part in node.named_children(&mut cursor) {
                collect(part, source, words)?;
            }
            return Some(());
        }
        // A note between two elements.
        "jsx_expression" if node.named_child_count() > 0 && code::children(node).is_empty() => {
            let mut cursor = node.walk();
            for note in node.named_children(&mut cursor) {
                collect(note, source, words)?;
            }
            return Some(());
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
pub(crate) fn shown(text: &str) -> Option<String> {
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

#[cfg(test)]
mod tests {
    use super::is_same_code;

    const CODE: &str = "import { a } from \"./a\";\n\nexport function run(b: number) {\n  const text = `x ${b}`;\n  return a(text, [1, 2]);\n}\n\nexport const View = () => (\n  <p>\n    {one} {two}\n    now\n  </p>\n);\n";

    fn same(from: &str, to: &str) -> bool {
        assert!(CODE.contains(from), "{from}");
        is_same_code("a.tsx", CODE.as_bytes(), CODE.replace(from, to).as_bytes())
    }

    #[test]
    fn a_comment_and_an_empty_line_change_nothing() {
        for (from, to) in [
            ("import", "// Words.\nimport"),
            ("import", "/** Words.\n * More.\n */\n\nimport"),
            ("  return", "\n  /* Words. */\n  return"),
            ("[1, 2]", "[\n    // Words.\n    1, 2]"),
            ("  <p>", "  // Words.\n  <p>"),
            ("    now", "    {/* Words. */}\n    now"),
            ("\"./a\";", "\"./a\"; // Words."),
            (
                "export function",
                "/**\n * @param b A number.\n */\nexport function",
            ),
        ] {
            assert!(same(from, to), "{to}");
        }
    }

    #[test]
    fn other_code_is_no_same_code() {
        for (from, to) in [
            ("[1, 2]", "[1, 3]"),
            ("[1, 2]", "[1, 2, 3]"),
            ("./a", "./b"),
            ("text", "word"),
            ("x ${b}", "x  ${b}"),
            ("x ${b}", "${b}"),
            ("x ${b}", "x ${b}/* Words. */"),
            ("return a", "return\n  a"),
            ("{one} {two}", "{one}{two}"),
            ("{one} {two}", "{one}\n    {two}"),
            ("now", "then"),
            ("  return", "  /* return 1; */ b;\n  return"),
            ("  return a", "  // return a"),
            ("import", "/** @jsx h */\nimport"),
            ("a(text", "a(/* @vite-ignore */ text"),
            ("a(text", "/* #__PURE__ */ a(text"),
        ] {
            assert!(!same(from, to), "{to}");
        }
        let template = |space| format!("const t = `${{a}}{space}${{b}}`;");
        assert!(!is_same_code(
            "a.ts",
            template(" ").as_bytes(),
            template("").as_bytes()
        ));
        assert!(!is_same_code("a.ts", b"const a = 1;", b"const a = ;"));
    }
}
