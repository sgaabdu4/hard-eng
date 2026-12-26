use crate::code::{self, Code, DECLARATORS, Index, WRAPPERS, below, field, is_function};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

mod claims;
mod clock;
mod patterns;
mod placing;
mod querysets;
mod screens;
mod waits;
mod writes;

type Check = for<'t> fn(Code<'t>, usize) -> bool;

/// For each rule, the forms that it names and that are no fault, read from the syntax of the file.
const CHECKS: [(&str, Check); 8] = [
    ("e2e-writes-through-ui", writes::are_no_step),
    ("fixed-waits-tests", waits::are_limits),
    ("real-clock-tests", clock::is_spare),
    ("hot-path-json-column", claims::are_read),
    ("hot-path-whole-rows", querysets::are_lazy),
    ("hot-path-regex-in-function", patterns::are_outside_loops),
    ("ui-screen-styling", screens::are_unseen),
    ("ui-loading-states", screens::show_content),
];

/// For each place, given as file, rule and line: whether each finding of the rule there has a form that is no fault.
pub(crate) fn held(texts: &BTreeMap<String, String>, places: &[(&str, &str, u32)]) -> Vec<bool> {
    let mut held = vec![false; places.len()];
    let mut files: BTreeMap<&str, Vec<(usize, Check, u32)>> = BTreeMap::new();
    for (at, (file, rule, line)) in places.iter().enumerate() {
        if let Some((_, check)) = CHECKS.iter().find(|(name, _)| name == rule) {
            files.entry(*file).or_default().push((at, *check, *line));
        }
    }
    for (file, asked) in files {
        let Some(text) = texts.get(file) else {
            continue;
        };
        let Some(tree) = code::tree(file, text) else {
            continue;
        };
        let root = tree.root_node();
        let index = Index::new(root, text);
        let code = Code {
            root,
            text,
            index: &index,
        };
        for (at, check, line) in asked {
            let row = usize::try_from(line).unwrap_or(1).saturating_sub(1);
            if let Some(answer) = held.get_mut(at) {
                *answer = check(code, row);
            }
        }
    }
    held
}

/// `true` when there is at least one place and each one is free.
fn each<'t>(places: &[Node<'t>], is_free: impl Fn(Node<'t>) -> bool) -> bool {
    !places.is_empty() && places.iter().all(|place| is_free(*place))
}

fn is_wrapper(node: Node<'_>) -> bool {
    WRAPPERS.contains(&node.kind())
}

/// The call of which `node` is the called part.
fn call_of(node: Node<'_>) -> Option<Node<'_>> {
    let call = node.parent()?;
    (call.kind() == "call_expression" && field(call, "function") == Some(node)).then_some(call)
}

fn holds(outer: Node<'_>, inner: Node<'_>) -> bool {
    outer.start_byte() <= inner.start_byte() && inner.end_byte() <= outer.end_byte()
}

/// The declaration that gives `value` its one name.
fn named_by(value: Node<'_>) -> Option<Node<'_>> {
    let declarator = value.parent()?;
    let is_named = DECLARATORS.contains(&declarator.kind())
        && field(declarator, "value") == Some(value)
        && field(declarator, "name").is_some_and(|name| name.kind() == "identifier");
    let list = declarator.parent()?;
    let is_seen_elsewhere =
        list.kind() == "variable_declaration" || list.parent()?.kind() == "export_statement";
    (is_named && !is_seen_elsewhere).then_some(declarator)
}

impl<'t> Code<'t> {
    fn names_in(&self, pattern: Node<'t>) -> Vec<Node<'t>> {
        let is_name = |node: &Node<'t>| {
            matches!(
                node.kind(),
                "identifier" | "shorthand_property_identifier_pattern"
            )
        };
        below(pattern).into_iter().filter(is_name).collect()
    }

    /// The names of the functions that run when `callback` runs.
    fn called_by(&self, callback: Node<'t>) -> BTreeSet<&'t str> {
        if callback.kind() == "identifier" {
            return BTreeSet::from([self.said(callback)]);
        }
        if !is_function(callback) {
            return BTreeSet::new();
        }
        below(callback)
            .into_iter()
            .filter(|node| node.kind() == "call_expression")
            .filter_map(|node| field(node, "function"))
            .filter(|called| called.kind() == "identifier")
            .map(|called| self.said(called))
            .collect()
    }
}
