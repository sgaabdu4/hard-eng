//! Copies of a colour that the change takes out of the design. An email, an icon or a manifest cannot read a token, so
//! each holds a copy, and a new brand colour leaves the ones behind that nobody thinks of.

use crate::style::DESIGN;
use crate::test_calls::is_test_file;
use crate::work::{self, Loaded, has_modules_folder};
use crate::{foreign, graph};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const SHEETS: [&str; 5] = [".css", ".scss", ".sass", ".less", ".pcss"];
const COPIES: [&str; 26] = [
    ".astro",
    ".cjs",
    ".css",
    ".dart",
    ".hbs",
    ".html",
    ".js",
    ".json",
    ".jsx",
    ".kt",
    ".less",
    ".mdx",
    ".mjml",
    ".mjs",
    ".plist",
    ".py",
    ".sass",
    ".scss",
    ".svelte",
    ".svg",
    ".swift",
    ".ts",
    ".tsx",
    ".vue",
    ".webmanifest",
    ".xml",
];
const MOST_TOLD: usize = 5;

/// One line for each old colour, with the places that still hold it.
pub(crate) fn lines(loaded: &Loaded) -> Vec<String> {
    let of_design = |path: &str| {
        path.rsplit('/').next() == Some(DESIGN) || SHEETS.iter().any(|end| path.ends_with(end))
    };
    let mut old = BTreeSet::new();
    for change in &loaded.changes {
        if of_design(&change.path) && !foreign::is_foreign(&loaded.root, &change.path) {
            let before = loaded.base_text(&change.path).unwrap_or_default();
            let now = named(&change.path, &loaded.text(&change.path).unwrap_or_default());
            let gone = named(
                &change.path,
                &rewritten(&before, &loaded.text(&change.path).unwrap_or_default()),
            );
            old.extend(gone.difference(&now).cloned());
        }
    }
    // A colour that the change brings into another file has moved there.
    for change in loaded.changes.iter().filter(|change| !change.deleted) {
        if !old.is_empty() && can_hold_a_copy(loaded, &change.path) {
            let had: BTreeSet<String> =
                colours(&loaded.base_text(&change.path).unwrap_or_default())
                    .into_iter()
                    .collect();
            let has = colours(&loaded.text(&change.path).unwrap_or_default());
            for colour in has.iter().filter(|colour| !had.contains(*colour)) {
                old.remove(colour);
            }
        }
    }
    // Black, white and the greys between them stand in each project for other reasons.
    old.retain(|colour| colour.get(..2) != colour.get(2..4) || colour.get(..2) != colour.get(4..));
    for path in loaded.listed.iter().filter(|path| of_design(path)) {
        if old.is_empty() {
            return Vec::new();
        }
        let now = named(path, &loaded.text(path).unwrap_or_default());
        old.retain(|colour| !now.contains(colour));
    }
    if old.is_empty() {
        return Vec::new();
    }
    let mut places: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in loaded
        .listed
        .iter()
        .filter(|path| can_hold_a_copy(loaded, path))
    {
        for (number, line) in loaded.text(path).unwrap_or_default().lines().enumerate() {
            for colour in colours(line).into_iter().filter(|one| old.contains(one)) {
                let place = format!("{path}:{}", number + 1);
                let all = places.entry(colour).or_default();
                if all.last() != Some(&place) {
                    all.push(place);
                }
            }
        }
    }
    let told = places.into_iter().map(|(colour, all)| {
        let shown: Vec<&str> = all.iter().take(MOST_TOLD).map(String::as_str).collect();
        let rest = match all.len().saturating_sub(MOST_TOLD) {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        format!(
            "old colour: the change takes #{colour} out of the design, and a copy still stands in {}{rest}. Give each \
             the new colour, or name the old one in {DESIGN}",
            shown.join(", ")
        )
    });
    let mut told: Vec<String> = told.collect();
    let rest = told.len().saturating_sub(MOST_TOLD);
    told.truncate(MOST_TOLD);
    if rest > 0 {
        told.push(format!("old colour: {rest} more old colours have copies"));
    }
    told
}

fn can_hold_a_copy(loaded: &Loaded, path: &str) -> bool {
    COPIES.iter().any(|end| path.ends_with(end))
        && !is_test_file(path)
        && !has_modules_folder(path)
        && !path.split('/').any(|part| part == "fixtures")
        && !work::has_dot_folder(graph::ONE_PACKAGE, path)
        && !foreign::is_foreign(&loaded.root, path)
}

/// The old text without the tokens that a colour function writes now, such as `#5a2d75` as `oklch(…)`: the colour can be
/// the same.
fn rewritten(before: &str, now: &str) -> String {
    const FUNCTIONS: [&str; 7] = ["color(", "hsl", "hwb(", "lab(", "lch(", "oklab(", "rgb"];
    let token = |part: &str| {
        let (name, value) = part.split_once(':')?;
        let name = name.rsplit("*/").next()?.trim();
        (!name.is_empty()).then(|| (name.to_owned(), value.to_owned()))
    };
    let is_function = |value: &String| FUNCTIONS.iter().any(|name| value.contains(name));
    let written: BTreeSet<String> = now
        .split([';', '{', '}', '\n'])
        .filter_map(token)
        .filter(|(_, value)| is_function(value))
        .map(|(name, _)| name)
        .collect();
    let kept = before.split_inclusive([';', '{', '}', '\n']);
    kept.filter(|part| token(part).is_none_or(|(name, _)| !written.contains(&name)))
        .collect()
}

/// The colours that the design file names, or that a style sheet gives to a token.
fn named(path: &str, text: &str) -> BTreeSet<String> {
    if path.ends_with(DESIGN) {
        return text.lines().flat_map(colours).collect();
    }
    let is_token = |part: &&str| {
        let part = part.rsplit("*/").next().unwrap_or(part).trim_start();
        ["--", "$", "@"].iter().any(|start| part.starts_with(start))
    };
    let parts = text.split([';', '{', '}']);
    parts.filter(is_token).flat_map(colours).collect()
}

/// Each colour of the line as six small digits, where `#2046` is the number of an issue: `#abc`, `#aabbcc`, `#aabbccdd`, and `0xffaabbcc` of Dart.
fn colours(line: &str) -> Vec<String> {
    let digits = |from: usize| -> Option<&str> {
        let rest = line.get(from..)?;
        let end = rest.find(|sign: char| !sign.is_ascii_alphanumeric() && sign != '_');
        let word = rest.get(..end.unwrap_or(rest.len()))?;
        word.bytes()
            .all(|byte| byte.is_ascii_hexdigit())
            .then_some(word)
    };
    let hashed = line.match_indices('#').filter_map(|(at, _)| {
        let word = digits(at + 1)?;
        match word.len() {
            3 | 4 if word.bytes().all(|byte| byte.is_ascii_digit()) => None,
            3 | 4 => Some(word.chars().take(3).flat_map(|one| [one, one]).collect()),
            6 | 8 => word.get(..6).map(str::to_owned),
            _ => None,
        }
    });
    let of_dart = line.match_indices("0x").filter_map(|(at, _)| {
        let word = digits(at + 2)?;
        (word.len() == 8)
            .then(|| word.get(2..))
            .flatten()
            .map(str::to_owned)
    });
    hashed
        .chain(of_dart)
        .map(|colour: String| colour.to_ascii_lowercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{colours, named};

    #[test]
    fn a_colour_is_the_same_one_in_each_way_to_write_it() {
        for (line, want) in [
            ("color: #5A2d75;", vec!["5a2d75"]),
            ("fill=\"#abc\" stroke='#ABCF'", vec!["aabbcc", "aabbcc"]),
            ("background:#5a2d7580", vec!["5a2d75"]),
            ("const Color(0xFF5A2D75)", vec!["5a2d75"]),
            ("href=\"#feedback\" id #12345 0x5a2d75", vec![]),
        ] {
            assert_eq!(colours(line), want, "{line}");
        }
    }

    #[test]
    fn only_a_token_of_a_sheet_names_a_colour_of_the_design() {
        let sheet = "/* one */ :root{--brand:#5a2d75}\n.card { color: #112233; }\n";
        let all: Vec<String> = named("a.css", sheet).into_iter().collect();
        assert_eq!(all, ["5a2d75"]);
        assert_eq!(named("DESIGN.md", sheet).len(), 2);
    }
}
