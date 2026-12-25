//! The walks of a syntax tree. Each one is a loop, so deep source cannot overflow the stack.

use crate::graph::literal;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Tree};

/// The steps of one chain of calls or of one value. Source that needs more is not judged.
pub(super) const LINKS: usize = 500;

pub(super) struct Nodes<'a> {
    /// Each named node, a parent before its children.
    pub all: Vec<Node<'a>>,
    parents: HashMap<usize, Node<'a>>,
}

impl<'a> Nodes<'a> {
    pub fn of(tree: &'a Tree) -> Self {
        let mut all = vec![tree.root_node()];
        let mut parents = HashMap::new();
        let mut at = 0;
        while let Some(node) = all.get(at).copied() {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                parents.insert(child.id(), node);
                all.push(child);
            }
            at += 1;
        }
        Self { all, parents }
    }

    /// `Node::parent` walks down from the root, which is slow in deep source.
    pub fn parent(&self, node: Node<'_>) -> Option<Node<'a>> {
        self.parents.get(&node.id()).copied()
    }
}

pub(super) fn text<'a>(source: &'a str, node: Node<'_>) -> &'a str {
    source.get(node.byte_range()).unwrap_or_default()
}

pub(super) fn field<'a>(source: &'a str, node: Node<'_>, name: &str) -> Option<&'a str> {
    node.child_by_field_name(name).map(|one| text(source, one))
}

/// The value with the wrappers that change no value taken off, and whether something waits for it.
pub(super) fn bare(mut node: Node<'_>) -> (Node<'_>, bool) {
    let mut is_awaited = false;
    for _ in 0..LINKS {
        if !matches!(
            node.kind(),
            "parenthesized_expression"
                | "non_null_expression"
                | "as_expression"
                | "satisfies_expression"
                | "await_expression"
        ) {
            break;
        }
        is_awaited |= node.kind() == "await_expression";
        match node.named_child(0) {
            Some(inner) => node = inner,
            None => break,
        }
    }
    (node, is_awaited)
}

