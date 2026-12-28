use super::impact::literal;
use tree_sitter::Node;

/// Calls of a test program that load the real file behind a mock.
pub(super) const REAL: [&str; 6] = [
    "createMockFromModule",
    "genMockFromModule",
    "importActual",
    "importMock",
    "requireActual",
    "requireMock",
];

/// Whether this place of `require` or `createRequire` can load a file that no literal name shows.
pub(super) fn hands_on_a_loader(source: &str, node: Node<'_>) -> bool {
    let text = source.get(node.byte_range());
    let name = match node.kind() {
        "identifier"
        | "property_identifier"
        | "shorthand_property_identifier"
        | "shorthand_property_identifier_pattern" => text,
        "string" => text.and_then(literal),
        _ => None,
    };
    let Some(name) = name else {
        return false;
    };
    let is_real = REAL.contains(&name);
    if !is_real && !matches!(name, "createRequire" | "require") {
        return false;
    }
    // The way to the parent starts at the top of the file, so only a node with such a name asks for it.
    let Some(parent) = node.parent() else {
        return false;
    };
    if node.kind() == "string" && !matches!(parent.kind(), "subscript_expression" | "pair_pattern")
    {
        return false;
    }
    if is_real {
        let named = Some(parent).filter(|parent| parent.kind() == "member_expression");
        let named = named.filter(|_| node.kind() == "property_identifier");
        let call = named.unwrap_or(node);
        // With types the grammar reads `await` as a part of the called name.
        let awaited = call
            .parent()
            .filter(|above| above.kind() == "await_expression");
        let whole = awaited.filter(|awaited| {
            let above = awaited.parent();
            above.is_some_and(|above| above.child_by_field_name("function") == Some(*awaited))
        });
        let call = whole.unwrap_or(call);
        let is_called = call
            .parent()
            .is_some_and(|above| above.child_by_field_name("function") == Some(call));
        return !only_declares(node, parent) && !is_called;
    }
    !only_declares(node, parent)
        && (name == "createRequire" || !loads_nothing(source, node, parent))
}

/// A call, which `script_spec` reads, and the uses that hand nothing on.
fn loads_nothing(source: &str, node: Node<'_>, parent: Node<'_>) -> bool {
    let field = |of: Node<'_>, name| {
        let part = of.child_by_field_name(name)?;
        source.get(part.byte_range())
    };
    let is_called = |part: Node<'_>, of: Node<'_>| {
        of.kind() == "call_expression" && of.child_by_field_name("function") == Some(part)
    };
    node.kind() == "identifier"
        && match parent.kind() {
            "call_expression" => is_called(node, parent),
            "member_expression" => match field(parent, "property") {
                Some("main" | "cache") => true,
                Some("resolve") => parent.parent().is_some_and(|call| is_called(parent, call)),
                _ => false,
            },
            "unary_expression" => field(parent, "operator") == Some("typeof"),
            _ => false,
        }
}

/// A key of an object, a member of a type or class, or a name that `declare` gives.
fn only_declares(node: Node<'_>, parent: Node<'_>) -> bool {
    let is_field = |name| parent.child_by_field_name(name) == Some(node);
    let is_member = match parent.kind() {
        "pair" => is_field("key"),
        "property_signature"
        | "method_signature"
        | "method_definition"
        | "public_field_definition" => is_field("name"),
        _ => false,
    };
    is_member
        || std::iter::successors(Some(parent), Node::parent)
            .any(|above| above.kind() == "ambient_declaration")
}
