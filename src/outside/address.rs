//! Where the address of a call leads, as far as the text of its file shows it.

use super::scope::Scopes;
use super::text::{Seg, Text, classify, decoded, join};
use super::tree::text;
use crate::graph::literal;
use std::cell::Cell;
use tree_sitter::Node;

const DEPTH: usize = 6;
/// Names that are given each other can be followed in more ways than a check can try.
const STEPS: usize = 2000;
/// What the reading of all addresses of one file may cost: a step, a key or some bytes of text each.
const WORK: usize = 2_000_000;
/// A longer text, or a template with more parts, is not read.
const LONG: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Address {
    /// What an outside host or a setting is called.
    Outside(String),
    /// This machine.
    Own,
    /// A path with no host, which goes to the base address of its client, else to the app itself.
    Path,
    Unread,
}

impl Address {
    /// The one of two possible addresses that says more. One that cannot be read can be outside.
    fn or(self, other: Address) -> Address {
        let rank = |one: &Address| match one {
            Address::Outside(name) if name.starts_with("setting ") => 0,
            Address::Outside(_) => 1,
            Address::Unread => 2,
            Address::Own => 3,
            Address::Path => 4,
        };
        if rank(&other) < rank(&self) {
            other
        } else {
            self
        }
    }
}

/// The address of the page that runs the code, which is the app itself.
fn is_own_page(text: &str) -> bool {
    let text = text.strip_prefix("window.").unwrap_or(text);
    let text = text.strip_prefix("self.").unwrap_or(text);
    matches!(text, "location.origin" | "location.href" | "location.host")
}

fn is_nothing(node: Node<'_>) -> bool {
    matches!(node.kind(), "null" | "undefined")
}

/// The texts that a value can be.
type Texts = Vec<Text>;

fn unknown() -> Texts {
    vec![vec![Seg::Unknown]]
}

fn one(seg: Seg) -> Texts {
    vec![vec![seg]]
}

/// One piece of a template or of a `+` chain.
enum Part<'a> {
    Text(&'a str),
    Value(Node<'a>),
}

pub(super) struct Values<'a> {
    pub source: &'a str,
    pub names: Scopes<'a>,
    steps: Cell<usize>,
    work: Cell<usize>,
}

impl<'a> Values<'a> {
    pub fn new(source: &'a str, names: Scopes<'a>) -> Self {
        Self {
            source,
            names,
            steps: Cell::new(STEPS),
            work: Cell::new(WORK),
        }
    }

