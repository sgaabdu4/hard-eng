use super::part::{Part, Text};
use super::{Design, FAINT, FONT};
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang as Language;
use std::collections::BTreeSet;
use tree_sitter::Node;

const WIDTHS: [&str; 5] = ["sm", "md", "lg", "xl", "2xl"];
const SMALL: [&str; 3] = ["text-xs", "text-sm", "text-base"];
/// The size of `text-lg`, the first that is not small.
const LARGE: f64 = 18.0;
const WEIGHTS: [&str; 4] = ["bold", "bolder", "lighter", "normal"];
const FAMILY: &str = "font-family";
/// How deep a condition is read for the name of a state.
const CONDITION: usize = 6;
/// The page parser needs a time that grows with the square of the open tags.
const OPEN_TAGS: usize = 512;
/// The most bytes of a page inside a string.
const LONGEST_PAGE: usize = 64 * 1024;
/// Tags that have no end tag.
const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Script(Language),
    Page,
    Sheet,
}

impl Kind {
    pub(super) fn of(path: &str) -> Option<Kind> {
        Some(match path.rsplit_once('.')?.1 {
            "ts" | "mts" | "cts" => Kind::Script(Language::TypeScript),
            "tsx" => Kind::Script(Language::Tsx),
            "js" | "jsx" | "mjs" | "cjs" => Kind::Script(Language::JavaScript),
            "html" => Kind::Page,
            "css" | "scss" | "less" => Kind::Sheet,
            _ => return None,
        })
    }
}

/// Reads code and pages by their syntax trees and style sheets in one pass, and keeps the line and rule of each finding.
pub(super) struct Reader<'a> {
    design: &'a Design,
    pub(super) found: BTreeSet<(u32, &'static str)>,
    /// The line of the first page that is not read.
    pub(super) crowded: Option<u32>,
    /// The values that can hold a typed colour, each with its line, when they are asked for.
    pub(super) values: Option<Vec<(u32, String)>>,
    /// A page gives only its theme colour.
    theme_only: bool,
}

/// One class: its variants with their last colon, and its name.
struct Class<'a> {
    variants: &'a str,
    name: &'a str,
    line: u32,
}

/// How far a `not` reaches in the text behind it: its own brackets, or the variant that `not-` starts.
fn reach(rest: &str) -> usize {
    if !rest.starts_with(['(', '-']) {
        return 0;
    }
    let is_call = rest.starts_with('(');
    let mut depth = 0_usize;
    for (at, sign) in rest.char_indices() {
        match sign {
            '(' | '[' => depth += 1,
            ')' | ']' if depth == 0 => return at,
            ')' | ']' => {
                depth -= 1;
                if depth == 0 && is_call {
                    return at;
                }
            }
            sign if depth == 0 && !(sign.is_alphanumeric() || "-_=".contains(sign)) => return at,
            _ => {}
        }
    }
    rest.len()
}

/// Whether the name of a state is one that is faint on purpose.
fn is_quiet(state: &str) -> bool {
    let state = state.to_lowercase();
    let is_undone = |at: usize, word: &str| {
        let value = state.get(at + word.len()..).unwrap_or_default();
        let is_off = value
            .trim_start_matches(['=', '"', '\'', ' '])
            .starts_with("false");
        is_off
            || state.match_indices("not").any(|(not, sign)| {
                let start = not + sign.len();
                let rest = state.get(start..).unwrap_or_default();
                (start..start + reach(rest)).contains(&at)
            })
    };
    ["disabled", "placeholder"].iter().any(|word| {
        state
            .match_indices(word)
            .any(|(at, word)| !is_undone(at, word))
    })
}

fn may_hold(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    text.contains("text-") || text.contains("font-")
}

fn entity(text: &str) -> Option<String> {
    quick_xml::escape::unescape(text)
        .ok()
        .map(|shown| shown.into_owned())
}

/// The text of an attribute without its character references.
fn attribute(part: Part<'_>) -> Text {
    const LONGEST: usize = 10;
    let mut text = Text::default();
    let mut rest = part;
    while let Some(at) = rest.text.find('&') {
        text.add(rest.get(0..at));
        rest = rest.from(at);
        let end = rest
            .text
            .bytes()
            .take(LONGEST)
            .position(|sign| sign == b';');
        let end = end.map_or(1, |end| end + 1);
        match entity(rest.get(0..end).text) {
            Some(shown) => text.push(&shown, rest.line(0)),
            None => text.add(rest.get(0..end)),
        }
        rest = rest.from(end);
    }
    text.add(rest);
    text
}

