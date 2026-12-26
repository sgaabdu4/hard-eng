//! The questions about forms that are often right and sometimes a fault, so no check stops them.

use crate::added_places::{self, children, has, lines};
use crate::design_parts;
use crate::git::GitError;
use ast_grep_language::{LanguageExt, SupportLang as Language};
use std::ops::RangeInclusive;
use std::path::Path;
use tree_sitter::Node;

const LISTED: usize = 5;
const AWAIT: &str = "Can these calls run together, or does each need the one before? Answer this for each place below, where an added line waits inside a loop. Report a place only when the answer is a defect.";
const REACT: &str = "Can the list change its order, or the prop change after the first render? Answer this for each place below, where an added line uses the index as key or copies a prop into state. Report a place only when the answer is a defect.";

const FUNCTIONS: &str = "arrow_function function_expression function_declaration generator_function generator_function_declaration method_definition";
const LOOPS: &str = "for_statement for_in_statement while_statement do_statement";

/// The questions of the brief with their added places, or an empty text without one.
pub(crate) fn questions(root: &Path, from: &str, to: &str) -> Result<String, GitError> {
    let [waits, react] = added_places::added(root, from, to, forms)?;
    Ok(added_places::asked(AWAIT, &waits, LISTED) + &added_places::asked(REACT, &react, LISTED))
}

/// The waits in a loop, then the index keys and the copied states.
fn forms(path: &str, text: &str) -> [Vec<RangeInclusive<u32>>; 2] {
    let mut found = [Vec::new(), Vec::new()];
    let Some(language) = added_places::language(path).filter(|language| {
        matches!(
            language,
            Language::TypeScript | Language::Tsx | Language::JavaScript
        )
    }) else {
        return found;
    };
    if !["await", "key=", "useState"]
        .iter()
        .any(|word| text.contains(word))
    {
        return found;
    }
    let Some(tree) = design_parts::parse(text, &language.get_ts_language()) else {
        return found;
    };
    let [waits, react] = &mut found;
    let source = Source(text);
    let mut waiting = vec![tree.root_node()];
    while let Some(node) = waiting.pop() {
        waiting.extend(children(node));
        match node.kind() {
            "await_expression" if source.waits_in_a_loop(node) => waits.push(lines(node, node)),
            "jsx_attribute" if source.is_index_key(node) => react.push(lines(node, node)),
            "call_expression" if source.copies_a_prop(node) => react.push(lines(node, node)),
            _ => {}
        }
    }
    found
}

struct Source<'a>(&'a str);

impl<'a> Source<'a> {
    fn of(&self, node: Node<'_>) -> &'a str {
        self.0.get(node.byte_range()).unwrap_or_default()
    }

    fn field(&self, node: Node<'_>, name: &str) -> &'a str {
        node.child_by_field_name(name)
            .map_or("", |part| self.of(part))
    }

    /// Whether the nearest loop or function around the wait is a loop that holds it in its body.
    fn waits_in_a_loop(&self, node: Node<'_>) -> bool {
        let mut inner = node;
        while let Some(outer) = inner.parent() {
            if has(FUNCTIONS, outer.kind()) {
                return false;
            }
            if has(LOOPS, outer.kind()) && outer.child_by_field_name("body") == Some(inner) {
                let mut walk = outer.walk();
                let is_stream = outer.children(&mut walk).any(|word| word.kind() == "await");
                return !is_stream && !self.pauses(outer);
            }
            inner = outer;
        }
        false
    }

    /// Whether the loop waits by a timer, as a retry or a poll does.
    fn pauses(&self, node: Node<'_>) -> bool {
        let called = self.field(node, "function");
        let name = called.rsplit('.').next().unwrap_or(called);
        let name = name.to_ascii_lowercase();
        (node.kind() == "call_expression"
            && (matches!(name.as_str(), "settimeout" | "waitfortimeout" | "wait")
                || name.ends_with("sleep")
                || name.ends_with("delay")))
            || children(node).into_iter().any(|child| self.pauses(child))
    }

    /// `key={index}` where `index` is the second parameter of a `.map` callback.
    fn is_index_key(&self, node: Node<'_>) -> bool {
        let parts = children(node);
        let [name, value] = parts.as_slice() else {
            return false;
        };
        let held = children(*value);
        let [index] = held.as_slice() else {
            return false;
        };
        if self.of(*name) != "key" || index.kind() != "identifier" {
            return false;
        }
        let index = self.of(*index);
        let mut inner = node;
        while let Some(outer) = inner.parent() {
            let at = self
                .parameters(outer)
                .iter()
                .position(|one| self.bound(*one).contains(&index));
            if let Some(at) = at {
                let call = outer.parent().and_then(|list| list.parent());
                return at == 1
                    && call.is_some_and(|call| self.field(call, "function").ends_with(".map"));
            }
            inner = outer;
        }
        false
    }

    fn parameters<'t>(&self, node: Node<'t>) -> Vec<Node<'t>> {
        if !has(FUNCTIONS, node.kind()) {
            return Vec::new();
        }
        if let Some(one) = node.child_by_field_name("parameter") {
            return vec![one];
        }
        let all = node.child_by_field_name("parameters").map(children);
        all.unwrap_or_default()
            .into_iter()
            .map(|one| one.child_by_field_name("pattern").unwrap_or(one))
            .collect()
    }

    /// The names that a parameter or the left side of a declaration binds.
    fn bound(&self, pattern: Node<'_>) -> Vec<&'a str> {
        let below = |field| {
            pattern
                .child_by_field_name(field)
                .map_or_else(Vec::new, |part| self.bound(part))
        };
        match pattern.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => vec![self.of(pattern)],
            "pair_pattern" => below("value"),
            "assignment_pattern" | "object_assignment_pattern" => below("left"),
            _ => children(pattern)
                .into_iter()
                .flat_map(|part| self.bound(part))
                .collect(),
        }
    }

    /// `useState(props.x)`, or `useState(x)` with `x` a destructured prop.
    fn copies_a_prop(&self, node: Node<'_>) -> bool {
        if !matches!(self.field(node, "function"), "useState" | "React.useState") {
            return false;
        }
        let given = node.child_by_field_name("arguments").map(children);
        let Some(first) = given.and_then(|given| given.first().copied()) else {
            return false;
        };
        let name = match first.kind() {
            "member_expression" if self.field(first, "object") == "props" => {
                self.field(first, "property")
            }
            "identifier" if self.is_prop(node, self.of(first)) => self.of(first),
            _ => return false,
        };
        !name.starts_with("initial") && !name.starts_with("default")
    }

    /// Whether the nearest binding of the name takes it out of the props of a part.
    fn is_prop(&self, node: Node<'_>, name: &str) -> bool {
        let mut inner = node;
        while let Some(outer) = inner.parent() {
            for step in children(outer) {
                if !matches!(step.kind(), "lexical_declaration" | "variable_declaration") {
                    continue;
                }
                for one in children(step) {
                    let pattern = one.child_by_field_name("name");
                    if pattern.is_some_and(|it| self.bound(it).contains(&name)) {
                        return pattern.is_some_and(|it| it.kind() == "object_pattern")
                            && self.field(one, "value") == "props";
                    }
                }
            }
            let parameters = self.parameters(outer);
            let taken = parameters
                .iter()
                .position(|one| self.bound(*one).contains(&name));
            if let Some(at) = taken {
                return at == 0
                    && parameters
                        .first()
                        .is_some_and(|one| one.kind() == "object_pattern");
            }
            inner = outer;
        }
        false
    }
}
