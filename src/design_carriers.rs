//! The parts that only carry what stands in them, such as an error boundary or a provider. They put nothing around a page, so they are no template.

use crate::design_parts::{nodes, parse, script, text};
use std::collections::BTreeSet;
use tree_sitter::Node;

/// The names of the parts of one file that give their children on with no element around them. The default export is `default` too.
pub(crate) fn carriers(file: &str, source: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let tree = script(file)
        .filter(|_| source.contains("children"))
        .and_then(|grammar| parse(source, &grammar));
    let Some(tree) = tree else {
        return found;
    };
    let mut defaults = Vec::new();
    let mut cursor = tree.root_node().walk();
    for statement in tree.root_node().named_children(&mut cursor) {
        let is_default = statement.kind() == "export_statement"
            && statement
                .children(&mut statement.walk())
                .any(|child| child.kind() == "default");
        let own = match statement.kind() {
            "export_statement" => statement
                .child_by_field_name("declaration")
                .or_else(|| statement.child_by_field_name("value")),
            _ => Some(statement),
        };
        let Some(own) = own else { continue };
        let parts: Vec<Node<'_>> = match own.kind() {
            "lexical_declaration" | "variable_declaration" => {
                own.named_children(&mut own.walk()).collect()
            }
            _ => vec![own],
        };
        for part in parts {
            let name = part.child_by_field_name("name");
            let name = name.map(|name| text(source, name).to_owned());
            if part.kind() == "identifier" {
                defaults.push(text(source, part).to_owned());
            } else if only_carries(source, part) {
                found.extend(name);
                if is_default {
                    found.insert("default".to_owned());
                }
            }
        }
    }
    if defaults.iter().any(|name| found.contains(name)) {
        found.insert("default".to_owned());
    }
    found
}

fn only_carries(source: &str, part: Node<'_>) -> bool {
    let places: Vec<bool> = nodes(part)
        .into_iter()
        .filter(|node| {
            matches!(node.kind(), "identifier" | "property_identifier")
                && text(source, *node) == "children"
        })
        .filter_map(|node| is_bare(source, node, part))
        .collect();
    !places.is_empty() && places.iter().all(|is_bare| *is_bare)
}

/// Whether the children stand here with no element around them. Nothing for a place that only names them, such as a type.
fn is_bare(source: &str, node: Node<'_>, part: Node<'_>) -> Option<bool> {
    let mut at = node;
    while at != part {
        let inner = at;
        at = at.parent()?;
        match at.kind() {
            "formal_parameters" | "object_pattern" | "type_annotation" | "interface_body"
            | "object_type" | "type_parameters" => return None,
            "call_expression" | "jsx_self_closing_element" | "pair" => return Some(false),
            "jsx_element" => {
                let name = at.child_by_field_name("open_tag");
                let name = name.and_then(|tag| tag.child_by_field_name("name"));
                let name = name.map_or("", |name| text(source, name));
                let puts_nothing = ["", "Fragment", "Suspense", "StrictMode"]
                    .iter()
                    .any(|own| name.rsplit('.').next() == Some(own))
                    || ["Provider", "Boundary", "Context"]
                        .iter()
                        .any(|end| name.ends_with(end));
                // A header that stands beside the children makes a frame.
                let is_drawn = |one: &Node<'_>| {
                    *one != inner
                        && matches!(one.kind(), "jsx_element" | "jsx_self_closing_element")
                };
                if !puts_nothing || at.named_children(&mut at.walk()).any(|one| is_drawn(&one)) {
                    return Some(false);
                }
            }
            _ => {}
        }
    }
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::carriers;

    #[test]
    fn a_boundary_and_a_provider_only_carry_and_a_frame_does_not() {
        for (source, wanted) in [
            (
                "export class Guard extends Component<{ children: ReactNode }> { render() { return this.state.bad ? <ErrorStep /> : this.props.children; } }",
                vec!["Guard"],
            ),
            (
                "export default function Data({ children }: Props) { return <Store.Provider value={1}><>{children}</></Store.Provider>; }",
                vec!["Data", "default"],
            ),
            (
                "const Data = ({ children }: Props) => children;\nexport default Data;",
                vec!["Data", "default"],
            ),
            (
                "export const Page = ({ children }: Props) => <main>{children}</main>;",
                vec![],
            ),
            (
                "export const Page = ({ children }: Props) => <Guard><PageMain>{children}</PageMain></Guard>;",
                vec![],
            ),
            (
                "export const Page = ({ children }: Props) => <><Header />{children}</>;",
                vec![],
            ),
            (
                "export const Page = ({ children }: Props) => <PageMain body={children} />;",
                vec![],
            ),
            (
                "export const Page = ({ children }: Props) => createElement(\"main\", null, children);",
                vec![],
            ),
            (
                "export const Page = ({ head }: Props) => <main>{head}</main>;",
                vec![],
            ),
        ] {
            let found: Vec<String> = carriers("a.tsx", source).into_iter().collect();
            assert_eq!(found, wanted, "{source}");
        }
    }
}