/// The value of a string in code. A part that only the run knows becomes `$`.
fn string(part: Part<'_>, node: Node<'_>) -> Text {
    let mut text = Text::default();
    let mut from = node.start_byte() + 1;
    for child in node.children(&mut node.walk()) {
        let raw = part.get(child.byte_range());
        let shown = match child.kind() {
            "template_substitution" => "$".to_owned(),
            "html_character_reference" => entity(raw.text).unwrap_or_default(),
            "escape_sequence" => match raw.text.trim_start_matches('\\') {
                "n" | "r" | "t" => "\n".to_owned(),
                sign if sign.starts_with(['u', 'x']) => "$".to_owned(),
                sign => sign.trim().to_owned(),
            },
            _ => continue,
        };
        text.add(part.get(from..child.start_byte()));
        text.push(&shown, raw.line(0));
        from = child.end_byte();
    }
    text.add(part.get(from..node.end_byte().saturating_sub(1)));
    text
}

/// Whether the text of a true and of a false condition stands in a quiet state.
fn states(part: Part<'_>, node: Node<'_>, depth: usize) -> (bool, bool) {
    let Some(depth) = depth.checked_sub(1) else {
        return (false, false);
    };
    let of = |node: Option<Node<'_>>| node.map_or((false, false), |node| states(part, node, depth));
    let field = |name: &str| node.child_by_field_name(name);
    let named = |node: Option<Node<'_>>| {
        let is_named = node.is_some_and(|node| is_quiet(part.get(node.byte_range()).text));
        (is_named, false)
    };
    match node.kind() {
        "identifier" => named(Some(node)),
        "member_expression" => named(field("property")),
        "parenthesized_expression" => of(node.named_child(0)),
        "unary_expression" if field("operator").is_some_and(|sign| sign.kind() == "!") => {
            let (yes, no) = of(field("argument"));
            (no, yes)
        }
        "binary_expression" if field("operator").is_some_and(|sign| sign.kind() == "&&") => {
            let (left, right) = (of(field("left")), of(field("right")));
            (left.0 || right.0, left.1 && right.1)
        }
        _ => (false, false),
    }
}

/// The parts of a node, each with whether it stands in a quiet state.
fn inner<'t>(part: Part<'_>, node: Node<'t>, is_quiet_here: bool) -> Vec<(Node<'t>, bool)> {
    let field = |name: &str| node.child_by_field_name(name);
    let states = |name: &str| field(name).map_or((false, false), |it| states(part, it, CONDITION));
    let (first, second, third) = match node.kind() {
        "ternary_expression" => {
            let (yes, no) = states("condition");
            let yes = (field("consequence"), is_quiet_here || yes);
            let no = (field("alternative"), is_quiet_here || no);
            ((field("condition"), false), yes, no)
        }
        "binary_expression" if field("operator").is_some_and(|sign| sign.kind() == "&&") => {
            let right = (field("right"), is_quiet_here || states("left").0);
            ((field("left"), is_quiet_here), right, (None, false))
        }
        "pair" => {
            let name = field("key").map_or("", |key| part.get(key.byte_range()).text);
            let is_quiet_value = name != "false" && (is_quiet_here || is_quiet(name));
            let key = (field("key"), is_quiet_here || states("value").0);
            (key, (field("value"), is_quiet_value), (None, false))
        }
        kind => {
            let is_kept = matches!(
                kind,
                "arguments"
                    | "array"
                    | "binary_expression"
                    | "call_expression"
                    | "object"
                    | "parenthesized_expression"
                    | "template_string"
                    | "template_substitution"
            );
            let mut cursor = node.walk();
            return node
                .named_children(&mut cursor)
                .map(|child| (child, is_kept && is_quiet_here))
                .collect();
        }
    };
    [first, second, third]
        .into_iter()
        .filter_map(|(node, is_quiet)| Some((node?, is_quiet)))
        .collect()
}

fn is_one_of(name: &str, list: &[&str]) -> bool {
    list.iter().any(|one| name.eq_ignore_ascii_case(one))
}

