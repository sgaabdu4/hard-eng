//! The actions that workflow files pin, and what their repository says about one.
use super::rule::{Known, Next, Verdict, judge, order};
use super::tree::{Forced, Found, From, Held, Kind, Tree};
use crate::graph::visit;
use crate::host::{Host, is_repo_name};
use crate::packages::unix_seconds;
use crate::stack::find::split;
use ast_grep_language::{LanguageExt, SupportLang};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Range, RangeInclusive};
use tree_sitter::Node;

const FOLDER: &str = ".github/workflows";

/// The value of one `uses:`, as it stands in the text.
struct Use<'a> {
    line: usize,
    /// Where the value and the rest start in the text.
    at: usize,
    rest_at: usize,
    value: &'a str,
    /// The rest of the line behind the value.
    rest: &'a str,
}

pub(crate) fn is_read(file: &str) -> bool {
    let (folder, name) = split(file);
    match name.rsplit_once('.') {
        Some((stem, "yml" | "yaml")) => folder == FOLDER || stem == "action",
        _ => false,
    }
}

pub(super) fn read(tree: &Tree<'_>, found: &mut Found) {
    for file in tree.files.iter().filter(|file| is_read(file)) {
        let text = match tree.text(file) {
            Ok(text) => text,
            Err(why) => {
                found.leave(format!("{file}: it {why}"));
                continue;
            }
        };
        let Some(uses) = uses(&text) else {
            found.leave(format!("{file}: it cannot be read as YAML"));
            continue;
        };
        for one in uses {
            // An action or workflow of the project itself has no version.
            if one.value.starts_with("./") {
                continue;
            }
            match pin(&one) {
                Some((name, commit, tag)) => {
                    found.held.insert(Held {
                        kind: Kind::Action,
                        name: name.to_owned(),
                        file: file.clone(),
                        line: Some(one.line),
                        version: tag.to_owned(),
                        from: From::Host { commit },
                        forced: Forced::default(),
                    });
                }
                None => {
                    found.note(format!("not a full pin {file}:{}: {}", one.line, one.value));
                }
            }
        }
    }
}

pub(super) fn is_commit(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The repository, the commit and the tag of `owner/name/path@<commit> # <tag>`.
fn pin<'a>(one: &Use<'a>) -> Option<(&'a str, String, &'a str)> {
    let (path, commit) = one.value.split_once('@')?;
    let end = path
        .match_indices('/')
        .nth(1)
        .map_or(path.len(), |(at, _)| at);
    let name = path.get(..end).filter(|name| is_repo_name(name))?;
    let note = one.rest.trim_start().strip_prefix('#')?;
    let tag = note.split_whitespace().next()?;
    (is_commit(commit) && order(tag).is_some()).then(|| (name, commit.to_ascii_lowercase(), tag))
}

/// The text with the pins of these repositories at another tag and commit. Nothing but the
/// commit and the tag in the comment changes.
pub(super) fn moved(text: &str, to: &BTreeMap<&str, (&str, &str)>) -> Option<String> {
    let mut moved = text.to_owned();
    for one in uses(text)?.iter().rev() {
        let Some((name, old, tag)) = pin(one) else {
            continue;
        };
        let Some((new_tag, commit)) = to.get(name) else {
            continue;
        };
        if order(tag)? >= order(new_tag)? {
            continue;
        }
        let tag_at = one.rest_at + one.rest.find(tag)?;
        moved.replace_range(tag_at..tag_at + tag.len(), new_tag);
        let commit_at = one.at + one.value.find('@')? + 1;
        moved.replace_range(commit_at..commit_at + old.len(), commit);
    }
    Some(moved)
}

/// The pins that move between two texts of one file, or why the files differ in more.
pub(crate) fn moves(before: &str, after: &str) -> Result<Vec<(String, String, String)>, String> {
    const YAML: &str = "cannot be read as YAML";
    let (old, new) = (uses(before).ok_or(YAML)?, uses(after).ok_or(YAML)?);
    let mut moved = Vec::new();
    let (mut old_rest, mut new_rest) = (before, after);
    for (one, other) in old.iter().zip(&new).rev() {
        if (one.value, one.rest) == (other.value, other.rest) {
            continue;
        }
        let path = |one: &Use<'_>| one.value.split_once('@').map(|(path, _)| path.to_owned());
        let (Some((name, was, from)), Some((_, is, to))) = (pin(one), pin(other)) else {
            return Err("changes an action that has no full pin".into());
        };
        let note = |one: &Use<'_>, tag: &str| one.rest.replacen(tag, "", 1);
        if path(one) != path(other) || note(one, from) != note(other, to) {
            return Err("changes an action or its comment in more than the version".into());
        }
        if (was == is) != (from == to) {
            return Err(format!("moves only the commit or only the tag of {name}"));
        }
        let (Some(low), Some(high)) = (order(from), order(to)) else {
            return Err(format!("has a tag of {name} that the program cannot order"));
        };
        if high <= low || low.is_release() && !high.is_release() {
            return Err(format!(
                "does not move {name} to a higher release, {from} to {to}"
            ));
        }
        let behind = |text: &'_ str, one: &Use<'_>| {
            text.get(one.rest_at + one.rest.len()..).map(str::to_owned)
        };
        if behind(old_rest, one) != behind(new_rest, other) {
            return Err(MORE.into());
        }
        moved.push((name.to_owned(), from.to_owned(), to.to_owned()));
        old_rest = old_rest.get(..one.at).unwrap_or_default();
        new_rest = new_rest.get(..other.at).unwrap_or_default();
    }
    if old.len() != new.len() || old_rest != new_rest {
        return Err(MORE.into());
    }
    moved.reverse();
    Ok(moved)
}

