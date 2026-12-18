use crate::bunfig;
use crate::git::{self, Change};
use crate::graph::{self, Cause, Pick};
use crate::record::{Evidence, Kind, Outcome as Verdict, Record, Subject, Writer};
use crate::report::Outcome;
use crate::tools::sha256_hex;
use crate::tsc;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const INSTALL_STEPS: &str = "run hard-eng tools install, then bun install --frozen-lockfile";
const BUNFIG: &str = "bunfig.toml";
const KEPT_ENV: [&str; 3] = ["PATH", "HOME", "TMPDIR"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckError(pub String);

impl fmt::Display for CheckError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}", self.0)
    }
}

impl std::error::Error for CheckError {}

impl From<git::GitError> for CheckError {
    fn from(error: git::GitError) -> Self {
        CheckError(error.0)
    }
}

pub fn io(error: std::io::Error) -> CheckError {
    CheckError(format!("a file operation failed: {error}"))
}

pub struct Options {
    pub root: PathBuf,
    pub base: String,
    pub records: PathBuf,
    pub bun: PathBuf,
    pub oxlint: PathBuf,
    pub oxfmt: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub passed: bool,
    pub lines: Vec<String>,
}

pub struct Loaded {
    pub root: PathBuf,
    pub base: String,
    pub changes: Vec<Change>,
    pub pick: Pick,
    pub head_packages: BTreeSet<String>,
    pub base_packages: BTreeSet<String>,
}

pub fn load(root: &Path, base: &str) -> Result<Loaded, CheckError> {
    let root = root.canonicalize().map_err(io)?;
    let base = git::resolve(&root, base)?;
    refuse_hidden(&root)?;
    let changes = git::changes(&root, &base)?;
    let paths: Vec<String> = changes.iter().map(|change| change.path.clone()).collect();
    let forced = test_setup_causes(&root, &paths)?;
    let (pick, base_packages) = pick_packages(&root, &base, &paths, forced)?;
    refuse_unsure(&pick)?;
    let head_packages = graph::packages(&root);
    refuse_orphans(&root, &head_packages, &base_packages)?;
    Ok(Loaded {
        root,
        base,
        changes,
        pick,
        head_packages,
        base_packages,
    })
}

fn refuse_hidden(root: &Path) -> Result<(), CheckError> {
    let hidden = git::hidden_files(root)?;
    let Some((kind, first)) = hidden.first() else {
        return Ok(());
    };
    let (what, clear) = match kind {
        git::Hidden::AssumeUnchanged => ("marked assume-unchanged", "--no-assume-unchanged"),
        git::Hidden::SkipWorktree => ("marked skip-worktree", "--no-skip-worktree"),
    };
    Err(CheckError(format!(
        "{} tracked files are hidden from the check by the index. The first is {first}, {what}. Next step: git update-index {clear} {first} (and the same for each other file), then run the command again.",
        hidden.len()
    )))
}

fn refuse_orphans(
    root: &Path,
    head: &BTreeSet<String>,
    base: &BTreeSet<String>,
) -> Result<(), CheckError> {
    for dir in base.difference(head) {
        let left = git::tree_files(root, dir)?
            .into_iter()
            .any(|file| !has_modules_folder(&file) && graph::owner(head.iter(), &file).is_none());
        if left {
            return Err(CheckError(format!(
                "the folder {dir} is no longer a package, but files that no package owns remain in it, so their checks and tests would vanish. Next step: restore {dir}/package.json, or delete the files that remain."
            )));
        }
    }
    Ok(())
}

fn refuse_unsure(pick: &Pick) -> Result<(), CheckError> {
    for cause in pick.causes() {
        match cause {
            Cause::UnsupportedWorkspacePattern { side, pattern } => {
                return Err(CheckError(format!(
                    "the workspace pattern {pattern} ({side:?}) is not understood, so the packages are not known. Next step: list the package folders in the workspaces field, or use only literal folders, * and ** segments."
                )));
            }
            Cause::UnreadableFolder { side, path } => {
                return Err(CheckError(format!(
                    "the folder {path} ({side:?}) cannot be read, so the packages are not known. Next step: make the folder readable, or list the package folders in the workspaces field."
                )));
            }
            _ => {}
        }
    }
    if pick.is_all() && pick.packages().is_empty() {
        return Err(CheckError(
            "no package was found, so the program cannot choose what to run. Next step: list the package folders in the workspaces field of the root package.json.".into(),
        ));
    }
    Ok(())
}

