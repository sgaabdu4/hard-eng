//! What the code of a Dart test uses: each name with what is given to it, and where a variable comes from.

use crate::code::{self, field};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

/// `Card.wide(order).size` has the name `Card`, the members `wide` and `size`, and `order` is given to it.
#[derive(Debug, Default)]
pub(crate) struct Use {
    /// Empty for a value with no name, as in `5.cents`.
    pub(crate) name: String,
    pub(crate) members: Vec<String>,
    pub(crate) is_called: bool,
    pub(crate) given: Vec<Self>,
}

impl Use {
    /// `find.byType(Card)` only names the type.
    pub(crate) fn is_named_only(&self) -> bool {
        let is_type = self
            .name
            .starts_with(|sign: char| sign.is_ascii_uppercase());
        is_type && !self.is_called && self.members.is_empty()
    }
}

/// Each variable and local function with what it is made of.
pub(crate) type Made = BTreeMap<String, Vec<Use>>;

/// The code of a test and of what stands around it.
#[derive(Debug, Default)]
pub(crate) struct Uses {
    pub(crate) body: Vec<Use>,
    pub(crate) made: Made,
}

impl Uses {
    /// `is_out`: a part of the code that is not read.
    pub(crate) fn of(node: Node<'_>, text: &str, is_out: &dyn Fn(Node<'_>) -> bool) -> Self {
        let mut reader = Reader {
            text,
            is_out,
            made: Made::new(),
        };
        let body = reader.read(node);
        Self {
            body,
            made: reader.made,
        }
    }

    /// The names that the code reaches, and each member, as `.cents`. What the code makes itself stands for what it is made of.
    pub(crate) fn names(&self, around: &Made) -> BTreeSet<String> {
        self.named(self.body.iter().collect(), around)
    }

    /// The same, with what nothing in this code uses, as in a file of helpers.
    pub(crate) fn all_names(&self) -> BTreeSet<String> {
        let all = self.body.iter().chain(self.made.values().flatten());
        self.named(all.collect(), &Made::new())
    }

    fn named<'a>(&'a self, mut open: Vec<&'a Use>, around: &'a Made) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut seen = BTreeSet::new();
        while let Some(one) = open.pop() {
            open.extend(&one.given);
            found.extend(one.members.iter().map(|member| format!(".{member}")));
            if let Some(made) = self.made_of(&one.name, around) {
                if seen.insert(one.name.clone()) {
                    open.extend(made);
                }
            } else if !one.name.is_empty() && !one.is_named_only() {
                found.insert(one.name.clone());
            }
        }
        found
    }

    pub(crate) fn made_of<'a>(&'a self, name: &str, around: &'a Made) -> Option<&'a Vec<Use>> {
        self.made.get(name).or_else(|| around.get(name))
    }
}

struct Reader<'a> {
    text: &'a str,
    is_out: &'a dyn Fn(Node<'_>) -> bool,
    made: Made,
}