/// The arguments of a call, without the comments between them.
pub(super) fn arguments(node: Node<'_>) -> Vec<Node<'_>> {
    let Some(list) = node.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let mut cursor = list.walk();
    list.named_children(&mut cursor)
        .filter(|one| one.kind() != "comment")
        .collect()
}

/// The module that `require("x")` or `import("x")` names.
pub(super) fn required<'a>(source: &'a str, node: Node<'_>) -> Option<&'a str> {
    let called = field(source, node, "function")?;
    let first = node.child_by_field_name("arguments")?.named_child(0)?;
    matches!(called, "require" | "import").then(|| literal(text(source, first)))?
}

/// The package that an import names, also in the forms of Deno with a registry and a version.
pub(super) fn package(spec: &str) -> Option<String> {
    let spec = ["npm:", "jsr:", "https://esm.sh/"]
        .iter()
        .find_map(|front| spec.strip_prefix(front))
        .unwrap_or(spec);
    let spec = spec.split_once('?').map_or(spec, |(path, _)| path);
    let mut parts = spec.split('/');
    let first = parts.next()?;
    let unversioned = |part: &str| {
        let version = part.rfind('@').filter(|at| *at > 0);
        version
            .and_then(|at| part.get(..at))
            .unwrap_or(part)
            .to_owned()
    };
    Some(match parts.next().filter(|_| first.starts_with('@')) {
        Some(second) => format!("{first}/{}", unversioned(second)),
        None => unversioned(first),
    })
}

pub(super) struct Chain {
    pub root: String,
    /// The imported package, when the root is a `require` call itself.
    pub required: Option<String>,
    pub members: Vec<String>,
    /// The chain as a line can show it: names only, never an argument or an address.
    pub shown: String,
    /// Whether a later step reads what a `new` or a call of the root itself gave.
    pub is_made: bool,
}

impl Chain {
    fn plain(root: &str) -> Self {
        Self {
            root: root.to_owned(),
            required: None,
            members: Vec::new(),
            shown: root.to_owned(),
            is_made: false,
        }
    }
}

pub(super) enum Walked {
    Chain(Chain),
    Other,
    TooDeep,
}

enum Link<'a> {
    /// The name, and whether it is read from something else than a name.
    Member(&'a str, bool),
    Call,
    New,
}

pub(super) fn chain(source: &str, mut node: Node<'_>) -> Walked {
    let mut links = Vec::new();
    let mut steps = 0;
    let mut found = loop {
        steps += 1;
        if steps > LINKS {
            return Walked::TooDeep;
        }
        let down = match node.kind() {
            "identifier" => break Chain::plain(text(source, node)),
            "member_expression" => {
                let object = node.child_by_field_name("object");
                let (Some(object), Some(name)) = (object, field(source, node, "property")) else {
                    return Walked::Other;
                };
                if object.kind() == "this" {
                    break Chain::plain(&format!("this.{name}"));
                }
                links.push(Link::Member(name, bare(object).0.kind() != "identifier"));
                Some(object)
            }
            "call_expression" => {
                if let Some(module) = required(source, node) {
                    let name = package(module).unwrap_or_default();
                    break Chain {
                        required: Some(module.to_owned()),
                        ..Chain::plain(&format!("require(\"{name}\")"))
                    };
                }
                links.push(Link::Call);
                node.child_by_field_name("function")
            }
            "new_expression" => {
                links.push(Link::New);
                node.child_by_field_name("constructor")
            }
            "subscript_expression" => node.child_by_field_name("object"),
            "parenthesized_expression"
            | "non_null_expression"
            | "as_expression"
            | "satisfies_expression"
            | "await_expression" => node.named_child(0),
            _ => return Walked::Other,
        };
        match down {
            Some(down) => node = down,
            None => return Walked::Other,
        }
    };
    let mut is_first = true;
    for link in links.into_iter().rev() {
        match link {
            Link::Member(name, of_made) => {
                found.is_made |= found.members.is_empty() && of_made;
                found.shown.push('.');
                found.shown.push_str(name);
                // The default export of a required module is the module.
                if !(is_first && found.required.is_some() && name == "default") {
                    found.members.push(name.to_owned());
                }
                is_first = false;
            }
            Link::Call => found.shown.push_str("()"),
            Link::New => found.is_made = true,
        }
    }
    Walked::Chain(found)
}

/// The node that a chain goes on with below this one.
fn below(node: Node<'_>) -> Option<Node<'_>> {
    match node.kind() {
        "member_expression" | "subscript_expression" => node.child_by_field_name("object"),
        "call_expression" => node.child_by_field_name("function"),
        "new_expression" => node.child_by_field_name("constructor"),
        "parenthesized_expression"
        | "non_null_expression"
        | "as_expression"
        | "satisfies_expression"
        | "await_expression" => node.named_child(0),
        _ => None,
    }
}

/// The nodes whose chain is too long to walk, so that each call of it is not walked again.
pub(super) fn long_chains(nodes: &Nodes<'_>) -> HashSet<usize> {
    let mut steps: HashMap<usize, usize> = HashMap::new();
    // A child stands after its parent, so it is counted first.
    for node in nodes.all.iter().rev() {
        if let Some(below) = below(*node) {
            let under = steps.get(&below.id()).copied().unwrap_or(1);
            steps.insert(node.id(), under + 1);
        }
    }
    steps.retain(|_, steps| *steps > LINKS);
    steps.into_keys().collect()
}

/// Whether a later call of the same chain takes this one up.
pub(super) fn is_inner<'a>(source: &str, nodes: &Nodes<'a>, mut node: Node<'a>) -> bool {
    while let Some(parent) = nodes.parent(node) {
        let is_of = |name: &str| parent.child_by_field_name(name) == Some(node);
        match parent.kind() {
            "member_expression" if is_of("object") => {
                let property = field(source, parent, "property");
                if matches!(property, Some("then" | "catch" | "finally")) {
                    return false;
                }
            }
            "subscript_expression" if is_of("object") => {}
            "parenthesized_expression"
            | "non_null_expression"
            | "as_expression"
            | "satisfies_expression"
            | "await_expression" => {}
            "call_expression" => return is_of("function"),
            _ => return false,
        }
        node = parent;
    }
    false
}

pub(super) fn is_awaited<'a>(nodes: &Nodes<'a>, mut node: Node<'a>) -> bool {
    for _ in 0..LINKS {
        let Some(parent) = nodes.parent(node) else {
            break;
        };
        match parent.kind() {
            "await_expression" => return true,
            "parenthesized_expression" | "non_null_expression" => node = parent,
            _ => break,
        }
    }
    false
}

pub(super) struct Words<'a> {
    /// The words with no layout and no comment.
    pub text: String,
    /// The names that are read.
    pub names: Vec<Node<'a>>,
    /// Whether something here is computed: a call, a function or a wait.
    pub is_computed: bool,
}

/// `left` is the count of nodes that the file may still cost. `None`: it is used up.
pub(super) fn words<'a>(source: &str, node: Node<'a>, left: &Cell<usize>) -> Option<Words<'a>> {
    let mut found: Vec<&str> = Vec::new();
    let mut names = Vec::new();
    let mut is_computed = false;
    let mut waiting = vec![node];
    while let Some(node) = waiting.pop() {
        left.set(left.get().checked_sub(1)?);
        match node.kind() {
            "comment" => continue,
            "identifier" | "shorthand_property_identifier" => names.push(node),
            "call_expression"
            | "new_expression"
            | "arrow_function"
            | "function_expression"
            | "await_expression" => is_computed = true,
            _ => {}
        }
        if node.child_count() == 0 {
            let word = text(source, node);
            // A long word costs more to copy.
            left.set(left.get().checked_sub(word.len() / 64)?);
            if matches!(word, ")" | "]" | "}") && found.last() == Some(&",") {
                found.pop();
            }
            if word != ";" {
                found.push(word);
            }
            continue;
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        waiting.extend(children.into_iter().rev());
    }
    Some(Words {
        text: found.join("\u{1}"),
        names,
        is_computed,
    })
}
