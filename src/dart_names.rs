//! Whether a Dart name can still mean something else after a rename: the old name that stays somewhere,
//! and a member that a parent outside the project can know by its name.

use crate::dart_added::is_declared;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use tree_sitter::{Node, Parser, Tree};

const OWNERS: [&str; 5] = [
    "class_declaration",
    "mixin_declaration",
    "enum_declaration",
    "extension_declaration",
    "extension_type_declaration",
];
const BODIES: [&str; 3] = ["class_body", "enum_body", "extension_body"];
/// A name below one of these belongs to the function that holds it.
const LOCAL: [&str; 4] = [
    "function_body",
    "function_expression",
    "formal_parameter_list",
    "block",
];

/// The class, or what else has members, that holds a name.
struct Owner {
    range: Range<usize>,
    parents: Vec<String>,
    /// Dart gives it members, or gives its members to a type that has others.
    is_open: bool,
    /// A class can have it beside a parent that holds the same name.
    is_mixin: bool,
}

/// One place where a file holds a name without another thing before it.
struct Place {
    row: usize,
    at: usize,
    is_declared: bool,
    is_local: bool,
    is_static: bool,
    /// The function or the variable at the top of the file or the class that holds the place.
    member: Range<usize>,
    owner: Option<Owner>,
}

fn parsed(text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_dart::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(text, None)?;
    (!tree.root_node().has_error()).then_some(tree)
}

/// Calls `act` for each node, with the nodes around it, the nearest last.
fn each<'tree>(
    node: Node<'tree>,
    above: &mut Vec<Node<'tree>>,
    act: &mut impl FnMut(Node<'tree>, &[Node<'tree>]),
) {
    act(node, above);
    above.push(node);
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        each(child, above, act);
    }
    above.pop();
}

/// `m.State<B>` is `State`.
fn plain_type(node: Node<'_>, text: &str) -> String {
    let whole = text.get(node.byte_range()).unwrap_or_default();
    let name = whole.split('<').next().unwrap_or_default();
    let name = name.rsplit('.').next().unwrap_or_default();
    name.trim().trim_end_matches('?').to_owned()
}

fn parents(node: Node<'_>, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "type" => found.push(plain_type(child, text)),
            "superclass"
            | "mixins"
            | "interfaces"
            | "mixin_application"
            | "mixin_application_class" => found.extend(parents(child, text)),
            _ => {}
        }
    }
    found
}

/// Behind `a.` a name is a member of `a`. Behind `this.` it means the same as alone.
fn is_behind_another(node: Node<'_>, holder: &str) -> bool {
    let Some(before) = node.prev_sibling() else {
        return holder.starts_with("cascade");
    };
    matches!(before.kind(), "." | "?." | ".." | "?..")
        && before.prev_sibling().is_none_or(|one| one.kind() != "this")
}

fn is_mixin(node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|one| one.kind() == "mixin")
}

fn place(node: Node<'_>, above: &[Node<'_>], text: &str) -> Place {
    let holder = above.last().map_or("", |parent| parent.kind());
    let mut found = Place {
        row: node.start_position().row,
        at: node.start_byte(),
        is_declared: is_declared(node, above.last()) || holder == "identifier_list",
        is_local: false,
        is_static: false,
        member: node.byte_range(),
        owner: None,
    };
    for (depth, one) in above.iter().enumerate().rev() {
        if OWNERS.contains(&one.kind()) {
            found.owner = Some(Owner {
                range: one.byte_range(),
                parents: parents(*one, text),
                is_mixin: is_mixin(*one),
                is_open: matches!(one.kind(), "enum_declaration" | "extension_declaration"),
            });
            break;
        }
        if BODIES.contains(&one.kind()) || depth == 0 {
            continue;
        }
        found.is_local |= LOCAL.contains(&one.kind());
        let mut cursor = one.walk();
        found.is_static |= !found.is_local
            && one
                .children(&mut cursor)
                .any(|child| child.kind() == "static");
        found.member = one.byte_range();
    }
    // The name of a class is no member of it.
    if OWNERS.contains(&holder) {
        found.owner = None;
    }
    found
}

/// `None` for a text that the parser cannot read in full.
fn places(text: &str, name: &str) -> Option<Vec<Place>> {
    if !text.contains(name) {
        return Some(Vec::new());
    }
    let tree = parsed(text)?;
    let mut found = Vec::new();
    each(tree.root_node(), &mut Vec::new(), &mut |node, above| {
        let is_name = node.child_count() == 0
            && node.kind().contains("identifier")
            && text.get(node.byte_range()) == Some(name);
        let holder = above.last().map_or("", |one| one.kind());
        if is_name && holder != "label" && !is_behind_another(node, holder) {
            found.push(place(node, above, text));
        }
    });
    Some(found)
}

