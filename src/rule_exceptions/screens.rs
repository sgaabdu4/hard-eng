//! The forms of the screen rules that are correct code. Each one is taken out of the text, and the
//! engine reads the file again: a finding that is gone then came from such a form alone.

use super::holds;
use crate::code::{below, children, field};
use crate::project::Screens;
use crate::report::Location;
use crate::rules::{Context, Engine};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser, Tree};

const STYLING: &str = "ui-screen-styling";
const ELEMENTS: &str = "ui-base-elements-in-library";
const TYPED: [&str; 2] = ["ui-typed-values", "ui-colour-literal"];

/// The class names that only place things, written whole.
const PLACES: [&str; 29] = [
    "block",
    "container",
    "sr-only",
    "not-sr-only",
    "inline-block",
    "inline",
    "flex",
    "inline-flex",
    "grid",
    "inline-grid",
    "contents",
    "hidden",
    "flow-root",
    "table",
    "inline-table",
    "table-row",
    "table-cell",
    "list-item",
    "static",
    "relative",
    "absolute",
    "fixed",
    "sticky",
    "grow",
    "shrink",
    "content-center",
    "content-start",
    "content-end",
    "content-between",
];
/// The starts of the class names that only place things. `content-` also writes text, so its
/// forms that align are listed whole.
const PLACE_STARTS: [&str; 42] = [
    "space-x-",
    "space-y-",
    "flex-",
    "grow-",
    "shrink-",
    "basis-",
    "grid-",
    "col-",
    "row-",
    "auto-cols-",
    "auto-rows-",
    "gap-",
    "m-",
    "mx-",
    "my-",
    "mt-",
    "mr-",
    "mb-",
    "ml-",
    "ms-",
    "me-",
    "w-",
    "h-",
    "min-w-",
    "min-h-",
    "max-w-",
    "max-h-",
    "size-",
    "inset-",
    "top-",
    "right-",
    "bottom-",
    "left-",
    "start-",
    "end-",
    "order-",
    "self-",
    "items-",
    "justify-",
    "place-",
    "overflow-",
    "z-",
];
const CONTENT: [&str; 4] = [
    "content-around",
    "content-evenly",
    "content-baseline",
    "content-stretch",
];

/// Next draws these files to an image, so they hold no screen.
fn is_drawn(path: &str) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let Some((stem, end)) = name.rsplit_once('.') else {
        return false;
    };
    let stem = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    let folders: Vec<&str> = folders.split('/').collect();
    ["tsx", "jsx", "js", "ts"].contains(&end)
        && ["opengraph-image", "twitter-image", "icon", "apple-icon"].contains(&stem)
        && folders
            .iter()
            .position(|part| *part == "app")
            .is_some_and(|at| !folders.iter().skip(at).any(|part| part.starts_with('_')))
}

/// The root layout or an entry of an app, where the global style sheet belongs.
fn is_root(path: &str, screens: &Screens) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let Some((stem, end)) = name.rsplit_once('.') else {
        return false;
    };
    if !["tsx", "jsx", "js", "ts"].contains(&end) {
        return false;
    }
    let last = folders.rsplit('/').next().unwrap_or_default();
    let is_top = last == "src"
        || screens
            .pages
            .iter()
            .any(|one| one.trim_end_matches('/') == folders);
    match stem {
        // Only groups and parameters may stand between `app` and the root layout.
        "layout" => {
            folders
                .rsplit('/')
                .find(|part| !part.starts_with(['(', '[']))
                == Some("app")
        }
        "_app" => last == "pages",
        // The one root of React Router and Remix, and of TanStack Router.
        "root" => last == "app",
        "__root" => last == "routes",
        "main" | "App" => is_top && last != "pages",
        // Under `app` and `pages` a file with this name is a screen.
        "index" => is_top && last != "pages" && last != "app",
        _ => false,
    }
}

/// `true` when the class only places things, whatever variants stand before it.
fn places(class: &str) -> bool {
    let mut depth = 0_usize;
    let mut start = 0;
    for (at, mark) in class.char_indices() {
        match mark {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => start = at + 1,
            _ => {}
        }
    }
    let name = class.get(start..).unwrap_or_default();
    let name = name.trim_matches('!').trim_start_matches('-');
    PLACES.contains(&name)
        || CONTENT.contains(&name)
        || PLACE_STARTS
            .iter()
            .any(|one| name.strip_prefix(one).is_some_and(|rest| !rest.is_empty()))
}

