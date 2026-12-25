use fancy_regex::Regex;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Tokens {
    Drag,
    Properties,
    WebStyle,
    WebBase,
    Config,
    Transition,
    Colour,
    SwiftStyle,
    SwiftColour,
    MacroCases,
    MacroAttributes,
    Selector,
    UploadPath,
}

type Patterns = BTreeMap<String, Regex>;
type Result<T> = std::result::Result<T, String>;

pub(super) fn normalize_lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace(
        [
            '\r', '\u{b}', '\u{c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}', '\u{2029}',
        ],
        "\n",
    )
}

fn tables() -> Result<&'static serde_json::Value> {
    static DATA: LazyLock<Result<serde_json::Value>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("hook_tables.json")).map_err(|e| e.to_string())
    });
    DATA.as_ref().map_err(Clone::clone)
}

pub(super) fn any_name(key: &str, test: impl Fn(&str) -> bool) -> bool {
    tables()
        .ok()
        .and_then(|data| data[key].as_array())
        .is_some_and(|names| names.iter().filter_map(|name| name.as_str()).any(test))
}

pub(super) fn ui_library(module: &str) -> bool {
    patterns()
        .and_then(|p| {
            p["real_clock.UI_LIBRARY"]
                .is_match(&format!("'{module}'"))
                .map_err(error)
        })
        .unwrap_or(false)
}

pub(super) fn expand(value: &mut serde_json::Value) -> Result<()> {
    use serde_json::Value;
    match value {
        Value::Object(map) => {
            for field in map.values_mut() {
                expand(field)?;
            }
        }
        Value::Array(list) => {
            for field in list {
                expand(field)?;
            }
        }
        Value::String(text) if text.contains("@{") => {
            while let Some((before, rest)) = text.split_once("@{") {
                let (key, after) = rest.split_once('}').ok_or("unfinished hook table name")?;
                let table = tables()?
                    .get(key)
                    .ok_or_else(|| format!("unknown hook table {key}"))?;
                let pattern = match table {
                    Value::String(s) => s.clone(),
                    Value::Array(items) => items
                        .iter()
                        .map(|item| {
                            item.as_str()
                                .map(fancy_regex::escape)
                                .ok_or("expected hook names")
                        })
                        .collect::<std::result::Result<Vec<_>, _>>()?
                        .join("|"),
                    Value::Object(entries) if entries.contains_key("pattern") => entries["pattern"]
                        .as_str()
                        .ok_or("expected hook pattern")?
                        .to_owned(),
                    Value::Object(entries) => entries
                        .keys()
                        .map(|s| fancy_regex::escape(s))
                        .collect::<Vec<_>>()
                        .join("|"),
                    _ => return Err(format!("invalid hook table {key}")),
                };
                *text = format!("{before}{pattern}{after}");
            }
        }
        _ => (),
    }
    Ok(())
}

fn patterns() -> Result<&'static Patterns> {
    static PATTERNS: LazyLock<Result<Patterns>> = LazyLock::new(|| {
        let data = tables()?.as_object().ok_or("expected hook tables")?;
        let mut patterns = Patterns::new();
        for (key, value) in data {
            let Some(pattern) = value["pattern"].as_str() else {
                continue;
            };
            let flags = value["flags"].as_u64().ok_or("missing flags")?;
            let mut text = pattern.replace(r"[\w/.[", r"[\w/.\[");
            if key == "ui_whole.SCALE" {
                text = text.replace(r"[\d[]", r"[\d\[]");
            }
            if key == "ui_whole.SIZED" {
                text.insert(0, '^');
            }
            if key == "ui_raw.ATTRIBUTE_COLOUR" {
                // The required closing quote already excludes word characters and '-'.
                text = text.replace(r"(?![\w-])", "");
            }
            if key == "ui_raw.QUOTED_HEX" {
                let start = text.find("(?P<quote>").ok_or("missing quote capture")?;
                text = text.get(start..).ok_or("invalid quote capture")?.to_owned();
            }
            if key == "ui_raw.COLOUR_FUNCTION" {
                text = text.replace(r"(?!\s*var\()", "");
            }
            if matches!(
                key.as_str(),
                "ui_raw.COLOUR_PROPERTY"
                    | "ui_raw.LENGTH_PROPERTY"
                    | "ui_raw.BARE_NUMBER"
                    | "ui_whole.BARE_UTILITY"
                    | "ui_whole.CLASS_WORD"
            ) {
                text = format!(r"\A(?:{text})\z");
            }
            for (mask, prefix) in [(2, "(?i)"), (8, "(?m)"), (16, "(?s)")] {
                if flags & mask != 0 && !text.starts_with(prefix) {
                    text.insert_str(0, prefix);
                }
            }
            patterns.insert(
                key.clone(),
                Regex::new(&text).map_err(|e| format!("{key}: {e}"))?,
            );
        }
        Ok(patterns)
    });
    PATTERNS.as_ref().map_err(Clone::clone)
}

