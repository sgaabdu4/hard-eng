//! A text that the change takes out of the sources while a browser test still looks for it. Only a hosted run starts
//! such a test, so without this line the fault shows after the push.

use crate::test_calls::{self, is_test_file};
use crate::unjudged::START;
use crate::work::{self, Loaded, has_modules_folder};
use crate::{foreign, git, graph, plain, tsc};
use std::collections::BTreeSet;
use tree_sitter::Node;

/// What finds a part of a page by its text, or asks for the text of one.
const LOOKS: [&str; 12] = [
    "getByAltText",
    "getByLabel",
    "getByPlaceholder",
    "getByRole",
    "getByTestId",
    "getByText",
    "getByTitle",
    "toContainText",
    "toHaveAccessibleName",
    "toHaveText",
    "toHaveTitle",
    "filter",
];
const TITLED: [&str; 4] = ["test", "it", "describe", "step"];
const ABSENT: [&str; 11] = [
    ".not.",
    ".toHaveCount(0)",
    ".toBeHidden(",
    ".toBeFalsy(",
    ".count()).toBe(0)",
    ".count()).toEqual(0)",
    ".count()).toStrictEqual(0)",
    ".isVisible()).toBe(false)",
    "'hidden'",
    "\"hidden\"",
    "detached",
];
/// The same behind `expect(name)`.
const ABSENT_BY_NAME: [&str; 7] = [
    ".not.",
    ".toHaveCount(0)",
    ".toBeHidden(",
    ".toBeFalsy(",
    ".toBe(0)",
    ".toEqual(0)",
    ".toBe(false)",
];
/// Files that hold no text of a page.
const NO_TEXT: [&str; 18] = [
    ".avif", ".gif", ".gz", ".ico", ".jpeg", ".jpg", ".lock", ".map", ".mov", ".mp3", ".mp4",
    ".otf", ".pdf", ".png", ".ttf", ".webp", ".woff", ".woff2",
];
/// A shorter text stands in too many places by chance.
const LEAST: usize = 3;
const MOST_TOLD: usize = 5;
pub(crate) const PAGES: [&str; 9] = [
    ".astro", ".html", ".json", ".md", ".mdx", ".svelte", ".vue", ".yaml", ".yml",
];

struct Look {
    line: usize,
    text: String,
}

/// One line for each text, with the first place that looks for it.
pub(crate) fn lines(loaded: &Loaded, tests: &BTreeSet<&String>) -> Vec<String> {
    if tests.is_empty() {
        return Vec::new();
    }
    let mut had = String::new();
    let mut has = String::new();
    for change in &loaded.changes {
        if is_of_a_page(loaded, &change.path) && !tests.contains(&change.path) {
            add(&mut had, loaded.base_text(&change.path));
            add(&mut has, loaded.text(&change.path));
        }
    }
    if had.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(String, String, usize)> = Vec::new();
    for file in tests.iter().copied().chain(helpers(loaded, tests)) {
        let Some(source) = loaded.text(file) else {
            continue;
        };
        for look in looks(file, &source) {
            let wanted = spoken(&look.text);
            if had.contains(&wanted)
                && !has.contains(&wanted)
                && !found.iter().any(|(text, _, _)| spoken(text) == wanted)
            {
                found.push((look.text, file.clone(), look.line));
            }
        }
    }
    if found.is_empty() {
        return Vec::new();
    }
    let helpers: BTreeSet<&String> = helpers(loaded, tests).collect();
    // A helper can write the text into the page or into the data of the test.
    for file in &helpers {
        let given = loaded.text(file).map(|text| given(file, &text));
        let given = given.unwrap_or_default();
        found.retain(|(wanted, _, _)| !given.contains(&spoken(wanted)));
    }
    for file in &loaded.listed {
        if can_hold_text(loaded, file) && !tests.contains(file) && !helpers.contains(file) {
            let mut text = String::new();
            add(&mut text, loaded.text(file));
            found.retain(|(wanted, _, _)| !text.contains(&spoken(wanted)));
            if found.is_empty() {
                break;
            }
        }
    }
    let rest = found.len().saturating_sub(MOST_TOLD);
    let mut lines: Vec<String> = found
        .into_iter()
        .take(MOST_TOLD)
        .map(|(text, file, line)| {
            format!(
                "{START}tests: the change takes the text \"{}\" out of the sources, and {file}:{line} still looks for \
                 it. No job here starts that test, so change the test too, or give the text back",
                plain::one_line(&text)
            )
        })
        .collect();
    if rest > 0 {
        lines.push(format!(
            "{START}tests: browser tests still look for {rest} more texts that the change takes away"
        ));
    }
    lines
}

fn is_of_a_page(loaded: &Loaded, path: &str) -> bool {
    let is_page = tsc::is_source(path) || PAGES.iter().any(|end| path.ends_with(end));
    is_page && can_hold_text(loaded, path)
}