/// A value that the code works out, so it cannot stand in a style sheet.
fn is_computed(node: Node<'_>) -> bool {
    let of = |name: &str| field(node, name).is_some_and(|child| is_computed(child));
    match node.kind() {
        "identifier" | "member_expression" | "subscript_expression" | "undefined" | "null" => true,
        "template_string" => children(node)
            .into_iter()
            .filter(|child| child.kind() == "template_substitution")
            .any(|child| children(child).into_iter().any(|it| is_computed(it))),
        "ternary_expression" => of("consequence") && of("alternative"),
        "binary_expression" => {
            let operator = field(node, "operator").map(|it| it.kind());
            if matches!(operator, Some("??" | "||")) {
                of("left") && of("right")
            } else if operator == Some("&&") {
                of("right")
            } else {
                of("left") || of("right")
            }
        }
        "call_expression" => field(node, "arguments").is_some_and(|list| {
            let list = children(list);
            list.is_empty() || list.into_iter().any(|one| is_computed(one))
        }),
        "parenthesized_expression"
        | "as_expression"
        | "satisfies_expression"
        | "non_null_expression"
        | "unary_expression" => children(node)
            .first()
            .is_some_and(|child| is_computed(*child)),
        _ => false,
    }
}

/// An object with at least one member whose every value is computed.
fn is_computed_object(node: Node<'_>) -> bool {
    let mut node = node;
    while matches!(
        node.kind(),
        "parenthesized_expression" | "as_expression" | "satisfies_expression"
    ) {
        let Some(inner) = children(node).first().copied() else {
            return false;
        };
        node = inner;
    }
    let members = children(node);
    node.kind() == "object"
        && !members.is_empty()
        && members.into_iter().all(|member| match member.kind() {
            "shorthand_property_identifier" => true,
            "pair" => field(member, "value").is_some_and(|value| is_computed(value)),
            "spread_element" => children(member)
                .first()
                .is_some_and(|value| is_computed(*value)),
            _ => false,
        })
}

struct Source<'t> {
    text: &'t str,
    cuts: Vec<(usize, usize, &'static str)>,
}

impl Source<'_> {
    fn said(&self, node: Node<'_>) -> &str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    fn cut(&mut self, node: Node<'_>, instead: &'static str) {
        self.cuts
            .push((node.start_byte(), node.end_byte(), instead));
    }

    /// The text without the cuts, with every line at its old number.
    fn without(mut self) -> Option<String> {
        if self.cuts.is_empty() {
            return None;
        }
        self.cuts.sort_unstable();
        let mut left = String::with_capacity(self.text.len());
        let mut from = 0;
        for (start, end, instead) in self.cuts {
            if start < from {
                continue;
            }
            left.push_str(self.text.get(from..start)?);
            left.push_str(instead);
            let taken = self.text.get(start..end)?;
            left.extend(taken.chars().filter(|c| *c == '\n'));
            from = end;
        }
        left.push_str(self.text.get(from..)?);
        Some(left)
    }

    /// Form 1, 5 and 6: a global style sheet, a computed style and classes that only place.
    fn styling(&mut self, node: Node<'_>, is_root: bool) {
        match node.kind() {
            "import_statement" if is_root => {
                let is_bare = !children(node).iter().any(|it| it.kind() == "import_clause");
                let is_global = field(node, "source").is_some_and(|source| {
                    let file = self.said(source).trim_matches(['"', '\'']);
                    file.ends_with(".css") && !file.ends_with(".module.css")
                });
                if is_bare && is_global {
                    self.cut(node, "");
                }
            }
            "jsx_attribute" => {
                let parts = children(node);
                let is_style = parts
                    .first()
                    .is_some_and(|name| self.said(*name) == "style");
                let value = parts
                    .get(1)
                    .and_then(|value| children(*value).first().copied());
                if is_style && value.is_some_and(|value| is_computed_object(value)) {
                    self.cut(node, "");
                }
            }
            "variable_declarator" => {
                let is_style = field(node, "name").is_some_and(|name| self.said(name) == "style");
                if let Some(value) = field(node, "value")
                    && is_style
                    && is_computed_object(value)
                {
                    self.cut(value, "{}");
                }
            }
            "string" | "template_string" => {
                let said = self.said(node);
                let inner = said
                    .get(1..said.len().saturating_sub(1))
                    .unwrap_or_default();
                let mut classes = inner.split_whitespace().peekable();
                if !inner.contains("${") && classes.peek().is_some() && classes.all(places) {
                    self.cut(node, "\"\"");
                }
            }
            _ => {}
        }
    }

    /// Form 2: an input that the person never sees.
    fn elements(&mut self, node: Node<'_>) {
        if !matches!(
            node.kind(),
            "jsx_opening_element" | "jsx_self_closing_element"
        ) {
            return;
        }
        let Some(name) = field(node, "name").filter(|name| self.said(*name) == "input") else {
            return;
        };
        // A spread after the type can give the input another one.
        let mut is_hidden = false;
        for part in children(node) {
            match part.kind() {
                "jsx_expression" => is_hidden = false,
                "jsx_attribute" => {
                    let parts = children(part);
                    if parts.first().is_some_and(|key| self.said(*key) == "type") {
                        is_hidden = parts.get(1).is_some_and(|value| {
                            self.said(*value).trim_matches(['{', '}', '"', '\'']) == "hidden"
                        });
                    }
                }
                _ => {}
            }
        }
        if is_hidden {
            self.cut(name, "Input");
        }
    }

    /// Form 3: the colours that Next puts into the head of the page.
    fn typed(&mut self, node: Node<'_>) {
        let is_exported = node
            .parent()
            .and_then(|list| list.parent())
            .is_some_and(|it| it.kind() == "export_statement" && holds(it, node));
        let is_head = field(node, "name")
            .is_some_and(|name| matches!(self.said(name), "metadata" | "viewport"));
        let is_viewport =
            field(node, "name").is_some_and(|name| self.said(name) == "generateViewport");
        if node.kind() == "function_declaration"
            && is_viewport
            && node
                .parent()
                .is_some_and(|it| it.kind() == "export_statement")
            && let Some(body) = field(node, "body")
        {
            self.cut(body, "{}");
        }
        if node.kind() == "variable_declarator"
            && is_exported
            && is_head
            && let Some(value) = field(node, "value")
        {
            self.cut(value, "{}");
        }
    }
}

