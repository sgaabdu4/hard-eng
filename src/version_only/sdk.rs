//! The one SDK version of `hard-eng.json`, and the files that have to name the same one.
use super::number::climbs;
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
use std::collections::BTreeSet;

const MANIFEST: &str = "pubspec.yaml";
pub(crate) const NAMES: [&str; 2] = ["flutter", "dart"];

pub(super) fn is_settings(path: &str) -> bool {
    split(path).1 == FILE
}

/// If the file belongs to this folder of a project and can name its SDK: what install writes there, the file of a version
/// manager on the way up or down, or a workflow.
pub(crate) fn is_beside(folder: &str, path: &str) -> bool {
    let mut written = [WORKFLOW, PIPELINE, SCRIPT].into_iter();
    written.any(|name| joined(folder, name) == path)
        || managed(path).is_some_and(|managed| are_nested(folder, managed))
        || manifest(path).is_some_and(|below| is_in(folder, below))
        || actions::is_read(path)
}

/// The folder for which this file of a version manager names the version.
pub(crate) fn managed(path: &str) -> Option<&str> {
    let mut above = MANAGER_FILES
        .into_iter()
        .filter_map(|name| path.strip_suffix(name));
    above.find_map(|above| match above.strip_suffix('/') {
        Some(folder) => Some(folder),
        None => above.is_empty().then_some(""),
    })
}

/// The folder of a `pubspec.yaml`, whose `environment` can name an exact version.
pub(crate) fn manifest(path: &str) -> Option<&str> {
    let (folder, name) = split(path);
    (name == MANIFEST).then_some(folder)
}

/// If one of the folders is the other one or holds it.
pub(crate) fn are_nested(one: &str, other: &str) -> bool {
    is_in(one, other) || is_in(other, one)
}

pub(crate) fn is_in(folder: &str, inner: &str) -> bool {
    folder.is_empty()
        || inner
            .strip_prefix(folder)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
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

/// One line in parts. The flag marks what no move of an SDK changes: an action with its comment, an image
/// with its digest, and prose.
struct Line<'a> {
    parts: Vec<(&'a str, bool)>,
    /// The words that can name the SDK, in small letters.
    names: String,
    /// What names it for each number of the line, whatever stands before that.
    whole: String,
}

fn lines<'a>(path: &str, text: &'a str) -> Option<Vec<Line<'a>>> {
    let is_workflow = actions::is_read(path);
    let (kept, steps) = if is_workflow {
        (actions::places(text)?, actions::steps(text)?)
    } else {
        (Vec::new(), Vec::new())
    };
    let is_manifest = split(path).1 == MANIFEST;
    // Each byte of a file of install is that of the template with the new version.
    let is_written = !pin::is_changed(text);
    let (mut at, mut is_environment) = (0, false);
    let lines = text.split_inclusive('\n').enumerate().map(|(row, line)| {
        let end = at + line.len();
        let word = line.trim_start_matches([' ', '-', '{', '"', '\'']);
        let key = word
            .split(':')
            .next()
            .unwrap_or_default()
            .trim_end_matches(['"', '\'']);
        if is_manifest && !line.starts_with([' ', '#', '\n', '\r']) {
            is_environment = key == "environment";
        }
        // A range such as `^3.10.0` is what the package allows, and no version in use.
        let is_exact = || {
            let value = word.split_once(':').map_or("", |(_, value)| value);
            let value = value.split('#').next().unwrap_or_default().trim();
            is_release(value.trim_matches(['"', '\'']))
        };
        // A runtime takes the digest of an image, and the version beside it is only text.
        let is_kept = line.contains("@sha256:")
            || is_manifest && !(is_environment && ["flutter", "sdk"].contains(&key) && is_exact())
            || !is_written && line.trim_start().starts_with('#');
        let mut parts = Vec::new();
        for place in kept.iter().filter(|_| !is_kept) {
            let (from, to) = (place.start.max(at), place.end.min(end));
            if from < to {
                parts.push((text.get(at..from)?, false));
                parts.push((text.get(from..to)?, true));
                at = to;
            }
        }
        parts.push((text.get(at..end)?, is_kept));
        at = end;
        let names = line.to_ascii_lowercase();
        let mut whole = if is_written {
            names.clone()
        } else {
            String::new()
        };
        if is_manifest && key == "sdk" {
            whole.push_str("dart");
        }
        // `sdk: 3.10.0` of `dart-lang/setup-dart` names its SDK by the action alone.
        if ["sdk", "version"].contains(&key) {
            let of_step = steps.iter().filter(|(_, rows)| rows.contains(&row));
            whole.extend(of_step.map(|(action, _)| action.as_str()));
        }
        Some(Line {
            parts,
            names,
            whole,
        })
    });
    lines.collect()
}

/// Words that say nothing about which tool a number is for, as in `ref: 3.10.0`.
const OPEN: [&str; 14] = [
    "branch", "channel", "default", "ref", "release", "sdk", "stable", "tag", "v", "value", "ver",
    "version", "versions", "with",
];
/// What can stand behind the name of an SDK in the name of its version or its archive.
const TAILS: [&str; 11] = [
    "arm64",
    "git",
    "linux",
    "macos",
    "sdk",
    "sdkversion",
    "stable",
    "ver",
    "version",
    "versions",
    "x64",
];
const ADDS: [&str; 3] = ["activate", "add", "install"];

