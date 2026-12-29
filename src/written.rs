use crate::key::{Disk, Unnamed};
use crate::work::has_modules_folder;
use crate::{git, plain, tsc};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What the stop of each job begins with.
pub(crate) const STOPPED: &str = ": a file changed during the run, so no record was written";

/// The first line of a job that stopped because of this file.
pub(crate) fn stopped(job: &str, file: Option<&str>) -> String {
    let named = file.map(|file| format!(": {}", plain::one_line(file)));
    format!("{job}{STOPPED}{}", named.unwrap_or_default())
}

/// What changed on the disk while the tests ran.
pub(crate) enum Moved {
    Nothing,
    /// Only files that Git ignores and that no kind, settings file or link makes an input.
    Output(String),
    Input(String),
    /// A file that Git holds or would hold.
    Edited(String),
    Refused(Unnamed),
}

impl Moved {
    pub(crate) fn refusal(&self) -> Option<Vec<String>> {
        let first = match self {
            Self::Nothing | Self::Output(_) => return None,
            Self::Input(what) if what.split('/').any(|part| part == "__snapshots__") => {
                return Some(vec![
                    format!(
                        "a test asks for a snapshot that is not in the project yet, and its run made {}, so nothing was stored, no record was written and no result is given",
                        plain::one_line(what)
                    ),
                    "Next step: write the snapshot with `bun test <the test file>`, read it, and keep it with the test. Then run hard-eng verify again.".to_owned(),
                ]);
            }
            Self::Input(what) | Self::Edited(what) => format!(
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
    is_input_of(path, None)
}

/// The same, where the only job that reads ignored source files named each file that it read.
fn is_input_of(path: &str, read: Option<&BTreeSet<String>>) -> bool {
    let is_read = read.is_none_or(|read| read.contains(path));
    let path = path.to_ascii_lowercase();
    let name = path.rsplit('/').next().unwrap_or(&path);
    let is_setting = !name.ends_with(".tsbuildinfo")
        && [".env", "tsconfig", "jsconfig"]
            .iter()
            .any(|start| name.starts_with(start))
        || ["package.json", "bunfig.toml", ".npmrc"].contains(&name);
    let mut parts = path.split('/').skip_while(|part| *part != "node_modules");
    let is_cache = parts.nth(1).is_some_and(|part| TOOL_CACHES.contains(&part));
    is_setting || is_read && tsc::is_source(&path) || has_modules_folder(&path) && !is_cache
}

pub(crate) fn judge(top: &Path, before: &Disk, after: &Disk, may_be_output: bool) -> Moved {
    let changed = before.differences(after);
    judge_these(top, (before, after), changed, None, may_be_output)
}

/// What `check` makes of two readings with the same Git tree, one before its first job and one after the last.
pub(crate) enum Look {
    Same,
    /// Only files moved that no job reads, so the results count and are not stored.
    Beside(String),
    /// An input was written and holds its old bytes again, so nobody knows which bytes the jobs saw.
    Back(String),
    /// With the first input that is another one now.
    Changed(Option<String>),
}

/// `read` holds the files that the type job read. Without it each source file counts as read.
pub(crate) fn look(
    top: &Path,
    before: &Disk,
    after: &Disk,
    read: Option<&BTreeSet<String>>,
) -> Look {
    let judged = |changed| judge_these(top, (before, after), changed, read, true);
    let rewritten = before.rewritten(after);
    if !rewritten.is_empty()
        && let Moved::Input(file) = judged(rewritten)
    {
        return Look::Back(file);
    }
    if before.digest() == after.digest() {
        return Look::Same;
    }
    match judged(before.differences(after)) {
        Moved::Output(_) => Look::Beside(
            "a file that Git ignores and that no job reads changed during the run".to_owned(),
        ),
        Moved::Input(file) => Look::Changed(Some(file)),
        _ => Look::Changed(None),
    }
}

fn judge_these(
    top: &Path,
    (before, after): (&Disk, &Disk),
    changed: Vec<(String, bool)>,
    source_read: Option<&BTreeSet<String>>,
    may_be_output: bool,
) -> Moved {
    let ignored = git::ignored(top, &changed);
    let mut read: Vec<PathBuf> = Vec::new();
    let mut installed: BTreeSet<(String, bool)> = BTreeSet::new();
    for disk in [before, after] {
        let (settings, links) = disk.named();
        let links: Vec<&str> = links.collect();
        for link in links.iter().filter(|link| has_modules_folder(link)) {
            let target = top.join(link).canonicalize().ok();
            let inside = target
                .as_deref()
                .and_then(|full| full.strip_prefix(top).ok());
            let below = |folder: &str| {
                let folder = format!("{folder}/");
                changed.iter().any(|(path, _)| path.starts_with(&folder))
            };
            if let Some(folder) = inside
                .and_then(Path::to_str)
                .filter(|folder| below(folder) && !has_modules_folder(folder))
            {
                installed.insert((folder.to_owned(), true));
            }
        }
        let links = links
            .into_iter()
            .filter(|link| is_input(link) || settings.contains(*link));
        for path in settings.iter().map(String::as_str).chain(links) {
            read.push(top.join(path));
            read.extend(top.join(path).canonicalize());
        }
    }
    read.sort();
    read.dedup();
    let installed: Vec<(String, bool)> = installed.into_iter().collect();
    let installed = git::ignored(top, &installed);
    let is_read = |path: &str| {
        [before, after]
            .iter()
            .any(|disk| disk.is_link_to(path, is_input))
            || read.binary_search(&top.join(path)).is_ok()
            || installed
                .iter()
                .any(|folder| Path::new(path).starts_with(folder))
    };
    let is_output = |path: &str, is_folder: bool| {
        if is_input_of(path, source_read) || is_read(path) {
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