fn error(e: fancy_regex::Error) -> String {
    e.to_string()
}

fn at(text: &str, offset: usize) -> usize {
    text.get(..offset)
        .unwrap_or_default()
        .bytes()
        .filter(|b| *b == b'\n')
        .count()
}

impl Tokens {
    pub(super) fn lines(
        self,
        node: &ast_grep_core::NodeMatch<'_, super::View>,
        event: Option<usize>,
        unread: &[super::UnreadRange],
    ) -> Result<Vec<usize>> {
        let p = patterns()?;
        let raw = node.text();
        let text = raw.as_ref();
        let mut out = Vec::new();
        match self {
            Self::Drag => {
                use ast_grep_core::Doc;
                let source = node.get_doc().get_source();
                let marked = |pos| {
                    let start = source
                        .get(..pos)
                        .and_then(|s| s.rfind('\n'))
                        .map_or(0, |i| i + 1);
                    let line = source
                        .get(start..)
                        .and_then(|s| s.split('\n').next())
                        .unwrap_or_default();
                    any_name("comments.DRAG_MARKS", |mark| line.contains(mark))
                };
                if node.kind() == "template_string" {
                    static EVENT: LazyLock<Result<Regex>> = LazyLock::new(|| {
                        Regex::new(r#"\bnew\s+(?:Mouse|Pointer|Touch)Event\s*\(\s*(["'])(?:mouse|pointer|touch)move\1\s*[,)]"#).map_err(error)
                    });
                    for hit in EVENT.as_ref().map_err(Clone::clone)?.find_iter(text) {
                        let at_byte = hit.map_err(error)?.start();
                        if marked(node.range().start + at_byte) {
                            out.push(at(text, at_byte));
                        }
                    }
                } else {
                    if marked(event.unwrap_or(node.range().start)) {
                        out.push(0);
                    }
                }
            }
            Self::WebStyle | Self::WebBase => {
                if !matches!(node.kind().as_ref(), "string" | "template_string") {
                    return Ok(vec![0]);
                }
                let body = text
                    .get(1..text.len().saturating_sub(1))
                    .unwrap_or_default();
                let base = matches!(self, Self::WebBase);
                let fixed = fixed_text(node);
                let body = match fixed.get(1..fixed.len().saturating_sub(1)) {
                    Some(fixed) if !base && !fixed.contains('<') => fixed,
                    _ => body,
                };
                if body.contains('<') || (!base && body.trim_start().starts_with("style=")) {
                    let live = base && rendered(node);
                    let key = if base {
                        "ui_library.BASE_ELEMENT"
                    } else {
                        "ui_atomic.STYLE_PROP"
                    };
                    for (i, line) in body.lines().enumerate() {
                        for hit in p[key].find_iter(line) {
                            let hit = hit.map_err(error)?;
                            if base && !live {
                                let tag = hit.as_str();
                                if !tag.starts_with('<') {
                                    continue;
                                }
                                let after = line.get(hit.end()..).unwrap_or_default();
                                if !(after.starts_with(char::is_whitespace)
                                    && after
                                        .trim_start()
                                        .starts_with(|c: char| c.is_alphabetic() || c == '_')
                                    || after.starts_with("/>")
                                    || body
                                        .contains(&format!("</{}>", tag.trim_start_matches('<'))))
                                {
                                    continue;
                                }
                            }
                            out.push(i);
                            if !base {
                                break;
                            }
                        }
                    }
                } else if !base && class_list(p, node, body)? {
                    out.push(0);
                }
            }
            Self::UploadPath => {
                if text.starts_with("path") {
                    let line = text
                        .lines()
                        .enumerate()
                        .find(|(_, s)| !s.trim().is_empty() && !s.trim_end().ends_with(['|', '>']));
                    if let Some((i, _)) = line {
                        out.push(i);
                    }
                } else {
                    out.push(0);
                }
            }
            Self::Properties => {
                let mut code = masked(node, |c| {
                    c.kind() == "comment" && c.text().starts_with("/*")
                });
                for span in unread {
                    let start = span
                        .bytes
                        .start
                        .saturating_sub(node.range().start)
                        .min(code.len());
                    let end = span
                        .bytes
                        .end
                        .saturating_sub(node.range().start)
                        .min(code.len());
                    let blank = code
                        .get(start..end)
                        .ok_or("invalid unread bytes")?
                        .bytes()
                        .map(|b| if b == b'\n' { '\n' } else { ' ' })
                        .collect::<String>();
                    code.replace_range(start..end, &blank);
                }
                return properties(p, &normalize_lines(&code));
            }
            Self::Config => {
                let mut seen = BTreeSet::new();
                let mut record = |i, base: usize, hit: fancy_regex::Match<'_>| {
                    if !super::partial::overlaps(unread, base + hit.start()..base + hit.end())
                        && seen.insert((i, hit.as_str().to_owned()))
                    {
                        out.push(i);
                    }
                };
                if node.kind() == "document" {
                    for array in node.dfs().filter(|n| n.kind() == "array") {
                        let raw = array.text();
                        if !raw.contains("\"quint\"")
                            || !raw.contains('\n')
                            || array
                                .children()
                                .any(|c| c.is_named() && c.kind() != "string")
                        {
                            continue;
                        }
                        for hit in p["pbt_guards.QUINT_CLI_OFF"].find_iter(raw.as_ref()) {
                            let hit = hit.map_err(error)?;
                            let i = array.start_pos().line() - node.start_pos().line()
                                + at(&raw, hit.start());
                            record(i, array.range().start, hit);
                        }
                    }
                }
                let mut offset = node.range().start;
                for (i, part) in text.split_inclusive('\n').enumerate() {
                    let base = offset;
                    offset += part.len();
                    let line = part.trim_end_matches(['\r', '\n']);
                    if line.trim_start().starts_with('#') {
                        continue;
                    }
                    for hit in p["pbt_guards.CONFIG_WEAK"].find_iter(line) {
                        record(i, base, hit.map_err(error)?);
                    }
                    if p["pbt_guards.QUINT_CMD_WORD"]
                        .is_match(line)
                        .map_err(error)?
                        || line.contains("\"quint\"")
                    {
                        for hit in p["pbt_guards.QUINT_CLI_OFF"].find_iter(line) {
                            record(i, base, hit.map_err(error)?);
                        }
                    }
                }
            }
            Self::Selector => {
                if let Some(selector) = node.get_env().get_match("SELECTOR") {
                    return Ok(vec![selector.start_pos().line() - node.start_pos().line()]);
                }
                let offset = node
                    .field("function")
                    .filter(|f| f.text().ends_with("tapAt"))
                    .and_then(|_| node.field("arguments"))
                    .and_then(|args| args.text().find("Offset").map(|i| args.range().start + i))
                    .unwrap_or(node.range().start);
                out.push(at(text, offset - node.range().start));
            }
            Self::MacroCases => return Ok(vec![0]),
            Self::MacroAttributes => {
                if node.kind() != "token_tree" {
                    return Ok(vec![0]);
                }
                let mut tokens = node.dfs().filter(|n| n.kind() == "#").peekable();
                let code = masked(node, |n| {
                    matches!(
                        n.kind().as_ref(),
                        "string_literal" | "raw_string_literal" | "line_comment" | "block_comment"
                    )
                });
                for hit in p["rust_switch_offs.RUST_CFG_ATTR"].find_iter(code.as_str()) {
                    let start = hit.map_err(error)?.start();
                    let pos = node.range().start + start;
                    while tokens.peek().is_some_and(|n| n.range().start < pos) {
                        tokens.next();
                    }
                    if tokens.peek().is_some_and(|n| n.range().start == pos) {
                        out.push(at(text, start));
                    }
                }
            }
            Self::SwiftStyle | Self::SwiftColour => {
                let key = if matches!(self, Self::SwiftStyle) {
                    "ui_atomic.SWIFT_SCREEN_STYLE"
                } else {
                    "ui_whole.SWIFT_RAW"
                };
                if let Some(hit) = p[key].find_iter(text).last() {
                    out.push(at(text, hit.map_err(error)?.start()));
                }
            }
            Self::Transition | Self::Colour => {
                for (i, line) in text.lines().enumerate() {
                    let found = if matches!(self, Self::Colour) {
                        p["ui_rules.TAILWIND_COLOUR"]
                            .is_match(line)
                            .map_err(error)?
                    } else {
                        p["ui_rules.TRANSITION_CLASS"]
                            .is_match(line)
                            .map_err(error)?
                            || p["ui_rules.TRANSITION_STYLE"]
                                .is_match(line)
                                .map_err(error)?
                    };
                    if found {
                        out.push(i);
                    }
                }
            }
        }
        Ok(out)
    }
}

