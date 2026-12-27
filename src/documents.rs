//! Texts for people that no package owns, such as a README at the top, and the code that can read one.

use crate::covered::project_path;
use crate::graph::folder_of;
use crate::small_change::is_text_for_people;
use crate::{git, graph, tsc};
use std::collections::BTreeSet;
use std::path::Path;

const WALKS: [&str; 8] = [
    "readdir",
    "opendir",
    "Glob(",
    "glob(",
    "fg(",
    "globSync(",
    "globby(",
    "globbySync(",
];
/// The working folder of a test start, and the top of the repository.
const TOPS: [&str; 3] = ["cwd(", "rev-parse", "--show-toplevel"];
const ENDINGS: [&str; 14] = [
    "json", "yml", "yaml", "toml", "sh", "bash", "py", "dart", "html", "css", "mdx", "vue",
    "svelte", "astro",
];

pub(crate) fn is_code(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    tsc::is_source(file) || ending.is_none_or(|ending| ENDINGS.contains(&ending))
}

/// Whether the file is a text for people or a plan (`features/<name>/criteria.json`). Only a file that names it or walks its folder takes it.
pub(crate) fn is_document(root: &Path, path: &str) -> bool {
    is_text_for_people(path) || is_plan(root, path)
}

fn is_plan(root: &Path, path: &str) -> bool {
    let inside = path.strip_prefix("features/");
    let name = inside.and_then(|inside| inside.strip_suffix("/criteria.json"));
    name.is_some_and(|name| !name.contains('/'))
        && git::read_project_file(root, path)
            .and_then(|body| serde_json::from_slice::<serde_json::Value>(&body).ok())
            .is_some_and(|plan| plan["criteria"].is_array() && !plan["schema_version"].is_null())
}

/// Whether the text names the file, or lists or puts together names in a folder that holds it.
pub(crate) fn reads(file: &str, text: &str, target: &str) -> bool {
    let name = target.rsplit('/').next().unwrap_or(target);
    if contains(text, name) || text.contains("ls-files") {
        return true;
    }
    let (stem, ending) = name.rsplit_once('.').unwrap_or((name, ""));
    let is_put_together = ["}.", "\".", "'.", "`."]
        .iter()
        .any(|start| text.contains(&format!("{start}{ending}")));
    let takes = |glob: &str| {
        let end = glob.rsplit('/').next().unwrap_or(glob);
        end.contains(ending) || !end.contains('.') || end.ends_with(".*")
    };
    let walks = || {
        let mut stars = graph::quoted(text)
            .map(|(_, named)| named)
            .filter(|named| named.contains('*'))
            .peekable();
        stars.peek().is_none() || stars.any(takes)
    };
    let walks = WALKS.iter().any(|word| text.contains(word)) && walks();
    if !is_put_together && !walks {
        return false;
    }
    let folders: Vec<&str> = folder_of(target)
        .split('/')
        .filter(|one| !one.is_empty())
        .collect();
    let holds = |(end, named): (usize, &str)| {
        if named == stem || named == "." && walks {
            return true;
        }
        let path = if named == ".." {
            graph::parted(text, end)
        } else {
            let known = named.split(['*', '$', '{']).next();
            known.unwrap_or_default().to_owned()
        };
        let last = path.trim_end_matches('/').rsplit('/').next();
        if last.is_some_and(|last| folders.contains(&last)) {
            return true;
        }
        let after = named
            .split_once("/../")
            .map(|(_, rest)| format!("../{rest}"));
        [Some(path), after].into_iter().flatten().any(|path| {
            path.contains("..")
                && project_path(folder_of(file), &path)
                    .is_some_and(|place| Path::new(target).starts_with(place))
        })
    };
    TOPS.iter().any(|word| text.contains(word)) || graph::quoted(text).any(holds)
}

/// Whether the name stands in the text in small or capital letters, because a Mac finds a file in either case.
fn contains(text: &str, name: &str) -> bool {
    text.contains(name) || text.to_lowercase().contains(&name.to_lowercase())
}

/// Settings of a tool that makes a website of the Markdown files. It finds them by a rule of its own, which no text names.
const SITES: [&str; 8] = [
    "docusaurus.config.",
    "mkdocs.y",
    "_config.yml",
    "book.toml",
    "source.config.",
    "theme.config.",
    "astro.config.",
    "_sidebar.md",
];

fn is_of_a_site(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    SITES.iter().any(|start| name.starts_with(start))
        || file
            .split('/')
            .any(|part| [".vitepress", ".vuepress"].contains(&part))
}

/// The changed paths, where the files that can read a document stand for it when it lies in no package.
pub(crate) fn as_read(
    root: &Path,
    changed: &[String],
    packages: [&BTreeSet<String>; 2],
    listed: &BTreeSet<String>,
) -> Vec<String> {
    let is_free = |path: &str| {
        packages
            .iter()
            .all(|dirs| match graph::owner(dirs.iter(), path) {
                None => true,
                Some(dir) => {
                    dir == graph::ONE_PACKAGE
                        && (!path.contains('/') || path.starts_with("docs/") || is_plan(root, path))
                }
            })
    };
    let is_loose = |path: &&String| is_document(root, path) && is_free(path);
    let (documents, mut kept): (Vec<&String>, Vec<&String>) = changed.iter().partition(is_loose);
    if packages.iter().all(|dirs| dirs.is_empty()) || listed.iter().any(|file| is_of_a_site(file)) {
        return changed.to_vec();
    }
    if !documents.is_empty() {
        let is_in_package = |file: &str| {
            packages
                .iter()
                .any(|dirs| graph::owner(dirs.iter(), file).is_some())
        };
        for file in listed.iter().filter(|file| is_code(file)) {
            if file.starts_with('.') || !file.contains('/') && !is_in_package(file) {
                continue;
            }
            let Some(text) = git::read_project_file(root, file) else {
                continue;
            };
            let is_reader = std::str::from_utf8(&text)
                .is_ok_and(|text| documents.iter().any(|one| reads(file, text, one)));
            if is_reader {
                kept.push(file);
            }
        }
    }
    kept.sort();
    kept.dedup();
    kept.into_iter().cloned().collect()
}
