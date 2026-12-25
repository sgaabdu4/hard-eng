//! The start of a script, such as `if (import.meta.main)`. A test loads the file and never starts it, so no test can run these lines.

use crate::test_calls::parsed;
use std::collections::BTreeSet;
use tree_sitter::Node;

const CONDITIONS: [&str; 6] = [
    "import.meta.main",
    "import.meta.path===Bun.main",
    "Bun.main===import.meta.path",
    "import.meta.path==Bun.main",
    "require.main===module",
    "module===require.main",
];

/// The lines of a start condition alone at the top level, and of its body when that is one plain call.
pub(crate) fn lines(file: &str, text: &str) -> BTreeSet<u32> {
    let mut found = BTreeSet::new();
    if !["import.meta.main", "Bun.main", "require.main"]
        .iter()
        .any(|name| text.contains(name))
    {
        return found;
    }
    let Ok(tree) = parsed(file, text) else {
        return found;
    };
    let root = tree.root_node();
    let mut cursor = root.walk();
    let all: Vec<Node<'_>> = root.named_children(&mut cursor).collect();
    for start in &all {
        let Some(last) = last_free_row(text, *start) else {
            continue;
        };
        // Other code on one of these lines stays judged.
        let is_shared = |row: &usize| {
            let mut others = all.iter().filter(|other| other.id() != start.id());
            others.any(|other| rows(*other).contains(row))
        };
        let free = (start.start_position().row..=last).filter(|row| !is_shared(row));
        found.extend(free.filter_map(|row| u32::try_from(row + 1).ok()));
    }
    found
}

fn rows(node: Node<'_>) -> std::ops::RangeInclusive<usize> {
    node.start_position().row..=node.end_position().row
}

fn last_free_row(text: &str, start: Node<'_>) -> Option<usize> {
    let condition = start.child_by_field_name("condition")?;
    let words = text.get(condition.byte_range())?;
    let words = words.strip_prefix('(')?.strip_suffix(')')?;
    let words: String = words.split_whitespace().collect();
    if start.kind() != "if_statement" || !CONDITIONS.contains(&words.as_str()) {
        return None;
    }
    let body = start.child_by_field_name("consequence")?;
    let parts = parts(body);
    if start.child_by_field_name("alternative").is_none()
        && let [one] = parts.as_slice()
        && is_one_call(text, *one)
    {
        return Some(start.end_position().row);
    }
    let first = parts.first().map(|part| part.start_position().row);
    let last = condition.end_position().row;
    match first {
        Some(first) if first <= last => first.checked_sub(1),
        _ => Some(last),
    }
}

fn parts(body: Node<'_>) -> Vec<Node<'_>> {
    if body.kind() != "statement_block" {
        return vec![body];
    }
    let mut cursor = body.walk();
    let all = body.named_children(&mut cursor);
    all.filter(|part| part.kind() != "comment").collect()
}

fn only(node: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = node.walk();
    let mut all = node
        .named_children(&mut cursor)
        .filter(|part| part.kind() != "comment");
    let one = all.next()?;
    all.next().is_none().then_some(one)
}

fn is_one_call(text: &str, statement: Node<'_>) -> bool {
    if statement.kind() != "expression_statement" {
        return false;
    }
    let Some(mut call) = only(statement) else {
        return false;
    };
    let is_void = |node: Node<'_>| {
        let operator = node.child_by_field_name("operator");
        node.kind() == "unary_expression" && operator.is_some_and(|one| one.kind() == "void")
    };
    while call.kind() == "await_expression" || is_void(call) {
        let inner = if call.kind() == "await_expression" {
            only(call)
        } else {
            call.child_by_field_name("argument")
        };
        let Some(inner) = inner else {
            return false;
        };
        call = inner;
    }
    is_call(call) || caught(text, call).is_some_and(is_call)
}

/// The call before `.catch(name)`.
fn caught<'t>(text: &str, call: Node<'t>) -> Option<Node<'t>> {
    let function = call.child_by_field_name("function")?;
    let name = function.child_by_field_name("property")?;
    let handler = only(call.child_by_field_name("arguments")?)?;
    let is_plain = text.get(name.byte_range()) == Some("catch") && is_name(handler);
    is_plain.then(|| function.child_by_field_name("object"))?
}

