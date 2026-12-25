//! The commits of a branch that other people pushed, so that a session is not blocked for them.
use crate::git;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The newest commit after `base` that came to this clone from a remote, with only such commits
/// between the two. None when the first commit after `base` is of this clone, or when that is not
/// known. What this clone pushed since `since` is its own work, and so is each commit that this
/// checkout made since then.
pub(crate) fn newest(root: &Path, base: &str, head: &str, since: u64) -> Option<String> {
    if base == head {
        return None;
    }
    let after = |held: &[String]| -> Option<Vec<String>> {
        let mut args = vec!["rev-list", "--first-parent", head, "--not", base];
        args.extend(held.iter().map(String::as_str));
        lines(root, &args)
    };
    let mut chain = after(&[])?;
    chain.reverse();
    let refs = lines(
        root,
        &[
            "for-each-ref",
            "--format=%(objectname) %(refname) %(symref)",
            "--contains",
            chain.first()?,
            "refs/remotes",
        ],
    )?;
    let mut held: BTreeMap<&str, Option<String>> = refs
        .iter()
        .filter_map(|line| line.trim_end().split_once(' '))
        .filter(|(_, name)| !name.contains(' '))
        .map(|(commit, name)| (name, Some(commit.to_owned())))
        .collect();
    // With no reflog a push of this clone cannot be told from a fetch.
    if held.is_empty() || !has_reflogs(root)? {
        return None;
    }
    let names: Vec<&str> = held.keys().copied().collect();
    let moves = moves(root, &names)?;
    for name in names {
        if let Some(before) = before_push(&moves, name, since) {
            held.insert(name, before);
        }
    }
    let made: BTreeSet<&str> = moves
        .iter()
        .filter(|one| one.name == "HEAD" && one.at >= since && !only_moves(&one.how))
        .map(|one| one.commit.as_str())
        .collect();
    let held: Vec<String> = held.into_values().flatten().collect();
    let own: BTreeSet<String> = after(&held)?.into_iter().collect();
    let of_others = chain
        .into_iter()
        .take_while(|commit| !own.contains(commit) && !made.contains(commit.as_str()));
    let found = of_others.last()?;
    // A merge of the base can bring commits that the found one does not hold.
    let follows = git::merge_base(root, base, &found).is_ok_and(|both| both == base);
    follows.then_some(found)
}

/// One step of a reflog.
struct Move {
    name: String,
    commit: String,
    at: u64,
    how: String,
}

/// The steps of HEAD and of each named branch, the newest of a name first. A branch with no reflog
/// has none.
fn moves(root: &Path, names: &[&str]) -> Option<Vec<Move>> {
    let form = "--format=%H%x00%gD%x00%gs";
    let args = ["reflog", "show", "--date=unix", form, "HEAD"];
    let found = lines(root, &[&args, names, &["--"]].concat())?;
    let read = |line: &String| {
        let mut parts = line.splitn(3, '\0');
        let (commit, at, how) = (parts.next()?, parts.next()?, parts.next()?);
        let (name, at) = at.strip_suffix('}')?.rsplit_once("@{")?;
        Some(Move {
            name: name.to_owned(),
            commit: commit.to_owned(),
            at: at.parse().ok()?,
            how: how.to_owned(),
        })
    };
    found.iter().map(read).collect()
}

/// Where a remote branch stood before the first push of this clone since `since`: the inner value is
/// none when that push made the branch, and the outer one when there was no push.
fn before_push(moves: &[Move], name: &str, since: u64) -> Option<Option<String>> {
    let is_push = |one: &Move| one.how == "update by push" && one.at >= since;
    let mut oldest = moves.iter().filter(|one| one.name == name).rev();
    let mut before = None;
    let push = oldest.find(|one| {
        let found = is_push(one);
        if !found {
            before = Some(one.commit.clone());
        }
        found
    });
    push.map(|_| before)
}

/// Whether a step of HEAD only went to a commit that was there. Any other word counts as a new one.
fn only_moves(how: &str) -> bool {
    let starts = ["checkout: ", "reset: ", "clone: ", "rebase (start)"];
    starts.iter().any(|start| how.starts_with(start)) || how.ends_with(": Fast-forward")
}

fn has_reflogs(root: &Path) -> Option<bool> {
    let set = git::setting(root, "core.logAllRefUpdates").ok()?;
    Some(set.is_none_or(|value| ["true", "always"].contains(&&*value.to_lowercase())))
}

fn lines(root: &Path, args: &[&str]) -> Option<Vec<String>> {
    let output = git::fed(root, args, "").ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let found = text.lines().map(str::to_owned).collect();
    output.status.success().then_some(found)
}