/// The open tags that a tag ends, as the parser does.
fn ended_by(name: &str) -> &'static [&'static str] {
    match name.to_ascii_lowercase().as_str() {
        "li" => &["li", "p"],
        "dd" | "dt" => &["dd", "dt", "p"],
        "td" | "th" => &["td", "th", "p"],
        "tr" => &["tr", "td", "th", "p"],
        "p" => &["p"],
        _ => &[],
    }
}

/// Whether more tags of a page are open at one time than the parser reads fast. One pass, which counts a tag that it cannot tell as open.
fn is_crowded(page: &str) -> bool {
    let mut open: Vec<&str> = Vec::new();
    let (mut has_comment_ends, mut has_raw_ends) = (true, true);
    let mut rest = page;
    while let Some(at) = rest.find('<') {
        rest = rest.get(at + 1..).unwrap_or_default();
        // A comment that no mark ends costs the parser as much as an open tag.
        if let Some(comment) = rest.strip_prefix("!--") {
            let end = has_comment_ends.then(|| comment.split_once("-->"));
            match end.flatten() {
                Some((_, after)) => rest = after,
                None => {
                    has_comment_ends = false;
                    open.push("!--");
                    if open.len() > OPEN_TAGS {
                        return true;
                    }
                }
            }
            continue;
        }
        let tag = rest.strip_prefix('/').unwrap_or(rest);
        if !tag.starts_with(|sign: char| sign.is_ascii_alphabetic()) {
            continue;
        }
        let is_name = |sign: char| sign.is_alphanumeric() || matches!(sign, '-' | '_' | ':' | '.');
        let after = tag.trim_start_matches(is_name);
        let name = tag.get(..tag.len() - after.len()).unwrap_or_default();
        if rest.starts_with('/') {
            if let Some(at) = open.iter().rposition(|one| one.eq_ignore_ascii_case(name)) {
                open.truncate(at);
            }
            continue;
        }
        let inside = after.find(['<', '>']).and_then(|at| {
            let is_closed = after.get(at..).is_some_and(|end| end.starts_with('>'));
            after.get(..at).filter(|_| is_closed)
        });
        if let Some(inside) = inside {
            if inside.ends_with('/') || is_one_of(name, &VOID) {
                continue;
            }
            let ended = ended_by(name);
            while open.last().is_some_and(|one| is_one_of(one, ended)) {
                open.pop();
            }
            if has_raw_ends && is_one_of(name, &["script", "style"]) {
                let close = format!("</{name}");
                let found = after
                    .as_bytes()
                    .windows(close.len())
                    .position(|part| part.eq_ignore_ascii_case(close.as_bytes()));
                match found {
                    Some(at) => {
                        rest = after.get(at..).unwrap_or_default();
                        continue;
                    }
                    None => has_raw_ends = false,
                }
            }
        }
        open.push(name);
        if open.len() > OPEN_TAGS {
            return true;
        }
    }
    false
}

/// The pieces of a selector list, split at the commas outside of brackets and quotes.
fn selectors(list: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let (mut start, mut at, mut depth) = (0, 0, 0_usize);
    while let Some(rest) = list.get(at..)
        && let Some(sign) = rest.chars().next()
    {
        let mut length = sign.len_utf8();
        match sign {
            '"' | '\'' => length = quoted(rest, sign),
            '\\' => length += rest.chars().nth(1).map_or(0, char::len_utf8),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                pieces.push(list.get(start..at).unwrap_or_default());
                start = at + 1;
            }
            _ => {}
        }
        at += length;
    }
    pieces.push(list.get(start..).unwrap_or_default());
    pieces
}

