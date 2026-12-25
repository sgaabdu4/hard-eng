//! What the text of a Swift file is.

use crate::git;
use crate::tools::sha256_hex;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The files that `flutter create` writes.
const NAMES: [&str; 4] = [
    "AppDelegate.swift",
    "SceneDelegate.swift",
    "MainFlutterWindow.swift",
    "RunnerTests.swift",
];
/// Those files in each released Flutter so far, by the start of the digest of their code.
const RELEASED: [&str; 16] = [
    "1eff988992eb32b0",
    "25fb1e3fb54302ea",
    "6251df1a8fde5169",
    "6928c708042f490b",
    "815cfc0b59f4cb43",
    "86f43c5b2d1d3c55",
    "968d685a6b01ce2a",
    "9f5a4831570b4f04",
    "a4d2c4a98ede38d7",
    "a73afd9acac29914",
    "bf11566752275639",
    "c0d7b928e905c1bc",
    "d71330b02bace6a0",
    "dfb836aa6951c81d",
    "e5fecc57b992ed4a",
    "f22e19fc036a16ef",
];

/// Takes out each part from `open` to `close`, over lines too.
fn without(text: &str, open: &str, close: &str) -> String {
    let mut left = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(open) {
        left.push_str(before);
        let Some((_, after)) = after.split_once(close) else {
            left.push_str(open);
            left.push_str(after);
            return left;
        };
        rest = after;
    }
    left + rest
}

/// The text without comments.
pub(super) fn code(text: &str) -> String {
    let text = without(text, "/*", "*/");
    let lines = text
        .lines()
        .map(|line| line.split_once("//").map_or(line, |(code, _)| code));
    lines.collect::<Vec<_>>().join("\n")
}

fn fingerprint(text: &str) -> String {
    let code: String = code(text).split_whitespace().collect();
    let digest = sha256_hex(code.as_bytes());
    digest.get(..16).unwrap_or(&digest).to_owned()
}

/// A template of Flutter as it looks in an app that is no plugin.
fn plain_app(template: &str) -> String {
    let mut text = template.to_owned();
    while let Some((before, rest)) = text.split_once("{{^") {
        let Some((name, rest)) = rest.split_once("}}") else {
            break;
        };
        let Some((kept, after)) = rest.split_once(&format!("{{{{/{name}}}}}")) else {
            break;
        };
        text = format!("{before}{kept}{after}");
    }
    while let Some((before, rest)) = text.split_once("{{#") {
        let Some((name, rest)) = rest.split_once("}}") else {
            break;
        };
        let Some((_, after)) = rest.split_once(&format!("{{{{/{name}}}}}")) else {
            break;
        };
        text = format!("{before}{after}");
    }
    text
}

/// The digests of the files that the Flutter at this place writes, which can be newer than the list above.
pub(super) fn installed(flutter: &Path) -> BTreeSet<String> {
    let templates = flutter.join("packages/flutter_tools/templates");
    let mut found = BTreeSet::new();
    let mut folders = vec![(templates, 0)];
    while let Some((folder, depth)) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_str().unwrap_or_default();
            if path.is_dir() && depth < 4 && (depth > 0 || name.starts_with("app")) {
                folders.push((path, depth + 1));
            } else if NAMES.contains(&name.trim_end_matches(".tmpl"))
                && let Ok(text) = fs::read_to_string(&path)
            {
                found.insert(fingerprint(&plain_app(&text)));
            }
        }
    }
    found
}

/// Whether `flutter create` wrote this file and nobody changed its code.
pub(super) fn is_starter(root: &Path, path: &str, more: &BTreeSet<String>) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let text = git::read_project_file(root, path).and_then(|bytes| String::from_utf8(bytes).ok());
    NAMES.contains(&name)
        && text.is_some_and(|text| {
            let own = fingerprint(&text);
            RELEASED.contains(&own.as_str()) || more.contains(&own)
        })
}

/// Whether the file holds something that runs. One with types or protocols alone is in no coverage report.
pub(super) fn runs(text: &str) -> bool {
    let code = code(text);
    let mut words = code.split(|c: char| !c.is_alphanumeric() && c != '_');
    let has = |wanted: &[&str]| {
        let mut words = code.split(|c: char| !c.is_alphanumeric() && c != '_');
        words.any(|word| wanted.contains(&word))
    };
    let is_type = has(&["class", "struct", "enum", "extension", "actor"]);
    let is_function =
        words.any(|word| ["func", "init", "deinit", "subscript", "body"].contains(&word));
    is_function && (is_type || !has(&["protocol"]))
}
