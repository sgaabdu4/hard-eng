use jsonc_parser::common::Ranged;
use jsonc_parser::{CollectOptions, CommentCollectionStrategy, ParseOptions, ast, parse_to_ast};
use serde_json::{Map, Value};
use std::path::{Component, Path};

pub(crate) type Object = Map<String, Value>;

pub(crate) fn is_git(part: &str) -> bool {
    part.eq_ignore_ascii_case(".git")
}

pub(crate) fn is_inside(relative: &Path) -> bool {
    relative.components().all(|part| match part {
        Component::Normal(name) => name.to_str().is_none_or(|name| !is_git(name)),
        Component::CurDir => true,
        _ => false,
    })
}

pub(crate) fn one_line(text: &str) -> String {
    text.replace(|sign: char| sign.is_control() || turns(sign), " ")
}

pub(crate) fn first_of<S: AsRef<str>>(names: &[S], shown: usize) -> String {
    let first: Vec<&str> = names.iter().take(shown).map(AsRef::as_ref).collect();
    match names.len().saturating_sub(shown) {
        0 => first.join(", "),
        more => format!("{} and {more} more", first.join(", ")),
    }
}

pub(crate) fn first_lines(lines: &[String], listed: usize) -> String {
    let shown: String = lines.iter().take(listed).map(String::as_str).collect();
    match lines.len().saturating_sub(listed) {
        0 => shown,
        more => format!("{shown}  and {more} more\n"),
    }
}

/// A sign that shows the text after it in another order.
fn turns(sign: char) -> bool {
    matches!(sign, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// The sentences of a line, each with its sign. `closers` may stand between a sign and the space.
pub(crate) fn sentences<'l>(line: &'l str, ends: &[char], closers: &str) -> Vec<&'l str> {
    let mut found = Vec::new();
    let mut from = 0;
    for (at, sign) in line.char_indices() {
        if !ends.contains(&sign) {
            continue;
        }
        let rest = line.get(at + sign.len_utf8()..).unwrap_or_default();
        let next = rest
            .trim_start_matches(|c| closers.contains(c))
            .chars()
            .next();
        if next.is_none_or(char::is_whitespace) {
            found.extend(line.get(from..at + sign.len_utf8()));
            from = at + sign.len_utf8();
        }
    }
    found.extend(line.get(from..).filter(|rest| !rest.trim().is_empty()));
    found
}

pub(crate) fn object(text: &str) -> Result<Object, String> {
    match value(text)? {
        Some(Value::Object(object)) => Ok(object),
        _ => Err("it holds no object".into()),
    }
}

