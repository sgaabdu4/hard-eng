//! The one SDK version of `hard-eng.json`, and the files that have to name the same one.
use super::number::{Version, climbs};
use super::tables::Moved;
use super::{actions, joined};
use crate::flutter_version::MANAGER_FILES;
use crate::install::gitlab::{PIPELINE, SCRIPT};
use crate::install::pin;
use crate::jobs::WORKFLOW;
use crate::plain::Object;
use crate::project::{FILE, is_release};
use crate::stack::find::split;
use serde_json::Value;

pub(crate) const NAMES: [&str; 2] = ["flutter", "dart"];

pub(super) fn is_settings(path: &str) -> bool {
    split(path).1 == FILE
}

/// If the file belongs to this folder of a project and can name its SDK: what install writes there, the
/// file of a version manager, or a workflow.
pub(crate) fn is_beside(folder: &str, path: &str) -> bool {
    let written = [WORKFLOW, PIPELINE, SCRIPT];
    let mut names = written.into_iter().chain(MANAGER_FILES);
    names.any(|name| joined(folder, name) == path) || actions::is_read(path)
}

/// If the file can only be judged beside the settings of its project.
pub(super) fn is_follower(path: &str) -> bool {
    let names = [PIPELINE, SCRIPT].into_iter().chain(MANAGER_FILES);
    let mut above = names.filter_map(|name| path.strip_suffix(name));
    above.any(|above| above.is_empty() || above.ends_with('/'))
}

/// The exact version that the settings name for this SDK.
pub(crate) fn version<'a>(settings: &'a Object, name: &str) -> Option<&'a str> {
    let version = settings.get(name)?.as_str()?;
    is_release(version).then_some(version)
}

pub(super) fn settings(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let mut moved = Vec::new();
    let (mut old_rest, mut new_rest) = (old.clone(), new.clone());
    for name in NAMES {
        let (was, is): (Option<Value>, Option<Value>) =
            (old_rest.remove(name), new_rest.remove(name));
        if was == is {
            continue;
        }
        let (Some(from), Some(to)) = (version(old, name), version(new, name)) else {
            return Err(format!("changes {name} in more than its exact version"));
        };
        climbs(from, to).map_err(|why| format!("{name} {why}"))?;
        moved.push((name.to_owned(), from.to_owned(), to.to_owned()));
    }
    if old_rest != new_rest {
        return Err("changes more than the version of the SDK".into());
    }
    Ok(moved)
}

/// The text with the new version on each line that names the SDK. A line of another tool stays, because it can have the
/// same number, and so does the comment behind the pin of an action. The first line of a file of install is written again
/// for its new text.
pub(crate) fn moved(text: &str, (name, from, to): (&str, &str, &str)) -> String {
    let lines = text.split_inclusive('\n').map(|line| {
        let step = line.trim_start_matches(['-', ' ', '"']);
        let is_action = ["uses:", "uses\":"].iter().any(|key| step.starts_with(key))
            && !step.contains("docker://");
        if line.to_ascii_lowercase().contains(name) && !is_action {
            replaced(line, from, to)
        } else {
            line.to_owned()
        }
    });
    let new: String = lines.collect();
    match new.split_once('\n') {
        Some((_, body)) if new != text && !pin::is_changed(text) => {
            format!("{}\n{body}", pin::stamp(body))
        }
        _ => new,
    }
}

/// The moves of `sdks` that make the new text of the old one, or none when they do not. The highest old version goes
/// first, so that no move takes the new version of another one.
pub(super) fn all_moved((old, new): (&str, &str), sdks: &[&Moved]) -> Option<Vec<Moved>> {
    let mut sdks = sdks.to_vec();
    sdks.sort_by_key(|(_, from, _)| std::cmp::Reverse(Version::read(from)));
    let (mut text, mut all) = (old.to_owned(), Vec::new());
    for one in sdks {
        let (name, from, to) = one;
        let next = moved(&text, (name, from, to));
        if next != text {
            all.push(one.clone());
            text = next;
        }
    }
    (!all.is_empty() && text == new).then_some(all)
}

/// If the text holds this whole version, and not as a part of a longer one.
pub(crate) fn names(text: &str, version: &str) -> bool {
    next(text, version).is_some()
}

fn next(text: &str, version: &str) -> Option<usize> {
    text.match_indices(version).map(|(at, _)| at).find(|at| {
        let before = text.get(..*at).unwrap_or_default();
        let after = text.get(at + version.len()..).unwrap_or_default();
        let is_part = |sign: char| sign.is_ascii_alphanumeric() || sign == '+';
        let goes_on = after
            .strip_prefix('.')
            .is_some_and(|rest| rest.starts_with(is_part));
        !before.ends_with(|sign| is_part(sign) || sign == '.')
            && !after.starts_with(is_part)
            && !goes_on
    })
}

fn replaced(line: &str, from: &str, to: &str) -> String {
    let mut new = String::new();
    let mut rest = line;
    while let Some(at) = next(rest, from) {
        new.push_str(rest.get(..at).unwrap_or_default());
        new.push_str(to);
        rest = rest.get(at + from.len()..).unwrap_or_default();
    }
    new + rest
}
