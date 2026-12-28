//! The files that hold versions and that no reader here understands. Each is named.
use super::tree::{Found, Tree};
use crate::plain::first_of;
use crate::stack::find::split;
use crate::work::has_modules_folder;
use std::collections::BTreeMap;

pub(super) const NAMED: usize = 10;

fn kind(file: &str) -> Option<&'static str> {
    let name = split(file).1;
    let is_requirements = name.starts_with("requirements") && name.ends_with(".txt");
    Some(match name {
        "Cargo.toml" => "Rust",
        "pyproject.toml" => "Python",
        _ if is_requirements => "Python",
        "deno.json" | "deno.jsonc" => "Deno",
        "Package.swift" | "Package.resolved" | "Podfile" => "Swift",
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
        let shown = first_of(&files, NAMED);
        found.leave(format!("{shown}: no reader for {kind}"));
    }
}
