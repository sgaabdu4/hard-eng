use crate::code::{ancestors, is_function};
use crate::react_use::{self, Reader};
use crate::test_calls::parsed;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use tree_sitter::{Node, Tree};

const TYPES: [&str; 3] = ["button", "submit", "reset"];
const NATIVE: [&str; 4] = ["button", "input", "select", "textarea"];

/// A role whose own items take the focus, as in the patterns of the W3C, and the roles of these items.
const HOLDERS: [(&str, &[&str]); 6] = [
    ("tablist", &["tab"]),
    ("menu", MENU),
    ("menubar", MENU),
    ("radiogroup", &["radio"]),
    ("listbox", &["option"]),
    ("tree", &["treeitem"]),
];
const MENU: &[&str] = &["menuitem", "menuitemcheckbox", "menuitemradio"];

/// The default that each name of a scope gets, by the id of the scope, so that each scope is read once.
type Names<'t, 's> = HashMap<usize, HashMap<&'s str, Option<Node<'t>>>>;
type Judge = for<'t, 's> fn(Node<'t>, &'s str, &mut Names<'t, 's>) -> Option<bool>;

/// The lint report without the findings that call correct code a fault and that no option of their rule can leave out.
/// `read` gives the files of the report. `None`: the report stays as it is.
pub(crate) fn without_wrong(read: Reader<'_>, report: &[u8]) -> Option<Vec<u8>> {
    let mut report: Value = serde_json::from_slice(report).ok()?;
    let findings = report["diagnostics"].as_array_mut()?;
    let before = findings.len();
    let wrong = wrong_places(read, findings);
    let mut places = 0..;
    findings.retain(|finding| {
        let place = places.next().unwrap_or_default();
        !wrong.contains(&place) && !react_use::is_wrong(read, finding)
    });
    let left_out = before - findings.len();
    if left_out == 0 {
        return None;
    }
    report["left_out_findings"] = left_out.into();
    serde_json::to_vec(&report).ok()
}

/// The places in the list of the wrong findings. Each file is read and parsed once.
fn wrong_places(read: Reader<'_>, findings: &[Value]) -> HashSet<usize> {
    let mut files: BTreeMap<&str, Vec<(usize, Judge, &Value)>> = BTreeMap::new();
    for (place, finding) in findings.iter().enumerate() {
        let judge: Judge = match finding["code"].as_str().unwrap_or_default() {
            "react(button-has-type)" => has_sure_type,
            "typescript(no-invalid-void-type)" => is_argument_of_a_call,
            "jsx-a11y(interactive-supports-focus)" => gives_focus_to_items,
            "react(jsx-no-target-blank)" => has_rel_with_the_target,
            "eslint(no-template-curly-in-string)" => is_only_for_a_workflow,
            _ => continue,
        };
        if let Some(file) = finding["filename"].as_str() {
            files.entry(file).or_default().push((place, judge, finding));
        }
    }
    let mut wrong = HashSet::new();
    for (file, list) in files {
        let bytes = read(file);
        let Some(source) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) else {
            continue;
        };
        let Ok(tree) = parsed(file, &source) else {
            continue;
        };
        let mut names = Names::new();
        for (place, judge, finding) in list {
            let node = node_of(&tree, finding);
            if node.and_then(|node| judge(node, &source, &mut names)) == Some(true) {
                wrong.insert(place);
            }
        }
    }
    wrong
}

fn node_of<'t>(tree: &'t Tree, finding: &Value) -> Option<Node<'t>> {
    let span = &finding["labels"][0]["span"];
    let number = |name: &str| usize::try_from(span[name].as_u64()?).ok();
    let start = number("offset")?;
    let end = start.checked_add(number("length")?)?;
    tree.root_node().named_descendant_for_byte_range(start, end)
}

fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or_default()
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.named_children(&mut node.walk())
        .filter(|child| child.kind() != "comment")
        .collect()
}

/// The text of a string with no escape in it.
fn literal<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let quoted = (node.kind() == "string").then(|| text(node, source))?;
    let inner = quoted.get(1..quoted.len().checked_sub(1)?)?;
    (!inner.contains('\\')).then_some(inner)
}

/// The value of an attribute, without its braces and parentheses.
fn value_of(attribute: Node<'_>) -> Option<Node<'_>> {
    children(attribute).get(1).copied().and_then(bare)
}

fn bare(node: Node<'_>) -> Option<Node<'_>> {
    match node.kind() {
        "jsx_expression" | "parenthesized_expression" => {
            children(node).first().copied().and_then(bare)
        }
        _ => Some(node),
    }
}

fn attribute<'a>(element: Node<'a>, name: &str, source: &str) -> Option<Node<'a>> {
    children(element).into_iter().find(|child| {
        let named = children(*child).first().copied();
        child.kind() == "jsx_attribute" && named.is_some_and(|word| text(word, source) == name)
    })
}