    fn text(&self, node: Node<'_>) -> &'a str {
        text(self.source, node)
    }

    /// Whether the budget of the file is used up, so that no further address is read.
    pub fn is_spent(&self) -> bool {
        self.work.get() == 0
    }

    pub fn spend(&self, cost: usize) {
        self.work.set(self.work.get().saturating_sub(cost));
    }

    pub fn read(&self, node: Node<'a>) -> Address {
        self.steps.set(STEPS);
        let found = self
            .at(node, 0)
            .iter()
            .map(|text| classify(text))
            .reduce(Address::or)
            .unwrap_or(Address::Unread);
        match found {
            _ if self.is_spent() => Address::Unread,
            // What was not read in time can be outside.
            Address::Own | Address::Path if self.steps.get() == 0 => Address::Unread,
            found => found,
        }
    }

    /// The value of a key of an object.
    pub fn key(&self, object: Node<'a>, name: &str) -> Option<Node<'a>> {
        let mut cursor = object.walk();
        object
            .named_children(&mut cursor)
            .find_map(|child| match child.kind() {
                "pair" => {
                    let key = self.text(child.child_by_field_name("key")?);
                    self.spend(1 + key.len() / 64);
                    let key = literal(key).unwrap_or(key);
                    (key == name).then(|| child.child_by_field_name("value"))?
                }
                "shorthand_property_identifier" => {
                    self.spend(1);
                    (self.text(child) == name).then_some(child)
                }
                _ => None,
            })
    }

    fn step(&self) -> bool {
        let left = self.steps.get().checked_sub(1);
        self.steps.set(left.unwrap_or_default());
        self.spend(1);
        left.is_some() && !self.is_spent()
    }

    fn either(&self, values: impl Iterator<Item = Option<Node<'a>>>, depth: usize) -> Texts {
        let mut found = Texts::new();
        // Each value costs a step, also one that is nothing or too deep to follow.
        for value in values.take_while(|_| self.step()) {
            if !value.is_some_and(is_nothing) {
                found.extend(value.map_or_else(unknown, |value| self.at(value, depth + 1)));
            }
        }
        if found.is_empty() { unknown() } else { found }
    }

    fn named(&self, node: Node<'a>, depth: usize) -> Texts {
        let word = self.text(node);
        if self.names.is_overwritten(word, node) {
            return unknown();
        }
        let given = self.names.given(word, node);
        self.either(given.into_iter().flatten().copied(), depth)
    }

    /// The name of the setting that a member or a call reads.
    fn setting(&self, node: Node<'a>) -> Option<&'a str> {
        let is_store = |object: Node<'_>| {
            matches!(
                self.text(object),
                "process.env" | "import.meta.env" | "Bun.env" | "env"
            )
        };
        let short = |node: Node<'_>| (node.byte_range().len() <= LONG).then(|| self.text(node));
        match node.kind() {
            "member_expression" => {
                let object = node.child_by_field_name("object")?;
                let name = short(node.child_by_field_name("property")?)?;
                (is_store(object) && !matches!(name, "toString" | "href")).then_some(name)
            }
            "subscript_expression" => {
                let object = node.child_by_field_name("object")?;
                let index = literal(short(node.child_by_field_name("index")?)?)?;
                is_store(object).then_some(index)
            }
            "call_expression" => {
                let called = self.text(node.child_by_field_name("function")?);
                let first = node.child_by_field_name("arguments")?.named_child(0)?;
                matches!(called, "Deno.env.get" | "Netlify.env.get")
                    .then(|| literal(short(first)?))?
            }
            _ => None,
        }
    }

    /// The pieces of a template or a `+` chain, from left to right. `None`: too many.
    fn parts(&self, node: Node<'a>) -> Option<Vec<Part<'a>>> {
        let mut found = Vec::new();
        let mut waiting = vec![Part::Value(node)];
        while let Some(part) = waiting.pop() {
            if !self.step() {
                return None;
            }
            let Part::Value(node) = part else {
                found.push(part);
                continue;
            };
            let is_sum = node
                .child_by_field_name("operator")
                .is_some_and(|one| self.text(one) == "+");
            match node.kind() {
                "binary_expression" if is_sum => {
                    for side in ["right", "left"] {
                        waiting.extend(node.child_by_field_name(side).map(Part::Value));
                    }
                }
                "template_string" if node.named_child_count() > STEPS => return None,
                "template_string" => waiting.extend(self.pieces(node).into_iter().rev()),
                "parenthesized_expression" => {
                    waiting.extend(node.named_child(0).map(Part::Value));
                }
                _ => found.push(part),
            }
        }
        Some(found)
    }

    /// The raw texts and the values of a template.
    fn pieces(&self, node: Node<'a>) -> Vec<Part<'a>> {
        let mut found = Vec::new();
        let mut from = node.start_byte() + 1;
        let raw = |from, to| Part::Text(self.source.get(from..to).unwrap_or_default());
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "template_substitution" {
                found.push(raw(from, child.start_byte()));
                found.extend(child.named_child(0).map(Part::Value));
                from = child.end_byte();
            }
        }
        found.push(raw(from, node.end_byte().saturating_sub(1)));
        found
    }

    /// The text of a raw piece, with its escapes read.
    fn written(&self, raw: &str) -> Option<String> {
        if raw.len() > LONG {
            return None;
        }
        self.spend(raw.len() / 16);
        decoded(raw)
    }

    fn joined(&self, node: Node<'a>, depth: usize) -> Texts {
        let Some(parts) = self.parts(node) else {
            return unknown();
        };
        let mut found: Texts = vec![Text::new()];
        for part in parts {
            let next = match part {
                Part::Text(raw) => match self.written(raw) {
                    Some(text) => one(Seg::Text(text)),
                    // A text that cannot be decoded can hold anything, also before this place.
                    None => return unknown(),
                },
                Part::Value(value) => self.at(value, depth + 1),
            };
            let (joined, cost) = join(found, &next, LONG);
            self.spend(cost);
            found = joined;
        }
        found
    }

    /// The base stands for each address that is only a path.
    fn based(&self, found: Texts, base: Node<'a>, depth: usize) -> Texts {
        let (paths, mut other): (Texts, Texts) = found
            .into_iter()
            .partition(|text| classify(text) == Address::Path);
        if !paths.is_empty() {
            other.extend(self.at(base, depth + 1));
        }
        other
    }

    fn at(&self, node: Node<'a>, depth: usize) -> Texts {
        let is_long =
            node.byte_range().len() > LONG && matches!(node.kind(), "string" | "template_string");
        if !self.step() || depth > DEPTH || is_long {
            return unknown();
        }
        if is_own_page(self.text(node)) {
            return one(Seg::Page);
        }
        if let Some(name) = self.setting(node) {
            return one(Seg::Setting(name.to_owned()));
        }
        let field = |name: &str| node.child_by_field_name(name);
        let inner =
            |inner: Option<Node<'a>>| inner.map_or_else(unknown, |one| self.at(one, depth + 1));
        let sides = |first: &str, second: &str| {
            let sides = [field(first), field(second)];
            self.either(sides.into_iter().flatten().map(Some), depth)
        };
        match node.kind() {
            "string" => {
                let text = self.text(node);
                let raw = text.get(1..text.len().saturating_sub(1));
                raw.and_then(|raw| self.written(raw))
                    .map_or_else(unknown, |text| one(Seg::Text(text)))
            }
            "number" => one(Seg::Text(self.text(node).to_owned())),
            "template_string" => self.joined(node, depth),
            "identifier" | "shorthand_property_identifier" => self.named(node, depth),
            "parenthesized_expression"
            | "non_null_expression"
            | "as_expression"
            | "satisfies_expression"
            | "await_expression" => inner(node.named_child(0)),
            "binary_expression" => match field("operator").map(|one| self.text(one)) {
                Some("+") => self.joined(node, depth),
                Some("||" | "??") => sides("left", "right"),
                _ => unknown(),
            },
            "ternary_expression" => sides("consequence", "alternative"),
            "member_expression" => match field("property").map(|one| self.text(one)) {
                Some("href" | "origin") => inner(field("object")),
                _ => unknown(),
            },
            "call_expression" | "new_expression" => {
                let called = field("function").or_else(|| field("constructor"));
                let arguments = field("arguments");
                let argument = |at| arguments.and_then(|list| list.named_child(at));
                match called.map(|one| self.text(one)).unwrap_or_default() {
                    "URL" => match argument(1) {
                        Some(base) => self.based(inner(argument(0)), base, depth),
                        None => inner(argument(0)),
                    },
                    "Request" | "String" | "encodeURI" => inner(argument(0)),
                    text if text.ends_with(".toString") => {
                        inner(called.and_then(|one| one.child_by_field_name("object")))
                    }
                    _ => unknown(),
                }
            }
            "object" => {
                let base = self
                    .key(node, "baseURL")
                    .or_else(|| self.key(node, "prefixUrl"));
                match (self.key(node, "url"), base) {
                    (Some(url), Some(base)) => self.based(self.at(url, depth + 1), base, depth),
                    (Some(one), None) | (None, Some(one)) => self.at(one, depth + 1),
                    (None, None) => unknown(),
                }
            }
            _ => unknown(),
        }
    }
}
