use super::View;
use serde::Deserialize;

type Node<'a> = ast_grep_core::Node<'a, View>;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Condition {
    Below(f64),
    UnlessText { characters: usize, words: usize },
}

enum Literal {
    Number(f64),
    Text(String),
}

impl Condition {
    pub(super) fn accepts(&self, node: &Node) -> bool {
        let value = if node.kind() == "identifier" {
            initializer(node)
                .filter(|v| !v.get_inner_node().asserted())
                .and_then(|v| literal(&v))
        } else {
            fold(node, 0)
        };
        match (self, value) {
            (Self::Below(limit), Some(Literal::Number(n))) => n < *limit,
            (Self::Below(_), _) => false,
            (Self::UnlessText { characters, words }, Some(Literal::Text(s))) => {
                s.chars().count() < *characters || s.split_whitespace().count() < *words
            }
            (Self::UnlessText { .. }, _) => true,
        }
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

fn binds(pattern: &Node, name: &str) -> bool {
    pattern.dfs().any(|n| {
        matches!(
            n.kind().as_ref(),
            "identifier" | "shorthand_property_identifier_pattern"
        ) && n.text() == name
    })
}

fn initializer<'a>(node: &Node<'a>) -> Option<Node<'a>> {
    let name = node.text();
    let mut preceding = None;
    for scope in node.ancestors() {
        match scope.kind().as_ref() {
            "program" | "statement_block" | "for_statement" | "switch_case" | "switch_default" => {}
            "for_in_statement"
            | "catch_clause"
            | "arrow_function"
            | "function_expression"
            | "function_declaration"
            | "method_definition"
            | "generator_function"
            | "generator_function_declaration" => {
                if ["left", "parameter", "parameters", "name"]
                    .iter()
                    .any(|field| scope.field(field).is_some_and(|p| binds(&p, &name)))
                {
                    return None;
                }
                continue;
            }
            _ => continue,
        }
        for statement in scope.children() {
            if statement.range().end <= node.range().start
                && matches!(
                    statement.kind().as_ref(),
                    "try_statement" | "if_statement" | "switch_statement"
                )
                && let Some(binding) = statement.dfs().find(|b| {
                    b.kind() == "variable_declarator"
                        && b.field("name").is_some_and(|id| id.text() == name)
                        && !b
                            .ancestors()
                            .take_while(|p| p.range() != statement.range())
                            .any(|p| {
                                matches!(
                                    p.kind().as_ref(),
                                    "function_declaration"
                                        | "function_expression"
                                        | "arrow_function"
                                        | "method_definition"
                                )
                            })
                })
            {
                preceding = binding.field("value");
            }
            let declaration = statement.field("declaration").unwrap_or(statement);
            if !matches!(
                declaration.kind().as_ref(),
                "lexical_declaration" | "variable_declaration"
            ) {
                if declaration.field("name").is_some_and(|n| n.text() == name) {
                    return None;
                }
                continue;
            }
            for binding in declaration
                .children()
                .filter(|c| c.kind() == "variable_declarator")
            {
                let pattern = binding.field("name")?;
                if binds(&pattern, &name) {
                    let keyword = declaration.child(0)?;
                    let unchanged = keyword.kind() == "const"
                        || (keyword.kind() == "let"
                            && binding.range().end < node.range().start
                            && !scope.dfs().any(|n| {
                                matches!(
                                    n.kind().as_ref(),
                                    "assignment_expression"
                                        | "augmented_assignment_expression"
                                        | "update_expression"
                                ) && n
                                    .field("left")
                                    .or_else(|| n.field("argument"))
                                    .is_some_and(|p| binds(&p, &name))
                            }));
                    if pattern.kind() == "identifier" && unchanged {
                        return binding.field("value");
                    }
                    return None;
                }
            }
        }
    }
    preceding
}
