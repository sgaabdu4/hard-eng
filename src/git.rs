use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const GENERATED_DIR: &str = "node_modules/.cache/hard-eng";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitError(pub String);

impl std::fmt::Display for GitError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}", self.0)
    }
}

impl std::error::Error for GitError {}

fn git(root: &Path, args: &[&str], index: Option<&Path>) -> Result<Vec<u8>, GitError> {
    let mut command = Command::new("git");
    command
        .current_dir(root)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0");
    if let Some(file) = index {
        command.env("GIT_INDEX_FILE", file);
    }
    let output = command
        .output()
        .map_err(|error| GitError(format!("git cannot start: {error}. Install git.")))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(GitError(format!(
            "git {} failed: {}",
            args.first().copied().unwrap_or(""),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

fn split_nul(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect()
}

pub fn resolve(root: &Path, rev: &str) -> Result<String, GitError> {
    let spec = format!("{rev}^{{commit}}");
    let out = git(
        root,
        &["rev-parse", "--verify", "--end-of-options", &spec],
        None,
    )?;
    Ok(String::from_utf8_lossy(&out).trim().to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Change {
    pub path: String,
    pub deleted: bool,
}

pub fn changes(root: &Path, base: &str) -> Result<Vec<Change>, GitError> {
    let tracked = git(
        root,
        &[
            "-c",
            "core.quotePath=false",
            "diff",
            "--name-status",
            "-z",
            "--no-renames",
            "--no-ext-diff",
            "--relative",
            base,
            "--",
        ],
        None,
    )?;
    let words = split_nul(&tracked);
    let mut found: BTreeSet<Change> = BTreeSet::new();
    for pair in words.chunks(2) {
        if let [status, path] = pair {
            found.insert(Change {
                path: path.clone(),
                deleted: status.starts_with('D'),
            });
        }
    }
    let untracked = git(root, &["ls-files", "-o", "--exclude-standard", "-z"], None)?;
    for path in split_nul(&untracked) {
        found.insert(Change {
            path,
            deleted: false,
        });
    }
    Ok(found.into_iter().collect())
}

pub fn tree_files(root: &Path, under: &str) -> Result<Vec<String>, GitError> {
    let out = git(
        root,
        &["ls-files", "-co", "--exclude-standard", "-z", "--", under],
        None,
    )?;
    let mut files: Vec<String> = split_nul(&out)
        .into_iter()
        .filter(|path| root.join(path).is_file())
        .collect();
    files.sort();
    files.dedup();
    Ok(files)
}

pub fn files_at(root: &Path, rev: &str, under: &str) -> Result<Vec<String>, GitError> {
    let out = git(
        root,
        &["ls-tree", "-r", "-z", "--name-only", rev, "--", under],
        None,
    )?;
    Ok(split_nul(&out))
}

pub fn write_base_manifests(root: &Path, base: &str, into: &Path) -> Result<(), GitError> {
    let listing = git(
        root,
        &["ls-tree", "-r", "-z", "--name-only", base, "--"],
        None,
    )?;
    for path in split_nul(&listing) {
        if path.rsplit('/').next() != Some("package.json") {
            continue;
        }
        let blob = git(root, &["show", &format!("{base}:./{path}")], None)?;
        let target = into.join(&path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| GitError(error.to_string()))?;
        }
        fs::write(&target, blob).map_err(|error| GitError(error.to_string()))?;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedLine {
    pub path: String,
    pub line: u32,
    pub text: String,
}

pub fn added_lines(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Vec<AddedLine>, GitError> {
    let tracked_diff = git(
        root,
        &[
            "-c",
            "core.quotePath=false",
            "diff",
            "-U0",
            "--no-color",
            "--no-ext-diff",
            "--no-renames",
            "--relative",
            base,
            "--",
        ],
        None,
    )?;
    let mut found = parse_added(&String::from_utf8_lossy(&tracked_diff));
    let untracked = git(root, &["ls-files", "-o", "--exclude-standard", "-z"], None)?;
    let wanted: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    for path in split_nul(&untracked) {
        if !wanted.contains(path.as_str()) {
            continue;
        }
        if let Ok(bytes) = fs::read(root.join(&path)) {
            for (index, text) in String::from_utf8_lossy(&bytes).lines().enumerate() {
                found.push(AddedLine {
                    path: path.clone(),
                    line: u32::try_from(index + 1).unwrap_or(u32::MAX),
                    text: text.to_owned(),
                });
            }
        }
    }
    Ok(found)
}

fn parse_added(diff: &str) -> Vec<AddedLine> {
    let mut found = Vec::new();
    let mut path: Option<String> = None;
    let mut next_line = 0u32;
    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("+++ ") {
            path = rest.strip_prefix("b/").map(str::to_owned);
        } else if line.starts_with("--- ") || line.starts_with("diff --git ") {
            continue;
        } else if let Some(rest) = line.strip_prefix("@@ ") {
            let plus = rest
                .split(' ')
                .find(|part| part.starts_with('+'))
                .unwrap_or("+0");
            let start = plus[1..].split(',').next().unwrap_or("0");
            next_line = start.parse().unwrap_or(0);
        } else if let Some(text) = line.strip_prefix('+')
            && let Some(file) = &path
        {
            found.push(AddedLine {
                path: file.clone(),
                line: next_line,
                text: text.to_owned(),
            });
            next_line += 1;
        }
    }
    found
}

pub struct TreeHasher {
    root: PathBuf,
    index: PathBuf,
}

impl TreeHasher {
    pub fn new(root: &Path) -> TreeHasher {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        TreeHasher {
            root: root.to_owned(),
            index: std::env::temp_dir()
                .join(format!("hard-eng-index-{}-{nanos}", std::process::id())),
        }
    }

    pub fn hash(&self) -> Result<String, GitError> {
        git(&self.root, &["add", "-A", "--", "."], Some(&self.index))?;
        git(
            &self.root,
            &[
                "rm",
                "-r",
                "-q",
                "--cached",
                "--ignore-unmatch",
                "--",
                GENERATED_DIR,
            ],
            Some(&self.index),
        )?;
        let out = git(&self.root, &["write-tree"], Some(&self.index))?;
        Ok(String::from_utf8_lossy(&out).trim().to_owned())
    }
}

impl Drop for TreeHasher {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.index);
    }
}
