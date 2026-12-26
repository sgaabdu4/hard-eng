//! What a screen shows while it waits: the view of each loading branch, read from the syntax tree.

use crate::design_parts::{self as parts, line, nodes, unwrapped};
use crate::ui_places::{Beyond, body_of, is_name};
use crate::work::CheckError;
use fancy_regex::Regex;
use std::collections::BTreeSet;
use std::sync::OnceLock;
use tree_sitter::{Node, Tree};

/// How many parts deep a loading view is followed.
const DEPTH: u8 = 2;
/// A flag that holds while data loads. The first group is the `!` before it.
const FLAG: &str = r"(?x)
    (?<![\w$.]) (!\s*)? (?:[\w$]+\??\.)* (?!has[A-Z]) [\w$]* (?:[Ll]oading|[Pp]ending)\b
    (?! \s*\( | \s*[!=]==?\s*(?:null|undefined)\b | \??\.(?!value\b) )";
const LOADING_STATE: &str = r#"(?:(!)=|==)=?\s*["']loading["']"#;
const PENDING_STATE: &str =
    r#"(?:[Ss]tatus|[Ss]tate|[Vv]iew|[Ss]tep|[Pp]hase)\s*(?:(!)=|==)=?\s*["']pending["']"#;
const NO_DATA: &str = r"^\s*(?:![\w$?.]+|[\w$?.]+\s*[!=]==?\s*(?:null|undefined))\s*$";
const LOADING_TEXT: &str = r"^\s*Loading\b|\b[Ll]oading(?:\.\.\.|…|&hellip;)\s*$";
const HIDDEN: &str = r"^(?:throw\b|(?:aria-[\w-]+|ariaLabel|semanticsLabel|semanticLabel)\s*[=:]|(?:console|logger)\.\w+\()";
/// The view that Next.js shows while a page loads.
const ROUTE: &str = r"(?:^|/)app/(?!(?:.*/)?src/)(?:.*/)?loading\.(?:tsx|jsx|js)$";
const BUSY: [&str; 4] = ["spin", "progress", "loader", "loading"];
const FRAME: [&str; 3] = ["header", "nav", "h1"];

fn compiled(slot: &'static OnceLock<Option<Regex>>, pattern: &str) -> Option<&'static Regex> {
    slot.get_or_init(|| Regex::new(pattern).ok()).as_ref()
}

macro_rules! holds {
    ($pattern:expr, $text:expr) => {{
        static SLOT: OnceLock<Option<Regex>> = OnceLock::new();
        compiled(&SLOT, $pattern).is_some_and(|known| known.is_match($text).unwrap_or(false))
    }};
}

/// Whether a file can hold a loading branch at all.
pub(crate) fn can_wait(path: &str, text: &str) -> bool {
    let words = ["oading", "ending", "Suspense"];
    parts::ending(path) != "ts"
        && parts::script(path).is_some()
        && (words.iter().any(|word| text.contains(word)) || holds!(ROUTE, path))
}

/// The lines of the loading findings: those of the rule that have another cause than a branch, and
/// each branch whose view draws no skeleton or hides the frame of the page.
pub(crate) fn lines(
    beyond: &Beyond,
    path: &str,
    text: &str,
    of_rule: BTreeSet<u32>,
) -> Result<BTreeSet<u32>, CheckError> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let Some(tree) = tree_of(text).filter(|_| !stem.to_ascii_lowercase().ends_with("button"))
    else {
        return Ok(of_rule);
    };
    let file = File { beyond, text };
    let all = nodes(tree.root_node());
    let is_branch = |node: &&Node<'_>| {
        matches!(node.kind(), "if_statement" | "ternary_expression")
            || operator(**node) == "&&"
            || fallback(text, **node).is_some()
    };
    let of_branches: BTreeSet<u32> = all.iter().filter(is_branch).map(|it| line(*it)).collect();
    let agreed = beyond.agreed()?;
    let is_agreed = |view: &str| {
        let mut words = view.split('<').skip(1);
        words.any(|rest| agreed.contains(rest.split(|c| !is_name(c)).next().unwrap_or_default()))
    };
    let (others, free) = other_causes(text, &all, agreed);
    let mut lines: BTreeSet<u32> = of_rule
        .into_iter()
        .filter(|at| others.contains(at) || !(of_branches.contains(at) || free.contains(at)))
        .collect();
    for node in &all {
        let at = line(*node);
        if !lines.contains(&at)
            && let Some(branch) = branch(text, *node)
            && !is_agreed(branch.view)
            && (branch.hides_frame || !file.draws_shapes(branch.view, DEPTH)?)
        {
            lines.insert(at);
        }
    }
    if holds!(ROUTE, path)
        && let Some(whole) = all.iter().find(|node| {
            node.kind() == "export_statement"
                && parts::text(text, **node).starts_with("export default")
        })
        && let Some(view) = text.get(whole.start_byte()..)
        && !file.draws_shapes(view, DEPTH)?
    {
        lines.insert(line(*whole));
    }
    Ok(lines)
}

