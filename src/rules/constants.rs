use super::{
    View,
    flow::{Bindings, Paths},
};
use serde::Deserialize;

type Node<'a> = ast_grep_core::Node<'a, View>;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Condition {
    DartPattern,
    PythonPattern,
    MoveEvent,
    LoopIndependent,
    Below(f64),
    UnlessText { characters: usize, words: usize },
}

enum Literal {
    Number(f64),
    Text(String),
}

impl Condition {
    pub(super) fn accepts<'a>(
        &self,
        node: &Node<'a>,
        names: &std::cell::LazyCell<Bindings<'a>, impl FnOnce() -> Bindings<'a>>,
    ) -> bool {
        if matches!(self, Self::LoopIndependent) {
            return super::flow::independent(node);
        }
        self.check(node, names, 0)
    }

    fn check<'a>(&self, node: &Node<'a>, names: &Bindings<'a>, depth: usize) -> bool {
        if depth > 64 {
            return false;
        }
        if matches!(self, Self::DartPattern) {
            return dart_pattern(node, names, depth);
        }
        if matches!(self, Self::PythonPattern) {
            return python_pattern(node, names, depth, false);
        }
        if node.kind() == "identifier" {
            let paths = if matches!(self, Self::MoveEvent) {
                Paths::Any
            } else {
                Paths::Every
            };
            return names
                .literal(node, paths, |v| self.check(v, names, depth + 1))
                .is_some();
        }
        let value = if depth == 0 {
            fold(node, 0)
        } else if !matches!(self, Self::MoveEvent) && node.get_inner_node().asserted() {
            None
        } else {
            literal(node)
        };
        match (self, value) {
            (Self::MoveEvent, Some(Literal::Text(name))) => matches!(
                name.to_ascii_lowercase().as_str(),
                "mousemove" | "pointermove" | "touchmove"
            ),
            (Self::Below(limit), Some(Literal::Number(n))) => n < *limit,
            (
                Self::Below(_)
                | Self::MoveEvent
                | Self::DartPattern
                | Self::PythonPattern
                | Self::LoopIndependent,
                _,
            ) => false,
            (Self::UnlessText { characters, words }, Some(Literal::Text(s))) => {
                s.chars().count() < *characters || s.split_whitespace().count() < *words
            }
            (Self::UnlessText { .. }, _) => true,
        }
    }
}

fn python_pattern<'a>(
    node: &Node<'a>,
    names: &Bindings<'a>,
    depth: usize,
    interpolated: bool,
) -> bool {
    if depth > 12 {
        return false;
    }
    let known = |n: Node<'a>| python_pattern(&n, names, depth + 1, interpolated);
    let mut parts = node.children().filter(|n| n.is_named() && !n.is_extra());
    match node.kind().as_ref() {
        "integer" => interpolated,
        "string" => parts.filter(|n| n.kind() == "interpolation").all(|n| {
            n.field("expression")
                .is_some_and(|part| python_pattern(&part, names, depth + 1, true))
        }),
        "concatenated_string" => parts.all(known),
        "binary_operator" => {
            node.field("operator").is_some_and(|n| n.text() == "+") && parts.all(known)
        }
        "conditional_expression" => {
            parts.next().is_some_and(known) && parts.nth(1).is_some_and(known)
        }
        "identifier" => names
            .literal(node, Paths::Every, |n| known(n.clone()))
            .is_some(),
        _ => false,
    }
}

fn dart_pattern<'a>(node: &Node<'a>, names: &Bindings<'a>, depth: usize) -> bool {
    if depth > 8 {
        return false;
    }
    let known = |v: Node<'a>| dart_pattern(&v, names, depth + 1);
    match node.kind().as_ref() {
        "string_literal" => node
            .dfs()
            .filter(|c| c.kind() == "template_substitution")
            .all(|s| s.children().find(|c| c.is_named()).is_some_and(known)),
        "conditional_expression" => ["consequence", "alternative"]
            .iter()
            .all(|k| node.field(k).is_some_and(known)),
        "identifier" | "identifier_dollar_escaped" => names
            .literal(node, Paths::Every, |n| known(n.clone()))
            .is_some(),
        _ => false,
    }
}

fn literal(n: &Node) -> Option<Literal> {
    let raw = n.text();
    match n.kind().as_ref() {
        "number" => {
            let s = raw.replace('_', "");
            let number = match s.get(..2) {
                Some("0x" | "0X") => u64::from_str_radix(s.get(2..)?, 16).ok()? as f64,
                Some("0b" | "0B") => u64::from_str_radix(s.get(2..)?, 2).ok()? as f64,
                Some("0o" | "0O") => u64::from_str_radix(s.get(2..)?, 8).ok()? as f64,
                _ => s.parse().ok()?,
            };
            Some(Literal::Number(number))
        }
        "string" | "template_string"
            if !n.children().any(|c| c.kind() == "template_substitution") =>
        {
            let value = raw.get(1..raw.len().checked_sub(1)?)?;
            let text = if value.contains('\\') {
                serde_json::from_str(&format!("\"{}\"", value.replace("\\'", "'"))).ok()?
            } else {
                value.to_owned()
            };
            Some(Literal::Text(text))
        }
        _ => None,
    }
}

fn fold(n: &Node, depth: usize) -> Option<Literal> {
    if depth > 64 || (depth > 0 && n.get_inner_node().asserted()) {
        return None;
    }
    let eval = |child: Node| fold(&child, depth + 1);
    match n.kind().as_ref() {
        "parenthesized_expression" | "as_expression" => eval(
            n.children()
                .find(|c| c.is_named() && c.kind() != "comment")?,
        ),
        "unary_expression" => {
            let Literal::Number(value) = eval(n.field("argument")?)? else {
                return None;
            };
            Some(Literal::Number(
                match n.field("operator")?.text().as_ref() {
                    "-" => -value,
                    "+" => value,
                    _ => return None,
                },
            ))
        }
        "binary_expression" => {
            let left = eval(n.field("left")?)?;
            let right = eval(n.field("right")?)?;
            let op = n.field("operator")?;
            match (left, right, op.text().as_ref()) {
                (Literal::Text(mut a), Literal::Text(b), "+") => {
                    a.push_str(&b);
                    Some(Literal::Text(a))
                }
                (Literal::Number(a), Literal::Number(b), op) => {
                    let value = match op {
                        "+" => a + b,
                        "-" => a - b,
                        "*" => a * b,
                        "/" => a / b,
                        "%" => a % b,
                        "**" => a.powf(b),
                        _ => return None,
                    };
                    value.is_finite().then_some(Literal::Number(value))
                }
                _ => None,
            }
        }
        _ => literal(n),
    }
}
