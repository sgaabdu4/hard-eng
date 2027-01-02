use crate::forms;
use crate::git::{self, GitError};
use crate::jobs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// How far back along the first parents of the base a change may go and still count as an undo.
const WINDOW: usize = 20;

/// A commit and its first parents, the nearest first, each with its tree.
type Trail = Vec<(String, String)>;

/// A commit never changes, so its trail is kept under the folder and its id.
static TRAILS: Mutex<Vec<(PathBuf, String, Trail)>> = Mutex::new(Vec::new());

fn read_trail(root: &Path, commit: &str) -> Option<Trail> {
    let trails = TRAILS.lock().unwrap_or_else(PoisonError::into_inner);
    let found = trails
        .iter()
        .find(|(folder, id, _)| folder == root && id == commit);
    found.map(|(.., trail)| trail.clone())
}

/// A change whose files are those of a recent commit of the base branch: it undoes the commits after that one.
pub(crate) struct Undone {
    pub(crate) to: String,
    pub(crate) commits: Vec<String>,
}

/// The commit of the base branch whose files the tree holds byte for byte, when it is one of the last along first parents.
/// Only the rules on lost tests ask it: every other job still judges the change against the base.
pub(crate) fn of(root: &Path, base: &str, tree: &str) -> Option<Undone> {
    let trail = read_trail(root, base).or_else(|| listed(root, base))?;
    let mut commits = Vec::new();
    for (commit, of) in trail {
        if of == tree {
            return (!commits.is_empty()).then_some(Undone {
                to: commit,
                commits,
            });
        }
        commits.push(commit);
    }
    None
}

/// The trail of `base`, for a run that has not read it.
fn listed(root: &Path, base: &str) -> Option<Vec<(String, String)>> {
    let window = format!("--max-count={}", WINDOW);
    let args = [
        "rev-list",
        "--first-parent",
        &window,
        "--no-commit-header",
        "--format=%H %T",
        base,
        "--",
    ];
    let out = git::git(root, &args, None).ok()?;
    let lines = String::from_utf8(out).ok()?;
    let pairs = lines.lines().filter_map(|line| line.split_once(' '));
    Some(
        pairs
            .map(|(id, tree)| (id.to_owned(), tree.to_owned()))
            .collect(),
    )
}

/// The texts of `paths` at `commit`, from the start of Git that also reads the trail of `commit`.
pub(crate) fn texts_with_trail(
    root: &Path,
    commit: &str,
    paths: &[&str],
) -> Result<Vec<Vec<u8>>, GitError> {
    let names: Vec<String> = (0..WINDOW).map(|back| format!("{commit}~{back}")).collect();
    let (texts, told) = git::bytes_and(root, commit, paths, &names)?;
    let mut rest = told.as_slice();
    let mut commits = Vec::new();
    while let Some(id) = rest.split(|byte| *byte == b' ').next() {
        let Some((id, body)) = std::str::from_utf8(id)
            .ok()
            .and_then(|id| Some((id, git::next_object(&mut rest, id, "commit")?)))
        else {
            break;
        };
        let tree = body.strip_prefix(b"tree ").and_then(|body| {
            let end = body.iter().position(|byte| *byte == b'\n')?;
            std::str::from_utf8(body.get(..end)?).ok()
        });
        let Some(tree) = tree else {
            break;
        };
        commits.push((id.to_owned(), tree.to_owned()));
    }
    if !commits.is_empty() && forms::is_object_id(commit) {
        let mut trails = TRAILS.lock().unwrap_or_else(PoisonError::into_inner);
        trails.push((root.to_owned(), commit.to_owned(), commits));
    }
    Ok(texts)
}

/// The undo line that one of the jobs that write it kept in its evidence, so that a stored result tells it too.
pub(crate) fn told(job: &str, evidence: &Path) -> Option<String> {
    if !WRITERS.contains(&job) {
        return None;
    }
    let text = std::fs::read_to_string(evidence).ok()?;
    let body = serde_json::from_str::<serde_json::Value>(&text).ok()?;
    body.get(KEY)?.as_str().map(str::to_owned)
}

const WRITERS: [&str; 3] = [jobs::SWITCH_OFFS, jobs::TEST_RULES, jobs::COVERED];
pub(crate) const KEY: &str = "undone";
const START: &str = "undo: ";

/// The line that names what the change undoes.
pub(crate) fn line(undone: &Undone) -> String {
    let short = |commit: &String| commit.chars().take(9).collect::<String>();
    let commits: Vec<String> = undone.commits.iter().map(short).collect();
    format!(
        "{START}the files are those of {} on the base branch, so the rules on lost tests judge against it; this undoes {}",
        short(&undone.to),
        commits.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::{KEY, told};
    use crate::jobs;
    use std::fs;

    #[test]
    fn only_a_job_that_writes_the_undo_line_tells_it() {
        let dir = std::env::temp_dir().join(format!("undone-told-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap_or_default();
        let output = dir.join("output.txt");
        fs::write(&output, "undo: a line of test output\n").unwrap_or_default();
        let kept = dir.join("kept.json");
        let body = serde_json::json!({ KEY: "undo: kept" });
        fs::write(&kept, body.to_string()).unwrap_or_default();
        assert_eq!(told(jobs::TEST, &output), None);
        assert_eq!(told(jobs::COVERED, &output), None);
        assert_eq!(told(jobs::TEST, &kept), None);
        assert_eq!(told(jobs::TEST_RULES, &kept).as_deref(), Some("undo: kept"));
        fs::remove_dir_all(&dir).unwrap_or_default();
    }
}
