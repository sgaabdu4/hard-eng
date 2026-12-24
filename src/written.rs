use crate::key::{Disk, Unnamed};
use crate::work::has_modules_folder;
use crate::{git, plain, tsc};
use std::path::{Path, PathBuf};

/// What changed on the disk while the tests ran.
pub(crate) enum Moved {
    Nothing,
    /// Only files that Git ignores and that no kind, settings file or link makes an input.
    Output(String),
    Input(String),
    Refused(Unnamed),
}

impl Moved {
    pub(crate) fn refusal(&self) -> Option<Vec<String>> {
        let first = match self {
            Self::Nothing | Self::Output(_) => return None,
            Self::Input(what) => format!(
                "{} changed during the run, and verify reads it, so nothing was stored, no record was written and no result is given",
                plain::one_line(what)
            ),
            Self::Refused(cause) => format!(
                "the project files changed during the run and are refused now, so nothing was stored, no record was written and no result is given: {}. {}",
                plain::one_line(&cause.0),
                cause.1.step()
            ),
        };
        let next = "Next step: finish the edit, then run hard-eng verify again.";
        Some(vec![first, next.to_owned()])
    }
}

const TOOL_CACHES: [&str; 3] = [".cache", ".vite", ".vite-temp"];

/// An input by its own path: a source file, a settings file or an installed file.
fn is_input(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let name = path.rsplit('/').next().unwrap_or(&path);
    let is_setting = [".env", "tsconfig", "jsconfig"]
        .iter()
        .any(|start| name.starts_with(start))
        || ["package.json", "bunfig.toml", ".npmrc"].contains(&name);
    let mut parts = path.split('/').skip_while(|part| *part != "node_modules");
    let is_cache = parts.nth(1).is_some_and(|part| TOOL_CACHES.contains(&part));
    is_setting || tsc::is_source(&path) || has_modules_folder(&path) && !is_cache
}

pub(crate) fn judge(top: &Path, before: &Disk, after: &Disk, may_be_output: bool) -> Moved {
    let changed = before.differences(after);
    let ignored = git::ignored(top, &changed);
    let mut read: Vec<PathBuf> = Vec::new();
    for disk in [before, after] {
        let (settings, links) = disk.named();
        let links = links.filter(|link| is_input(link) || settings.contains(*link));
        for path in settings.iter().map(String::as_str).chain(links) {
            read.push(top.join(path));
            read.extend(top.join(path).canonicalize());
        }
    }
    read.sort();
    read.dedup();
    let is_read = |path: &str| read.binary_search(&top.join(path)).is_ok();
    let is_output = |path: &str, is_folder: bool| {
        if is_input(path) || is_read(path) {
            return false;
        }
        let below = format!("{path}/");
        ignored.contains(path)
            || is_folder
                && ignored
                    .range(below.clone()..)
                    .next()
                    .is_some_and(|one| one.starts_with(&below))
    };
    if let Some((path, _)) = changed
        .iter()
        .find(|(path, folder)| !is_output(path, *folder))
    {
        return Moved::Input(path.clone());
    }
    let files: Vec<&String> = changed
        .iter()
        .filter(|one| !one.1)
        .map(|one| &one.0)
        .collect();
    match (files.first(), changed.first()) {
        (Some(first), _) if may_be_output => {
            let s = if files.len() == 1 { "" } else { "s" };
            let (count, first) = (files.len(), plain::one_line(first));
            Moved::Output(format!(
                "the run wrote {count} ignored file{s}, first {first}"
            ))
        }
        (None, Some((first, _))) if may_be_output => Moved::Output(format!(
            "the run made or removed ignored folders, first {}",
            plain::one_line(first)
        )),
        (_, Some((first, _))) => Moved::Input(first.clone()),
        (_, None) => Moved::Input("a tool or a setting".to_owned()),
    }
}
