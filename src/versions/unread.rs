//! The files that hold versions and that no reader here understands. Each is named.
use super::tree::{Found, Tree};
use crate::version_only::split;
use crate::work::has_modules_folder;
use std::collections::BTreeMap;

const NAMED: usize = 10;

fn kind(file: &str) -> Option<&'static str> {
    let name = split(file).1;
    let is_requirements = name.starts_with("requirements") && name.ends_with(".txt");
    Some(match name {
        "Cargo.toml" => "Rust",
        "pyproject.toml" => "Python",
        _ if is_requirements => "Python",
        "deno.json" | "deno.jsonc" => "Deno",
        ".gitlab-ci.yml" => "includes of GitLab",
        _ => return None,
    })
}

pub(super) fn read(tree: &Tree<'_>, found: &mut Found) {
    let mut kinds: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for file in tree.files.iter().filter(|file| !has_modules_folder(file)) {
        if let Some(kind) = kind(file) {
            kinds.entry(kind).or_default().push(file);
        }
    }
    for (kind, files) in kinds {
        found.leave(format!("{}: no reader for {kind}", named(&files)));
    }
}

/// The first of these files, and how many more there are.
pub(super) fn named(files: &[&str]) -> String {
    let (shown, more) = files.split_at(files.len().min(NAMED));
    let end = match more.len() {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    format!("{}{end}", shown.join(", "))
}
