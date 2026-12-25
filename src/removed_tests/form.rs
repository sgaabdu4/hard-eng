//! The code of a test without what a formatter writes in another way: spaces, the last comma of a list, the kind of the
//! quotes, the end of a statement, brackets around one parameter or an element. Two tests of one form do the same.

use tree_sitter::Node;

const END: &str = "\u{1}";

/// Statements that mean the same with and without the semicolon at their end.
const STATEMENTS: [&str; 8] = [
    "expression_statement",
    "lexical_declaration",
    "variable_declaration",
    "return_statement",
    "throw_statement",
    "break_statement",
    "continue_statement",
    "type_alias_declaration",
];

enum Step<'tree> {
    Read(Node<'tree>),
    Write(String),
}

pub(super) fn form(source: &str, node: Node<'_>) -> String {
    let mut found = String::new();
    let mut waiting = vec![Step::Read(node)];
    while let Some(step) = waiting.pop() {
        match step {
            Step::Write(word) => {
                found.push_str(&word);
                found.push_str(END);
            }
            Step::Read(node) => waiting.extend(steps(source, node).into_iter().rev()),
        }
    }
    found
}

fn steps<'tree>(source: &str, node: Node<'tree>) -> Vec<Step<'tree>> {
    let text = source.get(node.byte_range()).unwrap_or_default();
    let write = |word: &str| Step::Write(word.to_owned());
    let mut cursor = node.walk();
    let parts: Vec<Node<'tree>> = node
        .children(&mut cursor)
        .filter(|part| part.kind() != "comment")
        .collect();
    match node.kind() {
        "comment" => return Vec::new(),
        "string" => return vec![Step::Write(quoted(node, text))],
        "template_string" if is_plain_text(node, text) => {
            let inner = text.trim_matches('`');
            return vec![Step::Write(format!("\"{inner}\""))];
        }
        "jsx_text" => {
            let shown = shown(text);
            return if shown.is_empty() {
                Vec::new()
            } else {
                vec![Step::Write(shown)]
            };
        }
        "parenthesized_expression" => {
            if let [_, inner, _] = parts.as_slice()
                && has_free_brackets(node, inner.kind())
            {
                return vec![Step::Read(*inner)];
            }
        }
        _ if parts.is_empty() => return vec![write(text)],
        _ => {}
    }
    let kinds: Vec<&str> = parts.iter().map(Node::kind).collect();
    let single = (node.kind() == "arrow_function")
        .then(|| node.child_by_field_name("parameter"))
        .flatten();
    let mut steps = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|at| kinds.get(at));
        let is_end = match node.kind() {
            // The members of a type.
            "object_type" | "interface_body" => matches!(part.kind(), ";" | ","),
            kind => part.kind() == ";" && STATEMENTS.contains(&kind),
        };
        if is_end || part.kind() == "," && is_last(before, kinds.get(at + 1)) {
            continue;
        }
        if single == Some(*part) {
            steps.extend([write("("), Step::Read(*part), write(")")]);
        } else {
            steps.push(Step::Read(*part));
        }
    }
    if STATEMENTS.contains(&node.kind()) {
        steps.push(write(";"));
    }
    steps
}

/// Whether the template is the same as a string in quotes.
fn is_plain_text(node: Node<'_>, text: &str) -> bool {
    let is_tagged = node
        .parent()
        .is_some_and(|parent| parent.child_by_field_name("arguments") == Some(node));
    !is_tagged && !text.contains("${") && !text.contains(['\\', '\n'])
}

/// Whether the brackets around this kind of code change nothing.
fn has_free_brackets(brackets: Node<'_>, inner: &str) -> bool {
    let is_result = || {
        let parent = brackets.parent();
        parent.is_some_and(|parent| parent.kind() == "arrow_function")
    };
    matches!(inner, "jsx_element" | "jsx_self_closing_element")
        || inner == "ternary_expression" && is_result()
}

/// A comma after a comma or an open bracket stands for an empty place in an array, so it counts.
fn is_last(before: Option<&&str>, after: Option<&&str>) -> bool {
    matches!(after, Some(&("]" | ")" | "}" | ">"))) && !matches!(before, Some(&("," | "[")))
}

