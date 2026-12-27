//! Rule `unknown-style-name`: a style sheet names a property or a unit that no browser knows, so its line does nothing.

use crate::code::{ancestors, below, children};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use tree_sitter::Node;

const UNKNOWN: &str = "unknown-style-name";
/// The properties that Chrome 153 takes, and the names of other browsers and of blocks such as `@font-face`.
static PROPERTIES: LazyLock<BTreeSet<&str>> =
    LazyLock::new(|| include_str!("css_properties.txt").lines().collect());
const UNITS: [&str; 60] = [
    "%", "cap", "ch", "cm", "cqb", "cqh", "cqi", "cqmax", "cqmin", "cqw", "db", "deg", "dpcm",
    "dpi", "dppx", "dvb", "dvh", "dvi", "dvmax", "dvmin", "dvw", "em", "ex", "fr", "grad", "hz",
    "ic", "in", "khz", "lh", "lvb", "lvh", "lvi", "lvmax", "lvmin", "lvw", "mm", "ms", "pc", "pt",
    "px", "q", "rad", "rcap", "rch", "rem", "rex", "ric", "rlh", "s", "st", "svb", "svh", "svi",
    "svmax", "svmin", "svw", "turn", "vb", "x",
];
const VIEW_UNITS: [&str; 5] = ["vh", "vi", "vmax", "vmin", "vw"];

/// Each unknown name of a sheet, with the words to say.
pub(super) fn unknown<'t>(
    root: Node<'t>,
    of: &dyn Fn(Node<'t>) -> &'t str,
) -> Vec<(u32, &'static str, String)> {
    let mut found = Vec::new();
    for node in below(root) {
        // The grammar stumbles over some lines that browsers know, and what it read there says nothing.
        if node.has_error() && node.kind() == "declaration"
            || ancestors(node).any(|above| above.is_error())
        {
            continue;
        }
        let words = match node.kind() {
            "declaration" => {
                // The names that a sheet gives to code are its own.
                let gives = |above: Node<'t>| {
                    [":export", ":import", "@font-feature-values"]
                        .iter()
                        .any(|word| of(above).starts_with(word))
                };
                if ancestors(node).any(gives) {
                    continue;
                }
                let name = children(node)
                    .into_iter()
                    .find(|one| one.kind() == "property_name");
                name.and_then(|name| misspelt(of(name)))
            }
            "unit" => {
                let unit = of(node).to_ascii_lowercase();
                let is_known = UNITS.contains(&&*unit) || VIEW_UNITS.contains(&&*unit);
                // A custom property can hold any text, and `2n` counts elements.
                let own = ancestors(node).find(|above| above.kind() == "declaration");
                let is_judged =
                    own.is_some_and(|own| !own.has_error() && !of(own).starts_with("--"));
                (is_judged && !is_known).then(|| {
                    format!(
                        "no browser knows the unit `{unit}`, so it leaves this line out. Write a unit such as `px` or `rem`"
                    )
                })
            }
            _ => None,
        };
        found.extend(words.map(|words| (super::line(node), UNKNOWN, words)));
    }
    found
}

/// A new property can be real, so a name is only wrong when one slip makes it from a known one.
fn misspelt(name: &str) -> Option<String> {
    let name = name.trim().to_ascii_lowercase();
    if name.len() < 4 || name.starts_with('-') || PROPERTIES.contains(&*name) {
        return None;
    }
    let meant = PROPERTIES.iter().find(|known| is_one_slip(&name, known))?;
    Some(format!(
        "no browser knows the property `{name}`, so it leaves this line out. Write `{meant}`"
    ))
}

/// One letter too many, one missing, another one, or two that changed places.
fn is_one_slip(wrong: &str, right: &str) -> bool {
    let (wrong, right) = (wrong.as_bytes(), right.as_bytes());
    let same = wrong.iter().zip(right).take_while(|(a, b)| a == b).count();
    let rest = |text: &[u8], from: usize| text.get(from..).unwrap_or_default().to_vec();
    let (left, wanted) = (rest(wrong, same), rest(right, same));
    match wrong.len().abs_diff(right.len()) {
        0 => {
            let is_turned = left.len() > 1
                && left.first() == wanted.get(1)
                && left.get(1) == wanted.first()
                && rest(&left, 2) == rest(&wanted, 2);
            is_turned || rest(&left, 1) == rest(&wanted, 1)
        }
        1 if wrong.len() > right.len() => rest(&left, 1) == wanted,
        1 => left == rest(&wanted, 1),
        _ => false,
    }
}