const MORE: &str = "changes more than the version of an action";

/// Each `uses:` of a step or a job. A comment and the text of a script have no place in the tree.
fn uses(text: &str) -> Option<Vec<Use<'_>>> {
    let mut found = Vec::new();
    visit(text, SupportLang::Yaml.get_ts_language(), |node| {
        if is_pair(&node) && key(&node, text) == Some("uses") && is_step(&node, text) {
            let value = node.child_by_field_name("value")?;
            let end = value.end_byte();
            let line = text.get(end..)?.lines().next().unwrap_or_default();
            let rest = line.trim_start_matches([' ', '}', ',']);
            let quoted = text.get(value.byte_range())?;
            let open = quoted.trim_start_matches(['"', '\'']);
            found.push(Use {
                line: value.start_position().row + 1,
                at: end - open.len(),
                rest_at: end + line.len() - rest.len(),
                value: open.trim_end_matches(['"', '\'']),
                rest,
            });
        }
        Some(())
    })?;
    Some(found)
}

/// The steps with an action: its name in small letters, and the lines of the step.
pub(crate) fn steps(text: &str) -> Option<Vec<(String, RangeInclusive<usize>)>> {
    let mut found = Vec::new();
    visit(text, SupportLang::Yaml.get_ts_language(), |node| {
        if is_pair(&node) && key(&node, text) == Some("uses") && is_step(&node, text) {
            let value = text.get(node.child_by_field_name("value")?.byte_range())?;
            let step = node.parent()?;
            let rows = step.start_position().row..=step.end_position().row;
            found.push((value.to_ascii_lowercase(), rows));
        }
        Some(())
    })?;
    Some(found)
}

/// Where the actions and the comments behind them stand in the text. An image of Docker is no action.
pub(crate) fn places(text: &str) -> Option<Vec<Range<usize>>> {
    let uses = uses(text)?;
    let actions = uses
        .iter()
        .filter(|one| !one.value.starts_with("docker://"));
    let places = actions.flat_map(|one| {
        let note = one.rest.find(" #").map(|at| at + 1);
        let note = note.or_else(|| one.rest.starts_with('#').then_some(0));
        let end = one.rest_at + one.rest.len();
        [
            Some(one.at..one.at + one.value.len()),
            note.map(|at| one.rest_at + at..end),
        ]
    });
    Some(places.flatten().collect())
}

fn is_pair(node: &Node<'_>) -> bool {
    matches!(node.kind(), "block_mapping_pair" | "flow_pair")
}

fn key<'a>(pair: &Node<'_>, text: &'a str) -> Option<&'a str> {
    let key = pair.child_by_field_name("key")?;
    Some(text.get(key.byte_range())?.trim_matches(['"', '\'']))
}

/// The names from the top down to the pair, with `[]` for a list.
fn is_step(pair: &Node<'_>, text: &str) -> bool {
    let mut names = Vec::new();
    let mut above = pair.parent();
    while let Some(node) = above {
        if is_pair(&node) {
            names.push(key(&node, text).unwrap_or_default());
        } else if matches!(node.kind(), "block_sequence" | "flow_sequence") {
            names.push("[]");
        }
        above = node.parent();
    }
    names.reverse();
    matches!(
        names.as_slice(),
        ["jobs", _] | ["jobs", _, "steps", "[]"] | ["runs", "steps", "[]"]
    )
}

/// The releases of the repository, and the commits of the tags that the verdict can name.
pub(super) fn ask(host: &Host, repo: &str, held: &[&Held], read: u64) -> Result<Known, String> {
    let mut known = listed(host, repo, "")?;
    let mut tags: BTreeSet<String> = BTreeSet::new();
    for one in held {
        tags.insert(one.version.clone());
        // A hold can come after the refresh, so the release that then counts is asked for too.
        let mut barred = BTreeSet::new();
        for _ in 0..2 {
            let to = match judge(&one.version, &known, &barred, read) {
                Verdict::Due { to, next, .. } => {
                    tags.extend(next.map(|next| next.to));
                    to
                }
                Verdict::Soon(Next { to, .. }) => to,
                _ => break,
            };
            let held = known.releases.get_key_value(&to);
            barred.extend(held.map(|(tag, _)| tag.as_str()));
            tags.insert(to);
        }
    }
    for tag in tags {
        // A tag that went away leaves the pin with nothing to compare.
        if let Some(commit) = host.tag_commit(repo, &tag).map_err(|error| error.0)? {
            known.commits.insert(tag, commit);
        }
    }
    Ok(known)
}

/// The releases by what their tags hold behind the prefix.
pub(super) fn listed(host: &Host, repo: &str, prefix: &str) -> Result<Known, String> {
    let releases = host.releases(repo).map_err(|error| error.0)?;
    let version = |tag: &str| tag.strip_prefix(prefix).map(str::to_owned);
    let stable = releases
        .into_iter()
        .filter(|one| !one.draft && !one.prerelease)
        .filter_map(|one| {
            let version = version(&one.tag_name)?;
            let at = one.published_at.as_deref().and_then(unix_seconds);
            order(&version)
                .is_some_and(|order| order.is_release())
                .then(|| (version, at.and_then(|at| u64::try_from(at).ok())))
        });
    let releases: BTreeMap<_, _> = stable.collect();
    if releases.is_empty() {
        return Err("no release is known".into());
    }
    let latest = host.latest_release(repo).map_err(|error| error.0)?;
    Ok(Known {
        releases,
        latest: version(&latest.tag_name),
        ..Known::default()
    })
}