impl Reader<'_> {
    fn said(&self, node: Node<'_>) -> String {
        self.text
            .get(node.byte_range())
            .unwrap_or_default()
            .to_owned()
    }

    fn read(&mut self, node: Node<'_>) -> Vec<Use> {
        if (self.is_out)(node) {
            return Vec::new();
        }
        let text = self.text;
        let said = |one: Node<'_>| text.get(one.byte_range()).unwrap_or_default().to_owned();
        match node.kind() {
            "type"
            | "type_identifier"
            | "type_arguments"
            | "formal_parameter_list"
            | "label"
            | "annotation"
            | "function_signature"
            | "getter_signature"
            | "setter_signature"
            | "constructor_signature"
            | "constant_constructor_signature" => Vec::new(),
            "identifier" => vec![Use {
                name: said(node),
                ..Use::default()
            }],
            "call_expression" | "member_expression" | "null_aware_member_expression" => {
                vec![self.chain(node)]
            }
            "assignable_expression" => {
                let mut parts = named(node).into_iter();
                let mut given = self.each(parts.by_ref().take(1).collect());
                let members = parts.map(|one| self.said(one));
                if let Some(first) = given.first_mut() {
                    first.members.extend(members);
                }
                given
            }
            "const_object_expression"
            | "new_expression"
            | "constructor_invocation"
            | "constructor_tearoff" => {
                let all = code::below(node).into_iter();
                let name = all.filter(|one| one.kind() == "type_identifier");
                vec![Use {
                    name: name
                        .min_by_key(Node::start_byte)
                        .map(said)
                        .unwrap_or_default(),
                    is_called: true,
                    given: self.each(field(node, "arguments").into_iter().collect()),
                    ..Use::default()
                }]
            }
            "cascade_call_expression" | "cascade_selector" => {
                let mut parts = named(node);
                parts.retain(|one| one.kind() != "identifier");
                self.each(parts)
            }
            "assignment_expression" => {
                let parts = named(node);
                let target = parts.first().filter(|one| {
                    let all = code::below(**one).into_iter();
                    all.filter(|one| one.is_named()).count() <= 2
                        && matches!(one.kind(), "identifier" | "assignable_expression")
                });
                let Some(target) = target.copied() else {
                    return self.each(parts);
                };
                let value = self.each(parts.into_iter().skip(1).collect());
                self.made.entry(said(target)).or_default().extend(value);
                Vec::new()
            }
            "function_declaration" | "local_function_declaration" | "class_declaration" => {
                let is_signature = |one: &Node<'_>| one.kind() == "function_signature";
                let mut parts = named(node);
                let signature = parts.iter().copied().find(is_signature);
                let name = field(signature.unwrap_or(node), "name").map(said);
                parts.retain(|one| !is_signature(one) && one.kind() != "identifier");
                let made = self.each(parts);
                match name {
                    Some(name) if name != "main" => {
                        self.made.entry(name).or_default().extend(made);
                        Vec::new()
                    }
                    _ => made,
                }
            }
            "initialized_variable_declaration"
            | "initialized_variable_definition"
            | "initialized_identifier"
            | "static_final_declaration" => {
                let mut parts = named(node);
                parts.retain(|one| one.kind() != "type");
                let is_more = |one: &Node<'_>| one.kind() == "initialized_identifier";
                let (more, own): (Vec<_>, Vec<_>) = parts.into_iter().partition(is_more);
                if let Some((name, value)) = own.split_first() {
                    let made = self.each(value.to_vec());
                    self.made.entry(said(*name)).or_default().extend(made);
                }
                self.each(more)
            }
            "for_statement" | "for_element"
                if named(node)
                    .first()
                    .is_some_and(|one| one.kind() == "identifier") =>
            {
                let parts = named(node);
                let name = parts.first().map(|one| self.said(*one));
                let made = self.each(parts.iter().skip(1).take(1).copied().collect());
                self.made
                    .entry(name.unwrap_or_default())
                    .or_default()
                    .extend(made);
                self.each(parts.into_iter().skip(2).collect())
            }
            "pattern_variable_declaration" => {
                let parts = named(node);
                let names: Vec<String> = parts.first().map_or_else(Vec::new, |first| {
                    let all = code::below(*first).into_iter();
                    all.filter(|one| one.kind() == "identifier")
                        .map(said)
                        .collect()
                });
                for name in names {
                    let value = self.each(parts.iter().skip(1).copied().collect());
                    self.made.entry(name).or_default().extend(value);
                }
                self.each(parts.into_iter().skip(1).collect())
            }
            _ => self.each(named(node)),
        }
    }

    fn each(&mut self, nodes: Vec<Node<'_>>) -> Vec<Use> {
        nodes.into_iter().flat_map(|node| self.read(node)).collect()
    }

    /// From the last member or call of a chain back to its first name.
    fn chain(&mut self, node: Node<'_>) -> Use {
        let mut found = Use::default();
        let mut at = node;
        loop {
            let parts = named(at);
            let Some((first, rest)) = parts.split_first() else {
                break;
            };
            match at.kind() {
                "call_expression" => {
                    found.is_called = true;
                    found.given.extend(self.each(rest.to_vec()));
                }
                "member_expression" | "null_aware_member_expression" => {
                    found.members.extend(rest.last().map(|one| self.said(*one)));
                }
                "identifier" => break,
                "instantiation_expression" => {}
                _ => {
                    found.given.extend(self.read(at));
                    break;
                }
            }
            at = *first;
        }
        if at.kind() == "identifier" {
            found.name = self.said(at);
        }
        found
    }
}

fn named(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

#[cfg(test)]
mod tests {
    use super::{Made, Uses};
    use crate::code;

    #[test]
    fn a_name_stands_for_what_it_is_made_of() {
        let cases = [
            ("f(Card.wide(order).size);", "Card f .size .wide order"),
            ("f(const Card.wide(1), 5.cents);", "Card f .cents"),
            (
                "f(find.byType(Card), <Card>[], (Card a) => 1);",
                "f find .byType",
            ),
            ("f(size: 1, '${price(2)}');", "f price"),
            ("final a = Card(b); f(a.size);", "Card b f .size"),
            ("final a = 1, b = Card(); f(b);", "Card f"),
            ("final (a, b) = pair(); f(b);", "f pair"),
            ("for (final a in [Card()]) { f(a); }", "Card f"),
            ("f([for (final a in b) a]);", "b f"),
            ("f(Card<int>(1), Row<int>.of(2), a?.b);", "Card Row a f .b"),
            ("f(Card.new);", "Card f"),
            ("late Card a; g(() { a = Card(); }); f(a);", "Card f g"),
            ("Card make() => Card(); f(make());", "Card f"),
            ("a.b = Card(); f(1);", "Card a f .b"),
            ("a..b(Card())..c = d;", "Card a d"),
            ("final a = Card(); f(1);", "f"),
            ("final a = a.next; f(a);", "f .next"),
        ];
        for (body, expected) in cases {
            let text = format!("void main() {{ {body} }}\n");
            let tree = code::whole(&text, &tree_sitter_dart::LANGUAGE.into());
            let uses = tree.map(|tree| Uses::of(tree.root_node(), &text, &|_| false));
            let names = uses.unwrap_or_default().names(&Made::new());
            let mut expected: Vec<&str> = expected.split(' ').collect();
            expected.sort_unstable();
            assert_eq!(names.into_iter().collect::<Vec<_>>(), expected, "{body}");
        }
    }

    #[test]
    fn a_class_and_a_helper_of_the_test_file_are_followed() {
        let text = "class Host extends W { build(c) => Card(); }\nfinal b = Row();\nWidget host() => Host();\nvoid main() { f(host()); }\n";
        let tree = code::whole(text, &tree_sitter_dart::LANGUAGE.into());
        let uses = tree.map(|tree| Uses::of(tree.root_node(), text, &|_| false));
        let uses = uses.unwrap_or_default();
        assert!(uses.names(&Made::new()).contains("Card"));
        assert!(!uses.names(&Made::new()).contains("Row"));
        assert!(uses.all_names().contains("Row"));
    }
}
