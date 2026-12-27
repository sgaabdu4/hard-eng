//! Rule `design-colour-differs`: the style gives a colour another value than DESIGN.md gives to the same name, so the next reader builds with the old one.

use crate::code::{ancestors, below, children};
use crate::style::Design;
use tree_sitter::Node;

const RULE: &str = "design-colour-differs";

/// A sheet for a dark page or for paper holds other values on purpose.
pub(super) fn is_of_another_theme(path: &str) -> bool {
    let mut words = path.split(|sign: char| !sign.is_alphanumeric());
    words.any(|word| {
        ["contrast", "dark", "light", "night", "print", "themes"].contains(&&*word.to_lowercase())
    })
}

/// Each colour of the first theme of the sheet that DESIGN.md names with another value.
pub(super) fn found<'t>(
    root: Node<'t>,
    of: &dyn Fn(Node<'t>) -> &'t str,
    design: &Design,
) -> Vec<(u32, &'static str, String)> {
    let nodes = below(root).into_iter();
    let colours: Vec<(Node<'t>, &str, &str)> = nodes
        .filter(|node| {
            node.kind() == "declaration" && !node.has_error() && is_of_the_theme(*node, of)
        })
        .filter_map(|node| {
            let name = children(node)
                .into_iter()
                .find(|one| one.kind() == "property_name")?;
            let own = of(name).strip_prefix("--")?;
            let value = of(node).split_once(':')?.1.trim().trim_end_matches(';');
            Some((
                node,
                own.strip_prefix("color-").unwrap_or(own),
                value.trim(),
            ))
        })
        .collect();
    let wrong = colours.iter().filter(|(_, name, value)| {
        let is_one = |other: &&(Node<'_>, &str, &str)| other.1 == *name;
        // Two values of one name are two themes, and DESIGN.md can speak of either.
        colours.iter().filter(is_one).count() == 1 && design.differs(name, value)
    });
    wrong
        .map(|(node, name, value)| (super::line(*node), RULE, format!("DESIGN.md gives `{name}` another colour than `{value}`. Write the colour that is meant in both places")))
        .collect()
}

/// A block for a dark page or for one part holds other values on purpose.
fn is_of_the_theme<'t>(node: Node<'t>, of: &dyn Fn(Node<'t>) -> &'t str) -> bool {
    if ancestors(node).any(|above| above.is_error()) {
        return false;
    }
    let is_block = |above: &Node<'t>| {
        above.kind().ends_with("rule")
            || above.kind() == "rule_set"
            || above.kind().ends_with("_statement")
    };
    ancestors(node).filter(is_block).all(|above| {
        let start = of(above).split('{').next().unwrap_or_default().trim();
        start == ":root" || start.starts_with("@theme") || start.starts_with("@layer")
    })
}