/// Whether each value that the code gives here is a valid type.
fn has_sure_type<'t, 's>(
    attribute: Node<'t>,
    source: &'s str,
    names: &mut Names<'t, 's>,
) -> Option<bool> {
    let is_attribute = attribute.kind() == "jsx_attribute";
    Some(is_attribute && value_of(attribute).is_some_and(|value| is_type(value, source, names)))
}

/// A list and no recursion, because an expression can be as deep as it is long.
/// Each part is guarded or not: when another value stands in for a missing one, the types of the project judge the rest.
fn is_type<'t, 's>(value: Node<'t>, source: &'s str, names: &mut Names<'t, 's>) -> bool {
    let mut waiting = vec![(value, false)];
    let mut defaults_left = 100;
    while let Some((node, is_guarded)) = waiting.pop() {
        let mut wait = |field: &str, is_guarded| {
            let part = node.child_by_field_name(field).and_then(bare);
            part.map(|part| waiting.push((part, is_guarded))).is_some()
        };
        let is_sure = match node.kind() {
            "string" => literal(node, source).is_some_and(|word| TYPES.contains(&word)),
            "ternary_expression" => {
                wait("consequence", is_guarded) && wait("alternative", is_guarded)
            }
            "binary_expression" => {
                node.child_by_field_name("operator")
                    .is_some_and(|sign| matches!(sign.kind(), "??" | "||"))
                    && wait("left", true)
                    && wait("right", is_guarded)
            }
            "identifier" if !is_guarded => {
                let value = default_of(node, source, names).filter(|_| defaults_left > 0);
                defaults_left -= 1;
                value.map(|value| waiting.push((value, false))).is_some()
            }
            "identifier" | "member_expression" => is_guarded,
            _ => false,
        };
        if !is_sure {
            return false;
        }
    }
    true
}

/// The default of the nearest place that binds the name.
fn default_of<'t, 's>(
    name: Node<'t>,
    source: &'s str,
    names: &mut Names<'t, 's>,
) -> Option<Node<'t>> {
    let word = text(name, source);
    let mut scope = name.parent();
    while let Some(node) = scope {
        let bound = names
            .entry(node.id())
            .or_insert_with(|| bound_in(node, source));
        if let Some(value) = bound.get(word) {
            return *value;
        }
        scope = node.parent();
    }
    None
}

/// The names that the node binds itself, each with the default that holds wherever the name is read.
fn bound_in<'t, 's>(node: Node<'t>, source: &'s str) -> HashMap<&'s str, Option<Node<'t>>> {
    let mut places = Vec::new();
    let mut is_parameter = false;
    match node.kind() {
        "statement_block" | "program" => declared(children(node), source, &mut places),
        "switch_body" => {
            let lines = children(node).into_iter().flat_map(children).collect();
            declared(lines, source, &mut places);
        }
        "for_statement" => {
            let first = node.child_by_field_name("initializer");
            declared(first.into_iter().collect(), source, &mut places);
        }
        "for_in_statement" if node.child_by_field_name("kind").is_some() => {
            places.extend(node.child_by_field_name("left").map(|one| (one, None)));
        }
        _ => {
            is_parameter = true;
            places.extend(node.child_by_field_name("parameter").map(|one| (one, None)));
            let listed = node.child_by_field_name("parameters").map(children);
            places.extend(listed.unwrap_or_default().into_iter().filter_map(|one| {
                Some((
                    one.child_by_field_name("pattern")?,
                    one.child_by_field_name("value"),
                ))
            }));
        }
    }
    let mut bound = Vec::new();
    for (pattern, value) in places {
        binding(pattern, value, source, &mut bound);
    }
    let mut found = HashMap::new();
    for (name, value) in bound {
        found.entry(name).or_insert(value);
    }
    if is_parameter && found.values().any(Option::is_some) {
        for name in written_in(node, source) {
            found.entry(name).and_modify(|value| *value = None);
        }
    }
    found
}

/// The patterns of the declarations in these lines. Only a `const` keeps its default.
fn declared<'t>(
    lines: Vec<Node<'t>>,
    source: &str,
    places: &mut Vec<(Node<'t>, Option<Node<'t>>)>,
) {
    let lines = lines.into_iter().flat_map(|line| match line.kind() {
        "export_statement" => children(line),
        _ => vec![line],
    });
    for line in lines {
        if !matches!(line.kind(), "lexical_declaration" | "variable_declaration") {
            continue;
        }
        let is_fixed = text(line, source).starts_with("const");
        places.extend(children(line).into_iter().filter_map(|one| {
            let value = one.child_by_field_name("value").filter(|_| is_fixed);
            Some((one.child_by_field_name("name")?, value))
        }));
    }
}