/// The text after a byte order mark of UTF-8, which editors on Windows write first.
pub(crate) fn without_mark(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// The one value of `text`, with the same limits as for an object. `None` stands for no value.
pub(crate) fn value(text: &str) -> Result<Option<Value>, String> {
    let text = without_mark(text);
    if text.contains(['\u{2028}', '\u{2029}']) {
        return Err("it holds the character U+2028 or U+2029".into());
    }
    let collect = CollectOptions {
        comments: CommentCollectionStrategy::AsTokens,
        tokens: true,
    };
    let form = ParseOptions {
        allow_missing_commas: false,
        ..ParseOptions::default()
    };
    let parsed = parse_to_ast(text, &collect, &form).map_err(|why| why.to_string())?;
    let mut end = 0;
    let tokens = parsed.tokens.unwrap_or_default();
    let ranges = tokens
        .iter()
        .map(|token| (token.range.start, token.range.end));
    for (start, next) in ranges.chain([(text.len(), text.len())]) {
        let gap = text.get(end..start).unwrap_or_default();
        if !gap.bytes().all(|byte| b" \t\r\n".contains(&byte)) {
            return Err("it has a space character that JSON does not allow".into());
        }
        end = next;
    }
    parsed
        .value
        .map(|value| plain_value(text, &value))
        .transpose()
}

fn plain_value(text: &str, value: &ast::Value<'_>) -> Result<Value, String> {
    match value {
        ast::Value::Object(object) => {
            let mut found = Object::new();
            for item in &object.properties {
                let name = match &item.name {
                    ast::ObjectPropName::String(name) => plain_part(text, name)?,
                    ast::ObjectPropName::Word(name) => plain_part(text, name)?,
                };
                let name = name.as_str().ok_or("a name is not text")?.to_owned();
                let inner = plain_value(text, &item.value)?;
                if found.insert(name.clone(), inner).is_some() {
                    return Err(format!("the name {name} stands two times in one object"));
                }
            }
            Ok(Value::Object(found))
        }
        ast::Value::Array(array) => array
            .elements
            .iter()
            .map(|item| plain_value(text, item))
            .collect::<Result<_, _>>()
            .map(Value::Array),
        single => plain_part(text, single),
    }
}

fn plain_part(text: &str, part: &impl Ranged) -> Result<Value, String> {
    let range = part.range();
    let part = text.get(range.start..range.end).unwrap_or_default();
    serde_json::from_str(part).map_err(|why| format!("{part}: {why}"))
}

pub(crate) fn wrong_path(folder: &str, value: &str) -> Option<&'static str> {
    if value.contains('\\') {
        return Some("holds a backslash");
    }
    if value.contains("${") {
        return Some("holds a template");
    }
    if value.starts_with('/') {
        return Some("is absolute");
    }
    if value
        .split('/')
        .next()
        .is_some_and(|first| first.ends_with(':'))
    {
        return Some("is a URL or names a drive");
    }
    if folder.split('/').any(is_git) {
        return Some("starts in .git");
    }
    let mut depth = folder.split('/').filter(|part| !part.is_empty()).count();
    let mut has_name = false;
    for part in value.split('/') {
        match part {
            "" | "." => {}
            ".." if has_name => return Some("has .. after a name"),
            ".." => match depth.checked_sub(1) {
                Some(up) => depth = up,
                None => return Some("leaves the project"),
            },
            name => {
                has_name = true;
                if is_git(name) || name.starts_with('.') && name.contains(['*', '?']) {
                    return Some("can enter .git");
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{is_inside, object, one_line, wrong_path};
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn every_allowed_feature_together_is_inside_the_form() {
        let text = "\u{feff}/* a\n b */ {\n\t\"text\": \"\\\" \\\\ \\/ \\b\\f\\n\\r\\t\\u0041\\ud83d\\ude00 // /* é\", // note\r\n  \"numbers\": [0, -1, 1.5, 2e3, -4.5E-6,],\n  \"words\": [true, false, null],\n  \"Name\": {}, \"name\": {\"inner\": {\"name\": []}},\n} // end";
        assert_eq!(
            object(text).map(serde_json::Value::Object),
            Ok(json!({
                "text": "\" \\ / \u{8}\u{c}\n\r\tA\u{1f600} // /* é",
                "numbers": [0, -1, 1.5, 2e3, -4.5E-6],
                "words": [true, false, null],
                "Name": {},
                "name": {"inner": {"name": []}},
            }))
        );
    }

    #[test]
    fn a_line_holds_no_sign_that_ends_it_or_turns_it() {
        assert_eq!(
            one_line("a\nb\u{1b}c\u{202e}d\u{2066}e\u{61c}é"),
            "a b c d e é"
        );
    }

    #[test]
    fn every_other_text_is_outside_the_form() {
        for text in [
            "",
            " // only a note",
            "[]",
            "1",
            "null",
            "{\"a\":1} {\"a\":1}",
            "{\"a\":1}}",
            "\u{feff}\u{feff}{}",
            "{\u{feff}}",
            "{\u{a0}\"a\":1}",
            "{\u{b}}",
            "{} // \u{2028}",
            "{} // \u{2029}",
            "/* \u{2028} */ {}",
            "{\"a\":\"\u{2028}\"}",
            "{\"a\":\"\u{2029}\"}",
            "{'a':1}",
            "{\"a\":'b'}",
            "{a:1}",
            "{1:1}",
            "{\"a\":b}",
            "{\"a\" 1}",
            "{\"a\":1 \"b\":2}",
            "{\"a\":[1 2]}",
            "{,}",
            "{\"a\":1,,}",
            "{\"a\":[,]}",
            "{\"a\":[1,,2]}",
            "{\"a\":0x1F}",
            "{\"a\":+1}",
            "{\"a\":.5}",
            "{\"a\":5.}",
            "{\"a\":01}",
            "{\"a\":-}",
            "{\"a\":1e}",
            "{\"a\":NaN}",
            "{\"a\":Infinity}",
            "{\"a\":TRUE}",
            "{\"a\":\"\\x41\"}",
            "{\"a\":\"\\v\"}",
            "{\"a\":\"\\'\"}",
            "{\"a\":\"\\\n\"}",
            "{\"a\":\"\n\"}",
            "{\"a\":\"\t\"}",
            "{\"a\":\"\\ud800\"}",
            "{\"a\\x41\":1}",
            "{\"a\":\"b}",
            "{\"a\":1 /* open",
            "{\"a\":1 # note\n}",
            "{\"a\":1,\"a\":1}",
            "{\"a\":1,\"\\u0061\":2}",
            "{\"o\":{\"a\":1,\"b\":{\"c\":1,\"c\":2}}}",
            "{\"o\":[{\"a\":1,\"a\":2}]}",
        ] {
            assert!(object(text).is_err(), "{text:?} is inside");
        }
    }

    #[test]
    fn a_path_value_is_plain_and_ends_inside_the_repository() {
        for (folder, value) in [
            ("", ""),
            ("", "."),
            ("", "src"),
            ("packages/a", "./src/**/*.ts"),
            ("packages/a", "../b/*"),
            ("packages/a", "../../tsconfig.json"),
            ("packages/a", "../.."),
            ("packages/a", "..a/b..c/..."),
            ("packages/a", "@scope/name"),
            ("packages/a", "ES2023"),
            ("packages/a", ".github/a.ts"),
            ("packages/a", "a/b:c"),
            ("packages/a", "local:x"),
        ] {
            assert_eq!(wrong_path(folder, value), None, "{folder:?} {value:?}");
        }
        for (folder, value) in [
            ("", ".."),
            ("", "../a"),
            ("packages/a", "../../.."),
            ("packages/a", "./../../../b"),
            ("packages/a", "/tmp"),
            ("packages/a", "a/../b"),
            ("packages/a", "../a/../../b"),
            ("packages/a", "**/../b"),
            ("packages/a", "a/.."),
            ("packages/a", "..\\b"),
            ("packages/a", "a\\b"),
            ("packages/a", "${configDir}/a"),
            ("packages/a", "a/${configDir}"),
            ("packages/a", "file:///a"),
            ("packages/a", "C:/a"),
            ("packages/a", "file:../../../a"),
            ("packages/a", "https://example.invalid/a"),
            ("packages/a", "../../.git"),
            ("packages/a", "../../.git/a"),
            ("packages/a", "../../.GIT/a"),
            ("packages/a", "a/.Git/b"),
            ("packages/a", "../../.g*/a"),
            ("packages/a", "../../.gi?/a"),
            ("packages/a", "../../.*"),
            (".git/a", "b"),
        ] {
            assert!(wrong_path(folder, value).is_some(), "{folder:?} {value:?}");
        }
    }

    #[test]
    fn a_relative_path_is_inside_without_a_git_part_or_a_way_up() {
        for path in ["a/b", "", ".github/a", "./a"] {
            assert!(is_inside(Path::new(path)), "{path}");
        }
        for path in ["../a", "/a", ".git", ".git/a", "a/.GIT/b", "a/../b"] {
            assert!(!is_inside(Path::new(path)), "{path}");
        }
    }
}
