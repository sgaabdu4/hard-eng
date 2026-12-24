use tree_sitter::{Node, Parser, Tree};

pub(crate) const MODIFIERS: [&str; 9] = [
    "only",
    "skip",
    "todo",
    "failing",
    "concurrent",
    "serial",
    "if",
    "skipIf",
    "todoIf",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Calls<'a> {
    None,
    /// The text of the call.
    One(&'a str),
    /// `test.failing`: the runner turns the result of the test round.
    Failing,
    Several,
}

/// The `test` and `it` calls whose first argument is the literal text `name`. `Err`: the file does not parse.
pub fn named<'a>(file: &str, source: &'a str, name: &str) -> Result<Calls<'a>, NotParsed> {
    if !source.contains(name) {
        return Ok(Calls::None);
    }
    let tree = parsed(file, source)?;
    let mut found = Calls::None;
    let mut waiting = vec![tree.root_node()];
    while let Some(node) = waiting.pop() {
        if let Some(call) = call_named(node, source, name) {
            found = if found == Calls::None {
                call
            } else {
                Calls::Several
            };
        }
        waiting.extend(node.named_children(&mut node.walk()));
    }
    Ok(found)
}

pub(crate) fn parsed(file: &str, source: &str) -> Result<Tree, NotParsed> {
    let grammar = if file.ends_with(".tsx") || file.ends_with(".jsx") || file.ends_with(".js") {
        tree_sitter_typescript::LANGUAGE_TSX
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    };
    let mut parser = Parser::new();
    parser
        .set_language(&grammar.into())
        .map_err(|_| NotParsed)?;
    let tree = parser.parse(source, None).ok_or(NotParsed)?;
    if tree.root_node().has_error() {
        return Err(NotParsed);
    }
    Ok(tree)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotParsed;

fn call_named<'a>(node: Node<'_>, source: &'a str, name: &str) -> Option<Calls<'a>> {
    if node.kind() != "call_expression" {
        return None;
    }
    let arguments = node.child_by_field_name("arguments")?;
    let title = arguments
        .named_children(&mut arguments.walk())
        .find(|child| child.kind() != "comment")?;
    if literal(title, source)? != name {
        return None;
    }
    let is_failing = modifiers(node.child_by_field_name("function")?, source)?.contains(&"failing");
    if is_failing {
        return Some(Calls::Failing);
    }
    source.get(node.byte_range()).map(Calls::One)
}

pub(crate) fn literal<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let is_plain = matches!(node.kind(), "string" | "template_string")
        && node
            .named_children(&mut node.walk())
            .all(|part| part.kind() == "string_fragment");
    let text = source.get(node.byte_range()).filter(|_| is_plain)?;
    text.get(1..text.len().checked_sub(1)?)
}

fn modifiers<'a>(callee: Node<'_>, source: &'a str) -> Option<Vec<&'a str>> {
    let text = |node: Node<'_>| source.get(node.byte_range());
    let mut callee = callee;
    let mut found = Vec::new();
    loop {
        callee = match callee.kind() {
            "identifier" => {
                return matches!(text(callee)?, "test" | "it").then_some(found);
            }
            "member_expression" => {
                let word = text(callee.child_by_field_name("property")?)?;
                found.push(*MODIFIERS.iter().find(|known| **known == word)?);
                callee.child_by_field_name("object")?
            }
            "call_expression" => callee.child_by_field_name("function")?,
            _ => return None,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::{Calls, NotParsed, named};

    #[test]
    fn a_test_is_found_by_its_literal_title_only() {
        let cases = [
            ("test('sum', () => {})", Calls::One("test('sum', () => {})")),
            (
                "describe('a', () => { it(\"sum\", () => {}) })",
                Calls::One("it(\"sum\", () => {})"),
            ),
            ("test(`sum`, () => {})", Calls::One("test(`sum`, () => {})")),
            (
                "test(/* why */ 'sum', () => {})",
                Calls::One("test(/* why */ 'sum', () => {})"),
            ),
            (
                "test.skip('sum', () => {})",
                Calls::One("test.skip('sum', () => {})"),
            ),
            (
                "test.if(true)('sum', () => {})",
                Calls::One("test.if(true)('sum', () => {})"),
            ),
            ("test.failing('sum', () => {})", Calls::Failing),
            ("test.concurrent.failing('sum', () => {})", Calls::Failing),
            ("test('sum', a); it('sum', b)", Calls::Several),
            ("test.failing('sum', a); it('sum', b)", Calls::Several),
            ("test('sum of', () => {})", Calls::None),
            ("test('a' + 'sum', () => {})", Calls::None),
            ("test(`sum${1}`, () => {})", Calls::None),
            ("describe('sum', () => {})", Calls::None),
            ("test.includes('sum')", Calls::None),
            ("run.test('sum')", Calls::None),
            ("// test('sum', () => {})", Calls::None),
            ("const a = \"test('sum', () => {})\"", Calls::None),
            ("other(", Calls::None),
        ];
        for (source, wanted) in cases {
            assert_eq!(named("a.test.ts", source, "sum"), Ok(wanted), "{source}");
        }
    }

    #[test]
    fn a_file_that_holds_the_name_and_does_not_parse_is_an_error() {
        assert_eq!(named("a.test.ts", "test('sum', (", "sum"), Err(NotParsed));
    }

    #[test]
    fn each_file_ending_has_its_grammar() {
        let element = "test('sum', () => { const a = <b>c</b>; })";
        let cast = "test('sum', () => { const a = <T>c; })";
        for (file, source, reads) in [
            ("a.test.tsx", element, true),
            ("a.test.jsx", element, true),
            ("a.test.js", element, true),
            ("a.test.ts", element, false),
            ("a.test.ts", cast, true),
            ("a.test.tsx", cast, false),
        ] {
            assert_eq!(named(file, source, "sum").is_ok(), reads, "{file} {source}");
        }
    }
}
