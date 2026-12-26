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

/// The parts around children that put nothing on the page. The empty name is `<>`.
const PUT_NOTHING: [&str; 7] = [
    "",
    "Fragment",
    "Suspense",
    "StrictMode",
    "Provider",
    "Boundary",
    "Context",
];

fn ends(name: &str, end: &str) -> bool {
    if end.is_empty() {
        name.is_empty()
    } else {
        name.ends_with(end)
    }
}

/// The name of an element, or an empty text for `<>`.
fn tag(source: &str, element: Node<'_>) -> String {
    let open = element.child_by_field_name("open_tag").unwrap_or(element);
    let name = open.child_by_field_name("name");
    name.map_or_else(String::new, |name| text(source, name).to_owned())
}

/// Whether something stands here, such as `<Header />`, `{header}` or `{isOpen && <Header />}`.
fn stands(source: &str, node: Node<'_>) -> bool {
    match node.kind() {
        "jsx_element" | "jsx_self_closing_element" => true,
        "jsx_expression" => node.named_child(0).is_some_and(|inner| {
            inner.kind() != "comment"
                && !(inner.kind() == "string" && text(source, inner).len() < 4)
        }),
        _ => false,
    }
}

/// Elements of a layout that are no part of a frame, by the end of their name.
const NO_FRAME: [&str; 14] = [
    "html",
    "body",
    "head",
    "script",
    "Script",
    "style",
    "link",
    "meta",
    "Toaster",
    "Analytics",
    "Insights",
    "Devtools",
    "Loader",
    "Metrics",
];

/// Whether a layout of Next puts something of its own around or beside its page: a header, a footer or a box.
pub(crate) fn draws_a_frame(file: &str, source: &str) -> bool {
    let tree = script(file).and_then(|grammar| parse(source, &grammar));
    let Some(tree) = tree else {
        return false;
    };
    let is_frame = |element: Node<'_>| {
        let name = tag(source, element);
        !PUT_NOTHING
            .iter()
            .chain(&NO_FRAME)
            .any(|end| ends(&name, end))
    };
    let places = nodes(tree.root_node()).into_iter().filter(|node| {
        node.kind() == "jsx_expression"
            && node
                .named_child(0)
                .is_some_and(|inner| text(source, inner).ends_with("children"))
    });
    places.into_iter().any(|place| {
        let mut inner = place;
        while let Some(at) = inner.parent() {
            if at.kind() == "jsx_element" {
                let beside = |one: Node<'_>| {
                    one != inner
                        && stands(source, one)
                        && (one.kind() == "jsx_expression" || is_frame(one))
                };
                if is_frame(at) || at.named_children(&mut at.walk()).any(beside) {
                    return true;
                }
            }
            inner = at;
        }
        false
    })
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
            // Under another name it can stand anywhere.
            "variable_declarator" if at != part => return Some(false),
            "jsx_element" => {
                let is_drawn = |one: Node<'_>| one != inner && stands(source, one);
                if !PUT_NOTHING.iter().any(|end| ends(&tag(source, at), end))
                    || at.named_children(&mut at.walk()).any(is_drawn)
                {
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
    use super::{carriers, draws_a_frame};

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
                "export const Page = ({ children, bare }: Props) => <>{!bare && <Header />}{children}</>;",
                vec![],
            ),
            (
                "export function Page({ children }: Props) { const header = <Header />; return <>{header}{children}</>; }",
                vec![],
            ),
            (
                "export function Page({ children }: Props) { const kids = children; return <main>{kids}</main>; }",
                vec![],
            ),
            (
                "export const Data = ({ children }: Props) => <>{/* all */}{children}{\" \"}</>;",
                vec!["Data"],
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

    #[test]
    fn a_layout_with_a_header_or_a_box_draws_a_frame() {
        for (inside, wanted) in [
            ("{children}", false),
            (
                "<Providers.Provider>{children}</Providers.Provider><Toaster />",
                false,
            ),
            ("<Script src=\"/a.js\" />{children}", false),
            ("<header>Shop</header>{children}", true),
            (
                "<ThemeProvider><SiteHeader />{children}</ThemeProvider>",
                true,
            ),
            ("<main>{props.children}</main>", true),
            ("{nav}{children}", true),
        ] {
            let source = format!(
                "export default function Root({{ children }}) {{ return <html lang=\"en\"><head /><body>{inside}</body></html>; }}"
            );
            assert_eq!(draws_a_frame("layout.tsx", &source), wanted, "{inside}");
        }
    }
}