fn quoted(node: Node<'_>, text: &str) -> String {
    let inner = text
        .get(1..text.len().saturating_sub(1))
        .unwrap_or_default();
    let parent = node.parent();
    let is_attribute = parent.is_some_and(|parent| parent.kind() == "jsx_attribute");
    if is_attribute {
        return format!("\"{inner}\"");
    }
    let is_key = parent.is_some_and(|parent| {
        parent.kind() == "pair" && parent.child_by_field_name("key") == Some(node)
    });
    let mut signs = inner.chars();
    let is_name = signs
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || matches!(first, '_' | '$'))
        && signs.all(|sign| sign.is_ascii_alphanumeric() || matches!(sign, '_' | '$'));
    // `__proto__` as a name and as a text both set the prototype.
    if is_key && is_name {
        return inner.to_owned();
    }
    let mut plain = String::from("\"");
    let mut signs = inner.chars();
    while let Some(sign) = signs.next() {
        if sign != '\\' {
            plain.push(sign);
            continue;
        }
        match signs.next() {
            Some(quote @ ('"' | '\'')) => plain.push(quote),
            Some(other) => plain.extend(['\\', other]),
            None => plain.push('\\'),
        }
    }
    plain.push('"');
    plain
}

/// The text of an element as a page shows it: a line break with the spaces around it is one space, and none at the ends.
fn shown(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len() - 1;
    let blank = [' ', '\t', '\r'];
    let lines = lines.iter().enumerate().map(|(at, line)| {
        let line = if at > 0 {
            line.trim_start_matches(blank)
        } else {
            line
        };
        if at < last {
            line.trim_end_matches(blank)
        } else {
            line
        }
    });
    let lines: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
    lines.join(" ")
}

#[cfg(test)]
mod tests {
    use super::form;
    use crate::test_calls::parsed;

    fn of(source: &str) -> Option<String> {
        let tree = parsed("a.test.tsx", source).ok()?;
        assert!(!tree.root_node().has_error(), "{source}");
        Some(form(source, tree.root_node()))
    }

    #[test]
    fn what_a_formatter_writes_in_another_way_has_the_same_form() {
        for (one, other) in [
            ("f([[1, 2], [3, 4],]);", "f([\n  [1, 2],\n  [3, 4],\n]);"),
            ("f([1], { a: 1 })", "f(\n  [1],\n  { a: 1, },\n);"),
            ("f('a', 'it\\'s');", "f(\"a\", \"it's\");"),
            ("f('say \"x\"');", "f(\"say \\\"x\\\"\");"),
            ("f({ 'a': 1, 'b-c': 2 });", "f({ a: 1, \"b-c\": 2 });"),
            ("f(x => x);", "f((x) => x);"),
            (
                "f(async x => { return x });",
                "f(async (x) => {\n  return x;\n});",
            ),
            ("let a = 1\na = 2", "let a = 1;\na = 2;"),
            (
                "f(() => <p title='a'>one two</p>);",
                "f(() => (\n  <p title=\"a\">\n    one\n    two\n  </p>\n));",
            ),
            ("f(x => (x ? 1 : 2));", "f((x) => x ? 1 : 2);"),
            ("let a: { b: 1, c: 2 };", "let a: {\n  b: 1;\n  c: 2;\n};"),
            ("f(`say \"a\"`);", "f('say \"a\"');"),
            ("f(1); // a note", "/* a note */ f(1);"),
        ] {
            assert_eq!(of(one), of(other), "{one}\n{other}");
        }
    }

    #[test]
    fn code_that_does_another_thing_has_another_form() {
        for (one, other) in [
            ("f([1, 2]);", "f([1]);"),
            ("f([1,,]);", "f([1,]);"),
            ("f([,]);", "f([]);"),
            ("f('a');", "f(a);"),
            ("f('a b');", "f('ab');"),
            ("f('\\\\n');", "f('\\n');"),
            ("f(`a\n`);", "f(`a `);"),
            ("f((a + b) * c);", "f(a + b * c);"),
            ("f({ a: 1 });", "f({ 'a-': 1 });"),
            ("f((a ? b : c).d);", "f(a ? b : c.d);"),
            ("f`a`;", "f('a');"),
            ("f(`${a}`);", "f('${a}');"),
            ("f({ [a]: 1 });", "f({ a: 1 });"),
            ("if (a); f();", "if (a) f();"),
            ("f(() => { return; x; });", "f(() => { return x; });"),
            ("f(<p>a b</p>);", "f(<p>a  b</p>);"),
            ("f(<p> a</p>);", "f(<p>a</p>);"),
            ("f(/a/);", "f(/b/);"),
        ] {
            assert_ne!(of(one), of(other), "{one}\n{other}");
        }
    }
}