fn can_hold_text(loaded: &Loaded, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    !is_test_file(path)
        && !has_modules_folder(path)
        && !NO_TEXT.iter().any(|end| name.ends_with(end))
        && !name.starts_with("README")
        && !name.starts_with("CHANGELOG")
        && name != "criteria.json"
        && !work::has_dot_folder(graph::ONE_PACKAGE, path)
        && !foreign::is_foreign(&loaded.root, path)
}

/// The scripts beside the browser tests that hold their steps.
fn helpers<'a>(
    loaded: &'a Loaded,
    tests: &'a BTreeSet<&String>,
) -> impl Iterator<Item = &'a String> {
    let folders: BTreeSet<&str> = tests.iter().map(|file| graph::folder_of(file)).collect();
    loaded.listed.iter().filter(move |file| {
        tsc::is_source(file)
            && !is_test_file(file)
            && folders
                .iter()
                .any(|folder| graph::below(folder, file).is_some())
            && (is_apart(file)
                || git::project_text(&loaded.root, file)
                    .is_some_and(|text| text.contains("playwright")))
    })
}

/// A folder that holds nothing of the page, by its name.
fn is_apart(file: &str) -> bool {
    let names = ["__tests__", "e2e", "playwright", "specs", "test", "tests"];
    let mut folders = graph::folder_of(file).split('/');
    folders.any(|part| names.contains(&part))
}

/// The text as it stands, and as a person reads it when a part of it is marked up.
fn add(all: &mut String, text: Option<String>) {
    if let Some(text) = text {
        all.push_str(&spoken(&text));
        all.push('\0');
        if text.contains('<') {
            all.push_str(&spoken(&without_marks(&text)));
            all.push('\0');
        }
    }
}

/// Without the marks around a part of a sentence, such as `<b>`, and without the space that JSX writes as `{" "}`.
fn without_marks(text: &str) -> String {
    let text = text.replace("{\" \"}", " ").replace("{' '}", " ");
    let mut plain = String::new();
    let mut rest = text.as_str();
    while let Some((before, tag)) = rest.split_once('<') {
        plain.push_str(before);
        let starts = tag.starts_with(|sign: char| sign.is_ascii_alphabetic() || sign == '/');
        let behind = end_of_tag(tag).filter(|_| starts);
        rest = match behind.and_then(|end| tag.get(end + 1..)) {
            Some(behind) => behind,
            None => {
                plain.push('<');
                tag
            }
        };
    }
    plain + rest
}

/// A tag that is longer than this is none.
const LONGEST_TAG: usize = 4000;

/// The `>` that ends the tag: not the one of `() => go()` in braces, nor one in quotes. When the quotes or braces do not
/// close, the first one.
fn end_of_tag(tag: &str) -> Option<usize> {
    let signs = || tag.char_indices().take(LONGEST_TAG);
    let (mut depth, mut quote) = (0_usize, None);
    for (at, sign) in signs() {
        match (quote, sign) {
            (Some(open), _) if open == sign => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'' | '`') => quote = Some(sign),
            (None, '{') => depth += 1,
            (None, '}') => depth = depth.saturating_sub(1),
            (None, '>') if depth == 0 => return Some(at),
            _ => {}
        }
    }
    signs().find(|(_, sign)| *sign == '>').map(|(at, _)| at)
}

/// `&#32;` and `&#x20;` as the sign that they stand for.
fn without_numbers(text: &str) -> String {
    let mut parts = text.split("&#");
    let mut plain = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let sign = part.split_once(';').and_then(|(number, rest)| {
            let code = number.strip_prefix(['x', 'X']).map_or_else(
                || number.parse().ok(),
                |hex| u32::from_str_radix(hex, 16).ok(),
            );
            Some((char::from_u32(code?)?, rest))
        });
        match sign {
            Some((sign, rest)) => {
                plain.push(sign);
                plain.push_str(rest);
            }
            None => {
                plain.push_str("&#");
                plain.push_str(part);
            }
        }
    }
    plain
}

