use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

pub const GENERATED_DIR: &str = "node_modules/.cache/hard-eng";

const DIFF_OPTIONS: [&str; 13] = [
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-renames",
    "--relative",
    "--src-prefix=a/",
    "--dst-prefix=b/",
    "--inter-hunk-context=0",
    "--ignore-submodules=none",
    "--submodule=short",
    "--diff-algorithm=myers",
    "--indent-heuristic",
    "-O/dev/null",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitError(pub String);

impl std::fmt::Display for GitError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}", self.0)
    }
}

impl std::error::Error for GitError {}

static GIT_ON_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();

fn locate_git() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let here = std::env::current_dir().ok()?;
    std::env::split_paths(&path)
        .map(|dir| {
            if dir.is_absolute() {
                dir
            } else {
                here.join(dir)
            }
        })
        .map(|dir| dir.join("git"))
        .find(|candidate| {
            fs::metadata(candidate).is_ok_and(|found| found.is_file() && is_executable(&found))
        })
}

#[cfg(unix)]
fn is_executable(metadata: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_metadata: &fs::Metadata) -> bool {
    true
}

fn trusted_git(root: &Path) -> Result<PathBuf, GitError> {
    let found = GIT_ON_PATH
        .get_or_init(locate_git)
        .clone()
        .ok_or_else(|| GitError("git cannot start: no git is on PATH. Install git.".into()))?;
    let folders: Vec<PathBuf> = [Some(root.to_owned()), root.canonicalize().ok()]
        .into_iter()
        .flatten()
        .collect();
    let resolved = found.canonicalize().unwrap_or_else(|_| found.clone());
    if folders
        .iter()
        .any(|folder| found.starts_with(folder) || resolved.starts_with(folder))
    {
        return Err(GitError(format!(
            "the git found on PATH is {}, which is inside the project folder, so project files could choose what git runs. Next step: put a git outside the project first on PATH, and run hard-eng directly, not through a package script.",
            found.display()
        )));
    }
    Ok(found)
}

static USER_TRUST: OnceLock<Vec<String>> = OnceLock::new();

fn user_safe_directories(program: &Path) -> &'static [String] {
    USER_TRUST.get_or_init(|| {
        let mut found = Vec::new();
        for scope in ["--global", "--system"] {
            let mut command = Command::new(program);
            command
                .args(["config", scope, "--get-all", "-z", "safe.directory"])
                .current_dir("/")
                .env_clear();
            for name in ["PATH", "HOME", "XDG_CONFIG_HOME"] {
                if let Some(value) = std::env::var_os(name) {
                    command.env(name, value);
                }
            }
            if let Ok(output) = command.output()
                && output.status.success()
            {
                found.extend(split_nul_all(&output.stdout));
            }
        }
        found
    })
}

fn split_nul_all(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|byte| *byte == 0)
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect()
}

fn user_trusts(program: &Path, folder: &Path) -> bool {
    let wanted = folder.display().to_string();
    user_safe_directories(program)
        .iter()
        .any(|value| value == "*" || *value == wanted)
}