/// The names that the pattern binds, each with the value to read for it, if there is one.
fn binding<'t, 's>(
    pattern: Node<'t>,
    value: Option<Node<'t>>,
    source: &'s str,
    bound: &mut Vec<(&'s str, Option<Node<'t>>)>,
) {
    let field = |field: &str| pattern.child_by_field_name(field);
    match pattern.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => {
            bound.push((text(pattern, source), value));
        }
        "object_assignment_pattern" | "assignment_pattern" => {
            if let Some(left) = field("left") {
                binding(left, field("right"), source, bound);
            }
        }
        "pair_pattern" => {
            if let Some(value) = field("value") {
                binding(value, None, source, bound);
            }
        }
        _ => {
            for part in children(pattern) {
                binding(part, None, source, bound);
            }
        }
    }
}

/// The names that a line below the node gives a new value.
fn written_in<'s>(node: Node<'_>, source: &'s str) -> Vec<&'s str> {
    let mut bound = Vec::new();
    let mut waiting = vec![node];
    while let Some(node) = waiting.pop() {
        let target = match node.kind() {
            "assignment_expression" | "augmented_assignment_expression" => {
                node.child_by_field_name("left")
            }
            "update_expression" => node.child_by_field_name("argument"),
            "for_in_statement" if node.child_by_field_name("kind").is_none() => {
                node.child_by_field_name("left")
            }
            _ => None,
        };
        let target = target.and_then(bare).filter(|target| {
            matches!(
                target.kind(),
                "identifier" | "array_pattern" | "object_pattern"
            )
        });
        if let Some(target) = target {
            binding(target, None, source, &mut bound);
        }
        waiting.extend(children(node));
    }
    bound.into_iter().map(|(name, _)| name).collect()
}

/// The rule allows `void` as an argument of a type, and an argument of a call says the same.
fn is_argument_of_a_call<'t, 's>(
    node: Node<'t>,
    _: &'s str,
    _: &mut Names<'t, 's>,
) -> Option<bool> {
    let list = node.parent()?;
    let of = list.parent()?;
    Some(list.kind() == "type_arguments" && of.kind() == "call_expression")
}

/// Whether the items of the element take the focus, or stand in another place, so that the element itself needs none.
fn gives_focus_to_items<'t, 's>(
    node: Node<'t>,
    source: &'s str,
    _: &mut Names<'t, 's>,
) -> Option<bool> {
    let role = attribute(node, "role", source).and_then(value_of)?;
    let role = literal(role, source)?;
    let (_, items) = HOLDERS.iter().find(|(holder, _)| *holder == role)?;
    let whole = node.parent().filter(|one| one.kind() == "jsx_element")?;
    let (mut is_held, mut is_elsewhere) = (false, false);
    let mut waiting: Vec<Node<'_>> = children(whole)
        .into_iter()
        .filter(|child| child.kind() != "jsx_opening_element")
        .collect();
    while let Some(part) = waiting.pop() {
        match part.kind() {
            "jsx_opening_element" | "jsx_self_closing_element" => {
                let tag = part
                    .child_by_field_name("name")
                    .map(|name| text(name, source))
                    .unwrap_or_default();
                let is_own = !tag.starts_with(char::is_lowercase) || tag.contains('.');
                let says = |name: &str| {
                    let value = value_of(attribute(part, name, source)?)?;
                    literal(value, source)
                };
                let is_item = says("role").is_some_and(|role| items.contains(&role))
                    || role == "radiogroup" && tag == "input" && says("type") == Some("radio");
                let is_open = children(part)
                    .iter()
                    .any(|child| child.kind() == "jsx_expression");
                let has = |name: &str| attribute(part, name, source).is_some();
                let takes_focus = is_own
                    || is_open
                    || NATIVE.contains(&tag)
                    || has("tabIndex")
                    || tag == "a" && has("href");
                if is_item && !takes_focus {
                    return Some(false);
                }
                is_held |= is_item;
                is_elsewhere |= is_own;
            }
            "jsx_expression" if part.parent().is_some_and(|one| one.kind() == "jsx_element") => {
                is_elsewhere |= !holds_markup(part)
                    && can_be_items(part, source)
                    && (puts_items(part, source) || !is_in_an_item(part, whole, source));
            }
            _ => {}
        }
        waiting.extend(children(part));
    }
    Some(is_held || is_elsewhere)
}