/// The tree of a script. The grammar stops at a plain `&` in a text of JSX, so each lone one is a
/// `+` here, and every place stays the same.
fn tree_of(text: &str) -> Option<Tree> {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut before = ' ';
    while let Some(c) = chars.next() {
        let is_lone = c == '&' && before != '&' && chars.peek() != Some(&'&');
        plain.push(if is_lone { '+' } else { c });
        before = c;
    }
    parts::parse(&plain, &tree_sitter_typescript::LANGUAGE_TSX.into())
}

struct Branch<'s> {
    view: &'s str,
    hides_frame: bool,
}

/// What is on the screen while the condition of this node holds because data loads.
fn branch<'s>(text: &'s str, node: Node<'_>) -> Option<Branch<'s>> {
    if in_button(text, node) {
        return None;
    }
    let shown = |view: Node<'_>, hides_frame: bool| {
        let view = parts::text(text, view);
        Some(Branch { view, hides_frame })
    };
    if let Some(view) = fallback(text, node) {
        return shown(view, false);
    }
    match node.kind() {
        "ternary_expression" => {
            let condition = node.child_by_field_name("condition")?;
            let first = unwrapped(node.child_by_field_name("consequence")?);
            let second = unwrapped(node.child_by_field_name("alternative")?);
            let is_plain = !nodes(condition)
                .iter()
                .any(|it| matches!(operator(*it), "&&" | "||"));
            let (view, other) = match waits(text, condition)? {
                true if !is_mixed(text, condition) => (first, second),
                false if is_plain => (second, first),
                _ => return None,
            };
            let is_child = is_child(node);
            let is_view = draws(view)
                || (is_nothing(text, view) && (draws(other) || is_child))
                || (is_child && is_text(view) && draws(other));
            let hides = !frame(text, &nodes(other)).is_subset(&frame(text, &nodes(view)));
            (is_view && !swaps_a_button(text, view, other)).then(|| shown(view, hides))?
        }
        "binary_expression" if operator(node) == "&&" => {
            let mut left = node.child_by_field_name("left")?;
            if operator(left) == "&&" {
                left = left.child_by_field_name("right")?;
            }
            let view = unwrapped(node.child_by_field_name("right")?);
            let is_view = draws(view) || (is_text(view) && is_child(node));
            (is_view && is_loading(text, left)).then(|| shown(view, false))?
        }
        "if_statement" => {
            if !is_loading(text, node.child_by_field_name("condition")?) {
                return None;
            }
            let body = node.child_by_field_name("consequence")?;
            let view = unwrapped(returned(body)?);
            let mut block = node.parent()?;
            while matches!(block.kind(), "else_clause" | "if_statement") {
                block = block.parent()?;
            }
            let rest: Vec<Node<'_>> = nodes(block)
                .into_iter()
                .filter(|it| it.start_byte() >= body.end_byte())
                .collect();
            let next: Vec<Node<'_>> = rest
                .iter()
                .filter(|it| it.kind() == "return_statement")
                .filter_map(|it| it.named_child(0).map(unwrapped))
                .collect();
            let is_view =
                draws(view) || (is_nothing(text, view) && next.iter().any(|it| draws(*it)));
            let is_swap = next
                .first()
                .is_some_and(|next| swaps_a_button(text, view, *next));
            let hides = !frame(text, &rest).is_subset(&frame(text, &nodes(view)));
            (is_view && !is_swap).then(|| shown(view, hides))?
        }
        _ => None,
    }
}

