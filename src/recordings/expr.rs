//! The value of one expression, and what a condition on CI gives.

use super::module::{DEPTH, Module};
use super::value::{Field, Js, Map};
use crate::code::children;
use tree_sitter::Node;

impl Module<'_> {
    pub(super) fn value(&self, node: Node<'_>, step: usize) -> Js {
        if step >= DEPTH {
            return self.unread(node);
        }
        let inner = || children(node);
        match node.kind() {
            "string" | "template_string" => {
                if inner()
                    .iter()
                    .any(|it| it.kind() == "template_substitution")
                {
                    return self.unread(node);
                }
                let text = self.of(node);
                let end = text.len().saturating_sub(1);
                Js::Text(text.get(1..end).unwrap_or_default().to_owned())
            }
            "number" => self
                .of(node)
                .parse()
                .map_or_else(|_| self.unread(node), Js::Number),
            "true" | "false" => Js::Flag,
            "regex" => Js::Pattern(self.of(node).to_owned()),
            "null" | "undefined" => Js::Empty,
            "object" => Js::Map(self.object(node, step)),
            "array" => Js::List(
                inner()
                    .into_iter()
                    .flat_map(|item| {
                        let line = self.line(item);
                        if item.kind() != "spread_element" {
                            let value = self.value(item, step + 1);
                            return vec![Field { value, line }];
                        }
                        let spread = children(item).first().map(|it| self.value(*it, step + 1));
                        match spread {
                            Some(Js::List(items)) => items,
                            _ => vec![Field {
                                value: self.unread(item),
                                line,
                            }],
                        }
                    })
                    .collect(),
            ),
            "parenthesized_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
            | "type_assertion" => {
                let child = match node.kind() {
                    "type_assertion" => inner().last().copied(),
                    _ => inner().first().copied(),
                };
                child.map_or_else(|| self.unread(node), |it| self.value(it, step + 1))
            }
            "identifier" => self
                .named(self.of(node), step)
                .unwrap_or_else(|| self.unread(node)),
            "member_expression" => {
                let object = node.child_by_field_name("object");
                let property = node.child_by_field_name("property");
                match (object, property) {
                    (Some(object), Some(property)) if self.of(object) != "process.env" => {
                        let from = self.value(object, step + 1);
                        self.member(from, self.of(property), node)
                    }
                    _ => self.unread(node),
                }
            }
            "subscript_expression" => {
                let object = node.child_by_field_name("object");
                match object.map(|it| self.value(it, step + 1)) {
                    Some(Js::Devices) => Js::Map(Map::default()),
                    _ => self.unread(node),
                }
            }
            "call_expression" => self.call(node, step),
            "ternary_expression" => self.ternary(node, step),
            "binary_expression" => self.binary(node, step),
            _ => self.unread(node),
        }
    }

    pub(super) fn member(&self, from: Js, name: &str, at: Node<'_>) -> Js {
        match from {
            Js::Map(map) => map.get(name).cloned().unwrap_or_else(|| {
                if map.unread.is_empty() {
                    Js::Empty
                } else {
                    self.unread(at)
                }
            }),
            Js::Devices => Js::Map(Map::default()),
            _ => self.unread(at),
        }
    }

    fn object(&self, node: Node<'_>, step: usize) -> Map {
        let mut map = Map::default();
        for part in children(node) {
            let line = self.line(part);
            let (key, value) = match part.kind() {
                "pair" => {
                    let key = part.child_by_field_name("key");
                    let value = part.child_by_field_name("value");
                    let (Some(key), Some(value)) = (key, value) else {
                        continue;
                    };
                    let key = self.of(key).trim_matches(['"', '\'']).to_owned();
                    (key, self.value(value, step + 1))
                }
                "shorthand_property_identifier" => {
                    let name = self.of(part);
                    let value = self.named(name, step);
                    (name.to_owned(), value.unwrap_or_else(|| self.unread(part)))
                }
                "spread_element" => {
                    match children(part).first() {
                        Some(from) => map.spread(self.value(*from, step + 1)),
                        None => map.spread(self.unread(part)),
                    }
                    continue;
                }
                _ => continue,
            };
            map.fields.insert(key, Field { value, line });
        }
        map
    }

    fn call(&self, node: Node<'_>, step: usize) -> Js {
        let name = node.child_by_field_name("function").map(|it| self.of(it));
        let arguments = node.child_by_field_name("arguments").map(children);
        let arguments = arguments.unwrap_or_default();
        match name.map(|name| name.rsplit('.').next().unwrap_or(name)) {
            Some("defineConfig") => {
                let mut map = Map::default();
                for argument in arguments {
                    map.defined(self.value(argument, step + 1));
                }
                Js::Map(map)
            }
            Some("require") => match arguments.first() {
                Some(source) => self.imported(*source, "*", step),
                None => self.unread(node),
            },
            Some("join" | "resolve") if name.is_some_and(|it| it.starts_with("path.")) => {
                let mut path = Vec::new();
                for argument in arguments {
                    match (self.of(argument), self.value(argument, step + 1)) {
                        ("__dirname" | "import.meta.dirname", _) => path.push(".".to_owned()),
                        (_, Js::Text(part)) => path.push(part),
                        _ => return self.unread(node),
                    }
                }
                Js::Text(path.join("/"))
            }
            _ => self.settings_of(node, arguments, step),
        }
    }

    /// A factory of another package: what its arguments state is read, and the rest is not known.
    fn settings_of(&self, call: Node<'_>, arguments: Vec<Node<'_>>, step: usize) -> Js {
        let unread = self.unread(call);
        let mut map = Map::default();
        for argument in arguments {
            if let Js::Map(found) = self.value(argument, step + 1) {
                map.spread(Js::Map(found));
            }
        }
        if map.fields.is_empty() {
            return unread;
        }
        map.spread(unread);
        Js::Map(map)
    }

    /// True when the text is truthy on CI, false when it is falsy there.
    fn on_ci(&self, node: Node<'_>, step: usize) -> Option<bool> {
        if step >= DEPTH {
            return None;
        }
        let first = || children(node).first().copied();
        match node.kind() {
            "member_expression" | "subscript_expression" => {
                let text = self.of(node).replace(['"', '\''], "");
                matches!(text.as_str(), "process.env.CI" | "process.env[CI]").then_some(true)
            }
            "identifier" => {
                let name = self.of(node);
                let statements = children(self.tree.root_node()).into_iter();
                let value = statements
                    .filter_map(|part| match part.kind() {
                        "export_statement" => part.child_by_field_name("declaration"),
                        _ => Some(part),
                    })
                    .flat_map(children)
                    .filter(|it| it.kind() == "variable_declarator")
                    .find(|it| {
                        let target = it.child_by_field_name("name");
                        target.is_some_and(|target| self.of(target) == name)
                    })
                    .and_then(|it| it.child_by_field_name("value"));
                match value {
                    Some(value) => self.on_ci(value, step + 1),
                    None => (name == "isCI").then_some(true),
                }
            }
            "parenthesized_expression" | "as_expression" | "non_null_expression" => {
                self.on_ci(first()?, step + 1)
            }
            "unary_expression" if node.child(0).is_some_and(|sign| sign.kind() == "!") => {
                let argument = node.child_by_field_name("argument")?;
                self.on_ci(argument, step + 1).map(|it| !it)
            }
            "call_expression" => {
                let name = node.child_by_field_name("function")?;
                let argument = children(node.child_by_field_name("arguments")?);
                (self.of(name) == "Boolean").then_some(())?;
                self.on_ci(*argument.first()?, step + 1)
            }
            "binary_expression" => {
                let left = node.child_by_field_name("left")?;
                let right = node.child_by_field_name("right")?;
                let is_set = self.on_ci(left, step + 1)?;
                let sign = self.of(node.child_by_field_name("operator")?);
                let against = self.of(right).trim_matches(['"', '\'']);
                let equal = match against {
                    "true" | "1" => is_set,
                    "undefined" | "null" | "" | "false" | "0" => !is_set,
                    _ => return None,
                };
                match sign {
                    "==" | "===" => Some(equal),
                    "!=" | "!==" => Some(!equal),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn ternary(&self, node: Node<'_>, step: usize) -> Js {
        let child = |name| node.child_by_field_name(name);
        let (Some(condition), Some(yes), Some(no)) = (
            child("condition"),
            child("consequence"),
            child("alternative"),
        ) else {
            return self.unread(node);
        };
        match self.on_ci(condition, step) {
            Some(true) => self.value(yes, step + 1),
            Some(false) => self.value(no, step + 1),
            None => Js::Either(
                Box::new(self.value(yes, step + 1)),
                Box::new(self.value(no, step + 1)),
            ),
        }
    }

    fn binary(&self, node: Node<'_>, step: usize) -> Js {
        let child = |name| node.child_by_field_name(name);
        let (Some(left), Some(sign), Some(right)) =
            (child("left"), child("operator"), child("right"))
        else {
            return self.unread(node);
        };
        match self.of(sign) {
            "||" | "??" => match self.on_ci(left, step) {
                Some(true) => self.value(left, step + 1),
                Some(false) => self.value(right, step + 1),
                None => {
                    let Js::Unread(text) = self.unread(node) else {
                        return self.unread(node);
                    };
                    Js::Fallback(Box::new(self.value(right, step + 1)), text)
                }
            },
            "&&" => match self.on_ci(left, step) {
                Some(true) => self.value(right, step + 1),
                _ => self.unread(node),
            },
            _ => self.unread(node),
        }
    }
}