/// Each value that the braces can give.
fn values_of(braces: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut waiting = children(braces);
    while let Some(node) = waiting.pop() {
        match node.kind() {
            "parenthesized_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression" => waiting.extend(node.named_child(0)),
            "ternary_expression" => {
                waiting.extend(node.child_by_field_name("consequence"));
                waiting.extend(node.child_by_field_name("alternative"));
            }
            "binary_expression" => {
                let sign = node.child_by_field_name("operator");
                match sign.map_or("", |sign| sign.kind()) {
                    "&&" => waiting.extend(node.child_by_field_name("right")),
                    "||" | "??" => {
                        waiting.extend(node.child_by_field_name("left"));
                        waiting.extend(node.child_by_field_name("right"));
                    }
                    _ => {}
                }
            }
            _ => found.push(node),
        }
    }
    found
}

/// Whether the braces can put elements here: no comment, fixed value or text that the code joins.
fn can_be_items(braces: Node<'_>, source: &str) -> bool {
    values_of(braces).into_iter().any(|node| match node.kind() {
        "string" | "number" | "template_string" | "null" | "true" | "false" | "undefined"
        | "unary_expression" => false,
        "identifier" => text(node, source) != "undefined",
        _ => true,
    })
}

/// Whether the braces hold a `.map`, or give `children` or what a function that renders gives.
fn puts_items(braces: Node<'_>, source: &str) -> bool {
    let is_items = |node: Node<'_>| {
        let called = node.child_by_field_name("function");
        let named = called.unwrap_or(node);
        let name = named.child_by_field_name("property").unwrap_or(named);
        let name = text(name, source);
        name == "children" || called.is_some() && name.starts_with("render")
    };
    text(braces, source).contains(".map(") || values_of(braces).into_iter().any(is_items)
}

/// Whether the braces are the text of one item: in an element with its own `onClick`, or in one that a function makes for each entry.
fn is_in_an_item(braces: Node<'_>, whole: Node<'_>, source: &str) -> bool {
    ancestors(braces)
        .take_while(|outer| *outer != whole)
        .any(|outer| {
            let opening = outer.child_by_field_name("open_tag");
            is_function(outer)
                || opening.is_some_and(|opening| attribute(opening, "onClick", source).is_some())
        })
}

fn holds_markup(node: Node<'_>) -> bool {
    let mut waiting = children(node);
    while let Some(part) = waiting.pop() {
        if part.kind().starts_with("jsx_") {
            return true;
        }
        waiting.extend(children(part));
    }
    false
}

/// The condition of an attribute with two values, and these values.
fn choice(attribute: Node<'_>) -> Option<(Node<'_>, [Node<'_>; 2])> {
    let value = value_of(attribute).filter(|value| value.kind() == "ternary_expression")?;
    let part = |field: &str| value.child_by_field_name(field).and_then(bare);
    let values = [part("consequence")?, part("alternative")?];
    Some((part("condition")?, values))
}

/// Whether the target and the rel hang on the same condition, and each new tab gets a safe rel.
fn has_rel_with_the_target<'t, 's>(
    value: Node<'t>,
    source: &'s str,
    _: &mut Names<'t, 's>,
) -> Option<bool> {
    let target = value.parent()?;
    let (when, targets) = choice(target)?;
    let (same, rels) = choice(attribute(target.parent()?, "rel", source)?)?;
    let is_safe = |(target, rel): (Node<'_>, Node<'_>)| {
        let stays = text(target, source) == "undefined"
            || literal(target, source).is_some_and(|word| !word.eq_ignore_ascii_case("_blank"));
        let guards = |word: &str| matches!(word, "noopener" | "noreferrer");
        stays || literal(rel, source).is_some_and(|words| words.split(' ').any(guards))
    };
    let is_same = text(when, source) == text(same, source);
    Some(is_same && targets.into_iter().zip(rels).all(is_safe))
}

/// `${{ }}` is the form of a GitHub workflow. Hardly any template string has it.
fn is_only_for_a_workflow<'t, 's>(
    node: Node<'t>,
    source: &'s str,
    _: &mut Names<'t, 's>,
) -> Option<bool> {
    let mut places = text(node, source).split("${").skip(1).peekable();
    places.peek()?;
    Some(places.all(|after| after.starts_with('{') && after.contains("}}")))
}

#[cfg(test)]
mod tests {
    use super::{Names, is_argument_of_a_call, parsed};

    #[test]
    fn a_void_type_argument_counts_only_on_a_call() {
        for (source, wanted) in [
            ("send<void>();", true),
            ("let a: Box<void>;", false),
            ("new Box<void>();", false),
        ] {
            let found = parsed("a.ts", source).ok().and_then(|tree| {
                let at = source.find("void")?;
                let root = tree.root_node();
                let node = root.named_descendant_for_byte_range(at, at + 4)?;
                is_argument_of_a_call(node, source, &mut Names::new())
            });
            assert_eq!(found, Some(wanted), "{source}");
        }
    }
}