fn operator<'t>(node: Node<'t>) -> &'t str {
    match node.kind() {
        "binary_expression" => node
            .child_by_field_name("operator")
            .map_or("", |operator| operator.kind()),
        _ => "",
    }
}

/// True for a condition that holds while data loads, false for one that holds when nothing loads.
fn waits(text: &str, node: Node<'_>) -> Option<bool> {
    static SLOTS: [OnceLock<Option<Regex>>; 3] = [const { OnceLock::new() }; 3];
    let node = unwrapped(node);
    if let Some(inner) = node.child_by_field_name("argument")
        && node.kind() == "unary_expression"
        && inner.kind() == "parenthesized_expression"
        && parts::text(text, node).starts_with('!')
    {
        return waits(text, inner).map(|is_waiting| !is_waiting);
    }
    let [flag, loading, pending] = &SLOTS;
    let whole = parts::text(text, node);
    let bare = without_texts(text, node);
    let mut signs = BTreeSet::new();
    for (slot, pattern, text) in [
        (flag, FLAG, bare.as_str()),
        (loading, LOADING_STATE, whole),
        (pending, PENDING_STATE, whole),
    ] {
        let found = compiled(slot, pattern)?.captures_iter(text);
        signs.extend(found.flatten().map(|hit| hit.get(1).is_none()));
    }
    let sign = signs.pop_first()?;
    signs.is_empty().then_some(sign)
}

/// The text of a node with nothing in its strings.
fn without_texts(text: &str, node: Node<'_>) -> String {
    let mut bare = String::new();
    let mut at = node.start_byte();
    for part in nodes(node) {
        if matches!(part.kind(), "string_fragment" | "comment") && part.start_byte() >= at {
            bare.push_str(text.get(at..part.start_byte()).unwrap_or_default());
            at = part.end_byte();
        }
    }
    bare.push_str(text.get(at..node.end_byte()).unwrap_or_default());
    bare
}

/// An `||` with a side that is neither a loading test nor a test for no data.
fn is_mixed(text: &str, condition: Node<'_>) -> bool {
    let either = nodes(condition).into_iter();
    either.filter(|it| operator(*it) == "||").any(|it| {
        ["left", "right"].iter().any(|side| {
            it.child_by_field_name(side)
                .map(unwrapped)
                .is_some_and(|side| {
                    operator(side) != "||"
                        && waits(text, side) != Some(true)
                        && !holds!(NO_DATA, parts::text(text, side))
                })
        })
    })
}

fn is_loading(text: &str, condition: Node<'_>) -> bool {
    waits(text, condition) == Some(true) && !is_mixed(text, condition)
}

/// The value that a body gives back with its first statement.
fn returned<'t>(body: Node<'t>) -> Option<Node<'t>> {
    let mut cursor = body.walk();
    let first = match body.kind() {
        "statement_block" => body
            .named_children(&mut cursor)
            .find(|it| it.kind() != "comment")?,
        _ => body,
    };
    (first.kind() == "return_statement").then(|| first.named_child(0))?
}

/// JSX, or a choice with JSX in one of its arms.
fn draws(node: Node<'_>) -> bool {
    match node.kind() {
        "jsx_element" => node.named_child_count() > 2 || tag_node(node).is_some(),
        "jsx_self_closing_element" => true,
        "ternary_expression" => ["consequence", "alternative"].iter().any(|arm| {
            let arm = node.child_by_field_name(arm).map(unwrapped);
            arm.is_some_and(draws)
        }),
        _ => false,
    }
}

fn is_nothing(text: &str, node: Node<'_>) -> bool {
    matches!(
        parts::text(text, node),
        "null" | "undefined" | "false" | "<></>"
    )
}

fn is_text(node: Node<'_>) -> bool {
    matches!(node.kind(), "string" | "template_string")
}

/// The value stands between two tags, and not in an attribute or a call.
fn is_child(node: Node<'_>) -> bool {
    let mut above = node.parent();
    while let Some(one) = above {
        match one.kind() {
            "parenthesized_expression" | "ternary_expression" => above = one.parent(),
            "jsx_expression" => {
                return one.parent().is_some_and(|it| it.kind() == "jsx_element");
            }
            _ => return false,
        }
    }
    false
}