fn is_call(node: Node<'_>) -> bool {
    let is_named = node.child_by_field_name("function").is_some_and(is_name);
    let Some(given) = node.child_by_field_name("arguments") else {
        return false;
    };
    let mut cursor = given.walk();
    node.kind() == "call_expression"
        && given.kind() == "arguments"
        && is_named
        && given.named_children(&mut cursor).all(is_plain)
}

/// A name, or a member of one.
fn is_name(node: Node<'_>) -> bool {
    match node.kind() {
        "identifier" | "import" | "meta_property" | "this" => true,
        "member_expression" => node.child_by_field_name("object").is_some_and(is_name),
        _ => false,
    }
}

/// A value with no choice and no calculation in it.
fn is_plain(node: Node<'_>) -> bool {
    match node.kind() {
        "string" | "number" | "true" | "false" | "null" | "undefined" | "comment" => true,
        "template_string" => {
            let mut cursor = node.walk();
            node.named_children(&mut cursor)
                .all(|part| part.kind() != "template_substitution")
        }
        "unary_expression" => {
            let is_minus = node
                .child_by_field_name("operator")
                .is_some_and(|one| one.kind() == "-");
            let given = node.child_by_field_name("argument");
            is_minus && given.is_some_and(|given| given.kind() == "number")
        }
        "array" => {
            let mut cursor = node.walk();
            node.named_children(&mut cursor).all(is_plain)
        }
        "subscript_expression" => {
            let index = node.child_by_field_name("index");
            node.child_by_field_name("object").is_some_and(is_name)
                && index.is_some_and(|index| matches!(index.kind(), "string" | "number"))
        }
        "await_expression" | "non_null_expression" => only(node).is_some_and(is_plain),
        "call_expression" => is_call(node),
        _ => is_name(node),
    }
}

#[cfg(test)]
mod tests {
    use super::lines;

    fn free(text: &str) -> Vec<u32> {
        lines("a.ts", text).into_iter().collect()
    }

    #[test]
    fn a_start_with_one_plain_call_is_free() {
        for body in [
            "main();",
            "await main();",
            "void main();",
            "process.exit(await main(process.argv.slice(2)));",
            "console.log(total([1, 2]));",
            "main(process.argv[2]!, `a`, \"b\", 1, true);",
            "main(import.meta.dir, -1);",
            "main().catch(console.error);",
            "await main().catch(fail);",
        ] {
            let text =
                format!("const a = 1;\nif (import.meta.main) {{\n  // starts\n  {body}\n}}\n");
            assert_eq!(free(&text), [2, 3, 4, 5], "{body}");
            let text = format!("if (import.meta.main) {body}\n");
            assert_eq!(free(&text), [1], "{body}");
        }
        for condition in ["import.meta.path === Bun.main", "require.main === module"] {
            let text = format!("if ({condition}) {{\n  main();\n}}\n");
            assert_eq!(free(&text), [1, 2, 3], "{condition}");
        }
    }

    #[test]
    fn other_logic_in_a_start_is_judged_and_only_its_condition_is_free() {
        for body in [
            "a();\n  b();",
            "const a = main();",
            "a = main();",
            "main(a + 1);",
            "main(a ? 1 : 2);",
            "main(a ?? 2);",
            "main(() => 1);",
            "main(...all);",
            "main({ a: 1 });",
            "main(`a ${b}`);",
            "main(list[i]);",
            "a && main();",
            "main() || fail();",
            "main().catch(() => 1);",
            "main().then(a).then(b);",
            "(() => 1)();",
            "new Main();",
            "for (const a of b) main(a);",
            "if (a) main();",
        ] {
            let text = format!("if (import.meta.main) {{\n  {body}\n}}\n");
            assert_eq!(free(&text), [1], "{body}");
            let text = format!("if (import.meta.main) {{ {body} }}\n");
            assert_eq!(free(&text), Vec::<u32>::new(), "{body}");
        }
    }

    #[test]
    fn a_start_with_another_condition_an_else_or_code_beside_it_is_judged() {
        for text in [
            "if (import.meta.main && a) {\n  main();\n}\n",
            "if (!import.meta.main) {\n  main();\n}\n",
            "if (a) {\n  main();\n}\nconst b = import.meta.main;\n",
            "function a() {\n  if (import.meta.main) {\n    main();\n  }\n}\n",
            "const a = 1 > 2; if (import.meta.main) main();\n",
        ] {
            assert_eq!(free(text), Vec::<u32>::new(), "{text}");
        }
        let text = "if (import.meta.main) {\n  main();\n} else {\n  other();\n}\n";
        assert_eq!(free(text), [1]);
    }
}
