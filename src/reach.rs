//! Whether a change can reach what the project builds, by who reads each changed file.

use crate::covered::project_path;
use crate::verify::is_counted_test;
use crate::{documents, git, graph, work};
use std::collections::BTreeSet;
use std::path::Path;

/// Folders whose texts agents read.
const OF_AGENTS: [&str; 3] = [".agents/", ".claude/", ".codex/"];

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    /// Only people and agents read what changed.
    Nobody,
    /// Unit tests are all that changed, or that reads what changed.
    Tests,
    /// The first file that can reach what is built, or that reads one that changed.
    Built(String),
}

/// A file of a kind or a place that this program does not know counts as one of the build.
pub(crate) fn of(loaded: &work::Loaded) -> Reach {
    let tests: Vec<&String> = loaded.listed.iter().chain(changed(loaded)).collect();
    let played = loaded.played(tests.into_iter());
    let is_test = |file: &str| {
        let package = graph::owner(loaded.head_packages.iter(), file);
        // Each other runner is one that a script of the project starts.
        let is_for_bun = || {
            let text = loaded.text(file).unwrap_or_default();
            text.contains("\"bun:test\"") || text.contains("'bun:test'")
        };
        is_for_bun()
            && !played.contains(file)
            && package.is_some_and(|dir| is_counted_test(&loaded.root, dir, file))
    };
    let mut reach = Reach::Nobody;
    let mut texts = Vec::new();
    for change in &loaded.changes {
        let path = &change.path;
        if is_test(path) && !change.deleted {
            reach = Reach::Tests;
        } else if !is_text(loaded, path) {
            return Reach::Built(path.clone());
        }
        texts.push(path);
    }
    for file in &loaded.listed {
        // The scripts of the project start no workflow.
        let is_apart = !file.contains('/') && file.to_lowercase().ends_with(".md")
            || [".he/", ".github/"]
                .iter()
                .chain(&OF_AGENTS)
                .any(|dir| file.starts_with(dir));
        if is_apart || texts.contains(&file) {
            continue;
        }
        if texts.iter().any(|one| links_to(&loaded.root, file, one)) {
            return Reach::Built(file.clone());
        }
        if file.to_lowercase().ends_with(".md") {
            continue;
        }
        let Some(body) = git::read_project_file(&loaded.root, file) else {
            continue;
        };
        let Ok(text) = std::str::from_utf8(&body) else {
            continue;
        };
        if texts.iter().any(|one| reads(file, text, one)) {
            if !is_test(file) {
                return Reach::Built(file.clone());
            }
            reach = Reach::Tests;
        }
    }
    reach
}

fn changed(loaded: &work::Loaded) -> impl Iterator<Item = &String> {
    loaded.changes.iter().map(|change| &change.path)
}

/// A text for people or agents, in a place that no package holds.
fn is_text(loaded: &work::Loaded, path: &str) -> bool {
    if documents::is_plan(&loaded.root, path) && path.starts_with("features/") {
        return true;
    }
    let is_near = !path.contains('/')
        || ["docs/", "features/"]
            .iter()
            .chain(&OF_AGENTS)
            .any(|folder| path.starts_with(folder));
    let is_markdown = path.to_lowercase().ends_with(".md");
    let is_in_a_package = |dirs: &BTreeSet<String>| {
        graph::owner(dirs.iter(), path).is_some_and(|dir| dir != graph::ONE_PACKAGE)
    };
    is_near
        && is_markdown
        && ![&loaded.head_packages, &loaded.base_packages]
            .into_iter()
            .any(is_in_a_package)
        && !documents::has_site(&loaded.listed)
}

fn reads(file: &str, text: &str, target: &str) -> bool {
    // An import of a test leaves its ending out.
    if crate::tsc::is_source(target) {
        let last = target.rsplit('/').next().unwrap_or(target);
        let stem = last.rsplit_once('.').map_or(last, |(stem, _)| stem);
        return text.contains(stem) || documents::reads(file, text, target);
    }
    text.contains("*.md")
        || names_folder(text, target)
        || names_start(text, target)
        || documents::reads(file, text, target)
}

/// Whether the text names a folder that holds the file, and no other place in it.
fn names_folder(text: &str, target: &str) -> bool {
    let Some((top, _)) = target.split_once('/') else {
        return false;
    };
    let is_part = |c: char| c.is_alphanumeric() || "_-./".contains(c);
    text.match_indices(top).any(|(at, _)| {
        let before = text.get(..at).and_then(|text| text.chars().next_back());
        let rest = text.get(at..).unwrap_or_default();
        let end = rest.find(|c| !is_part(c)).unwrap_or(rest.len());
        let named = rest.get(..end).unwrap_or_default();
        let named = named.trim_end_matches(['/', '.']);
        !before.is_some_and(|c| c.is_alphanumeric() || "_-".contains(c))
            && Path::new(target).starts_with(named)
    })
}

/// Whether a name in the text starts as that of the file or of a folder of it does, and goes on with a part that only a run knows.
fn names_start(text: &str, target: &str) -> bool {
    let is_open = |c: char| "${*?[".contains(c);
    text.match_indices(is_open).any(|(at, _)| {
        let before = text.get(..at).unwrap_or_default();
        let is_part = |c: char| c.is_alphanumeric() || "_-.".contains(c);
        let start = before.trim_end_matches(is_part).len();
        let (path, start) = before.split_at_checked(start).unwrap_or_default();
        let is_name = start.len() > 1 || !start.is_empty() && path.ends_with('/');
        is_name && target.split('/').any(|part| part.starts_with(start))
    })
}

/// Whether the file is a link to a place that holds the target, or to one that nobody can tell.
fn links_to(root: &Path, file: &str, target: &str) -> bool {
    let is_link = std::fs::symlink_metadata(root.join(file)).is_ok_and(|meta| meta.is_symlink());
    let place = || {
        let named = std::fs::read_link(root.join(file)).ok()?;
        project_path(graph::folder_of(file), named.to_str()?)
    };
    is_link && place().is_none_or(|place| Path::new(target).starts_with(place))
}