fn tag_node<'t>(node: Node<'t>) -> Option<Node<'t>> {
    let opening = match node.kind() {
        "jsx_element" => node.child_by_field_name("open_tag")?,
        "jsx_opening_element" | "jsx_self_closing_element" => node,
        _ => return None,
    };
    opening.child_by_field_name("name")
}

fn tag<'s>(text: &'s str, node: Node<'_>) -> Option<&'s str> {
    tag_node(node).map(|name| parts::text(text, name))
}

fn is_button(text: &str, node: Node<'_>) -> bool {
    tag(text, node).is_some_and(|name| name == "button" || name.ends_with("Button"))
}

/// A busy mark in a button is the state of an action, and not of content that loads.
fn in_button(text: &str, node: Node<'_>) -> bool {
    std::iter::successors(node.parent(), Node::parent).any(|above| is_button(text, above))
}

/// A busy mark with no text that takes the place of a button.
fn swaps_a_button(text: &str, view: Node<'_>, other: Node<'_>) -> bool {
    is_button(text, other) && is_busy(parts::text(text, view)) && !has_words(text, &nodes(view))
}

fn is_busy(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    BUSY.iter().any(|word| text.contains(word))
}

fn has_words(text: &str, all: &[Node<'_>]) -> bool {
    all.iter()
        .any(|it| it.kind() == "jsx_text" && !parts::text(text, *it).trim().is_empty())
}

/// The tags of the frame of a page.
fn frame<'s>(text: &'s str, all: &[Node<'_>]) -> BTreeSet<&'s str> {
    all.iter()
        .filter_map(|it| tag(text, *it))
        .filter(|name| FRAME.contains(name))
        .collect()
}

/// The value of `fallback` at the tag of a `Suspense`.
fn fallback<'t>(text: &str, node: Node<'t>) -> Option<Node<'t>> {
    let is_tag = matches!(
        node.kind(),
        "jsx_opening_element" | "jsx_self_closing_element"
    );
    if !is_tag || !matches!(tag(text, node)?, "Suspense" | "React.Suspense") {
        return None;
    }
    let mut cursor = node.walk();
    let named = node.named_children(&mut cursor).find(|it| {
        let name = it.named_child(0).map(|name| parts::text(text, name));
        it.kind() == "jsx_attribute" && name == Some("fallback")
    })?;
    let value = named.named_child(1)?;
    match value.kind() {
        "jsx_expression" => value.named_child(0).map(unwrapped),
        _ => Some(value),
    }
}

/// A text that a list of the file or another part gets. The view that shows it is judged by its own branch.
fn is_handed_on(node: Node<'_>) -> bool {
    let value = node.parent().filter(|it| is_text(*it));
    value
        .and_then(|it| it.parent())
        .is_some_and(|it| matches!(it.kind(), "pair" | "jsx_attribute"))
}

/// The lines with a loading text, or with a skeleton around the frame of the page, and the lines
/// where such a text is no fault.
fn other_causes(
    text: &str,
    all: &[Node<'_>],
    agreed: &BTreeSet<String>,
) -> (BTreeSet<u32>, BTreeSet<u32>) {
    let mut lines = BTreeSet::new();
    let mut free = BTreeSet::new();
    for node in all {
        let is_cause = match node.kind() {
            "string_fragment" | "jsx_text" => {
                let above: Vec<_> = std::iter::successors(node.parent(), Node::parent).collect();
                let is_told = holds!(LOADING_TEXT, parts::text(text, *node))
                    && !above
                        .iter()
                        .any(|above| holds!(HIDDEN, parts::text(text, *above)));
                let is_free = is_handed_on(*node)
                    || above.iter().any(|it| {
                        it.kind() == "jsx_element"
                            && tag(text, *it).is_some_and(|name| agreed.contains(name))
                    });
                if is_told && is_free {
                    free.insert(line(*node));
                }
                is_told && !is_free
            }
            "jsx_element" => {
                let name = tag(text, *node).unwrap_or_default();
                ["Skeleton", "Shimmer"].iter().any(|it| name.contains(it))
                    && !frame(text, &nodes(*node)).is_empty()
            }
            _ => false,
        };
        if is_cause {
            lines.insert(line(*node));
        }
    }
    (lines, free)
}

struct File<'a> {
    beyond: &'a Beyond,
    text: &'a str,
}