/// The classes of a text. White space ends a word, and so do quotes and marks outside of brackets.
fn split(part: Part<'_>) -> Vec<Class<'_>> {
    let mut classes = Vec::new();
    let (mut start, mut name, mut depth) = (0, 0, 0_usize);
    for (at, sign) in part.text.char_indices().chain([(part.text.len(), ' ')]) {
        let is_mark = matches!(
            sign,
            '"' | '\'' | '`' | ',' | ';' | '<' | '>' | '=' | '{' | '}'
        );
        if sign.is_whitespace() || (depth == 0 && is_mark) {
            if at > name {
                classes.push(Class {
                    variants: part.get(start..name).text,
                    name: part.get(name..at).text.trim_matches('!'),
                    line: part.line(name),
                });
            }
            let next = at + sign.len_utf8();
            (start, name, depth) = (next, next, 0);
            continue;
        }
        match sign {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => name = at + 1,
            _ => {}
        }
    }
    classes
}

impl Class<'_> {
    /// The variants that choose another element or state, and not only a width of the screen.
    fn state(&self) -> String {
        let is_width = |variant: &&str| {
            WIDTHS.contains(variant)
                || ["max-", "min-", "@"]
                    .iter()
                    .any(|start| variant.starts_with(start))
        };
        let states = self
            .variants
            .split(':')
            .filter(|variant| !is_width(variant));
        states.collect::<Vec<_>>().join(":")
    }

    fn is_small(&self) -> bool {
        let Some(size) = self.name.split('/').next() else {
            return false;
        };
        let bracketed = size
            .strip_prefix("text-[")
            .and_then(|size| size.strip_suffix(']'))
            .and_then(|size| {
                let size = size.strip_prefix("length:").unwrap_or(size);
                let of =
                    |unit, scale: f64| Some(size.strip_suffix(unit)?.parse::<f64>().ok()? * scale);
                of("px", 1.0).or_else(|| of("rem", 16.0))
            });
        SMALL.contains(&size) || bracketed.is_some_and(|size| size < LARGE)
    }

    /// The colour and the opacity of a text class such as `text-ink/20`.
    fn faded(&self) -> Option<(&str, f64)> {
        let (colour, amount) = self.name.strip_prefix("text-")?.split_once('/')?;
        let is_name = |sign: char| sign.is_alphanumeric() || matches!(sign, '-' | '_');
        let inner = amount
            .strip_prefix('[')
            .and_then(|inner| inner.strip_suffix(']'));
        let value = inner.unwrap_or(amount);
        let number: f64 = value.trim_end_matches('%').parse().ok()?;
        let is_part = inner.is_some() && !value.ends_with('%');
        let alpha = if is_part { number } else { number / 100.0 };
        let is_faded = alpha > 0.0 && alpha < 1.0;
        (is_faded && colour.chars().all(is_name)).then_some((colour, alpha))
    }

    /// The fonts of a class such as `font-[Name]`.
    fn fonts(&self) -> Option<String> {
        let inner = |start| self.name.strip_prefix(start)?.strip_suffix(']');
        let list = inner("[font-family:").or_else(|| {
            let value = inner("font-[")?;
            let value = value.strip_prefix("family-name:").unwrap_or(value);
            let is_weight = value.parse::<f64>().is_ok() || WEIGHTS.contains(&value);
            (!is_weight && !value.contains(':')).then_some(value)
        })?;
        Some(list.replace('_', " "))
    }
}

/// Whether an address without quotes follows, which can hold marks of the language.
fn is_address(before: &str) -> bool {
    let start = before.len().checked_sub(3).and_then(|at| before.get(at..));
    start.is_some_and(|word| word.eq_ignore_ascii_case("url"))
}

/// The length of the string that opens the text, which ends at its quote or before the end of its line.
fn quoted(text: &str, quote: char) -> usize {
    let mut signs = text.char_indices().skip(1);
    while let Some((at, sign)) = signs.next() {
        match sign {
            '\\' => {
                signs.next();
            }
            '\n' => return at,
            sign if sign == quote => return at + 1,
            _ => {}
        }
    }
    text.len()
}