type Node<'a> = ast_grep_core::Node<'a, super::View>;

fn masked(node: &Node, hide: impl Fn(&Node) -> bool) -> String {
    let mut code = node.text().into_owned();
    for part in node.dfs().filter(hide) {
        let start = part.range().start - node.range().start;
        let end = part.range().end - node.range().start;
        let blank = part
            .text()
            .bytes()
            .map(|b| if b == b'\n' { '\n' } else { ' ' })
            .collect::<String>();
        code.replace_range(start..end, &blank);
    }
    code
}

fn rendered(node: &Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind().as_ref() {
        "call_expression" => {
            node.kind() == "template_string"
                && parent
                    .field("function")
                    .is_some_and(|f| f.text().rsplit('.').next() == Some("html"))
        }
        "assignment_expression" => parent.field("left").is_some_and(|left| {
            left.field("property")
                .is_some_and(|key| matches!(key.text().as_ref(), "innerHTML" | "outerHTML"))
        }),
        "arguments" => parent
            .parent()
            .and_then(|call| call.field("function"))
            .is_some_and(|f| {
                f.text() == "document.write"
                    || (f.text().ends_with(".insertAdjacentHTML")
                        && parent
                            .children()
                            .filter(|n| n.is_named() && !n.is_extra())
                            .nth(1)
                            .is_some_and(|n| n.range() == node.range()))
            }),
        "pair" => {
            parent.field("key").is_some_and(|k| k.text() == "__html")
                && parent
                    .ancestors()
                    .find(|n| n.kind() == "jsx_attribute")
                    .is_some_and(|n| n.text().starts_with("dangerouslySetInnerHTML"))
        }
        _ => false,
    }
}