impl File<'_> {
    /// Whether a view draws the shapes of the content, itself or in a part that it shows.
    fn draws_shapes(&self, view: &str, depth: u8) -> Result<bool, CheckError> {
        let Some(tree) = tree_of(view) else {
            return Ok(false);
        };
        let all = nodes(tree.root_node());
        let code = code_of(view, tree.root_node());
        let is_plain = !is_busy(&code) && !has_words(view, &all);
        if ["keleton", "himmer"].iter().any(|word| code.contains(word))
            || (is_plain && code.contains("animate-pulse"))
            || (is_plain && holds_only_shapes(view, &all))
        {
            return Ok(true);
        }
        if depth == 0 {
            return Ok(false);
        }
        let names: BTreeSet<&str> = all
            .iter()
            .filter(|it| it.kind() == "identifier")
            .map(|it| parts::text(view, *it))
            .filter(|name| name.starts_with(|c: char| c.is_ascii_uppercase()))
            .filter(|name| {
                name.contains(|c: char| c.is_ascii_lowercase())
                    || body_of(self.text, name).is_some()
            })
            .filter(|name| !matches!(*name, "Suspense" | "React" | "Fragment"))
            .collect();
        for name in names {
            for (text, name) in self.declared(name)? {
                let file = File {
                    beyond: self.beyond,
                    text: &text,
                };
                if let Some(body) = body_of(&text, &name)
                    && file.draws_shapes(body, depth - 1)?
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// The texts that declare a part, each with the name of the part there.
    fn declared(&self, name: &str) -> Result<Vec<(String, String)>, CheckError> {
        if body_of(self.text, name).is_some() {
            return Ok(vec![(self.text.to_owned(), name.to_owned())]);
        }
        let mut names = vec![name.to_owned()];
        let renamed = format!(r"\b([A-Z][\w$]*)\s+as\s+{name}\b");
        let default = format!(r#"\bimport\s+{name}\b[^;'"]*\bfrom\s*["'][^"']*/([\w$]+)["']"#);
        for (at, pattern) in [renamed, default].iter().enumerate() {
            let known = Regex::new(pattern).ok();
            let hit = known.and_then(|it| it.captures(self.text).ok().flatten()?.get(1));
            if let Some(hit) = hit {
                let first = if at == 0 { 0 } else { names.len() };
                names.insert(first, hit.as_str().to_owned());
            }
        }
        for name in names {
            let texts = self.beyond.declaring(&name)?;
            if !texts.is_empty() {
                return Ok(texts.into_iter().map(|it| (it, name.clone())).collect());
            }
        }
        Ok(Vec::new())
    }
}

/// The text without its comments.
fn code_of(text: &str, root: Node<'_>) -> String {
    let mut code = String::new();
    let mut at = 0;
    for note in nodes(root).iter().filter(|it| it.kind() == "comment") {
        code.push_str(text.get(at..note.start_byte()).unwrap_or_default());
        at = note.end_byte();
    }
    code.push_str(text.get(at..).unwrap_or_default());
    code
}

/// Plain tags with a look and with no value between them.
fn holds_only_shapes(text: &str, all: &[Node<'_>]) -> bool {
    let mut tags = all.iter().filter_map(|it| match it.kind() {
        "jsx_opening_element" | "jsx_self_closing_element" => tag(text, *it),
        _ => None,
    });
    let has_look = all.iter().any(|it| {
        let name = it.named_child(0).map_or("", |name| parts::text(text, name));
        it.kind() == "jsx_attribute" && matches!(name, "class" | "className" | "style")
    });
    let is_value = |it: &Node<'_>| {
        it.kind() == "jsx_expression"
            && it
                .parent()
                .is_some_and(|above| above.kind() == "jsx_element")
            && it
                .named_child(0)
                .is_some_and(|value| value.kind() != "comment")
            && !nodes(*it).iter().any(|inner| tag_node(*inner).is_some())
    };
    has_look
        && tags.all(|name| name.starts_with(|c: char| c.is_ascii_lowercase()))
        && !all.iter().any(is_value)
}