impl<'a> Reader<'a> {
    pub(super) fn new(design: &'a Design) -> Reader<'a> {
        Reader {
            design,
            found: BTreeSet::new(),
            crowded: None,
            values: None,
            theme_only: false,
        }
    }

    /// Reads a sheet, a picture or a page for the values of its typed colours.
    pub(super) fn values_of(mut self, path: &str, source: &str) -> Vec<(u32, String)> {
        self.values = Some(Vec::new());
        self.theme_only = path.ends_with(".html");
        let text = Text::of(source);
        if path.ends_with("ss") {
            self.sheet(text.part());
        } else {
            self.page(text.part(), true);
        }
        self.values.unwrap_or_default()
    }

    fn keep(&mut self, line: u32, value: &str) {
        if let Some(values) = &mut self.values {
            values.push((line, value.to_owned()));
        }
    }

    pub(super) fn read(&mut self, kind: Kind, source: &str) {
        if !may_hold(source) {
            return;
        }
        let text = Text::of(source);
        match kind {
            Kind::Script(language) => self.script(text.part(), language),
            Kind::Page => self.page(text.part(), true),
            Kind::Sheet => self.sheet(text.part()),
        }
    }

    fn script(&mut self, part: Part<'_>, language: Language) {
        let Ok(doc) = StrDoc::try_new(part.text, language) else {
            return;
        };
        let mut waiting = vec![(doc.tree.root_node(), false)];
        while let Some((node, is_quiet)) = waiting.pop() {
            if matches!(node.kind(), "string" | "template_string") {
                self.string(string(part, node).part(), is_quiet);
            }
            waiting.extend(inner(part, node, is_quiet));
        }
    }

    /// A string holds markup, a style or classes.
    fn string(&mut self, part: Part<'_>, is_quiet: bool) {
        let is_markup = part
            .text
            .split('<')
            .skip(1)
            .any(|tag| tag.starts_with(|sign: char| sign.is_ascii_alphabetic()));
        let start = part.text.trim_start().get(..FAMILY.len());
        let is_declared = part.text.contains(':') || part.text.contains("@apply");
        let is_style = start.is_some_and(|start| start.eq_ignore_ascii_case(FAMILY))
            || part.text.contains('{')
            || (part.text.contains(';') && is_declared);
        if is_markup {
            self.page(part, false);
        } else if is_style {
            self.sheet(part);
        } else {
            self.classes(part, is_quiet);
        }
    }

    /// `has_scripts` tells that the page is a file, not a string in code.
    fn page(&mut self, part: Part<'_>, has_scripts: bool) {
        if (!has_scripts && part.text.len() > LONGEST_PAGE) || is_crowded(part.text) {
            self.crowded.get_or_insert(part.line(0));
            return;
        }
        let Ok(doc) = StrDoc::try_new(part.text, Language::Html) else {
            return;
        };
        let mut waiting = vec![doc.tree.root_node()];
        while let Some(node) = waiting.pop() {
            let raw = |node: Node<'_>| {
                let raw = node
                    .children(&mut node.walk())
                    .find(|child| child.kind() == "raw_text");
                raw.map_or_else(Part::default, |raw| part.get(raw.byte_range()))
            };
            match node.kind() {
                "attribute" => self.attribute(part, node, has_scripts),
                "style_element" if !self.theme_only => self.sheet(raw(node)),
                "self_closing_tag" | "start_tag" if self.theme_only => self.theme(part, node),
                "script_element" if has_scripts && self.values.is_none() => {
                    self.script(raw(node), Language::JavaScript)
                }
                _ => {}
            }
            waiting.extend(node.named_children(&mut node.walk()));
        }
    }

    /// The `content` of `<meta name="theme-color">`.
    fn theme(&mut self, part: Part<'_>, node: Node<'_>) {
        let text = part.get(node.byte_range()).text.to_ascii_lowercase();
        if !text.starts_with("<meta") || !text.contains("theme-color") {
            return;
        }
        for one in node.named_children(&mut node.walk()) {
            let Some((name, value)) = one.named_child(0).zip(one.named_child(1)) else {
                continue;
            };
            if part
                .get(name.byte_range())
                .text
                .eq_ignore_ascii_case("content")
            {
                let value = part.get(value.byte_range());
                self.keep(value.line(0), value.text);
            }
        }
    }

    fn attribute(&mut self, part: Part<'_>, node: Node<'_>, has_scripts: bool) {
        if self.theme_only {
            return;
        }
        let Some((name, value)) = node.named_child(0).zip(node.named_child(1)) else {
            return;
        };
        let value = match value.kind() {
            "quoted_attribute_value" => value.start_byte() + 1..value.end_byte() - 1,
            _ => value.byte_range(),
        };
        let value = attribute(part.get(value));
        let value = value.part();
        match part.get(name.byte_range()).text.to_lowercase().as_str() {
            "class" => self.classes(value, false),
            "style" => self.sheet(value),
            "fill" | "stroke" | "stop-color" | "flood-color" | "lighting-color" | "color" => {
                self.keep(value.line(0), value.text);
            }
            name if has_scripts && name.trim_end_matches(']').ends_with("class") => {
                let mut code = Text::default();
                code.push("(", value.line(0));
                code.add(value);
                code.push(")", value.line(value.text.len()));
                self.script(code.part(), Language::JavaScript);
            }
            _ => {}
        }
    }

