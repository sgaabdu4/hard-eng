//! The commits of a branch that other people pushed, so that a session is not blocked for them.
use crate::git;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The newest commit after `base` that came to this clone from a remote, with only such commits
/// between the two. None when the first commit after `base` is of this clone, or when that is not
/// known. What this clone pushed since `since` is its own work, and so is each commit that this
/// checkout made since then, and each merge that brings such a commit.
pub(crate) fn newest(root: &Path, base: &str, head: &str, since: u64) -> Option<String> {
    if base == head {
        return None;
    }
    let graph = Graph::read(root, base, head)?;
    let chain = graph.chain(head);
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
    let is_new = |one: &&Move| one.at >= since;
    let mut of_head = moves.iter().filter(|one| one.name == "HEAD");
    // The session came here somehow, so a reflog that does not say how was emptied.
    of_head.clone().find(is_new)?;
    let mut own: BTreeSet<String> = of_head
        .by_ref()
        .filter(|one| is_new(one) && !only_moves(&one.how))
        .map(|one| one.commit.clone())
        .collect();
    let is_push = |one: &Move| one.how == "update by push";
    let fetched: Vec<&Move> = moves
        .iter()
        .filter(|one| one.name != "HEAD" && !is_push(one))
        .collect();
    for name in names {
        let steps: Vec<&Move> = moves.iter().filter(|one| one.name == name).collect();
        let pushes = steps.iter().enumerate();
        for (at, push) in pushes.filter(|(_, one)| is_new(one) && is_push(one)) {
            let before = steps.get(at + 1).map(|one| one.commit.clone());
            // What another branch brought here earlier is only passed on.
            let earlier = fetched.iter().filter(|one| one.at < push.at);
            let had = before.iter().chain(earlier.map(|one| &one.commit));
            own.extend(graph.brought(&push.commit, had, since));
            // The oldest push comes last, and the branch counts as it stood before that one.
            held.insert(name, before);
        }
    }
    let mut args = vec!["rev-list", head, "--not", base];
    args.extend(held.values().flatten().map(String::as_str));
    own.extend(lines(root, &args)?);
    let own = graph.with_what_follows(own);
    let of_others = chain.into_iter().take_while(|commit| !own.contains(commit));
    let found = of_others.last()?;
    // A merge of the base can bring commits that the found one does not hold.
    let follows = git::merge_base(root, base, &found).is_ok_and(|both| both == base);
    follows.then_some(found)
}

struct Commit {
    id: String,
    at: u64,
    parents: Vec<String>,
}

/// The commits that the head holds and the base does not, each one after its parents.
struct Graph(Vec<Commit>);

impl Graph {
    fn read(root: &Path, base: &str, head: &str) -> Option<Graph> {
        let options = ["--topo-order", "--reverse", "--parents", "--timestamp"];
        let args = [&["rev-list"], &options[..], &[head, "--not", base]].concat();
        let commit = |line: &String| {
            let mut words = line.split(' ').map(str::to_owned);
            Some(Commit {
                at: words.next()?.parse().ok()?,
                id: words.next()?,
                parents: words.collect(),
            })
        };
        Some(Graph(
            lines(root, &args)?
                .iter()
                .map(commit)
                .collect::<Option<_>>()?,
        ))
    }

    /// The first parents of the head, the oldest first.
    fn chain(&self, head: &str) -> Vec<String> {
        let mut wanted = Some(head);
        let mut found = Vec::new();
        for commit in self.0.iter().rev() {
            if wanted == Some(&commit.id) {
                found.push(commit.id.clone());
                wanted = commit.parents.first().map(String::as_str);
            }
        }
        found.reverse();
        found
    }

    fn held_by<'a>(&'a self, tips: impl IntoIterator<Item = &'a String>) -> BTreeSet<&'a str> {
        let mut found: BTreeSet<&str> = tips.into_iter().map(String::as_str).collect();
        for commit in self.0.iter().rev() {
            if found.contains(&*commit.id) {
                found.extend(commit.parents.iter().map(String::as_str));
            }
        }
        found
    }

    /// The commits from `since` on that a push added to what this clone `had` from a remote.
    fn brought<'a>(
        &'a self,
        tip: &'a String,
        had: impl IntoIterator<Item = &'a String>,
        since: u64,
    ) -> Vec<String> {
        let (has, had) = (self.held_by([tip]), self.held_by(had));
        let commits = self.0.iter().filter(|commit| commit.at >= since);
        let is_brought = |id: &&String| has.contains(id.as_str()) && !had.contains(id.as_str());
        commits
            .map(|commit| &commit.id)
            .filter(is_brought)
            .cloned()
            .collect()
    }

    /// These commits and each one that holds one of them. One that the base holds too says nothing.
    fn with_what_follows(&self, mut own: BTreeSet<String>) -> BTreeSet<String> {
        let known: BTreeSet<&str> = self.0.iter().map(|commit| &*commit.id).collect();
        own.retain(|id| known.contains(&**id));
        for commit in &self.0 {
            if commit.parents.iter().any(|parent| own.contains(parent)) {
                own.insert(commit.id.clone());
            }
        }
        own
    }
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

/// Whether a step of HEAD only went to a commit that was there. Any other word counts as a new one.
/// Each commit that a rebase writes has a step of its own between its start and its end.
fn only_moves(how: &str) -> bool {
    let (action, _) = how.split_once(": ").unwrap_or((how, ""));
    ["checkout", "reset", "clone"].contains(&action)
        || ["(start)", "(finish)", "(abort)"]
            .iter()
            .any(|end| action.ends_with(end))
        || how.ends_with(": Fast-forward")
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