/// The text of a node with `$` in the place of each value that a template takes in.
fn fixed_text(node: &Node) -> String {
    let start = node.range().start;
    let mut text = node.text().into_owned();
    for value in node.children() {
        if value.kind() == "template_substitution" {
            let range = value.range();
            let (from, to) = (range.start - start, range.end - start);
            text.replace_range(from..to, &"$".repeat(to - from));
        }
    }
    text
}

fn class_context<'a>(node: &Node<'a>) -> Option<Node<'a>> {
    node.ancestors().find(|n| {
        matches!(
            n.kind().as_ref(),
            "jsx_attribute"
                | "call_expression"
                | "pair"
                | "variable_declarator"
                | "statement_block"
                | "arrow_function"
                | "assignment_expression"
        )
    })
}

pub(super) fn class_helper(node: &Node) -> Option<usize> {
    let call = class_context(node)?;
    (call.kind() == "call_expression"
        && call.field("function").is_some_and(|f| {
            matches!(
                f.text().rsplit('.').next(),
                Some("cn" | "clsx" | "classNames" | "twMerge")
            )
        }))
    .then(|| call.range().start)
}

fn class_list(p: &Patterns, node: &Node, body: &str) -> Result<bool> {
    let mut utilities = 0;
    let context = class_context(node);
    let factory = context.as_ref().is_some_and(|outer| outer.kind() == "pair");
    let direct = context.is_some_and(|outer| match outer.kind().as_ref() {
        "jsx_attribute" => outer
            .text()
            .split_once('=')
            .is_some_and(|(name, _)| matches!(name.trim(), "class" | "className")),
        "call_expression" => class_helper(node).is_some(),
        "pair" => {
            outer.field("key").is_some_and(|k| {
                matches!(k.text().trim_matches(['\'', '"']), "className" | "class")
            }) && outer
                .parent()
                .and_then(|o| o.parent())
                .filter(|a| a.kind() == "arguments")
                .and_then(|a| a.parent())
                .and_then(|c| c.field("function"))
                .is_some_and(|f| {
                    matches!(
                        f.text().trim_end_matches(')').rsplit('.').next(),
                        Some("jsx" | "jsxs" | "jsxDEV" | "createElement" | "h")
                    )
                })
        }
        _ => false,
    });
    let mut custom = false;
    let mut scale = false;
    let mut sized = false;
    for word in body.split_whitespace() {
        if !direct && word.starts_with("internal:") {
            return Ok(false);
        }
        if !direct
            && !word.contains('[')
            && word
                .split('.')
                .skip(1)
                .any(|label| label.starts_with(|c: char| c.is_ascii_alphabetic()))
        {
            return Ok(false);
        }
        if word.bytes().all(|byte| byte == b'$') {
            continue;
        }
        let key = if (factory && direct) || word.contains(['-', ':']) {
            "ui_atomic.TW_UTILITY"
        } else {
            "ui_whole.BARE_UTILITY"
        };
        let utility = p[key].is_match(word).map_err(error)?;
        if direct {
            if utility {
                return Ok(true);
            }
            continue;
        }
        if utility {
            utilities += 1;
            let scaled = p["ui_whole.SCALE"].is_match(word).map_err(error)?;
            scale |= word.contains(':') || scaled;
            sized |= word.contains(':')
                || (scaled && p["ui_whole.SIZED"].is_match(word).map_err(error)?);
        } else if p["ui_whole.CLASS_WORD"].is_match(word).map_err(error)? {
            custom = true;
        } else {
            return Ok(false);
        }
    }
    if utilities == 0 {
        return Ok(false);
    }
    for outer in node.ancestors() {
        match outer.kind().as_ref() {
            // The method of a text, as in `text.trim()`, takes the text and gives it back.
            "call_expression"
                if outer.field("function").is_some_and(|function| {
                    function.kind() == "member_expression"
                        && function
                            .field("object")
                            .is_some_and(|text| text.range() == node.range())
                }) => {}
            "jsx_attribute" | "call_expression" => return Ok(false),
            "literal_type"
            | "property_signature"
            | "type_alias_declaration"
            | "import_statement" => return Ok(false),
            "pair"
                if outer
                    .field("key")
                    .is_some_and(|k| k.range() == node.range()) =>
            {
                return Ok(false);
            }
            "array"
            | "pair"
            | "variable_declarator"
            | "return_statement"
            | "expression_statement" => break,
            _ => (),
        }
    }
    Ok(if custom {
        utilities > 1 && scale
    } else {
        utilities > 1 || sized
    })
}

