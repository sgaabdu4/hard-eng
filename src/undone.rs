use crate::{git, jobs};
use std::path::Path;

/// How far back along the first parents of the base a change may go and still count as an undo.
const WINDOW: &str = "--max-count=20";

/// A change whose files are those of a recent commit of the base branch: it undoes the commits after that one.
pub(crate) struct Undone {
    pub(crate) to: String,
    pub(crate) commits: Vec<String>,
}

/// The commit of the base branch whose files the tree holds byte for byte, when it is one of the last along first parents.
/// Only the rules on lost tests ask it: every other job still judges the change against the base.
pub(crate) fn of(root: &Path, base: &str, tree: &str) -> Option<Undone> {
    let args = [
        "rev-list",
        "--first-parent",
        WINDOW,
        "--no-commit-header",
        "--format=%H %T",
        base,
        "--",
    ];
    let out = git::git(root, &args, None).ok()?;
    let mut commits = Vec::new();
    for line in String::from_utf8(out).ok()?.lines() {
        let Some((commit, of)) = line.split_once(' ') else {
            continue;
        };
        if of == tree {
            return (!commits.is_empty()).then(|| Undone {
                to: commit.to_owned(),
                commits,
            });
        }
        commits.push(commit.to_owned());
    }
    None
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