fn git(root: &Path, args: &[&str], index: Option<&Path>) -> Result<Vec<u8>, GitError> {
    let program = trusted_git(root)?;
    let canonical = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    let mut command = Command::new(&program);
    command
        .current_dir(root)
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args([
            "-c",
            "core.quotePath=false",
            "-c",
            "core.excludesFile=/dev/null",
            "-c",
            "core.fsmonitor=false",
        ])
        .args(["-c", "core.hooksPath=/dev/null"]);
    if user_trusts(&program, &canonical) {
        command
            .arg("-c")
            .arg(format!("safe.directory={}", canonical.display()));
    }
    command.args(args);
    for name in ["PATH", "HOME"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    if let Some(file) = index {
        command.env("GIT_INDEX_FILE", file);
    }
    let output = command
        .output()
        .map_err(|error| GitError(format!("git cannot start: {error}. Install git.")))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        let reason = String::from_utf8_lossy(&output.stderr);
        let advice = if reason.contains("dubious ownership") {
            format!(
                "\nIf you trust this folder, add it: git config --global --add safe.directory {}",
                canonical.display()
            )
        } else {
            String::new()
        };
        Err(GitError(format!(
            "git {} failed: {}{advice}",
            args.first().copied().unwrap_or(""),
            reason.trim()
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
            &["diff", "--name-status", "-z"],
            &DIFF_OPTIONS[..],
            &[base, "--"],
        ]
        .concat(),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hidden {
    AssumeUnchanged,
    SkipWorktree,
}

pub fn hidden_files(root: &Path) -> Result<Vec<(Hidden, String)>, GitError> {
    let out = git(root, &["ls-files", "-v", "-z"], None)?;
    let mut found = Vec::new();
    for record in out.split(|byte| *byte == 0).filter(|part| !part.is_empty()) {
        let text = String::from_utf8_lossy(record);
        let Some((tag, path)) = text.split_once(' ') else {
            return Err(GitError(format!(
                "git ls-files printed a record that cannot be read: {text}"
            )));
        };
        match tag {
            "S" => found.push((Hidden::SkipWorktree, path.to_owned())),
            tag if tag.len() == 1 && tag.chars().all(|c| c.is_ascii_lowercase()) => {
                found.push((Hidden::AssumeUnchanged, path.to_owned()));
            }
            _ => {}
        }
    }
    Ok(found)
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    pub lines: Vec<AddedLine>,
    pub unknown: Vec<String>,
}

pub fn added_lines(root: &Path, base: &str, changes: &[Change]) -> Result<Added, GitError> {
    let listing = git(
        root,
        &[
            &["diff", "--name-status", "-z"],
            &DIFF_OPTIONS[..],
            &[base, "--"],
        ]
        .concat(),
        None,
    )?;
    let patch = git(
        root,
        &[&["diff", "-U0", "--text"], &DIFF_OPTIONS[..], &[base, "--"]].concat(),
        None,
    )?;
    let words = split_nul(&listing);
    let names: Vec<(&str, &str)> = words
        .chunks(2)
        .filter_map(|pair| match pair {
            [status, path] => Some((status.as_str(), path.as_str())),
            _ => None,
        })
        .collect();
    let expected: usize = names
        .iter()
        .map(|(status, _)| if status.starts_with('T') { 2 } else { 1 })
        .sum();
    let blocks = parse_patch(&String::from_utf8_lossy(&patch));
    if blocks.len() != expected || names.len() * 2 != words.len() {
        return Err(GitError(format!(
            "git printed {} patches for {} changed files, so the added lines cannot be matched to file names",
            blocks.len(),
            names.len()
        )));
    }
    let mut found = Vec::new();
    let mut unknown = Vec::new();
    let mut blocks = blocks.into_iter();
    for (status, path) in names {
        let own = if status.starts_with('T') { 2 } else { 1 };
        for block in blocks.by_ref().take(own) {
            if block.binary {
                unknown.push(path.to_owned());
            }
            for (line, text) in block.lines {
                found.push(AddedLine {
                    path: path.to_owned(),
                    line,
                    text,
                });
            }
        }
    }
    let untracked = git(root, &["ls-files", "-o", "--exclude-standard", "-z"], None)?;
    let wanted: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    for path in split_nul(&untracked) {
        if !wanted.contains(path.as_str()) {
            continue;
        }
        let bytes = fs::read(root.join(&path)).map_err(|error| {
            GitError(format!("the changed file {path} cannot be read: {error}"))
        })?;
        for (index, text) in String::from_utf8_lossy(&bytes).lines().enumerate() {
            found.push(AddedLine {
                path: path.clone(),
                line: u32::try_from(index + 1).unwrap_or(u32::MAX),
                text: text.to_owned(),
            });
        }
    }
    Ok(Added {
        lines: found,
        unknown,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchBlock {
    pub lines: Vec<(u32, String)>,
    pub binary: bool,
}

pub fn parse_patch(diff: &str) -> Vec<PatchBlock> {
    let mut blocks: Vec<PatchBlock> = Vec::new();
    let mut in_header = true;
    let mut next_line = 0u32;
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            blocks.push(PatchBlock {
                lines: Vec::new(),
                binary: false,
            });
            in_header = true;
        } else if in_header
            && (line.starts_with("Binary files ") || line.starts_with("GIT binary patch"))
        {
            if let Some(block) = blocks.last_mut() {
                block.binary = true;
            }
        } else if let Some(rest) = line.strip_prefix("@@ ") {
            in_header = false;
            let plus = rest
                .split(' ')
                .find(|part| part.starts_with('+'))
                .unwrap_or("+0");
            let start = plus[1..].split(',').next().unwrap_or("0");
            next_line = start.parse().unwrap_or(0);
        } else if !in_header
            && let Some(text) = line.strip_prefix('+')
            && let Some(block) = blocks.last_mut()
        {
            block.lines.push((next_line, text.to_owned()));
            next_line += 1;
        } else if !in_header && (line.starts_with(' ') || line.is_empty()) {
            next_line += 1;
        }
    }
    blocks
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
        let named = git(&self.root, &["rev-parse", "--git-path", "index"], None)?;
        let real = self.root.join(String::from_utf8_lossy(&named).trim());
        match fs::copy(&real, &self.index) {
            Ok(_) => keep_index_time(&real, &self.index)
                .map_err(|error| GitError(format!("the index time cannot be kept: {error}")))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let _ = fs::remove_file(&self.index);
            }
            Err(error) => return Err(GitError(format!("the index cannot be copied: {error}"))),
        }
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

fn keep_index_time(real: &Path, copy: &Path) -> std::io::Result<()> {
    fs::OpenOptions::new()
        .write(true)
        .open(copy)?
        .set_modified(fs::metadata(real)?.modified()?)
}

impl Drop for TreeHasher {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.index);
    }
}