/// If the word is the name of the SDK itself, and not of a package such as `flutter_bloc`.
fn is_sdk(word: &str, name: &str) -> bool {
    let word = word.rsplit('/').next().unwrap_or_default();
    let mut rest = word.rsplitn(2, name);
    let behind = rest.next().unwrap_or_default();
    let mut behind = behind.split(['-', '_', '.']);
    rest.next().is_some() && behind.all(|part| part.is_empty() || TAILS.contains(&part))
}

/// If the number behind `before` is the one of another tool on the line of this SDK. `before` is in small letters.
fn is_of_another(before: &str, name: &str) -> bool {
    let before = before.trim_end_matches([' ', '"', '\'', '^', '[']);
    let signs = ['@', ':', '=', '<', '>', '~', '!'];
    if before.ends_with(signs) {
        let at = before.trim_end_matches(|sign| signs.contains(&sign) || " \"'".contains(sign));
        let is_part = |sign: char| sign.is_ascii_alphanumeric() || "-_./".contains(sign);
        let word = at.rsplit(|sign| !is_part(sign)).next().unwrap_or_default();
        let mut parts = word.split(['-', '_']);
        let is_open = parts.all(|part| part.is_empty() || OPEN.contains(&part));
        return !is_open && !is_sdk(word, name);
    }
    let command = before.rsplit(['&', ';', '|']).next().unwrap_or_default();
    let mut words = command.split_whitespace();
    let is_added = words.any(|word| ADDS.contains(&word));
    let added = words.find(|word| !word.starts_with('-'));
    is_added && added.is_some_and(|word| !is_sdk(word, name))
}

/// The line with the new version of each SDK that it names. The number of another tool stays, because it can be the same.
fn line_moved(line: &Line<'_>, sdks: &[&Moved]) -> String {
    let mut at = 0;
    let part_moved = |(part, is_kept): &(&str, bool)| {
        let start = at;
        at += part.len();
        let mut found: Vec<(usize, &Moved)> = Vec::new();
        for sdk in sdks.iter().filter(|_| !is_kept) {
            let (name, from, _) = *sdk;
            let named = places(part, from).filter(|place| {
                let before = line.names.get(..start + place).unwrap_or_default();
                line.whole.contains(name)
                    || line.names.contains(name) && !is_of_another(before, name)
            });
            found.extend(named.map(|place| (place, *sdk)));
        }
        found.sort();
        let (mut new, mut done) = (String::new(), 0);
        for (place, (_, from, to)) in found {
            if let Some(between) = part.get(done..place) {
                new.push_str(between);
                new.push_str(to);
                done = place + from.len();
            }
        }
        new + part.get(done..).unwrap_or_default()
    };
    line.parts.iter().map(part_moved).collect()
}

/// The text with the new version on each line that names the SDK, or none for a workflow that cannot be read. The first
/// line of a file of install is written again for its new text.
pub(crate) fn moved(path: &str, text: &str, sdk: &Moved) -> Option<String> {
    let lines = lines(path, text)?;
    let new: String = lines.iter().map(|line| line_moved(line, &[sdk])).collect();
    Some(match new.split_once('\n') {
        Some((_, body)) if new != text && !pin::is_changed(text) => {
            format!("{}\n{body}", pin::stamp(body))
        }
        _ => new,
    })
}

/// The moves of `sdks` that make the new text of the old one, or none when they do not. Two projects can move the same old
/// version to different new ones, so each line is judged by itself.
pub(super) fn all_moved(
    path: &str,
    (old, new): (&str, &str),
    sdks: &[&Moved],
) -> Option<Vec<Moved>> {
    let new_lines: Vec<&str> = new.split_inclusive('\n').collect();
    let old_lines = lines(path, old)?;
    if old_lines.len() != new_lines.len() {
        return None;
    }
    let is_stamped = !pin::is_changed(old);
    if is_stamped && pin::is_changed(new) {
        return None;
    }
    let mut ways: Vec<Vec<&Moved>> = sdks.iter().map(|one| vec![*one]).collect();
    for one in sdks {
        let others = sdks.iter().filter(|other| other.0 != one.0);
        ways.extend(others.map(|other| vec![*one, *other]));
    }
    let mut all = BTreeSet::new();
    let pairs = old_lines.iter().zip(new_lines);
    for (line, new) in pairs.skip(usize::from(is_stamped)) {
        if line.parts.iter().map(|(part, _)| *part).collect::<String>() == new {
            continue;
        }
        let way = ways.iter().find(|way| line_moved(line, way) == new)?;
        all.extend(way.iter().map(|one| (*one).clone()));
    }
    (!all.is_empty()).then(|| all.into_iter().collect())
}

/// If the text holds this whole version, and not as a part of a longer one.
pub(crate) fn names(text: &str, version: &str) -> bool {
    places(text, version).next().is_some()
}

/// Where the text holds the whole version.
fn places<'a>(text: &'a str, version: &'a str) -> impl Iterator<Item = usize> + 'a {
    let is_whole = move |at: &usize| {
        let before = text.get(..*at).unwrap_or_default();
        let after = text.get(at + version.len()..).unwrap_or_default();
        let is_part = |sign: char| sign.is_ascii_alphanumeric() || sign == '+';
        let goes_on = after
            .strip_prefix('.')
            .is_some_and(|rest| rest.starts_with(is_part));
        !before.ends_with(|sign| is_part(sign) || sign == '.')
            && !after.starts_with(is_part)
            && !goes_on
    };
    text.match_indices(version)
        .map(|(at, _)| at)
        .filter(is_whole)
}