    fn sheet(&mut self, part: Part<'_>) {
        let mut statement = Text::default();
        let mut blocks: Vec<bool> = Vec::new();
        let mut rest = part;
        loop {
            let is_quiet_here = blocks.last().is_some_and(|is_quiet| *is_quiet);
            let marks = ['/', '"', '\'', '(', ';', '{', '}'];
            let Some(at) = rest.text.find(marks) else {
                statement.add(rest);
                self.statement(statement.part(), is_quiet_here);
                return;
            };
            statement.add(rest.get(0..at));
            rest = rest.from(at);
            let mark = rest.text.chars().next().unwrap_or_default();
            let next = rest.text.chars().nth(1);
            let past = |end: &str| {
                rest.text
                    .find(end)
                    .map_or(rest.text.len(), |at| at + end.len())
            };
            let hidden = match (mark, next) {
                ('/', Some('*')) => Some(past("*/")),
                ('/', Some('/')) => Some(past("\n")),
                _ => None,
            };
            if let Some(length) = hidden {
                statement.push(" ", rest.line(0));
                rest = rest.from(length);
                continue;
            }
            let length = match mark {
                '"' | '\'' => quoted(rest.text, mark),
                '(' if is_address(statement.part().text) && !matches!(next, Some('"' | '\'')) => {
                    past(")")
                }
                _ => 1,
            };
            match mark {
                ';' | '}' => {
                    self.statement(statement.part(), is_quiet_here);
                    statement = Text::default();
                    if mark == '}' {
                        blocks.pop();
                    }
                }
                '{' => {
                    let mut list = selectors(statement.part().text).into_iter();
                    blocks.push(is_quiet_here || list.all(is_quiet));
                    statement = Text::default();
                }
                _ => statement.add(rest.get(0..length)),
            }
            rest = rest.from(length);
        }
    }

    /// A substitution of a template can stand before the statement with no mark between them.
    fn statement(&mut self, part: Part<'_>, is_quiet: bool) {
        let mut text = part.text.trim_start();
        while let Some(after) = text
            .strip_prefix('$')
            .filter(|after| after.starts_with(char::is_whitespace))
        {
            text = after.trim_start();
        }
        if let Some((name, value)) = text.split_once(':')
            && name.trim() != "content"
        {
            let line = part.line(part.text.len() - value.len());
            self.keep(line, value);
        }
        if text.starts_with("@apply") {
            self.classes(part, is_quiet);
        } else if let Some((name, value)) = text.split_once(':')
            && name
                .trim_end()
                .trim_start_matches(['*', '_'])
                .eq_ignore_ascii_case(FAMILY)
        {
            let value = value.trim_start();
            self.fonts(value, part.line(part.text.len() - value.len()));
        }
    }

    fn classes(&mut self, part: Part<'_>, is_quiet_here: bool) {
        let classes = split(part);
        let small = classes.iter().filter(|class| class.is_small());
        let small: BTreeSet<String> = small.map(Class::state).collect();
        for class in &classes {
            if let Some(list) = class.fonts() {
                self.fonts(&list, class.line);
            }
            let Some((colour, alpha)) = class.faded() else {
                continue;
            };
            let is_small = small.contains("") || small.contains(&class.state());
            let need = if is_small { 4.5 } else { 3.0 };
            if !is_quiet_here
                && !is_quiet(class.variants)
                && self.design.is_faint(colour, alpha, need)
            {
                self.found.insert((class.line, FAINT));
            }
        }
    }

    /// Only the first font of a list counts.
    fn fonts(&mut self, list: &str, line: u32) {
        let list = list.trim();
        let name = match list.strip_prefix(['"', '\'']) {
            Some(rest) => rest.split(['"', '\'']).next(),
            None => list.split([',', '!']).next(),
        };
        if name.is_some_and(|name| self.design.is_foreign(name.trim())) {
            self.found.insert((line, FONT));
        }
    }
}