fn properties(p: &Patterns, text: &str) -> Result<Vec<usize>> {
    let mut out = Vec::new();
    let mut names = BTreeSet::new();
    for line in text.lines() {
        for style in p["ui_raw.STYLE_ATTRIBUTE"].find_iter(line) {
            let mut depth = 0;
            let start = style.map_err(error)?.end().saturating_sub(1);
            let part = line.get(start..).unwrap_or_default();
            let end = part
                .char_indices()
                .find_map(|(i, c)| {
                    depth += i32::from(c == '{') - i32::from(c == '}');
                    (depth == 0).then_some(i)
                })
                .unwrap_or(part.len());
            for name in p["ui_raw.IDENTIFIER"].find_iter(part.get(..end).unwrap_or_default()) {
                names.insert(fancy_regex::escape(name.map_err(error)?.as_str()));
            }
        }
    }
    let used = if names.is_empty() {
        None
    } else {
        let list = names.into_iter().collect::<Vec<_>>().join("|");
        Some(
            Regex::new(
                &p["ui_raw.USED_STYLE_OBJECT"]
                    .as_str()
                    .replace("VARIABLE", &list),
            )
            .map_err(error)?,
        )
    };
    let mut depth = 0;
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        let mut opened = None;
        if depth <= 0 {
            opened = p["ui_raw.STYLE_OPEN"].find(line).map_err(error)?;
            if opened.is_none()
                && let Some(pattern) = &used
            {
                opened = pattern.find(line).map_err(error)?;
            }
        }
        let style = opened.is_some() || depth > 0;
        if style {
            let start = opened.map_or(0, |m| m.start());
            if opened.is_some() {
                depth = 0;
            }
            for c in line.get(start..).unwrap_or_default().chars() {
                depth += i32::from(c == '{') - i32::from(c == '}');
            }
        }
        let mut hits = BTreeSet::new();
        let spaced = p["ui_raw.BRACKET_GROUP"]
            .try_replacen(line, 0, |m: &fancy_regex::Captures<'_, str>| {
                m[0].replace('_', " ")
            })
            .map_err(error)?;
        for decl in p["ui_raw.DECLARATION"].captures_iter(spaced.as_ref()) {
            let decl = decl.map_err(error)?;
            let key = p["ui_raw.CAMEL"]
                .try_replacen(&decl[1], 0, "-")
                .map_err(error)?
                .to_lowercase();
            let value = &decl[2];
            let full = |name: &str, v: &str| -> Result<bool> {
                Ok(p[name]
                    .find(v)
                    .map_err(error)?
                    .is_some_and(|m| m.as_str() == v))
            };
            if full("ui_raw.COLOUR_PROPERTY", &key)? {
                let after = decl.get(0).and_then(|m| spaced.as_bytes().get(m.end()));
                let css = after == Some(&b';')
                    || (after == Some(&b']')
                        && decl
                            .get(1)
                            .and_then(|property| spaced.get(..property.start()))
                            .is_some_and(|s| s.ends_with('[')));
                for m in p["ui_raw.HEX_VALUE"].find_iter(value) {
                    hits.insert(m.map_err(error)?.as_str().to_owned());
                }
                let clean = p["ui_raw.NOT_A_WORD"]
                    .try_replacen(value, 0, " ")
                    .map_err(error)?;
                let quoted = p["ui_raw.QUOTED_TEXT"]
                    .find_iter(clean.as_ref())
                    .map(|m| m.map(|s| s.range()))
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .map_err(error)?;
                for m in p["ui_raw.COLOUR_NAME_ANY"].find_iter(clean.as_ref()) {
                    let m = m.map_err(error)?;
                    if css
                        || quoted.iter().any(|r| r.contains(&m.start()))
                        || (m.as_str() == m.as_str().to_lowercase()
                            && !clean.get(..m.start()).is_some_and(|s| s.ends_with('.')))
                    {
                        hits.insert(format!("{key}: {}", m.as_str().to_lowercase()));
                    }
                }
            }
            if full("ui_raw.LENGTH_PROPERTY", &key)? {
                for m in p["ui_raw.LENGTH"].find_iter(value) {
                    hits.insert(format!("{key}: {}", m.map_err(error)?.as_str()));
                }
                if style && full("ui_raw.BARE_NUMBER", value)? {
                    hits.insert(format!("{key}: {}", value.trim()));
                }
            }
        }
        for m in p["ui_raw.COLOUR_FUNCTION"].find_iter(spaced.as_ref()) {
            let value = m.map_err(error)?.as_str();
            if !value
                .split_once('(')
                .is_some_and(|(_, args)| args.trim_start().starts_with("var("))
            {
                hits.insert(value.to_owned());
            }
        }
        for part in line.split(|c: char| c.is_whitespace() || matches!(c, '\'' | '"' | '\x60')) {
            if part.contains("-[") {
                for key in ["ui_raw.ARBITRARY_LENGTH", "ui_raw.ARBITRARY_COLOUR"] {
                    for m in p[key].find_iter(part) {
                        hits.insert(m.map_err(error)?.as_str().to_owned());
                    }
                }
            }
            for word in part.split([',', ';', '=', '(', ')', '{', '}', '[', ']', '.', '+']) {
                if word.contains('-') {
                    for m in p["ui_raw.PALETTE_CLASS"].find_iter(word) {
                        hits.insert(m.map_err(error)?.as_str().to_owned());
                    }
                }
            }
        }
        if line.contains('#') {
            for m in p["ui_raw.ATTRIBUTE_COLOUR"].captures_iter(line) {
                hits.insert(m.map_err(error)?[1].to_owned());
            }
            let mut from = 0;
            for m in p["ui_raw.QUOTED_HEX"].captures_iter(line) {
                let m = m.map_err(error)?;
                let value = &m["hex"];
                let span = m.get(0).ok_or("missing hex match")?;
                let before = line.get(from..span.start()).unwrap_or_default();
                from = span.end();
                if !p["ui_raw.NOT_A_COLOUR"].is_match(before).map_err(error)?
                    && (matches!(value.len(), 7 | 9)
                        || value.contains(|c: char| c.is_ascii_digit()))
                {
                    hits.insert(value.to_owned());
                }
            }
        }
        for hit in &hits {
            if !hits.iter().any(|other| {
                other != hit && (other.contains(hit) || other.replace('_', " ").contains(hit))
            }) {
                out.push(i);
            }
        }
    }
    Ok(out)
}
