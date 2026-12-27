//! Rule `key-stands-twice`: an object of a JSON file holds each key one time.

use crate::code::{self, below, children, field};
use crate::json_tree::Json;
use ast_grep_language::{LanguageExt as _, SupportLang};
use std::collections::{BTreeMap, BTreeSet};

const TWICE: &str = "key-stands-twice";
/// `package.json` has no comments, so people write them behind this key, several times.
const REMARK: &str = "//";

/// The lines of the keys that one object of a JSON file holds twice. Its reader takes the last one with no word.
pub(super) fn twice(text: &str) -> Vec<(u32, &'static str, String)> {
    // A file with comments is read by its own tool.
    let is_worth_it = serde_json::from_str::<Json>(text).is_ok_and(|whole| holds_twice(&whole));
    let tree = is_worth_it
        .then(|| code::whole(text, &SupportLang::Json.get_ts_language()))
        .flatten();
    let nodes = tree.as_ref().map(|tree| below(tree.root_node()));
    let objects = nodes
        .into_iter()
        .flatten()
        .filter(|node| node.kind() == "object");
    let mut found = Vec::new();
    for object in objects {
        let mut lines: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        let pairs = children(object).into_iter();
        for key in pairs.filter_map(|pair| field(pair, "key")) {
            let name = text.get(key.byte_range()).unwrap_or_default();
            lines.entry(name).or_default().push(super::line(key));
        }
        lines.retain(|name, lines| lines.len() > 1 && name.trim_matches('"') != REMARK);
        for (name, lines) in lines {
            found.extend(lines.into_iter().map(|line| {
                let words = format!(
                    "{name} stands twice in one object, and only the last value counts. Keep one"
                );
                (line, TWICE, words)
            }));
        }
    }
    found
}

fn holds_twice(json: &Json) -> bool {
    match json {
        Json::List(items) => items.iter().any(holds_twice),
        Json::Object(pairs) => {
            let mut seen = BTreeSet::new();
            let mut pairs = pairs.iter();
            pairs.any(|(key, value)| !seen.insert(key) || holds_twice(value))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::twice;

    fn places(text: &str) -> Vec<String> {
        let found = twice(text).into_iter();
        found
            .map(|(line, rule, _)| format!("{line} {rule}"))
            .collect()
    }

    #[test]
    fn a_key_that_stands_twice_in_one_object_is_named() {
        let bad = "{\n  \"a\": 1,\n  \"b\": {\"c\": [1, null, true, 1.5, \"a\"]},\n  \"a\": 2\n}\n";
        let lines = ["2 key-stands-twice", "4 key-stands-twice"];
        assert_eq!(places(bad), lines);
        let nested =
            "{\n  \"home\": {\n    \"t\": 1,\n    \"t\": 2\n  },\n  \"about\": {\"t\": 3}\n}\n";
        assert_eq!(places(nested), ["3 key-stands-twice", "4 key-stands-twice"]);
        let good = [
            "{\"//\": \"one\", \"//\": \"two\"}\n",
            "{\"a\": 1, \"b\": {\"a\": 2}}\n",
            "[{\"a\": 1}, {\"a\": 2}]\n",
            "// words\n{\"a\": 1, \"a\": 2}\n",
        ];
        for text in good {
            assert_eq!(places(text), Vec::<String>::new(), "{text}");
        }
    }
}
