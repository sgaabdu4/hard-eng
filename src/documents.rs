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

/// The name of a plan, `features/<name>/criteria.json` in any folder.
fn plan_name(path: &str) -> Option<&str> {
    let (folder, name) = path.strip_suffix("/criteria.json")?.rsplit_once('/')?;
    (folder == "features" || folder.ends_with("/features")).then_some(name)
}

/// Whether a pattern as it stands takes no file with this ending: its own end is one plain ending or a list of them, such as `*.{ts,tsx}`.
pub(crate) fn is_foreign(pattern: &str, wanted: &str) -> bool {
    let end = pattern.rsplit('/').next().unwrap_or(pattern);
    let Some((stem, ending)) = end.rsplit_once('.') else {
        return false;
    };
    let list = ending
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'));
    let mut words = list.unwrap_or(ending).split(',');
    let is_plain = |word: &str| !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric());
    !pattern.contains(['$', '\\', '!', '('])
        && !stem.contains(['{', '}', ','])
        && (list.is_some() || !ending.contains(','))
        && words.all(|word| is_plain(word) && word != wanted)
}

/// Whether a text can lead to a plan: by a walk of any folder, by its folder or by its name without an ending.
fn leads_to_plan(text: &str, name: &str) -> bool {
    let mut walks = WALKS.iter().chain(&[".sync(", ".scan"]);
    walks.any(|word| text.contains(word))
        || graph::quoted(text).any(|(_, named)| {
            let mut parts = named
                .split(['/', ' '])
                .skip_while(|part| *part != "features");
            let is_there = parts.next().is_some();
            let next = parts.next().unwrap_or_default();
            named.contains("criteria")
                || is_there
                    && (next.is_empty() || next == name || next.contains(['*', '$', '{', '[', '?']))
        })
}

pub(crate) fn is_plan(root: &Path, path: &str) -> bool {
    plan_name(path).is_some()
        && git::read_project_file(root, path)
            .and_then(|body| serde_json::from_slice::<serde_json::Value>(&body).ok())
            .is_some_and(|plan| plan["criteria"].is_array() && !plan["schema_version"].is_null())
}

pub(crate) fn is_named_as_plan(path: &str) -> bool {
    plan_name(path).is_some()
}

/// Whether the text names the file, or lists or puts together names in a folder that holds it.
pub(crate) fn reads(file: &str, text: &str, target: &str) -> bool {
    let name = target.rsplit('/').next().unwrap_or(target);
    let leads = |plan| leads_to_plan(text, plan);
    if contains(text, name) || text.contains("ls-files") || plan_name(target).is_some_and(leads) {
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
const SITES: [&str; 11] = [
    "eleventy.config.",
    ".eleventy.",
    "gatsby-config.",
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

pub(crate) fn has_site(listed: &BTreeSet<String>) -> bool {
    listed.iter().any(|file| is_of_a_site(file))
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
                    dir == graph::ONE_PACKAGE && (!path.contains('/') || path.starts_with("docs/"))
                }
            })
    };
    let is_document = |path: &&String| is_text_for_people(path) && is_free(path);
    let (documents, mut kept): (Vec<&String>, Vec<&String>) = changed.iter().partition(is_document);
    if packages.iter().all(|dirs| dirs.is_empty()) || has_site(listed) {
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