fn tree(file: &str, text: &str) -> Option<Tree> {
    let grammar = if file.ends_with(".ts") {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    } else {
        tree_sitter_typescript::LANGUAGE_TSX
    };
    let mut parser = Parser::new();
    parser.set_language(&grammar.into()).ok()?;
    parser.parse(text, None)
}

/// The findings of a file and the lines that the engine cannot read.
fn read(engine: &Engine, file: (&str, &str, Context)) -> Option<(Vec<Location>, BTreeSet<usize>)> {
    let (found, partial) = engine.scan_with_context([file]).ok()?.into_parts();
    let unread = partial
        .iter()
        .flat_map(|part| &part.ranges)
        .flat_map(|range| range.lines.clone())
        .collect();
    Some((found, unread))
}

/// The text of the file without the forms that are no fault for this rule, when it has one.
fn without(file: &str, text: &str, rule: &str, screens: &Screens) -> Option<String> {
    let is_typed = TYPED.contains(&rule);
    if !crate::tsc::is_source(file) || !(is_typed || rule == STYLING || rule == ELEMENTS) {
        return None;
    }
    // A part that the grammar cannot read is left as it is, so one such part hides no other form.
    let tree = tree(file, text)?;
    let is_root = is_root(file, screens);
    let mut source = Source {
        text,
        cuts: Vec::new(),
    };
    for node in below(tree.root_node()) {
        if node.has_error() {
            continue;
        }
        match rule {
            STYLING => source.styling(node, is_root),
            ELEMENTS => source.elements(node),
            _ => source.typed(node),
        }
    }
    source.without()
}

/// The findings of the screen rules that come from correct forms alone.
pub(crate) struct LeftOut<'a> {
    pub(crate) engine: &'a Engine,
    pub(crate) screens: &'a Screens,
    pub(crate) contexts: &'a BTreeMap<String, Context>,
    /// For a file and a rule, the lines that stay. `None` when the file has no such form.
    stays: BTreeMap<(String, String), Option<BTreeSet<u32>>>,
}

impl<'a> LeftOut<'a> {
    pub(crate) fn new(
        engine: &'a Engine,
        screens: &'a Screens,
        contexts: &'a BTreeMap<String, Context>,
    ) -> LeftOut<'a> {
        LeftOut {
            engine,
            screens,
            contexts,
            stays: BTreeMap::new(),
        }
    }

    pub(crate) fn holds(&mut self, file: &str, text: &str, rule: &str, line: u32) -> bool {
        // The rules of `DESIGN.md` read a drawn image like any file.
        let is_screen_rule = !matches!(rule, "ui-faint-text" | "ui-font-family");
        if is_screen_rule && rule.starts_with("ui-") && is_drawn(file) {
            return true;
        }
        let context = self.contexts.get(file).copied().unwrap_or_default();
        let (engine, screens) = (self.engine, self.screens);
        let stays = self
            .stays
            .entry((file.to_owned(), rule.to_owned()))
            .or_insert_with(|| {
                let left = without(file, text, rule, screens)?;
                let (found, unread) = read(engine, (file, left.as_str(), context))?;
                // A cut that makes more of the file unreadable would hide findings.
                let (_, before) = read(engine, (file, text, context))?;
                if !unread.is_subset(&before) {
                    return None;
                }
                Some(
                    found
                        .into_iter()
                        .filter(|place| place.rule.as_deref() == Some(rule))
                        .filter_map(|place| place.line)
                        .collect(),
                )
            });
        stays.as_ref().is_some_and(|lines| !lines.contains(&line))
    }
}
