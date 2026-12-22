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
    text.replace(char::is_control, " ")
}

pub(crate) fn object(text: &str) -> Result<Object, String> {
    jsonc_parser::parse_to_serde_value(text.trim_start_matches('\u{feff}'), &Default::default())
        .map_err(|why| why.to_string())
}

pub(crate) fn wrong_path(_folder: &str, _value: &str) -> Option<&'static str> {
    None
}

#[cfg(test)]
mod tests {
    use super::{is_inside, object, wrong_path};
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