/// The text as a locator compares it: without a difference of letters and of white space.
fn spoken(text: &str) -> String {
    let mut plain = without_numbers(text)
        .replace("\\'", "'")
        .replace("\\\"", "\"");
    for (name, sign) in [
        ("&apos;", "'"),
        ("&rsquo;", "\u{2019}"),
        ("&quot;", "\""),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ] {
        if plain.contains(name) {
            plain = plain.replace(name, sign);
        }
    }
    let words: Vec<&str> = plain.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

fn looks(file: &str, source: &str) -> Vec<Look> {
    if !LOOKS.iter().any(|word| source.contains(word)) {
        return Vec::new();
    }
    let (mut found, own) = read(file, source);
    found.retain(|look| !own.contains(&spoken(&look.text)));
    found.sort_by_key(|look| look.line);
    found
}

/// The texts of the file that no locator looks for.
fn given(file: &str, source: &str) -> String {
    read(file, source).1
}

fn read(file: &str, source: &str) -> (Vec<Look>, String) {
    let Ok(tree) = test_calls::parsed(file, source) else {
        return (Vec::new(), String::new());
    };
    let mut found = Vec::new();
    // What the test writes into the page or answers for the server is no text of the sources.
    let mut own = String::new();
    let mut open = vec![tree.root_node()];
    while let Some(node) = open.pop() {
        if let Some(text) = text_of(node, source) {
            match place_of(node, source) {
                Place::Look if !is_absent(node, source) => {
                    let has_letters = text.chars().filter(|sign| sign.is_alphabetic()).count();
                    if has_letters >= LEAST {
                        found.push(Look {
                            line: node.start_position().row + 1,
                            text,
                        });
                    }
                }
                Place::Look | Place::Title => {}
                Place::Other => add(&mut own, Some(text)),
            }
            continue;
        }
        open.extend(node.children(&mut node.walk()));
    }
    (found, own)
}

fn text_of(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() == "regex" {
        let pattern = node.child_by_field_name("pattern")?;
        let text = source.get(pattern.byte_range())?;
        let text = text.strip_prefix('^').unwrap_or(text);
        let text = text.strip_suffix('$').unwrap_or(text);
        let is_plain = !text.contains(|sign| "\\^$.|?*+()[]{}".contains(sign));
        return is_plain.then(|| text.to_owned());
    }
    test_calls::literal(node, source).map(str::to_owned)
}

enum Place {
    Look,
    Title,
    Other,
}

/// The first argument of a call that looks for a text, or the name that `getByRole` and `filter` take.
fn place_of(node: Node<'_>, source: &str) -> Place {
    let mut at = node;
    let mut key = None;
    while let Some(parent) = at.parent() {
        match parent.kind() {
            "pair" => {
                key = parent
                    .child_by_field_name("key")
                    .and_then(|key| source.get(key.byte_range()));
            }
            "object" | "array" | "arguments" => {}
            "call_expression" => {
                let Some(callee) = parent.child_by_field_name("function") else {
                    return Place::Other;
                };
                let last = callee.child_by_field_name("property").unwrap_or(callee);
                let name = source.get(last.byte_range()).unwrap_or_default();
                if TITLED.contains(&name) {
                    return Place::Title;
                }
                let is_text = match name {
                    "getByRole" => key == Some("name"),
                    "filter" => matches!(key, Some("hasText")),
                    _ => key.is_none(),
                };
                return match (LOOKS.contains(&name), is_text) {
                    (true, true) => Place::Look,
                    (true, false) => Place::Title,
                    (false, _) => Place::Other,
                };
            }
            _ => return Place::Other,
        }
        at = parent;
    }
    Place::Other
}

/// The test expects that the text is gone, at once or through the name that it gives to the locator.
fn is_absent(node: Node<'_>, source: &str) -> bool {
    let is_told = |text: &str| ABSENT.iter().any(|sign| text.contains(sign));
    let mut at = node;
    while let Some(parent) = at.parent() {
        match parent.kind() {
            "expression_statement" => {
                return source.get(parent.byte_range()).is_some_and(is_told);
            }
            "variable_declarator" => {
                let name = parent
                    .child_by_field_name("name")
                    .and_then(|name| source.get(name.byte_range()))
                    .unwrap_or_default();
                let start = format!("expect({name})");
                return source.match_indices(&start).any(|(place, _)| {
                    let rest = source.get(place + start.len()..).unwrap_or_default();
                    ABSENT_BY_NAME
                        .iter()
                        .any(|sign| rest.trim_start().starts_with(sign))
                });
            }
            "statement_block" | "program" => return false,
            _ => at = parent,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{add, looks};

    #[test]
    fn a_locator_whose_text_must_be_gone_is_no_look_for_it() {
        let source = "expect(await page.getByText('First note').count()).toBe(0);\n\
                      expect(await page.getByText('Second note').isVisible()).toBe(false);\n\
                      const third = await page.getByText('Third note').count();\nexpect(third).toBe(0);\n\
                      expect(await page.getByText('Fourth note').count()).toBe(1);\n";
        let found: Vec<String> = looks("a.spec.ts", source)
            .into_iter()
            .map(|look| look.text)
            .collect();
        assert_eq!(found, ["Fourth note"]);
    }

    #[test]
    fn a_text_that_is_marked_up_or_split_still_stands() {
        for source in [
            "<p>Bold <b class=\"x\">words</b> here</p>",
            "<p>\n  Bold{\" \"}\n  words here</p>",
            "<p>Bold&#32;words&nbsp;here</p>",
            "<p>Bold <a title=\"a > b\" onClick={() => go()}>words</a> here</p>",
        ] {
            let mut all = String::new();
            add(&mut all, Some(source.to_owned()));
            assert!(all.contains("bold words here"), "{source}: {all}");
        }
        let mut all = String::new();
        add(&mut all, Some("if (bold < 3) { words(); }".to_owned()));
        assert!(!all.contains("bold words"), "{all}");
    }
}