pub fn has_modules_folder(path: &str) -> bool {
    path.split('/').any(|part| part == "node_modules")
}

pub fn lintable(changes: &[Change]) -> Vec<String> {
    changes
        .iter()
        .filter(|change| {
            !change.deleted && tsc::is_source(&change.path) && !has_modules_folder(&change.path)
        })
        .map(|change| change.path.clone())
        .collect()
}

struct TempFolder(PathBuf);

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn normalized(dir: &str, value: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
    for part in value.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

fn test_setup_causes(root: &Path, paths: &[String]) -> Result<Vec<Cause>, CheckError> {
    let mut causes: Vec<Cause> = paths
        .iter()
        .filter(|path| base_name(path) == BUNFIG)
        .map(|path| Cause::TestSetup { path: path.clone() })
        .collect();
    for file in git::tree_files(root, ".")? {
        if base_name(&file) != BUNFIG || has_modules_folder(&file) {
            continue;
        }
        let dir = file
            .strip_suffix(BUNFIG)
            .unwrap_or("")
            .trim_end_matches('/');
        let text = fs::read_to_string(root.join(&file)).map_err(io)?;
        let wanted = bunfig::preloads(&text).and_then(|named| preload_files(root, dir, &named));
        match wanted {
            Some(wanted) => {
                for name in wanted {
                    causes.extend(
                        paths
                            .iter()
                            .filter(|path| names_file(&name, path))
                            .map(|path| Cause::TestSetup { path: path.clone() }),
                    );
                }
            }
            None => causes.push(Cause::TestSetup { path: file }),
        }
    }
    Ok(causes)
}

const SOURCE_ENDINGS: [&str; 9] = ["ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "cts", "json"];

enum Resolved {
    Missing,
    Broken,
    Found(PathBuf),
}

fn resolve(path: &Path) -> Resolved {
    let mut prefix = PathBuf::new();
    for part in path.components() {
        prefix.push(part);
        match fs::symlink_metadata(&prefix) {
            Ok(found) => {
                if found.file_type().is_symlink() && fs::canonicalize(&prefix).is_err() {
                    return Resolved::Broken;
                }
            }
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
            {
                return Resolved::Missing;
            }
            Err(_) => return Resolved::Broken,
        }
    }
    fs::canonicalize(path).map_or(Resolved::Broken, Resolved::Found)
}

fn preload_candidates(root: &Path, dir: &str, value: &str) -> Vec<PathBuf> {
    let mut bases = vec![root.join(dir).join(value)];
    if !value.starts_with('.') {
        let mut here = PathBuf::from(dir);
        loop {
            bases.push(root.join(&here).join("node_modules").join(value));
            if !here.pop() {
                break;
            }
        }
    }
    let mut all = Vec::new();
    for base in bases {
        for ending in SOURCE_ENDINGS {
            let mut named = base.clone().into_os_string();
            named.push(format!(".{ending}"));
            all.push(PathBuf::from(named));
            all.push(base.join(format!("index.{ending}")));
        }
        all.push(base);
    }
    all
}

fn preload_files(root: &Path, dir: &str, values: &[String]) -> Option<Vec<String>> {
    let real_root = root.canonicalize().ok()?;
    let mut names = BTreeSet::new();
    for value in values {
        if !understood(value) {
            return None;
        }
        names.insert(normalized(dir, value)?);
        for candidate in preload_candidates(root, dir, value) {
            match resolve(&candidate) {
                Resolved::Missing => {}
                Resolved::Broken => return None,
                Resolved::Found(real) => {
                    if let Ok(inside) = real.strip_prefix(&real_root) {
                        let parts: Option<Vec<&str>> =
                            inside.iter().map(|part| part.to_str()).collect();
                        let name = parts?.join("/");
                        if !name.is_empty() {
                            names.insert(name);
                        }
                    }
                }
            }
        }
    }
    Some(names.into_iter().collect())
}

fn understood(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with(['/', '~'])
        && !value.contains(['\\', ':'])
        && !value.chars().any(char::is_whitespace)
}

fn without_extension(path: &str) -> &str {
    let name_at = path.rfind('/').map_or(0, |at| at + 1);
    match path[name_at..].rfind('.') {
        Some(dot) if dot > 0 => &path[..name_at + dot],
        _ => path,
    }
}

fn names_file(wanted: &str, changed: &str) -> bool {
    changed == wanted
        || without_extension(changed) == wanted
        || without_extension(changed) == without_extension(wanted)
        || changed.starts_with(&format!("{wanted}/"))
}

fn pick_packages(
    root: &Path,
    base: &str,
    paths: &[String],
    forced: Vec<Cause>,
) -> Result<(Pick, BTreeSet<String>), CheckError> {
    let folder = TempFolder(std::env::temp_dir().join(format!(
        "hard-eng-base-{}-{}",
        std::process::id(),
        unique()
    )));
    fs::create_dir_all(&folder.0).map_err(io)?;
    git::write_base_manifests(root, base, &folder.0)?;
    Ok((
        graph::pick_with(&folder.0, root, &[], paths, forced),
        graph::packages(&folder.0),
    ))
}

pub fn unique() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos())
}