impl Place {
    fn is_member(&self) -> bool {
        self.owner.is_some() && !self.is_local
    }

    fn shares_names(&self) -> bool {
        self.owner
            .as_ref()
            .is_some_and(|one| one.is_mixin || !one.parents.is_empty())
    }

    fn is_in_owner_of(&self, other: &Self) -> bool {
        let owner = other.owner.as_ref();
        owner.is_some_and(|owner| owner.range.contains(&self.at))
    }

    /// Whether this declaration is the one that `other`, a use in the same file, means.
    fn explains(&self, other: &Self) -> bool {
        self.is_declared
            && if self.is_local {
                self.member == other.member
            } else {
                self.owner.is_none() || other.is_in_owner_of(self)
            }
    }

    /// Whether `other`, in the same file, lies where this declaration counts.
    fn covers(&self, other: &Self) -> bool {
        if self.is_local {
            self.member.contains(&other.at)
        } else {
            self.owner.is_none() || other.is_in_owner_of(self)
        }
    }
}

fn declared_at(text: &str, name: &str, row: usize) -> Option<Vec<Place>> {
    let mut found = places(text, name)?;
    found.retain(|one| one.is_declared && one.row == row);
    (!found.is_empty()).then_some(found)
}

/// The parents of each class of this name.
fn parents_of(texts: &BTreeMap<String, String>, name: &str) -> Option<Vec<String>> {
    let mut found: Option<Vec<String>> = None;
    for text in texts.values() {
        let is_named = ["class ", "mixin ", "enum ", "type "]
            .iter()
            .any(|word| text.contains(&format!("{word}{name}")));
        if !is_named {
            continue;
        }
        let tree = parsed(text)?;
        each(tree.root_node(), &mut Vec::new(), &mut |node, _| {
            let kind = node.kind();
            let mut cursor = node.walk();
            let is_named = node.children(&mut cursor).any(|child| {
                text.get(child.byte_range()) == Some(name) && is_declared(child, Some(&node))
            });
            if is_named && (kind == "mixin_application_class" || OWNERS.contains(&kind)) {
                found.get_or_insert_default().extend(parents(node, text));
            }
        });
    }
    found
}

/// Whether a parent, or a parent of one, is none of the project.
fn has_outside_parent(texts: &BTreeMap<String, String>, first: &[String]) -> bool {
    let mut seen = BTreeSet::from(["Object".to_owned()]);
    let mut open = first.to_vec();
    while let Some(name) = open.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(parents) = parents_of(texts, &name) else {
            return true;
        };
        open.extend(parents);
    }
    false
}

/// Whether code that the project does not hold can reach a member of this place by its name.
fn is_known_outside(texts: &BTreeMap<String, String>, place: &Place, name: &str) -> bool {
    let is_free = !place.is_member() || place.is_static || name.starts_with('_');
    let Some(owner) = place.owner.as_ref().filter(|_| !is_free) else {
        return false;
    };
    owner.is_open || has_outside_parent(texts, &owner.parents)
}

/// Whether the old name still stands in `text` where it now means another thing than before.
fn is_left(text: &str, old: &str, new: &Place, is_same_file: bool) -> bool {
    let Some(places) = places(text, old) else {
        return true;
    };
    places.iter().any(|one| {
        if is_same_file && new.covers(one) {
            return true;
        }
        if new.is_local {
            return false;
        }
        if one.is_declared {
            return new.is_member()
                && one.is_member()
                && (new.shares_names() || one.shares_names());
        }
        !places.iter().any(|other| other.explains(one))
    })
}

/// One declaration of `new` in the file `path`, which was `old` before.
pub(crate) struct Declared<'a> {
    pub(crate) path: &'a str,
    pub(crate) row: usize,
    pub(crate) old: &'a str,
    pub(crate) new: &'a str,
}

/// Whether nothing but the name changed for each piece of code that knew it. `texts` are all Dart files.
pub(crate) fn is_whole(texts: &BTreeMap<String, String>, declared: &Declared<'_>) -> bool {
    let &Declared {
        path,
        row,
        old,
        new,
    } = declared;
    let Some(text) = texts.get(path) else {
        return false;
    };
    let Some(places) = declared_at(text, new, row) else {
        return false;
    };
    let is_private = old.starts_with('_') && !text.contains("part ");
    places.iter().all(|place| {
        !is_known_outside(texts, place, old)
            && !is_known_outside(texts, place, new)
            && !texts.iter().any(|(file, text)| {
                let is_same_file = file == path;
                let is_apart = place.is_local || is_private && !text.contains("part of ");
                (is_same_file || !is_apart)
                    && text.contains(old)
                    && is_left(text, old, place, is_same_file)
            })
    })
}