pub fn tool_command(program: &Path, root: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(root).env_clear();
    for name in KEPT_ENV {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
        .env("DO_NOT_TRACK", "1")
        .env("BUN_ENABLE_CRASH_REPORTING", "0")
        .env("NO_COLOR", "1");
    command
}

pub fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

pub fn identity(root: &Path, job: &str, parts: &[String], files: &[String]) -> String {
    let mut text = format!(
        "hard-eng-check 1\njob {job}\nprogram {}\n",
        env!("CARGO_PKG_VERSION")
    );
    for part in parts {
        text.push_str(&format!("part {}\n", sha256_hex(part.as_bytes())));
    }
    for file in files {
        let digest = fs::read(root.join(file))
            .map_or_else(|_| "missing".to_owned(), |bytes| sha256_hex(&bytes));
        text.push_str(&format!("file {file} {digest}\n"));
    }
    sha256_hex(text.as_bytes())
}

pub struct Job {
    pub name: &'static str,
    pub outcome: Outcome,
    pub skipped: bool,
    pub evidence: PathBuf,
    pub inputs: String,
}

pub struct Stamp<'a> {
    pub dir: &'a Path,
    pub tree: &'a str,
    pub base: &'a str,
    pub changes: &'a [Change],
}

pub fn write_record(stamp: &Stamp<'_>, job: &Job) -> Result<(), CheckError> {
    let result = match (&job.outcome, job.skipped) {
        (_, true) => Verdict::Skipped,
        (Outcome::Pass, false) => Verdict::Success,
        _ => Verdict::Failure,
    };
    let mut paths: Vec<String> = stamp
        .changes
        .iter()
        .map(|change| change.path.clone())
        .collect();
    paths.sort();
    let record = Record {
        kind: Kind::CheckJob {
            job: job.name.to_owned(),
        },
        writer: Writer::DeveloperMachine {},
        subject: Subject {
            tree: stamp.tree.to_owned(),
            base: stamp.base.to_owned(),
            paths,
        },
        inputs: job.inputs.clone(),
        result,
        evidence: Evidence::ToolReport {
            path: job.evidence.display().to_string(),
        },
    };
    let text = record
        .to_json()
        .map_err(|error| CheckError(format!("a record cannot be written: {error}")))?;
    fs::write(stamp.dir.join(format!("{}.json", job.name)), text).map_err(io)
}

pub fn describe(job: &Job) -> Vec<String> {
    match &job.outcome {
        Outcome::Pass => Vec::new(),
        Outcome::Invalid(reason) => vec![format!(
            "{}: the result cannot be trusted: {reason}",
            job.name
        )],
        Outcome::Findings { count, locations } => {
            let mut lines: Vec<String> = locations
                .iter()
                .map(|place| {
                    let at = match place.line {
                        Some(line) => format!("{}:{line}", place.file),
                        None => place.file.clone(),
                    };
                    match &place.rule {
                        Some(rule) => format!("{at} {rule} ({})", job.name),
                        None => format!("{at} ({})", job.name),
                    }
                })
                .collect();
            if *count > locations.len() {
                lines.push(format!(
                    "{}: {} more findings with no place, see {}",
                    job.name,
                    count - locations.len(),
                    job.evidence.display()
                ));
            }
            lines
        }
    }
}
