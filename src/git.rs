use crate::booking::{self, Hashing};
use crate::forms;
use crate::index_times;
use crate::private::PrivateFolder;
use crate::project::Project;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

const DIFF_OPTIONS: [&str; 4] = [
    "--no-renames",
    "--relative",
    "--ignore-submodules=none",
    "--no-abbrev",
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
    on_path("git")
}

/// The file that a start of `name` finds.
pub(crate) fn on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter_map(|dir| dir.canonicalize().ok())
        .map(|dir| dir.join(name))
        .find(|candidate| {
            fs::metadata(candidate).is_ok_and(|found| found.is_file() && is_executable(&found))
        })
}

fn is_executable(metadata: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.permissions().mode() & 0o111 != 0
}

fn trusted_git(root: &Path) -> Result<PathBuf, GitError> {
    if !root.is_dir() {
        return Err(GitError(format!("there is no folder {}", shown(root))));
    }
    let found = GIT_ON_PATH
        .get_or_init(locate_git)
        .clone()
        .ok_or_else(|| GitError("git cannot start: no git is on PATH. Install git.".into()))?;
    let folder = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    let resolved = found.canonicalize().unwrap_or_else(|_| found.clone());
    if found.starts_with(&folder) || resolved.starts_with(&folder) {
        return Err(GitError(format!(
            "the git found on PATH is {}, which is inside the project folder, so project files could choose what git runs. Next step: put a git outside the project first on PATH, and run hard-eng directly, not through a package script.",
            shown(&found)
        )));
    }
    Ok(found)
}

const PROBE_KEPT: [&str; 6] = [
    "PATH",
    "HOME",
    "XDG_CONFIG_HOME",
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_SYSTEM",
    "GIT_CONFIG_NOSYSTEM",
];

/// The sections of settings that say who the person is and how to sign in. A machine in the cloud
/// gives them to each command this way. The answers that the program reads do not follow from them,
/// and its own calls of Git do not get them.
const OF_THE_PERSON: [&str; 8] = [
    "advice",
    "user",
    "author",
    "committer",
    "credential",
    "gpg",
    "http",
    "url",
];

/// What each refusal of such a variable says.
pub(crate) const BY_VARIABLE: &str = "a setting in a variable of Git can change its answers";

fn refuse_command_scope() -> Result<(), GitError> {
    let given: BTreeMap<OsString, OsString> = std::env::vars_os()
        .filter(|(name, _)| name.as_encoded_bytes().starts_with(b"GIT_CONFIG_"))
        .collect();
    command_scope_fault(&given).map_or(Ok(()), |fault| {
        Err(GitError(format!(
            "{fault}, and {BY_VARIABLE}, so the program takes only the name of the person and the sign-in from there. Next step: unset it, and put the setting into a settings file (git config --global <name> <value>). To trust a folder: git config --global --add safe.directory <folder>."
        )))
    })
}

fn command_scope_fault(given: &BTreeMap<OsString, OsString>) -> Option<String> {
    const KEY: &str = "GIT_CONFIG_KEY_";
    const VALUE: &str = "GIT_CONFIG_VALUE_";
    let has =
        |start: &str, number: &str| given.contains_key(OsStr::new(&format!("{start}{number}")));
    for (name, value) in given {
        let shown = name.as_encoded_bytes().escape_ascii();
        // Git ends too when it cannot read one of these as text.
        let Some(text) = name.to_str() else {
            return Some(format!("{shown} is set"));
        };
        if text == "GIT_CONFIG_PARAMETERS" {
            return Some(format!("{text} is set"));
        }
        if let Some(number) = text.strip_prefix(KEY) {
            let key = value.to_str().and_then(|key| key.split_once('.'));
            let Some((section, rest)) = key else {
                return Some(format!("{text} names no setting"));
            };
            // What stands between the two can hold a password, so no message shows it.
            let last = rest.rsplit('.').next().unwrap_or(rest);
            let (section, last) = (section.to_lowercase(), last.to_lowercase());
            let whole = format!("{section}.{}", rest.to_lowercase());
            let is_known = OF_THE_PERSON.contains(&section.as_str())
                || [
                    "commit.gpgsign",
                    "tag.gpgsign",
                    "core.askpass",
                    "core.sshcommand",
                    "init.defaultbranch",
                ]
                .contains(&whole.as_str());
            if !is_known {
                return Some(format!(
                    "{text} sets {}.{}",
                    section.escape_debug(),
                    last.escape_debug()
                ));
            }
            if !has(VALUE, number) {
                return Some(format!("{text} has no value"));
            }
        } else if let Some(number) = text.strip_prefix(VALUE) {
            if !has(KEY, number) {
                return Some(format!("{text} has no key"));
            }
        } else if text == "GIT_CONFIG_COUNT" {
            let count: Option<usize> = value.to_str().and_then(|count| count.parse().ok());
            // A count is never larger than the number of variables, so this ends soon.
            let is_whole = count.is_some_and(|count| {
                count <= given.len() && (0..count).all(|at| has(KEY, &at.to_string()))
            });
            if !is_whole {
                return Some(format!("{text} does not fit the settings beside it"));
            }
        }
    }
    None
}

#[derive(Clone)]
struct Repository {
    top: PathBuf,
    common: PathBuf,
    /// The index of this working tree.
    index: PathBuf,
    /// The Git folder of this working tree, which holds its own settings.
    own: PathBuf,
}

static ACCEPTED: Mutex<BTreeMap<PathBuf, Repository>> = Mutex::new(BTreeMap::new());

static NO_FETCH: OnceLock<()> = OnceLock::new();

/// From now on no Git of this process gets a lost object from a remote.
pub(crate) fn stop_fetches() {
    let _ = NO_FETCH.set(());
}

/// An older Git does not know the first name; for it the second one closes each way to a remote.
fn without_fetch(command: &mut Command) {
    if NO_FETCH.get().is_some() {
        command
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "");
    }
}

/// Git with the settings of the person and the machine, but with no hook and no file monitor.
fn person_git(program: &Path, root: &Path) -> Command {
    let mut command = as_the_person(program, root);
    command.args([
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.fsmonitor=false",
    ]);
    command
}

/// Git with the settings of the person and the machine, each one as they wrote it.
fn as_the_person(program: &Path, root: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(root)
        .env_clear()
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_GRAFT_FILE", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0");
    for name in PROBE_KEPT {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    without_fetch(&mut command);
    command
}

/// The Git of the person for the repository of `root`, which also takes no lock that only saves time.
pub(crate) fn plain_command(root: &Path) -> Result<Command, GitError> {
    let mut command = person_git(&trusted_git(root)?, root);
    command.env("GIT_OPTIONAL_LOCKS", "0");
    Ok(command)
}

/// Git's own answer about the repository of `root`, with the settings that decide if Git trusts it.
fn asked(program: &Path, root: &Path, questions: &[&str]) -> Result<Output, GitError> {
    let mut command = person_git(program, root);
    command.arg("rev-parse").args(questions);
    booking::output(&mut command, Stdio::null()).map_err(cannot_start)
}

fn accepted(program: &Path, root: &Path) -> Result<Repository, GitError> {
    let canonical = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    if let Ok(known) = ACCEPTED.lock()
        && let Some(top) = known.get(&canonical)
    {
        return Ok(top.clone());
    }
    refuse_command_scope()?;
    let output = asked(
        program,
        root,
        &[
            "--show-toplevel",
            "--path-format=absolute",
            "--git-common-dir",
            "--git-path",
            "index",
            "--git-dir",
        ],
    )?;
    if !output.status.success() {
        let reason = escaped(&output.stderr);
        let advice = if reason.contains("dubious ownership") {
            format!(
                "\nIf you trust this folder, add it: git config --global --add safe.directory {}",
                shell_word(&canonical)
            )
        } else {
            String::new()
        };
        return Err(GitError(format!(
            "git rev-parse failed: {}{advice}",
            reason.trim()
        )));
    }
    let mut paths = utf8(&output.stdout)?.lines();
    let mut next = || paths.next();
    let (Some(top), Some(common), Some(index), Some(own), None) =
        (next(), next(), next(), next(), next())
    else {
        return Err(GitError("Git did not return four repository paths".into()));
    };
    let repo = Repository {
        top: top.into(),
        common: common.into(),
        index: index.into(),
        own: own.into(),
    };
    if !repo.top.is_absolute() || !repo.common.is_absolute() {
        return Err(GitError(
            "Git did not return absolute repository paths".into(),
        ));
    }
    if let Ok(mut known) = ACCEPTED.lock() {
        known.insert(canonical, repo.clone());
    }
    Ok(repo)
}

pub fn temp_dir() -> PathBuf {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let named = std::env::temp_dir();
            std::path::absolute(&named).unwrap_or(named)
        })
        .clone()
}

/// If a folder in the path begins with a dot, so that no tool looks for files there by itself.
pub(crate) fn is_in_dot_folder(path: &Path) -> bool {
    path.iter()
        .any(|name| name.as_encoded_bytes().starts_with(b"."))
}

/// Each other checkout of the repository that lies in a dot folder of this one, as an agent makes
/// one in `.claude/worktrees`. Git shows it as a new file. A folder with a path that the project
/// tracks is none, else a change of that path would not be seen.
fn work_folders(root: &Path) -> Result<Vec<String>, GitError> {
    let Repository { top, common, .. } = accepted(&trusted_git(root)?, root)?;
    let Ok(checkouts) = fs::read_dir(common.join("worktrees")) else {
        return Ok(Vec::new());
    };
    let top = top.canonicalize().unwrap_or(top);
    let one = |entry: std::io::Result<fs::DirEntry>| {
        let kept = entry.ok()?.path();
        // Git writes the place of the checkout here, and the checkout names this folder.
        let link = kept.join(fs::read_to_string(kept.join("gitdir")).ok()?.trim_end());
        let named = fs::read_to_string(&link).ok()?;
        let folder = link.parent()?.canonicalize().ok()?;
        let back = folder.join(named.strip_prefix("gitdir: ")?.trim_end());
        let path = folder.strip_prefix(&top).ok()?;
        let is_one = back.canonicalize().ok()? == kept.canonicalize().ok()?;
        (is_one && is_in_dot_folder(path)).then(|| path.to_str().map(str::to_owned))?
    };
    let mut folders: Vec<String> = checkouts.filter_map(one).collect();
    folders.retain(|folder| !folder.contains('\n'));
    if folders.is_empty() {
        return Ok(folders);
    }
    let within = folders.iter().map(|path| format!(":(top,literal){path}"));
    let within: Vec<String> = within.collect();
    let list = ["ls-files", "-z", "--"].into_iter();
    let list: Vec<&str> = list.chain(within.iter().map(String::as_str)).collect();
    let tracked = split_nul(&git(&top, &list, None)?)?;
    let args = ["cat-file", "--batch-check"];
    let asked: String = folders
        .iter()
        .map(|path| format!("HEAD:{path}\n"))
        .collect();
    let committed = succeeded(&args, fed(&top, &args, asked)?)?;
    let mut committed = utf8(&committed)?.lines();
    folders.retain(|folder| {
        let is_new = committed
            .next()
            .is_some_and(|line| line.ends_with(" missing"));
        is_new
            && !tracked
                .iter()
                .any(|path| Path::new(path).starts_with(folder))
    });
    Ok(folders)
}

fn but(folders: &[String]) -> Vec<String> {
    let all = folders.iter();
    all.map(|path| format!(":(top,exclude,literal){path}"))
        .collect()
}

/// The words that leave out the work folders in a command that lists files.
fn but_work_folders(root: &Path) -> Result<Vec<String>, GitError> {
    Ok(but(&work_folders(root)?))
}

/// The same for `git add`, which refuses the name of a folder that Git ignores already.
fn but_seen_work_folders(top: &Path) -> Result<Vec<String>, GitError> {
    let mut folders = work_folders(top)?;
    if !folders.is_empty() {
        let args = ["check-ignore", "-z", "--stdin"];
        let output = fed(top, &args, folders.join("\0"))?;
        if output.status.code() != Some(1) {
            let ignored = split_nul(&succeeded(&args, output)?)?;
            folders.retain(|folder| !ignored.contains(folder));
        }
    }
    Ok(but(&folders))
}

/// `git`, with the present files of the repository that no other checkout holds.
fn git_here(root: &Path, args: &[&str]) -> Result<Vec<u8>, GitError> {
    let but = but_work_folders(root)?;
    let args: Vec<&str> = [args, &["--", "."]]
        .concat()
        .into_iter()
        .chain(but.iter().map(String::as_str))
        .collect();
    git(root, &args, None)
}

/// The Git folder of this working tree; in a linked one it is not the common one.
pub(crate) fn own_dir(root: &Path) -> Result<PathBuf, GitError> {
    Ok(accepted(&trusted_git(root)?, root)?.own)
}

pub(crate) fn common_dir(root: &Path) -> Result<PathBuf, GitError> {
    Ok(accepted(&trusted_git(root)?, root)?.common)
}

/// Whether the clone can know a branch of the remote `origin`. It starts no Git beyond the first one of a run.
pub(crate) fn may_know_origin(root: &Path) -> bool {
    let Ok(common) = common_dir(root) else {
        return false;
    };
    let is_packed = || {
        fs::read(common.join("packed-refs")).is_ok_and(|text| {
            let name = b"refs/remotes/origin/";
            text.windows(name.len()).any(|one| one == name)
        })
    };
    ["refs/remotes/origin", "reftable"]
        .iter()
        .any(|folder| common.join(folder).is_dir())
        || is_packed()
}

pub(crate) fn repository(root: &Path) -> Result<PathBuf, GitError> {
    Ok(accepted(&trusted_git(root)?, root)?.top)
}

fn git(root: &Path, args: &[&str], index: Option<&Path>) -> Result<Vec<u8>, GitError> {
    succeeded(args, git_output(root, args, index)?)
}

fn finished(mut command: Command, args: &[&str]) -> Result<Vec<u8>, GitError> {
    let output = booking::output(command.args(args), Stdio::null());
    succeeded(args, output.map_err(cannot_start)?)
}

fn succeeded(args: &[&str], output: Output) -> Result<Vec<u8>, GitError> {
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(git_failed(args, &output))
    }
}

fn git_failed(args: &[&str], output: &Output) -> GitError {
    let reason = escaped(&output.stderr);
    GitError(format!(
        "git {} failed: {}",
        args.first().copied().unwrap_or(""),
        reason.trim()
    ))
}

/// Git in `folder`, with no setting from outside its repository.
fn closed_git(program: &Path, folder: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(folder)
        .env_clear()
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_GRAFT_FILE", "/dev/null")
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
    without_fetch(&mut command);
    command
}

/// Git in the repository of `root`, with no setting from outside it.
fn git_command(root: &Path) -> Result<Command, GitError> {
    let program = trusted_git(root)?;
    let top = accepted(&program, root)?.top;
    let mut command = closed_git(&program, root);
    let mut setting = std::ffi::OsString::from("safe.directory=");
    setting.push(&top);
    command.arg("-c").arg(setting);
    for name in ["PATH", "HOME"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    Ok(command)
}

fn cannot_start(error: std::io::Error) -> GitError {
    GitError(
        booking::stopped_by_limit(&error)
            .unwrap_or_else(|| format!("git cannot start: {error}. Install git.")),
    )
}

fn git_output(root: &Path, args: &[&str], index: Option<&Path>) -> Result<Output, GitError> {
    let mut command = git_command(root)?;
    command.args(args);
    if let Some(file) = index {
        command.env("GIT_INDEX_FILE", file);
        Hashing::output(command)
    } else {
        booking::output(&mut command, Stdio::null())
    }
    .map_err(cannot_start)
}

/// One start of Git that reads `asked`.
pub(crate) fn fed(
    root: &Path,
    args: &[&str],
    asked: impl Into<Vec<u8>>,
) -> Result<Output, GitError> {
    booking::fed(git_command(root)?.args(args), asked.into()).map_err(cannot_start)
}

/// How often a refused question is cut in two. A path that Git still refuses counts as not ignored.
const IGNORE_CALLS: usize = 64;

/// The paths that Git ignores and does not track. The second value says whether a path is a folder.
pub(crate) fn ignored(root: &Path, paths: &[(String, bool)]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut open = vec![paths];
    for _ in 0..IGNORE_CALLS {
        let Some(part) = open.pop().filter(|part| !part.is_empty()) else {
            break;
        };
        match asked_ignored(root, part) {
            Ok(Some(some)) => found.extend(some),
            Ok(None) if part.len() > 1 => {
                let (first, second) = part.split_at(part.len() / 2);
                open.extend([second, first]);
            }
            Ok(None) => {}
            // Git did not answer at all, and each further question would wait as long.
            Err(_) => break,
        }
    }
    found
}

/// No answer when Git refuses the question.
fn asked_ignored(root: &Path, paths: &[(String, bool)]) -> Result<Option<Vec<String>>, GitError> {
    let args = ["check-ignore", "-z", "--stdin"];
    let one =
        |(path, folder): &(String, bool)| format!("./{path}{}\0", if *folder { "/" } else { "" });
    let output = fed(root, &args, paths.iter().map(one).collect::<String>())?;
    if output.status.code() == Some(1) {
        return Ok(Some(Vec::new()));
    }
    let Ok(told) = succeeded(&args, output) else {
        return Ok(None);
    };
    let plain = |path: String| {
        path.trim_start_matches("./")
            .trim_end_matches('/')
            .to_owned()
    };
    Ok(Some(split_nul(&told)?.into_iter().map(plain).collect()))
}

/// The digest of the ignore file of this clone, which Git reads next to those of the tree.
pub(crate) fn local_ignores(root: &Path) -> String {
    // The folder is known from the check of the repository, so no other Git starts.
    let bytes = common_dir(root)
        .map(|common| std::fs::read(common.join("info/exclude")).unwrap_or_default());
    match bytes {
        Ok(bytes) => crate::tools::sha256_hex(&bytes),
        Err(error) => error.0,
    }
}

/// The files that a commit of the history of HEAD removed. A clone without its history knows fewer.
pub(crate) fn removed_ever(root: &Path) -> Result<BTreeSet<String>, GitError> {
    let args = [
        "log",
        "--diff-filter=D",
        "--no-renames",
        "--name-only",
        "--format=",
        "-z",
        "HEAD",
    ];
    let told = git(root, &args, None)?;
    // A path that is no UTF-8 is one that no document can name.
    let paths = told.split(|byte| *byte == 0);
    let paths = paths.filter_map(|path| std::str::from_utf8(path).ok());
    Ok(paths
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The folder of each submodule.
pub(crate) fn submodules(root: &Path) -> Result<Vec<String>, GitError> {
    let staged = git(root, &["ls-files", "-s", "-z"], None)?;
    let of_module = |record: &String| {
        let (meta, path) = record.split_once('\t')?;
        meta.starts_with(GITLINK).then(|| path.to_owned())
    };
    Ok(split_nul(&staged)?.iter().filter_map(of_module).collect())
}

/// Every file under `root` that Git ignores, outside the folders of installed packages. A name that is not UTF-8 is left out.
pub(crate) fn ignored_files(root: &Path) -> Result<Vec<String>, GitError> {
    let args = [
        "ls-files",
        "-z",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--",
        ".",
        ":(exclude,glob)**/node_modules/**",
    ];
    let out = git(root, &args, None)?;
    let names = out.split(|byte| *byte == 0).filter(|name| !name.is_empty());
    Ok(names
        .filter_map(|name| utf8(name).ok().map(str::to_owned))
        .collect())
}

/// The object of each file that `rev` holds under `root`, from one start of Git.
pub(crate) fn blob_ids(root: &Path, rev: &str) -> Result<BTreeMap<String, String>, GitError> {
    let files = tree_records(root, &[rev, "--"])?.into_iter();
    Ok(files
        .filter(|(mode, ..)| mode != GITLINK)
        .map(|(_, id, path)| (path, id))
        .collect())
}

/// The mode, the object and the path of each record that `ls-tree` lists under all folders.
fn tree_records(root: &Path, more: &[&str]) -> Result<Vec<(String, String, String)>, GitError> {
    let listing = git(root, &[&["ls-tree", "-r", "-z"], more].concat(), None)?;
    split_nul(&listing)?
        .into_iter()
        .map(|record| {
            let read = record.split_once('\t').and_then(|(meta, path)| {
                let mut words = meta.split(' ');
                let (mode, id) = (words.next()?, words.next_back()?);
                Some((mode.to_owned(), id.to_owned(), path.to_owned()))
            });
            read.ok_or_else(|| {
                GitError(format!(
                    "git ls-tree printed a record that cannot be read: {record}"
                ))
            })
        })
        .collect()
}

/// The bytes of each blob, in the order of `ids`, from one start of Git.
pub(crate) fn blobs(root: &Path, ids: &[&str]) -> Result<Vec<Vec<u8>>, GitError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let args = ["cat-file", "--batch"];
    let told = succeeded(&args, fed(root, &args, ids.join("\n") + "\n")?)?;
    let mut rest = told.as_slice();
    ids.iter()
        .map(|id| {
            next_object(&mut rest, id, "blob")
                .map(<[u8]>::to_owned)
                .ok_or_else(|| GitError(format!("git cat-file gave no blob for {id}")))
        })
        .collect()
}

pub(crate) fn next_object<'a>(rest: &mut &'a [u8], id: &str, kind: &str) -> Option<&'a [u8]> {
    let end = rest.iter().position(|byte| *byte == b'\n')?;
    let (head, body) = rest.split_at_checked(end)?;
    let size = std::str::from_utf8(head)
        .ok()?
        .strip_prefix(id)?
        .strip_prefix(' ')?
        .strip_prefix(kind)?
        .strip_prefix(' ')?
        .parse()
        .ok()?;
    let (object, after) = body.strip_prefix(b"\n")?.split_at_checked(size)?;
    *rest = after.strip_prefix(b"\n")?;
    Some(object)
}

pub(crate) fn escaped(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.escape_ascii().to_string())
}

pub fn strict_text<'a>(bytes: &'a [u8], what: &str) -> Result<&'a str, GitError> {
    std::str::from_utf8(bytes).map_err(|_| {
        GitError(format!(
            "{what} is not valid UTF-8 (bytes {}), so the program cannot read it exactly.",
            bytes.escape_ascii()
        ))
    })
}

pub fn shown(path: &Path) -> String {
    let bytes = path.as_os_str().as_encoded_bytes();
    std::str::from_utf8(bytes).map_or_else(|_| bytes.escape_ascii().to_string(), str::to_owned)
}

pub fn shell_word(path: &Path) -> String {
    let bytes = path.as_os_str().as_encoded_bytes();
    let Ok(text) = std::str::from_utf8(bytes) else {
        return format!("$'{}'", bytes.escape_ascii());
    };
    let plain = text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-'));
    if plain && !text.is_empty() {
        text.to_owned()
    } else if text.chars().any(char::is_control) {
        format!("$'{}'", bytes.escape_ascii())
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

pub(crate) fn short(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
}

pub(crate) fn root_flag(root: &Path) -> String {
    if root == Path::new(".") {
        String::new()
    } else {
        format!(" --root {}", shell_word(root))
    }
}

pub fn path_text(path: &Path) -> Result<&str, GitError> {
    utf8(path.as_os_str().as_encoded_bytes())
}

fn utf8(bytes: &[u8]) -> Result<&str, GitError> {
    std::str::from_utf8(bytes).map_err(|_| {
        GitError(format!(
            "the path {} is not valid UTF-8, so the program cannot name it exactly. Next step: rename or remove the file, then run the command again.",
            bytes.escape_ascii()
        ))
    })
}

fn split_nul(bytes: &[u8]) -> Result<Vec<String>, GitError> {
    bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| utf8(part).map(str::to_owned))
        .collect()
}

/// The name of the tree with no file. Git knows it in each repository without an object.
pub(crate) const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// What a run compares with when it is asked for `base`. The hosts name a commit of zeros as the one before the
/// first push of a branch, and then each file is new.
pub(crate) fn before_first_push(base: &str) -> &str {
    match base.len() {
        40 if base.bytes().all(|byte| byte == b'0') => EMPTY_TREE,
        _ => base,
    }
}

/// If the checkout has a commit. A new repository has none.
pub(crate) fn has_commit(root: &Path) -> Result<bool, GitError> {
    let args = ["rev-parse", "--verify", "--quiet", "HEAD"];
    Ok(git_output(root, &args, None)?.status.success())
}

pub fn resolve(root: &Path, rev: &str) -> Result<String, GitError> {
    let spec = format!("{rev}^{{commit}}");
    let args = ["rev-parse", "--verify", "--end-of-options", &spec];
    let output = git_output(root, &args, None)?;
    if !output.status.success() && output.stderr.ends_with(b"Needed a single revision\n") {
        return Err(GitError(no_commit(rev)));
    }
    Ok(utf8(&succeeded(&args, output)?)?.trim().to_owned())
}

fn no_commit(rev: &str) -> String {
    let is_id = rev.len() == 40 && rev.bytes().all(|byte| byte.is_ascii_hexdigit());
    if is_id && rev.bytes().all(|byte| byte == b'0') {
        format!(
            "{rev} stands for no commit: it is what Git gives for a branch that did not exist before. Next step: name the commit that the work started from, such as the answer of git merge-base HEAD origin/HEAD"
        )
    } else if is_id {
        format!("this clone does not have the commit {rev}. Next step: git fetch origin {rev}")
    } else {
        format!(
            "{} names no commit in this clone. Next step: correct the name, or fetch it with git fetch origin",
            shown(Path::new(rev))
        )
    }
}

/// The commits below `commit` along first parents, the nearest first, at most `count`.
pub fn first_parents(root: &Path, commit: &str, count: u64) -> Result<Vec<String>, GitError> {
    let limit = format!("--max-count={}", count.saturating_add(1));
    let out = git(root, &["rev-list", "--first-parent", &limit, commit], None)?;
    let found: Vec<String> = utf8(&out)?.lines().skip(1).map(str::to_owned).collect();
    let shallow = git(root, &["rev-parse", "--is-shallow-repository"], None)?;
    if (found.len() as u64) < count && utf8(&shallow)?.trim() != "false" {
        return Err(GitError(format!(
            "the history below {commit} is cut off. Next step: git fetch --unshallow"
        )));
    }
    Ok(found)
}

/// Each commit of the first-parent line of `to` that `from` does not reach, with its tree.
pub(crate) fn first_parent_trees(
    root: &Path,
    from: &str,
    to: &str,
) -> Result<Vec<(String, String)>, GitError> {
    let range = format!("{from}..{to}");
    let args = [
        "log",
        "--first-parent",
        "--no-show-signature",
        "--format=%H %T",
        &range,
        "--",
    ];
    let out = git(root, &args, None)?;
    let pairs = utf8(&out)?.lines().filter_map(|line| line.split_once(' '));
    Ok(pairs
        .map(|(commit, tree)| (commit.to_owned(), tree.to_owned()))
        .collect())
}

/// By path, the mode and object of each asked path that `commit` holds.
pub fn entries_at(
    root: &Path,
    commit: &str,
    paths: &[String],
) -> Result<BTreeMap<String, String>, GitError> {
    let mut args = vec!["ls-tree", "-z", "--full-tree", commit, "--"];
    args.extend(paths.iter().map(String::as_str));
    split_nul(&git(root, &args, None)?)?
        .into_iter()
        .map(|entry| {
            entry
                .split_once('\t')
                .map(|(object, path)| (path.to_owned(), object.to_owned()))
                .ok_or_else(|| GitError(format!("git ls-tree gave the entry {entry:?}")))
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    pub asked: String,
    /// The commit that HEAD and the asked one share. With more than one it is the asked commit:
    /// a change of the branch that the asked commit lacks also differs from it, so this can only
    /// select more.
    pub from: String,
    /// There are commits after `from`. None come after the empty tree.
    pub(crate) has_commits: bool,
}

/// A branch that is behind is not judged on what only the other branch changed. The empty tree
/// shares no commit with HEAD, so a run against it judges every file.
pub fn compared(root: &Path, rev: &str) -> Result<Compared, GitError> {
    if rev == EMPTY_TREE {
        let out = git(root, &["hash-object", "-t", "tree", "--stdin"], None)?;
        let from = utf8(&out)?.trim().to_owned();
        return Ok(Compared {
            asked: from.clone(),
            from,
            has_commits: false,
        });
    }
    let one = format!("{rev}^{{commit}}");
    let both = format!("{one}...HEAD");
    let mut command = git_command(root)?;
    command.args(["rev-parse", &one, &both]);
    let output = booking::output(&mut command, Stdio::null()).map_err(cannot_start)?;
    if rev.starts_with('-') || !output.status.success() {
        resolve(root, rev)?;
        resolve(root, "HEAD")?;
        return Err(git_failed(&["rev-parse"], &output));
    }
    let mut lines = utf8(&output.stdout)?.lines();
    let asked = lines.next().unwrap_or_default().to_owned();
    let head = lines.next().unwrap_or_default();
    let shared: Vec<&str> = lines.filter_map(|line| line.strip_prefix('^')).collect();
    let from = match shared.as_slice() {
        [] => return Err(GitError(no_shared_commit(root, rev)?)),
        [one] => (*one).to_owned(),
        _ => asked.clone(),
    };
    let has_commits = from != head;
    Ok(Compared {
        asked,
        from,
        has_commits,
    })
}

fn no_shared_commit(root: &Path, rev: &str) -> Result<String, GitError> {
    let rev = escaped(rev.as_bytes());
    Ok(if is_shallow(root) {
        format!(
            "this checkout holds only a part of the history, and no commit in it is shared by HEAD and {rev}. Next step: run `git fetch --unshallow`, then the same command again."
        )
    } else {
        format!(
            "HEAD and {rev} share no commit, so the changes of this branch are not known. Next step: give the branch that this one started from as --base."
        )
    })
}

fn peeled(command: Command, rev: &str, kind: &str) -> Result<String, GitError> {
    let spec = format!("{rev}^{{{kind}}}");
    let out = finished(
        command,
        &["rev-parse", "--verify", "--end-of-options", &spec],
    )?;
    Ok(utf8(&out)?.trim().to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Change {
    pub path: String,
    pub deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    status: char,
    src_mode: String,
    dst_mode: String,
    src_sha: String,
    path: String,
}

fn raw_entries(root: &Path, base: &str) -> Result<Vec<Entry>, GitError> {
    let entries = compared_entries(root, &[base])?;
    Ok(entries.into_iter().map(|(entry, _)| entry).collect())
}

/// With no side it compares the staged state with the working tree. When a file only has a new time,
/// this command writes the index anew, and no setting stops that without a wrong answer. So it gets a
/// copy: the person can use Git beside it, and a killed run leaves no lock.
fn compared_entries(root: &Path, sides: &[&str]) -> Result<Vec<(Entry, String)>, GitError> {
    let mut command = git_command(root)?;
    let failed = |error: std::io::Error| GitError(format!("the index cannot be copied: {error}"));
    let folder = PrivateFolder::create(&temp_dir(), "hard-eng-index-").map_err(failed)?;
    let copy = folder.path().join("index");
    let known = accepted(&trusted_git(root)?, root)?;
    fresh_index(&known.top, &known.index, &copy)?;
    command.env("GIT_INDEX_FILE", &copy);
    let args = [&["diff", "--raw", "-z"], &DIFF_OPTIONS[..], sides, &["--"]].concat();
    parse_entries(split_nul(&finished(command, &args)?)?)
}

/// Like `copy_index`, but the copy knows the times that the files of `top` have now.
///
/// It keeps the time of the real index, so Git still reads each file that changed since then.
fn fresh_index(top: &Path, real: &Path, copy: &Path) -> Result<(), GitError> {
    let failed = |error: std::io::Error| GitError(format!("the index cannot be copied: {error}"));
    let refresh = || {
        let folder = PrivateFolder::create(&temp_dir(), "hard-eng-index-").ok()?;
        let own = folder.path().join("index");
        copy_index(real, &own).ok()?;
        // Its exit code says that a file has other content, which is no fault here.
        let args = ["update-index", "-q", "--refresh"];
        git_output(top, &args, Some(&own)).ok()?;
        fs::read(own).ok()
    };
    let taken = index_times::bytes(top, real, refresh)
        .and_then(|bytes| fs::write(copy, bytes.as_slice()))
        .and_then(|()| keep_index_time(real, copy));
    match taken {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let _ = fs::remove_file(copy);
            Ok(())
        }
        taken => taken.map_err(failed),
    }
}

/// A clone with no index gets no copy.
fn copy_index(real: &Path, copy: &Path) -> std::io::Result<()> {
    // A plain copy would take over that nobody may write to the index.
    let taken = fs::read(real).and_then(|bytes| fs::write(copy, bytes));
    match taken.and_then(|()| keep_index_time(real, copy)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Each entry with the object that the second side holds. `Entry` cannot hold it, because its debug text is part of the change identity.
fn parse_entries(words: Vec<String>) -> Result<Vec<(Entry, String)>, GitError> {
    let mut entries = Vec::new();
    for pair in words.chunks(2) {
        let bad = || {
            GitError(format!(
                "git diff printed a record that cannot be read: {pair:?}"
            ))
        };
        let [meta, path] = pair else {
            return Err(bad());
        };
        let fields: Vec<&str> = meta.strip_prefix(':').ok_or_else(bad)?.split(' ').collect();
        let [src_mode, dst_mode, src_sha, dst_sha, status] = fields[..] else {
            return Err(bad());
        };
        let mode = |text: &str| text.len() == 6 && text.chars().all(|c| c.is_ascii_digit());
        let sha = |text: &str| text.len() >= 40 && text.chars().all(|c| c.is_ascii_hexdigit());
        let mut letters = status.chars();
        let (Some(letter), None) = (letters.next(), letters.next()) else {
            return Err(bad());
        };
        if !mode(src_mode) || !mode(dst_mode) || !sha(src_sha) || !letter.is_ascii_uppercase() {
            return Err(bad());
        }
        let entry = Entry {
            status: letter,
            src_mode: src_mode.to_owned(),
            dst_mode: dst_mode.to_owned(),
            src_sha: src_sha.to_owned(),
            path: path.clone(),
        };
        entries.push((entry, dst_sha.to_owned()));
    }
    entries.sort_by(|(left, _), (right, _)| left.path.cmp(&right.path));
    Ok(entries)
}

pub fn changes(root: &Path, base: &str) -> Result<Vec<Change>, GitError> {
    Ok(changes_with_identity(root, base)?.0)
}

pub fn changes_with_identity(root: &Path, base: &str) -> Result<(Vec<Change>, String), GitError> {
    let entries = raw_entries(root, base)?;
    let untracked = untracked(root)?;
    Ok(changes_of(&entries, &untracked))
}

fn untracked(root: &Path) -> Result<Vec<String>, GitError> {
    split_nul(&git_here(
        root,
        &["ls-files", "-o", "--exclude-standard", "-z"],
    )?)
}

fn changes_of(entries: &[Entry], untracked: &[String]) -> (Vec<Change>, String) {
    // A new file counts by its name, also after `git add` or a commit, so its results stay good.
    // Its bytes and its mode are in the tree that stands beside the identity.
    let (added, others): (Vec<&Entry>, Vec<&Entry>) =
        entries.iter().partition(|entry| entry.status == 'A');
    let new: BTreeSet<&String> = untracked
        .iter()
        .chain(added.iter().map(|entry| &entry.path))
        .collect();
    let names: String = new.iter().map(|path| format!("{path}\0")).collect();
    let names = crate::tools::sha256_hex(names.as_bytes());
    let identity = crate::tools::sha256_hex(format!("{others:?} {names}").as_bytes());
    let changed = entries.iter().map(|entry| Change {
        deleted: entry.status == 'D',
        path: entry.path.clone(),
    });
    let new = untracked.iter().map(|path| Change {
        path: path.clone(),
        deleted: false,
    });
    let found: BTreeSet<Change> = changed.chain(new).collect();
    (found.into_iter().collect(), identity)
}

/// What the working tree holds and how it differs from a base, from one listing and one comparison.
pub(crate) struct Working {
    entries: Vec<Entry>,
    untracked: Vec<String>,
    pub(crate) listed: Vec<String>,
}

impl Working {
    pub(crate) fn read(root: &Path, base: &str) -> Result<Self, GitError> {
        let list = ["ls-files", "-v", "-c", "-o", "--exclude-standard", "-z"];
        let (listing, entries) = std::thread::scope(|scope| {
            let listing = scope.spawn(|| git_here(root, &list));
            let entries = raw_entries(root, base);
            (joined(listing), entries)
        });
        let listing = listing?;
        let tagged = tagged(&listing)?;
        refuse_each_hidden(root, &hidden_of(&tagged))?;
        let (mut untracked, mut names) = (Vec::new(), Vec::new());
        for (tag, name) in tagged {
            let name = utf8(name)?.to_owned();
            if tag == b'?' {
                untracked.push(name.clone());
            }
            names.push(name);
        }
        Ok(Self {
            entries: entries?,
            untracked,
            listed: present(root, names.into_iter()),
        })
    }

    pub(crate) fn changes(&self) -> (Vec<Change>, String) {
        changes_of(&self.entries, &self.untracked)
    }
}

pub(crate) fn joined<T>(
    work: std::thread::ScopedJoinHandle<'_, Result<T, GitError>>,
) -> Result<T, GitError> {
    work.join()
        .unwrap_or_else(|_| Err(GitError("a thread that starts git stopped".to_owned())))
}

/// The files that `git status` of the person reports, in the plain path form.
pub(crate) fn uncommitted(root: &Path) -> Result<Vec<String>, GitError> {
    let mut command = person_git(&trusted_git(root)?, root);
    command.env("GIT_OPTIONAL_LOCKS", "0");
    let args = [
        "status",
        "--porcelain",
        "-z",
        "--no-renames",
        "--untracked-files=normal",
        "--",
        ":(top)",
    ];
    let but = but_work_folders(root)?;
    let args: Vec<&str> = args
        .into_iter()
        .chain(but.iter().map(String::as_str))
        .collect();
    let out = finished(command, &args)?;
    let records = out.split(|byte| *byte == 0).filter(|part| !part.is_empty());
    records
        .map(|record| match record {
            [_, _, b' ', name @ ..] => Ok(plain_path(name)),
            _ => Err(GitError(format!(
                "git status printed a record that cannot be read: {}",
                record.escape_ascii()
            ))),
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hidden {
    AssumeUnchanged,
    SkipWorktree,
}

fn utf8_or_plain(name: &[u8]) -> String {
    std::str::from_utf8(name).map_or_else(|_| plain_path(name), str::to_owned)
}

fn hidden_names(root: &Path) -> Result<Vec<(Hidden, Vec<u8>)>, GitError> {
    let out = git(root, &["ls-files", "-v", "-z"], None)?;
    Ok(hidden_of(&tagged(&out)?))
}

/// Each name with the letter that Git gives for it.
pub(crate) fn tagged(out: &[u8]) -> Result<Vec<(u8, &[u8])>, GitError> {
    out.split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|record| match record {
            [tag, b' ', name @ ..] => Ok((*tag, name)),
            _ => Err(GitError(format!(
                "git ls-files printed a record that cannot be read: {}",
                record.escape_ascii()
            ))),
        })
        .collect()
}

fn hidden_of(tagged: &[(u8, &[u8])]) -> Vec<(Hidden, Vec<u8>)> {
    let kind = |tag: u8| match tag {
        b'S' => Some(Hidden::SkipWorktree),
        b'a'..=b'z' => Some(Hidden::AssumeUnchanged),
        _ => None,
    };
    tagged
        .iter()
        .filter_map(|(tag, name)| Some((kind(*tag)?, (*name).to_owned())))
        .collect()
}

fn is_sparse(root: &Path) -> Result<bool, GitError> {
    let args = ["config", "--type=bool", "--get", "core.sparseCheckout"];
    Ok(git_output(root, &args, None)?.stdout == b"true\n")
}

pub fn refuse_hidden(root: &Path) -> Result<(), GitError> {
    refuse_each_hidden(root, &hidden_names(root)?)
}

fn refuse_each_hidden(root: &Path, hidden: &[(Hidden, Vec<u8>)]) -> Result<(), GitError> {
    let Some((kind, name)) = hidden.first() else {
        return Ok(());
    };
    let first = utf8_or_plain(name);
    let word = if first.as_bytes() == name {
        first.clone()
    } else {
        shell_word(Path::new(OsStr::from_bytes(name)))
    };
    let place = shell_word(&root.canonicalize().unwrap_or_else(|_| root.to_owned()));
    let clear = |flag: &str| {
        format!("git -C {place} update-index {flag} {word} (and the same for each other file)")
    };
    let (what, step) = match kind {
        Hidden::AssumeUnchanged => ("marked assume-unchanged", clear("--no-assume-unchanged")),
        Hidden::SkipWorktree if is_sparse(root)? => (
            "marked skip-worktree",
            format!("git -C {place} sparse-checkout disable"),
        ),
        Hidden::SkipWorktree => ("marked skip-worktree", clear("--no-skip-worktree")),
    };
    Err(GitError(format!(
        "{} tracked files are hidden from the check by the index. The first is {first}, {what}. Next step: {step}, then run the command again.",
        hidden.len()
    )))
}

pub fn is_project_file(root: &Path, relative: &str) -> bool {
    let mut walked = root.to_path_buf();
    let mut last_is_file = false;
    for part in Path::new(relative).components() {
        match part {
            Component::CurDir => continue,
            Component::Normal(name) => walked.push(name),
            _ => return false,
        }
        let Ok(found) = fs::symlink_metadata(&walked) else {
            return false;
        };
        let kind = found.file_type();
        if kind.is_symlink() {
            return false;
        }
        last_is_file = kind.is_file();
    }
    last_is_file
}

pub fn read_project_file(root: &Path, relative: &str) -> Option<Vec<u8>> {
    if is_project_file(root, relative) {
        fs::read(root.join(relative)).ok()
    } else {
        None
    }
}

pub(crate) fn project_text(root: &Path, relative: &str) -> Option<String> {
    String::from_utf8(read_project_file(root, relative)?).ok()
}

pub fn tree_paths(root: &Path, under: &str) -> Result<Vec<String>, GitError> {
    let under = if under.is_empty() { "." } else { under };
    let out = git(
        root,
        &["ls-files", "-co", "--exclude-standard", "-z", "--", under],
        None,
    )?;
    Ok(present(root, split_nul(&out)?.into_iter()))
}

/// The paths that are there and are no folder, each one time.
fn present(root: &Path, paths: impl Iterator<Item = String>) -> Vec<String> {
    let mut paths: Vec<String> = paths
        .filter(|path| fs::symlink_metadata(root.join(path)).is_ok_and(|found| !found.is_dir()))
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

/// The files of the project, tracked or new, that hold one of these texts.
pub(crate) fn paths_with(root: &Path, texts: &[&str]) -> Result<Vec<String>, GitError> {
    let found = files_now_holding(root, texts, &["."])?;
    Ok(present(root, found.into_iter()))
}

/// The files that Git leaves out by a rule and whose name fits `pattern`.
pub(crate) fn ignored_paths(root: &Path, pattern: &str) -> Result<Vec<String>, GitError> {
    let out = git(
        root,
        &["ls-files", "-oi", "--exclude-standard", "-z", "--", pattern],
        None,
    )?;
    Ok(present(root, split_nul(&out)?.into_iter()))
}

pub fn tree_files(root: &Path, under: &str) -> Result<Vec<String>, GitError> {
    Ok(tree_paths(root, under)?
        .into_iter()
        .filter(|path| is_project_file(root, path))
        .collect())
}

/// When the first commit that this clone knows with the file was made, in seconds.
pub(crate) fn first_commit_time(root: &Path, path: &str) -> Result<Option<i64>, GitError> {
    let args = [
        "log",
        "--no-show-signature",
        "--diff-filter=A",
        "--format=%ct",
        "HEAD",
        "--",
        path,
    ];
    let times = git(root, &args, None)?;
    Ok(strict_text(&times, "a time")?
        .lines()
        .filter_map(|time| time.parse().ok())
        .min())
}

pub fn files_at(root: &Path, rev: &str, under: &str) -> Result<Vec<String>, GitError> {
    let out = git(
        root,
        &["ls-tree", "-r", "-z", "--name-only", rev, "--", under],
        None,
    )?;
    split_nul(&out)
}

pub(crate) fn is_link_at(root: &Path, rev: &str, path: &str) -> Result<bool, GitError> {
    let out = git(root, &["ls-tree", rev, "--", path], None)?;
    Ok(out.starts_with(SYMLINK.as_bytes()))
}

/// The links and the folders of submodules at a commit.
pub(crate) fn links_and_submodules_at(
    root: &Path,
    rev: &str,
) -> Result<(Vec<String>, Vec<String>), GitError> {
    let (mut links, mut submodules) = (Vec::new(), Vec::new());
    for (mode, _, path) in tree_records(root, &[rev])? {
        match mode.as_str() {
            SYMLINK => links.push(path),
            GITLINK => submodules.push(path),
            _ => {}
        }
    }
    Ok((links, submodules))
}

/// The links of a commit from the top of the repository, each with its target as it is written.
pub(crate) fn link_targets(top: &Path, rev: &str) -> Result<Vec<(String, Vec<u8>)>, GitError> {
    let mut links = tree_records(top, &[rev])?;
    links.retain(|(mode, ..)| mode == SYMLINK);
    let ids: Vec<&str> = links.iter().map(|(_, id, _)| id.as_str()).collect();
    let targets = blobs(top, &ids)?;
    let names = links.into_iter().map(|(.., path)| path);
    Ok(names.zip(targets).collect())
}

/// By path, the object of each file at a commit.
pub(crate) fn objects_at(root: &Path, rev: &str) -> Result<BTreeMap<String, String>, GitError> {
    let records = tree_records(root, &["--full-tree", rev])?.into_iter();
    Ok(records.map(|(_, id, path)| (path, id)).collect())
}

pub(crate) fn file_at(root: &Path, rev: &str, path: &str) -> Result<Option<Vec<u8>>, GitError> {
    if !files_at(root, rev, path)?.iter().any(|found| found == path) {
        return Ok(None);
    }
    git(root, &["show", &format!("{rev}:./{path}")], None).map(Some)
}

/// The path and the bytes of each file under the folders at a commit, from two starts of Git, and one more for each
/// further 500 folders, so the arguments stay within the limit of the system. A link is left out.
pub(crate) fn texts_at(
    root: &Path,
    rev: &str,
    folders: &[String],
) -> Result<Vec<(String, Vec<u8>)>, GitError> {
    if folders.is_empty() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for part in folders.chunks(500) {
        let mut args = vec![rev, "--"];
        args.extend(part.iter().map(String::as_str));
        files.extend(tree_records(root, &args)?);
    }
    // A folder and a file below it can stand in two parts.
    if folders.len() > 500 {
        files.sort_by(|a, b| a.2.cmp(&b.2));
        files.dedup_by(|a, b| a.2 == b.2);
    }
    files.retain(|(mode, ..)| mode.starts_with("100"));
    let ids: Vec<&str> = files.iter().map(|(_, id, _)| id.as_str()).collect();
    let texts = blobs(root, &ids)?;
    Ok(files
        .into_iter()
        .map(|(.., path)| path)
        .zip(texts)
        .collect())
}

pub fn write_base_manifests(root: &Path, base: &str, into: &Path) -> Result<Vec<String>, GitError> {
    let mut paths = Vec::new();
    let mut manifests = Vec::new();
    for (_, id, path) in tree_records(root, &[base, "--"])? {
        if path.rsplit('/').next() == Some("package.json") || path == crate::project::FILE {
            manifests.push((id, path.clone()));
        }
        paths.push(path);
    }
    let ids: Vec<&str> = manifests.iter().map(|(id, _)| id.as_str()).collect();
    for (blob, (_, path)) in blobs(root, &ids)?.into_iter().zip(&manifests) {
        let target = into.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| GitError(error.to_string()))?;
        }
        fs::write(&target, blob).map_err(|error| GitError(error.to_string()))?;
    }
    Ok(paths)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedLine {
    pub path: String,
    pub line: u32,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Added {
    pub lines: Vec<AddedLine>,
    pub unknown: Vec<String>,
}

/// Whether a remote has an address here, and `core.hooksPath`, from one start of Git.
pub(crate) fn remote_and_hooks_path(root: &Path) -> Result<(bool, Option<String>), GitError> {
    let program = trusted_git(root)?;
    accepted(&program, root)?;
    let keys = r"^(core\.hookspath|remote\..*\.url)$";
    let args = ["config", "--null", "--type=path", "--get-regexp", keys];
    let output = as_the_person(&program, root)
        .args(args)
        .output()
        .map_err(cannot_start)?;
    if output.status.code() == Some(1) {
        return Ok((false, None));
    }
    let (mut has_remote, mut hooks) = (false, None);
    for entry in utf8(&succeeded(&args, output)?)?.split_terminator('\0') {
        match entry.split_once('\n') {
            Some(("core.hookspath", value)) => hooks = Some(value.to_owned()),
            _ => has_remote |= entry.starts_with("remote."),
        }
    }
    Ok((has_remote, hooks))
}

/// Whether a file of the commit holds this text. The text can be a secret, so Git reads it from its
/// input and no list of processes shows it.
pub(crate) fn holds(root: &Path, commit: &str, text: &[u8]) -> Result<bool, GitError> {
    let line = text.split(|byte| *byte == b'\n').next().unwrap_or_default();
    if line.is_empty() {
        return Ok(false);
    }
    let args = [
        "grep",
        "-l",
        "-z",
        "-a",
        "--full-name",
        "--fixed-strings",
        "--no-color",
        "-f",
        "-",
        commit,
    ];
    let output = fed(root, &args, [line, b"\n"].concat())?;
    if output.status.code() == Some(1) {
        return Ok(false);
    }
    for found in succeeded(&args, output)?.split(|byte| *byte == 0) {
        if found.is_empty() {
            continue;
        }
        let blob = git(root, &["cat-file", "blob", utf8(found)?], None)?;
        let is_apart = |at: Option<usize>| {
            let byte = at.and_then(|at| blob.get(at));
            byte.is_none_or(|byte| !byte.is_ascii_alphanumeric())
        };
        let mut parts = blob.windows(text.len()).enumerate();
        // A piece of a longer text is another key.
        if parts.any(|(at, part)| {
            part == text && is_apart(at.checked_sub(1)) && is_apart(at.checked_add(text.len()))
        }) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether these paths are files of the tree `held` that differ only by the person's own settings,
/// such as a filter of Git LFS. A file that only the person's own ignore list hides is no such one.
pub(crate) fn is_clean_for_the_person(
    root: &Path,
    held: &str,
    differ: &[String],
) -> Result<bool, GitError> {
    // The systems write these for their folder views.
    const OF_THE_SYSTEM: [&str; 3] = [".DS_Store", "Thumbs.db", "desktop.ini"];
    let records = tree_records(root, &["--full-tree", held])?;
    let modes: BTreeMap<&str, &str> = records
        .iter()
        .map(|(mode, _, path)| (path.as_str(), mode.as_str()))
        .collect();
    let is_file = |path: &String| {
        let name = path.rsplit('/').next().unwrap_or(path);
        let mode = modes.get(path.as_str());
        mode.map_or(OF_THE_SYSTEM.contains(&name), |mode| {
            mode.starts_with("100")
        })
    };
    if !differ.iter().all(is_file) {
        return Ok(false);
    }
    let program = trusted_git(root)?;
    accepted(&program, root)?;
    let args = [
        "--no-optional-locks",
        "status",
        "--porcelain",
        "--untracked-files=normal",
        "--ignore-submodules=none",
        "--",
        ":(top)",
    ];
    let output = person_git(&program, root)
        .args(args)
        .args(but_work_folders(root)?)
        .output()
        .map_err(cannot_start)?;
    Ok(succeeded(&args, output)?.is_empty())
}

/// The value of `core.hooksPath` that Git follows in the repository of `root`, when it is set.
pub(crate) fn hooks_path(root: &Path) -> Result<Option<String>, GitError> {
    let program = trusted_git(root)?;
    accepted(&program, root)?;
    let args = ["config", "--null", "--type=path", "--get", "core.hooksPath"];
    let output = as_the_person(&program, root)
        .args(args)
        .output()
        .map_err(cannot_start)?;
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    let told = succeeded(&args, output)?;
    let value = told.strip_suffix(&[0]).unwrap_or(&told);
    Ok(Some(utf8(value)?.to_owned()))
}

/// The file or other place that sets the `core.hooksPath` that Git follows.
pub(crate) fn hooks_path_origin(root: &Path) -> Result<String, GitError> {
    let program = trusted_git(root)?;
    let args = [
        "config",
        "--null",
        "--show-origin",
        "--get",
        "core.hooksPath",
    ];
    let output = as_the_person(&program, root)
        .args(args)
        .output()
        .map_err(cannot_start)?;
    let told = succeeded(&args, output)?;
    let origin = told.split(|byte| *byte == 0).next().unwrap_or_default();
    let origin = utf8(origin)?;
    Ok(origin.strip_prefix("file:").unwrap_or(origin).to_owned())
}

pub(crate) fn is_tracked(root: &Path, path: &Path) -> Result<bool, GitError> {
    let spec = format!(":(literal){}", path_text(path)?);
    let told = git(root, &["ls-files", "-z", "--", &spec], None)?;
    Ok(!told.is_empty())
}

/// The files that Git tracks. A name that is not UTF-8 is left out.
pub(crate) fn tracked(root: &Path) -> Result<BTreeSet<String>, GitError> {
    let listed = git(root, &["ls-files", "-z"], None)?;
    Ok(readable(&listed))
}

/// The files at a commit. A name that is not UTF-8 is left out.
pub(crate) fn readable_at(root: &Path, rev: &str) -> Result<BTreeSet<String>, GitError> {
    let listed = git(root, &["ls-tree", "-r", "-z", "--name-only", rev], None)?;
    Ok(readable(&listed))
}

fn readable(listed: &[u8]) -> BTreeSet<String> {
    let names = listed.split(|byte| *byte == 0);
    names
        .filter(|name| !name.is_empty())
        .filter_map(|name| utf8(name).ok().map(str::to_owned))
        .collect()
}

/// The mode of a file in the index, such as `100644`.
pub(crate) fn index_mode(root: &Path, path: &str) -> Result<Option<String>, GitError> {
    let spec = format!(":(literal){path}");
    let told = git(root, &["ls-files", "--stage", "-z", "--", &spec], None)?;
    Ok(utf8(&told)?
        .split_once(' ')
        .map(|(mode, _)| mode.to_owned()))
}

/// If Git takes the execute bit of a new file from the disk.
pub(crate) fn reads_modes(root: &Path) -> Result<bool, GitError> {
    let args = [
        "config",
        "--type=bool",
        "--default=true",
        "--get",
        "core.fileMode",
    ];
    Ok(git(root, &args, None)?.trim_ascii() != b"false")
}

pub(crate) fn is_ignored(root: &Path, path: &Path) -> Result<bool, GitError> {
    check_ignore(root, &[], path_text(path)?)
}

pub(crate) fn check_ignore(root: &Path, more: &[&str], path: &str) -> Result<bool, GitError> {
    let args = [&["check-ignore", "--quiet"], more, &["--", path]].concat();
    let output = git_output(root, &args, None)?;
    if output.status.code() == Some(1) {
        return Ok(false);
    }
    succeeded(&args, output).map(|_| true)
}

/// Each path with a mark of these that `.gitattributes` gives it. The path need not exist.
pub(crate) fn attributes(
    root: &Path,
    paths: &[String],
    marks: &[&str],
) -> Result<BTreeSet<(String, String)>, GitError> {
    let args = [&["check-attr", "--stdin", "-z"], marks].concat();
    let asked: String = paths.iter().map(|path| format!("{path}\0")).collect();
    let data = succeeded(&args, fed(root, &args, asked)?)?;
    let values: Vec<_> = utf8(&data)?.split_terminator('\0').collect();
    let mut found = BTreeSet::new();
    for row in values.chunks(3) {
        let [path, mark, value] = row else {
            return Err(GitError("git check-attr returned a partial record".into()));
        };
        if matches!(*value, "set" | "true") {
            found.insert(((*path).to_owned(), (*mark).to_owned()));
        }
    }
    Ok(found)
}

enum Source {
    Changed(String, String),
    All(String),
    Unknown,
}

const GITLINK: &str = "160000";
const SYMLINK: &str = "120000";

pub(crate) fn text_lines(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .split_inclusive('\n')
        .map(|line| line.trim_end_matches('\n').to_owned())
        .collect()
}

/// The lines of a text that another form of it does not hold, and the lines behind which the other
/// form only has a line more. The place before the first line is 0. Lines are laid beside each other without their
/// blanks, so a line does not stand beside an equal one of another depth.
pub(crate) fn other_lines(text: &str, form: &str) -> (BTreeSet<u32>, BTreeSet<u32>) {
    let (text, form) = (text.replace("\r\n", "\n"), form.replace("\r\n", "\n"));
    let text: Vec<_> = text.split_inclusive('\n').collect();
    let form: Vec<_> = form.split_inclusive('\n').collect();
    let bare = |lines: &[&str]| -> Vec<String> {
        let lines = lines.iter().map(|line| line.split_whitespace());
        lines.map(Iterator::collect).collect()
    };
    let (mut found, mut gaps) = (Vec::new(), Vec::new());
    for op in similar::capture_diff_slices(similar::Algorithm::Myers, &bare(&text), &bare(&form)) {
        let here = op.old_range();
        match op.tag() {
            similar::DiffTag::Equal => {
                let pairs = here.zip(op.new_range());
                let other = pairs.filter(|(at, to)| text.get(*at) != form.get(*to));
                found.extend(other.map(|(at, _)| at + 1));
            }
            similar::DiffTag::Insert => gaps.push(here.start),
            similar::DiffTag::Delete | similar::DiffTag::Replace => {
                found.extend(here.map(|index| index + 1));
            }
        }
    }
    let numbers = |all: Vec<usize>| {
        let all = all.into_iter();
        all.filter_map(|line| u32::try_from(line).ok()).collect()
    };
    (numbers(found), numbers(gaps))
}

/// The lines that the head has and the base has not, with their number.
pub(crate) fn inserted(base: &str, head: &str) -> Vec<(u32, String)> {
    let base: Vec<_> = base.split_inclusive('\n').collect();
    let head: Vec<_> = head.split_inclusive('\n').collect();
    similar::TextDiff::from_slices(&base, &head)
        .iter_all_changes()
        .filter(|change| change.tag() == similar::ChangeTag::Insert)
        .filter_map(|change| {
            let number = u32::try_from(change.new_index()? + 1).ok()?;
            Some((number, change.value().trim_end_matches('\n').to_owned()))
        })
        .collect()
}

/// The numbers of the lines of `old`, from 0, that stand in `now` too, in the same order.
fn kept(old: &[&str], now: &[&str]) -> BTreeSet<usize> {
    let diff = similar::TextDiff::from_slices(old, now);
    let same = diff
        .iter_all_changes()
        .filter(|change| change.tag() == similar::ChangeTag::Equal);
    same.filter_map(|change| change.old_index()).collect()
}

/// `base` with each part in the form of `tidy` that `now` has in that form. A change can bring a part of a file into the format.
pub(crate) fn blended(base: &str, tidy: &str, now: &str) -> String {
    fn parts(text: &str) -> Vec<&str> {
        text.split_inclusive('\n').collect()
    }
    let (old, new, now) = (parts(base), parts(tidy), parts(now));
    let (in_old, in_new) = (kept(&old, &now), kept(&new, &now));
    let diff = similar::TextDiff::from_slices(&old, &new);
    let mut text = String::new();
    for step in diff.ops() {
        let is_full =
            |all: &[&str], at: &usize| all.get(*at).is_some_and(|line| !line.trim().is_empty());
        let was: Vec<usize> = step.old_range().filter(|at| is_full(&old, at)).collect();
        let is: Vec<usize> = step.new_range().filter(|at| is_full(&new, at)).collect();
        let count = |all: &[usize], held: &BTreeSet<usize>| {
            all.iter().filter(|at| held.contains(at)).count()
        };
        let stayed = count(&was, &in_old);
        // A part that is there as it was stays, also when another place has lines of its tidy form.
        let part = if stayed < was.len() && count(&is, &in_new) > stayed {
            new.get(step.new_range())
        } else {
            old.get(step.old_range())
        };
        text.extend(part.unwrap_or_default().iter().copied());
    }
    text
}

fn source_lines(source: &Source) -> Option<Vec<(u32, String)>> {
    match source {
        Source::Changed(before, head) => Some(inserted(
            &before.replace("\r\n", "\n"),
            &head.replace("\r\n", "\n"),
        )),
        Source::All(text) => Some(
            text_lines(text)
                .into_iter()
                .enumerate()
                .map(|(index, line)| (u32::try_from(index + 1).unwrap_or(u32::MAX), line))
                .collect(),
        ),
        Source::Unknown => None,
    }
}

pub fn added_lines(root: &Path, base: &str, changes: &[Change]) -> Result<Added, GitError> {
    added_lines_matching(root, base, changes, |_| true)
}

pub(crate) fn added_lines_matching(
    root: &Path,
    base: &str,
    changes: &[Change],
    include: impl Fn(&str) -> bool,
) -> Result<Added, GitError> {
    Ok(added_lines_keeping(root, base, changes, include, |_| false)?.0)
}

/// A changed file as text, and what the base holds under the same path.
pub(crate) struct Texts {
    pub(crate) before: Option<String>,
    pub(crate) now: String,
}

/// The added lines, with both texts of each file that `keep` names, so no other reader asks for them again.
pub(crate) fn added_lines_keeping(
    root: &Path,
    base: &str,
    changes: &[Change],
    include: impl Fn(&str) -> bool,
    keep: impl Fn(&str) -> bool,
) -> Result<(Added, BTreeMap<String, Texts>), GitError> {
    let mut added = Added {
        lines: Vec::new(),
        unknown: Vec::new(),
    };
    let mut kept = BTreeMap::new();
    changed_sources(root, base, Some(changes), include, |path, source| {
        let Some(lines) = source_lines(&source) else {
            added.unknown.push(path);
            return Ok(());
        };
        added
            .lines
            .extend(lines.into_iter().map(|(line, text)| AddedLine {
                path: path.clone(),
                line,
                text,
            }));
        if keep(&path) {
            let texts = match source {
                Source::Changed(before, now) => Texts {
                    before: Some(before),
                    now,
                },
                Source::All(now) => Texts { before: None, now },
                Source::Unknown => return Ok(()),
            };
            kept.insert(path, texts);
        }
        Ok(())
    })?;
    Ok((added, kept))
}

/// The text at `base` of each file in `wanted` that the working tree holds changed.
pub(crate) fn modified_texts(
    root: &Path,
    base: &str,
    wanted: &BTreeSet<&str>,
) -> Result<BTreeMap<String, String>, GitError> {
    texts_before(root, base, wanted, 'M')
}

/// The text at `base` of each file in `wanted` that the working tree lost.
pub(crate) fn deleted_texts(
    root: &Path,
    base: &str,
    wanted: &BTreeSet<&str>,
) -> Result<BTreeMap<String, String>, GitError> {
    texts_before(root, base, wanted, 'D')
}

fn texts_before(
    root: &Path,
    base: &str,
    wanted: &BTreeSet<&str>,
    status: char,
) -> Result<BTreeMap<String, String>, GitError> {
    let mut entries = raw_entries(root, base)?;
    let is_opaque = |mode: &str| mode == GITLINK || mode == SYMLINK;
    entries.retain(|entry| {
        entry.status == status
            && !is_opaque(&entry.src_mode)
            && wanted.contains(entry.path.as_str())
    });
    let ids: Vec<&str> = entries.iter().map(|entry| entry.src_sha.as_str()).collect();
    let olds = blobs(root, &ids)?;
    let paths = entries.into_iter().map(|entry| entry.path);
    Ok(paths
        .zip(olds)
        .filter_map(|(path, old)| Some((path, String::from_utf8(old).ok()?)))
        .collect())
}

/// The path and the text at `base` of each file in `wanted` that Git calls renamed in `tree`.
pub(crate) fn renamed(
    root: &Path,
    base: &str,
    tree: &str,
    wanted: &BTreeSet<&str>,
) -> Result<BTreeMap<String, (String, Option<String>)>, GitError> {
    let options = [
        "diff",
        "--raw",
        "-z",
        "--find-renames=50%",
        "-l1000",
        "--diff-filter=R",
    ];
    let out = git(
        root,
        &[&options, &DIFF_OPTIONS[1..], &[base, tree, "--"]].concat(),
        None,
    )?;
    let words = split_nul(&out)?;
    let mut moved = Vec::new();
    for record in words.chunks(3) {
        let read = match record {
            [meta, from, to] if meta.contains(" R") => {
                meta.split(' ').nth(2).map(|id| (id, from, to))
            }
            _ => None,
        };
        let (id, from, to) = read.ok_or_else(|| {
            GitError(format!(
                "git diff printed a rename that cannot be read: {record:?}"
            ))
        })?;
        if wanted.contains(to.as_str()) {
            moved.push((id, from, to));
        }
    }
    let ids: Vec<&str> = moved.iter().map(|(id, ..)| *id).collect();
    // A base text that cannot be read holds no old finding.
    let olds = blobs(root, &ids).unwrap_or_default();
    let mut olds = olds.into_iter().map(|blob| String::from_utf8(blob).ok());
    Ok(moved
        .into_iter()
        .map(|(_, from, to)| (to.clone(), (from.clone(), olds.next().flatten())))
        .collect())
}

/// The path and the text at `base` of each file in `wanted` that the base holds, also under another name.
pub(crate) fn before(
    root: &Path,
    base: &str,
    wanted: &BTreeSet<&str>,
) -> Result<BTreeMap<String, (String, Option<String>)>, GitError> {
    if wanted.is_empty() || base == EMPTY_TREE {
        return Ok(BTreeMap::new());
    }
    let entries = raw_entries(root, base)?;
    let held: Vec<&Entry> = entries
        .iter()
        .filter(|entry| wanted.contains(entry.path.as_str()))
        .filter(|entry| entry.src_sha.contains(|digit| digit != '0') && entry.src_mode != GITLINK)
        .collect();
    let ids: Vec<&str> = held.iter().map(|entry| entry.src_sha.as_str()).collect();
    let olds = blobs(root, &ids)?;
    let mut found: BTreeMap<_, _> = held
        .iter()
        .zip(olds)
        .map(|(entry, old)| {
            let path = entry.path.clone();
            (path.clone(), (path, String::from_utf8(old).ok()))
        })
        .collect();
    let fresh: BTreeSet<&str> = wanted
        .iter()
        .filter(|path| !found.contains_key(**path))
        .copied()
        .collect();
    if !fresh.is_empty() && entries.iter().any(|entry| entry.status == 'D') {
        found.extend(renamed(root, base, &TreeHasher::new(root).hash()?, &fresh)?);
    }
    Ok(found)
}

/// The base text of each file in `wanted` that a deleted file became: one with the same text, or else
/// one that gave it at least half of its lines.
pub(crate) fn moved_texts(
    root: &Path,
    base: &str,
    changes: &[Change],
    wanted: &BTreeSet<&str>,
) -> Result<BTreeMap<String, String>, GitError> {
    const MOST_PAIRS: usize = 100_000;
    // A script can move to another ending of the compiler.
    let kind = |path: &str| {
        let ending = path.rsplit_once('.').map(|(_, ending)| ending.to_owned());
        ending.filter(|_| !crate::tsc::is_source(path))
    };
    let kinds: BTreeSet<_> = wanted.iter().map(|path| kind(path)).collect();
    let is_gone = |change: &&Change| change.deleted && kinds.contains(&kind(&change.path));
    let gone: Vec<String> = changes
        .iter()
        .filter(is_gone)
        .map(|change| change.path.clone())
        .collect();
    if gone.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut olds = BTreeMap::new();
    for part in gone.chunks(500) {
        for (path, bytes) in texts_at(root, base, part)? {
            if let Ok(text) = String::from_utf8(bytes) {
                olds.insert(path, text);
            }
        }
    }
    let at_base: BTreeSet<String> = files_at(root, base, ".")?.into_iter().collect();
    let is_new = |file: &&&str| !at_base.contains(**file);
    let nows: Vec<(&str, String)> = wanted
        .iter()
        .filter(is_new)
        .filter_map(|file| Some((*file, project_text(root, file)?)))
        .collect();
    let mut by_text: BTreeMap<(Option<String>, &str), Vec<&String>> = BTreeMap::new();
    for (path, text) in olds.iter().rev() {
        by_text.entry((kind(path), text)).or_default().push(path);
    }
    let (mut found, mut used) = (BTreeMap::new(), BTreeSet::new());
    let mut news = Vec::new();
    for (file, now) in &nows {
        let same = by_text.get_mut(&(kind(file), now.as_str()));
        if let Some(from) = same.and_then(Vec::pop) {
            used.insert(from);
            found.insert((*file).to_owned(), now.clone());
        } else {
            news.push((*file, now));
        }
    }
    let left: Vec<_> = olds
        .iter()
        .filter(|(path, _)| !used.contains(path))
        .map(|(path, text)| (path, counted(text)))
        .collect();
    if news.len().saturating_mul(left.len()) > MOST_PAIRS {
        return Ok(found);
    }
    let mut pairs = Vec::new();
    for (file, now) in &news {
        let lines = counted(now);
        let all: usize = lines.values().sum();
        for (from, old) in left.iter().filter(|(from, _)| kind(from) == kind(file)) {
            let shared = lines
                .iter()
                .map(|(line, count)| old.get(line).map_or(0, |held| *count.min(held)));
            let new = all - shared.sum::<usize>();
            if new * 2 <= all && new < all {
                pairs.push((new, *file, *from));
            }
        }
    }
    pairs.sort_unstable();
    for (_, file, from) in pairs {
        if !found.contains_key(file) && used.insert(from) {
            found.insert(file.to_owned(), olds.get(from).cloned().unwrap_or_default());
        }
    }
    Ok(found)
}

/// Each file in `wanted` that took the text of a file whose place now holds another one, as when
/// `git mv` frees a name for a new file. It gives the old path and text, as `renamed` does. `held`
/// is the base text of the changed files.
pub(crate) fn moved_aside(
    root: &Path,
    base: &str,
    held: &BTreeMap<String, Vec<u8>>,
    wanted: &BTreeSet<&str>,
) -> Result<BTreeMap<String, (String, Option<String>)>, GitError> {
    let text = |bytes: Option<Vec<u8>>| bytes.and_then(|bytes| String::from_utf8(bytes).ok());
    if wanted.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut others = Vec::new();
    for (path, bytes) in held {
        let old = text(Some(bytes.clone()));
        let now = text(read_project_file(root, path));
        if let (Some(old), Some(now)) = (old, now)
            && mostly_left(&old, &now)
        {
            others.push((path, old, now));
        }
    }
    if others.is_empty() {
        return Ok(BTreeMap::new());
    }
    let gone: Vec<Change> = others
        .iter()
        .map(|(path, ..)| Change {
            path: (*path).clone(),
            deleted: true,
        })
        .collect();
    let mut found = BTreeMap::new();
    for (file, old) in moved_texts(root, base, &gone, wanted)? {
        let Some(now) = text(read_project_file(root, &file)) else {
            continue;
        };
        let from = others
            .iter()
            .position(|(_, held, left)| *held == old && shared(&old, &now) > shared(&old, left));
        if let Some(from) = from {
            found.insert(file, (others.swap_remove(from).0.clone(), Some(old)));
        }
    }
    Ok(found)
}

/// The same as `moved_texts`, but nothing when a test went away with the move.
pub(crate) fn moved_texts_beside_their_tests(
    root: &Path,
    base: &str,
    changes: &[Change],
    wanted: &BTreeSet<&str>,
) -> Result<BTreeMap<String, String>, GitError> {
    let moved = |wanted| moved_texts(root, base, changes, wanted);
    let olds = moved(wanted)?;
    // The old place can have had a test, so a test that went away with the move takes nothing off.
    let is_test = |change: &&Change| {
        crate::verify::is_test_file(&change.path) || change.path.ends_with("_test.dart")
    };
    let tests = changes.iter().filter(is_test);
    let (gone, left): (Vec<_>, Vec<_>) = tests.partition(|change| change.deleted);
    if !olds.is_empty() && !gone.is_empty() {
        let left = left.iter().map(|change| change.path.as_str()).collect();
        if moved(&left)?.len() < gone.len() {
            return Ok(BTreeMap::new());
        }
    }
    Ok(olds)
}

/// Whether less than half of the lines of a file's text now were in its old text, so the old text may have moved to another file.
pub(crate) fn mostly_left(old: &str, now: &str) -> bool {
    shared(old, now) * 2 < counted(now).values().sum()
}

/// How many lines of the text now stand in the old text too.
fn shared(old: &str, now: &str) -> usize {
    let old = counted(old);
    let lines = counted(now).into_iter();
    let shared = lines.map(|(line, count)| old.get(&line).map_or(0, |held| count.min(*held)));
    shared.sum()
}

/// How often each line stands in a text, without the lines that hold no word. What a formatter
/// changes in a line does not count.
fn counted(text: &str) -> std::collections::HashMap<String, usize> {
    let mut lines = std::collections::HashMap::new();
    let has_word = |line: &&str| line.contains(char::is_alphanumeric);
    let is_kept = |one: &char| !one.is_whitespace() && ![';', ',', '(', ')'].contains(one);
    for line in text.lines().filter(has_word) {
        let line = line.replace('\'', "\"").chars().filter(is_kept).collect();
        *lines.entry(line).or_default() += 1;
    }
    lines
}

pub(crate) fn inserted_lines(base: &str, head: &str) -> BTreeSet<u32> {
    let lines = source_lines(&Source::Changed(base.to_owned(), head.to_owned()));
    let numbers = lines.into_iter().flatten().map(|(number, _)| number);
    numbers.collect()
}

fn has_no_lines(entry: &Entry) -> bool {
    let opaque = |mode: &str| mode == GITLINK || mode == SYMLINK;
    match entry.status {
        'A' | 'T' => opaque(&entry.dst_mode),
        'M' => opaque(&entry.src_mode) || opaque(&entry.dst_mode),
        _ => true,
    }
}

fn changed_sources(
    root: &Path,
    base: &str,
    changes: Option<&[Change]>,
    include: impl Fn(&str) -> bool,
    mut visit: impl FnMut(String, Source) -> Result<(), GitError>,
) -> Result<(), GitError> {
    let entries: Vec<Entry> = raw_entries(root, base)?
        .into_iter()
        .filter(|entry| entry.status != 'D' && include(&entry.path))
        .collect();
    let ids: Vec<&str> = entries
        .iter()
        .filter(|entry| entry.status == 'M' && !has_no_lines(entry))
        .map(|entry| entry.src_sha.as_str())
        .collect();
    let mut olds = blobs(root, &ids)?.into_iter();
    for entry in entries {
        if has_no_lines(&entry) {
            visit(entry.path, Source::Unknown)?;
            continue;
        }
        let head = read_text(root, &entry.path)?;
        let before = if matches!(entry.status, 'M') {
            olds.next().and_then(|blob| String::from_utf8(blob).ok())
        } else {
            Some(String::new())
        };
        let source = match (before, head) {
            (Some(before), Some(head)) => Source::Changed(before, head),
            _ => Source::Unknown,
        };
        visit(entry.path, source)?;
    }
    let untracked = untracked(root)?;
    let wanted = changes.map(|changes| {
        changes
            .iter()
            .map(|change| change.path.as_str())
            .collect::<BTreeSet<_>>()
    });
    for path in untracked {
        if wanted
            .as_ref()
            .is_some_and(|set| !set.contains(path.as_str()))
            || !include(&path)
        {
            continue;
        }
        let source = read_text(root, &path)?.map_or(Source::Unknown, Source::All);
        visit(path, source)?;
    }
    Ok(())
}

fn read_text(root: &Path, path: &str) -> Result<Option<String>, GitError> {
    if !is_project_file(root, path) {
        return Ok(None);
    }
    let bytes = fs::read(root.join(path))
        .map_err(|error| GitError(format!("the changed file {path} cannot be read: {error}")))?;
    Ok(String::from_utf8(bytes).ok())
}

pub struct TreeHasher {
    root: PathBuf,
    index: PathBuf,
    /// The content of the last index that hides no file.
    shown: Mutex<Option<String>>,
}

#[test]
fn simultaneous_hashers_have_distinct_indexes() -> Result<(), GitError> {
    let start = std::sync::Barrier::new(2);
    let pair = || {
        (0..200)
            .map(|_| {
                start.wait();
                TreeHasher::new(Path::new(".")).index
            })
            .collect::<Vec<_>>()
    };
    let (left, right) = std::thread::scope(|scope| {
        let other = scope.spawn(pair);
        (pair(), other.join())
    });
    let right = right.map_err(|_| GitError("hasher thread failed".into()))?;
    let distinct = left.into_iter().zip(right).filter(|(a, b)| a != b).count();
    assert_eq!(distinct, 200, "simultaneous hashers shared an index name");
    Ok(())
}

#[cfg(test)]
fn guard_test_repo() -> Result<(crate::work::TempFolder, TreeHasher), Box<dyn std::error::Error>> {
    let folder = crate::work::TempFolder::create("guard-loss")?;
    let root = folder.path().join("repo");
    fs::create_dir(&root)?;
    assert!(
        crate::work::tool_command(Path::new("git"), &root)
            .args(["init", "-q"])
            .status()?
            .success()
    );
    fs::write(root.join("file"), "content")?;
    let hasher = TreeHasher {
        root,
        index: folder.path().join("index"),
        shown: Mutex::new(None),
    };
    Ok((folder, hasher))
}

#[test]
fn a_mark_that_comes_after_the_first_hash_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    let (_folder, hasher) = guard_test_repo()?;
    let git = |args: &[&str]| git(&hasher.root, args, None);
    git(&["add", "file"])?;
    let expected = hasher.hash()?;
    for mark in ["assume-unchanged", "skip-worktree"] {
        assert_eq!(hasher.hash()?, expected);
        git(&["update-index", &format!("--{mark}"), "file"])?;
        for _ in 0..2 {
            let said = hasher.hash().err().map(|error| error.0);
            assert!(said.is_some_and(|said| said.contains(mark)), "{mark}");
        }
        git(&["update-index", &format!("--no-{mark}"), "file"])?;
    }
    assert_eq!(hasher.hash()?, expected);
    Ok(())
}

#[test]
fn files_with_only_a_new_status_time_are_read_once_and_each_edit_is_still_found()
-> Result<(), Box<dyn std::error::Error>> {
    let (folder, hasher) = guard_test_repo()?;
    let root = hasher.root.canonicalize()?;
    let file = root.join("file");
    // A second name keeps the place on the disk, so no later file can get it.
    fs::hard_link(&file, folder.path().join("first"))?;
    git(&root, &["add", "file"], None)?;
    let real = root.join(".git/index");
    // An index that is younger than its files, so Git trusts the times in it.
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    fs::OpenOptions::new()
        .write(true)
        .open(&real)?
        .set_modified(later)?;
    let unread = |name: &str| -> Result<Vec<u8>, GitError> {
        let copy = folder.path().join(name);
        fresh_index(&root, &real, &copy)?;
        git(&root, &["diff-files", "--name-only"], Some(&copy))
    };
    assert_eq!(unread("same")?, b"");
    // Another file on the disk with the same time, as in a folder that was copied or restored.
    let time = fs::metadata(&file)?.modified()?;
    let put = |text: &str| {
        let made = folder.path().join("made");
        fs::write(&made, text)?;
        let opened = fs::OpenOptions::new().write(true).open(&made)?;
        opened.set_modified(time)?;
        fs::rename(&made, &file)
    };
    put("content")?;
    let before = fs::read(&real)?;
    let first = hasher.hash()?;
    assert_eq!(git(&root, &["diff-files", "--name-only"], None)?, b"file\n");
    assert_eq!(
        unread("moved")?,
        b"",
        "each start of Git reads the file again"
    );
    assert!(fs::read(&real)? == before, "the index was written again");
    assert_eq!(fs::metadata(&real)?.modified()?, later);
    assert_eq!(hasher.hash()?, first);

    // An edit with the size and the time of the known file.
    put("CONTENT")?;
    assert_eq!(unread("edited")?, b"file\n");
    assert_ne!(hasher.hash()?, first);
    // And a newly staged state is a new question.
    git(&root, &["add", "file"], None)?;
    assert_eq!(unread("staged")?, b"");
    Ok(())
}

#[test]
fn a_checkout_that_git_had_half_made_is_forgotten_and_no_entry_of_another_one()
-> Result<(), Box<dyn std::error::Error>> {
    let (folder, hasher) = guard_test_repo()?;
    let run = |args: &[&str]| -> Result<(), Box<dyn std::error::Error>> {
        let mut command = crate::work::tool_command(Path::new("git"), &hasher.root);
        let name = ["-c", "user.name=a", "-c", "user.email=a@example.invalid"];
        assert!(command.args(name).args(args).status()?.success());
        Ok(())
    };
    run(&["commit", "-q", "--allow-empty", "-m", "one"])?;
    let list = hasher.root.canonicalize()?.join(".git/worktrees");
    let make = |name: &str| -> Result<PathBuf, Box<dyn std::error::Error>> {
        let tree = folder.path().join(name);
        run(&["worktree", "add", "-q", "--detach", path_text(&tree)?])?;
        // A kill leaves the lock, and the files that Git writes last are not there.
        fs::write(list.join(name).join("locked"), "initializing")?;
        for file in ["HEAD", "commondir"] {
            fs::remove_file(list.join(name).join(file))?;
        }
        Ok(tree)
    };
    forget_checkout(&make("half")?)?;
    assert!(!list.join("half").exists());

    let (one, two) = (make("one")?, make("two")?);
    fs::copy(two.join(".git"), one.join(".git"))?;
    assert!(forget_checkout(&one).is_err());
    assert!(list.join("one").exists() && list.join("two").exists());
    Ok(())
}

#[test]
fn a_hash_retries_after_cleanup_replaces_its_guard() -> Result<(), Box<dyn std::error::Error>> {
    let (_folder, hasher) = guard_test_repo()?;
    let expected = TreeHasher::new(&hasher.root).hash()?;
    let mut attempts = Vec::new();
    let result = hasher.hash_with(|guard| {
        let file = fs::File::create_new(guard)?;
        attempts.push(guard.to_owned());
        if attempts.len() == 1 {
            fs::remove_file(guard)?;
            fs::write(guard, "replacement")?;
        }
        Ok(file)
    });
    assert_eq!(result?, expected);
    assert_eq!(attempts.len(), 2, "used a replaced guard");
    assert_ne!(attempts[0], attempts[1]);
    assert_eq!(fs::read_to_string(&attempts[0])?, "replacement");
    let mut lost = BTreeSet::new();
    let result = TreeHasher::new(&hasher.root).hash_with(|guard| {
        let file = fs::File::create_new(guard)?;
        if lost.len() < 12 {
            fs::remove_file(guard)?;
            assert!(lost.insert(guard.to_owned()));
        }
        Ok(file)
    });
    assert_eq!(result?, expected);
    assert_eq!(lost.len(), 12);
    Ok(())
}

#[test]
fn cleanup_holding_the_guard_keeps_it_while_the_hash_retries()
-> Result<(), Box<dyn std::error::Error>> {
    let (_folder, hasher) = guard_test_repo()?;
    let expected = hasher.hash()?;
    let mut held = None;
    let result = hasher.hash_with(|guard| {
        let file = fs::File::create_new(guard)?;
        if held.is_none() {
            let other = fs::File::open(guard)?;
            other.lock()?;
            held = Some(other);
        }
        Ok(file)
    });
    assert_eq!(result?, expected);
    assert!(
        hasher.index.with_added_extension("guard").exists(),
        "deleted a busy guard"
    );
    Ok(())
}

#[test]
fn a_preexisting_guard_forces_a_new_name() -> Result<(), Box<dyn std::error::Error>> {
    let (_folder, hasher) = guard_test_repo()?;
    let expected = hasher.hash()?;
    let guard = hasher.index.with_added_extension("guard");
    fs::write(&guard, "owned")?;
    assert_eq!(hasher.hash()?, expected);
    assert_eq!(fs::read_to_string(guard)?, "owned");
    Ok(())
}

#[test]
fn persistent_guard_losses_stop_and_release_only_our_guards()
-> Result<(), Box<dyn std::error::Error>> {
    let folder = crate::work::TempFolder::create("guard-limit")?;
    for case in ["released", "busy", "replaced"] {
        let index = folder.path().join(case);
        let first = index.with_added_extension("guard");
        let mut holder = None;
        // A child that another test thread starts holds such a copy until its exec.
        let mut copies = vec![];
        let mut attempts = 0;
        let result = IndexCopy::acquire(index, |guard| {
            attempts += 1;
            assert!(attempts <= 10_000, "guard losses never stopped");
            if attempts == 1 {
                let file = fs::File::create_new(guard)?;
                let other = fs::File::open(guard)?;
                other.lock()?;
                copies.push(other.try_clone()?);
                holder = Some(other);
                return Ok(file);
            }
            if attempts == 2 {
                if case == "replaced" {
                    fs::remove_file(&first)?;
                    fs::write(&first, "replacement")?;
                }
                if case != "busy"
                    && let Some(held) = holder.take()
                {
                    held.unlock()?;
                }
            }
            if attempts == 10_000 && case == "busy" {
                let file = fs::File::create_new(guard)?;
                fs::remove_file(guard)?;
                return Ok(file);
            }
            Err(std::io::ErrorKind::AlreadyExists.into())
        });
        let error = result.err().ok_or("used an unavailable guard")?;
        let cause = if case == "busy" {
            "removed"
        } else {
            "already in use"
        };
        assert_eq!(attempts, 10_000);
        assert!(
            error.0.contains("10000") && error.0.contains(cause),
            "{error}"
        );
        assert_eq!(first.exists(), case != "released", "{case}");
        if case == "replaced" {
            assert_eq!(fs::read_to_string(first)?, "replacement");
        }
    }
    Ok(())
}

#[test]
fn a_creation_error_names_the_guard_and_previous_losses() -> Result<(), Box<dyn std::error::Error>>
{
    let (_folder, hasher) = guard_test_repo()?;
    let mut attempts = 0;
    let mut last = PathBuf::new();
    let result = hasher.hash_with(|guard| {
        attempts += 1;
        if attempts <= 2 {
            let file = fs::File::create_new(guard)?;
            fs::remove_file(guard)?;
            return Ok(file);
        }
        assert_eq!(attempts, 3, "retried a missing temporary folder");
        last = guard.to_owned();
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "missing folder",
        ))
    });
    let message = result.err().ok_or("accepted a missing folder")?.to_string();
    for word in [shown(&last).as_str(), "lost 2", "removed", "missing folder"] {
        assert!(message.contains(word), "{message}");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn acquisition_stops_at_the_first_lock_error() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::OpenOptionsExt;
    let folder = crate::work::TempFolder::create("acquire-lock")?;
    let index = folder.path().join("index");
    let mut attempts = 0;
    let result = IndexCopy::acquire(index.clone(), |guard| {
        attempts += 1;
        assert_eq!(attempts, 1, "retried a permanent lock error");
        fs::File::create_new(guard)?;
        fs::OpenOptions::new()
            .read(true)
            .custom_flags(nix::libc::O_PATH)
            .open(guard)
    });
    let error = result.err().ok_or("accepted a failed lock")?;
    assert!(error.0.contains("cannot lock"), "{error}");
    assert_eq!(attempts, 1);
    assert!(!index.with_added_extension("guard").exists());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_guard_that_cannot_be_locked_is_removed() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::OpenOptionsExt;
    let folder = crate::work::TempFolder::create("guard-lock")?;
    let index = folder.path().join("index");
    let guard = index.with_added_extension("guard");
    fs::File::create_new(&guard)?;
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(nix::libc::O_PATH)
        .open(&guard)?;
    assert!(IndexCopy::lock(index.clone(), file.try_clone()?, None).is_err());
    assert!(
        guard.exists(),
        "cleanup deleted another owner's guard on a lock error"
    );
    assert!(IndexCopy::lock(index, file, Some(&mut LostGuards::default())).is_err());
    assert!(!guard.exists(), "left an unlocked guard after a lock error");
    Ok(())
}

#[test]
fn two_indexes_in_the_same_clock_tick_have_different_names() {
    assert_ne!(index_name(42, 123, 0), index_name(42, 123, 1));
}

fn index_name(pid: u32, nanos: u128, counter: u64) -> String {
    format!("hard-eng-index-{pid}-{nanos}{counter:020}")
}

fn index_path() -> PathBuf {
    let (nanos, counter) = crate::work::unique_parts();
    temp_dir().join(index_name(std::process::id(), nanos, counter))
}

impl TreeHasher {
    pub fn new(root: &Path) -> TreeHasher {
        TreeHasher {
            root: root.to_owned(),
            index: index_path(),
            shown: Mutex::new(None),
        }
    }

    pub fn hash(&self) -> Result<String, GitError> {
        self.hash_with(|guard| fs::File::create_new(guard))
    }

    fn hash_with(
        &self,
        create: impl FnMut(&Path) -> std::io::Result<fs::File>,
    ) -> Result<String, GitError> {
        static CLEANUP: std::sync::Once = std::sync::Once::new();
        CLEANUP.call_once(remove_abandoned_indexes);
        crate::clean_run::leftovers();
        let top = repository(&self.root)?;
        std::thread::scope(|scope| {
            let hidden = scope.spawn(|| self.refuse_hidden(&top));
            let tree = self.write_tree(&top, create);
            joined(hidden).and(tree)
        })
    }

    /// The marks that hide a file stand in the index alone, so the same index is asked one time.
    fn refuse_hidden(&self, top: &Path) -> Result<(), GitError> {
        let real = self.real_index()?;
        let index = || Some(crate::tools::sha256_hex(&fs::read(&real).ok()?));
        let shown = || self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        let before = index();
        if before.is_some() && *shown() == before {
            return Ok(());
        }
        refuse_hidden(top)?;
        if before == index() {
            *shown() = before;
        }
        Ok(())
    }

    fn real_index(&self) -> Result<PathBuf, GitError> {
        Ok(accepted(&trusted_git(&self.root)?, &self.root)?.index)
    }

    fn write_tree(
        &self,
        top: &Path,
        create: impl FnMut(&Path) -> std::io::Result<fs::File>,
    ) -> Result<String, GitError> {
        let real = self.real_index()?;
        let _hash = Hashing::begin().map_err(|e| GitError(format!("signal setup: {e}")))?;
        let copy = IndexCopy::acquire(self.index.clone(), create)?;
        let path = &copy.path;
        fresh_index(top, &real, path)?;
        let but = but_seen_work_folders(top)?;
        let all = ["add", "-A", "--", "."].into_iter();
        let all: Vec<&str> = all.chain(but.iter().map(String::as_str)).collect();
        git(top, &all, Some(path))?;
        let out = git(&self.root, &["write-tree"], Some(path))?;
        Ok(utf8(&out)?.trim().to_owned())
    }
}

fn keep_index_time(real: &Path, copy: &Path) -> std::io::Result<()> {
    fs::OpenOptions::new()
        .write(true)
        .open(copy)?
        .set_modified(fs::metadata(real)?.modified()?)
}

struct IndexCopy {
    path: PathBuf,
    _guard: fs::File,
}

#[derive(Default)]
struct LostGuards(Vec<(PathBuf, fs::Metadata)>);

impl Drop for LostGuards {
    fn drop(&mut self) {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        let identity = |m: &fs::Metadata| (m.dev(), m.ino(), m.ctime(), m.ctime_nsec());
        for (guard, original) in &self.0 {
            // Compare open files even when the filesystem reports a different inode by name.
            let reopen = || {
                fs::OpenOptions::new()
                    .write(true)
                    .custom_flags(nix::libc::O_NOFOLLOW | nix::libc::O_NONBLOCK)
                    .open(guard)
                    .ok()
                    .filter(|f| {
                        f.metadata()
                            .is_ok_and(|m| identity(&m) == identity(original))
                    })
            };
            if let Some(file) = reopen()
                && file.try_lock().is_ok()
                && reopen().is_some()
            {
                let _ = fs::remove_file(guard);
            }
        }
    }
}

impl IndexCopy {
    fn acquire(
        mut path: PathBuf,
        mut create: impl FnMut(&Path) -> std::io::Result<fs::File>,
    ) -> Result<Self, GitError> {
        use std::io::ErrorKind::{AlreadyExists, NotFound, WouldBlock};
        let mut lost = LostGuards::default();
        let mut losses = 0_u64;
        let mut last = "";
        loop {
            let guard = path.with_added_extension("guard");
            let failure = |action: &str, error: std::io::Error| {
                let mut message = format!(
                    "cannot {action} temporary index guard {}: {error}",
                    shown(&guard)
                );
                if losses > 0 {
                    message.push_str(&format!(
                        ". Previous attempts lost {losses}. The last {last}."
                    ));
                }
                GitError(message)
            };
            last = match create(&guard) {
                Err(e) if e.kind() == AlreadyExists => "name was already in use",
                Err(e) => return Err(failure("create", e)),
                Ok(file) => match Self::lock(path, file, Some(&mut lost)) {
                    Ok(copy) => return Ok(copy),
                    Err(e) if e.kind() == NotFound => "guard was removed or replaced",
                    Err(e) if e.kind() == WouldBlock => "guard was locked by another process",
                    Err(e) => return Err(failure("lock", e)),
                },
            };
            losses += 1;
            if losses == 10_000 {
                return Err(GitError(format!(
                    "cannot acquire temporary index guard {} after {losses} losses. The last {last}.",
                    shown(&guard)
                )));
            }
            path = index_path();
        }
    }

    fn lock(
        path: PathBuf,
        file: fs::File,
        created: Option<&mut LostGuards>,
    ) -> std::io::Result<Self> {
        use std::os::unix::fs::MetadataExt;
        // Git replaces the index inode, so the lock needs a stable sibling.
        let guard = path.with_added_extension("guard");
        let locked = file.try_lock();
        let held = file.metadata()?;
        let named = fs::symlink_metadata(&guard)?;
        if !named.is_file() || (held.dev(), held.ino()) != (named.dev(), named.ino()) {
            if let Some(lost) = created
                && held.nlink() != 0
            {
                lost.0.push((guard, held));
            }
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "temporary index guard changed",
            ));
        }
        if let Some(lost) = created {
            match &locked {
                Err(fs::TryLockError::WouldBlock) => lost.0.push((guard, held)),
                Err(fs::TryLockError::Error(_)) => {
                    let _ = fs::remove_file(guard);
                }
                Ok(()) => {}
            }
        }
        locked?;
        Ok(Self { path, _guard: file })
    }
}

fn remove_abandoned_indexes() {
    let Ok(entries) = fs::read_dir(temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some((owner, stamp)) = name
            .to_str()
            .and_then(|s| s.strip_suffix(".guard"))
            .and_then(|s| s.strip_prefix("hard-eng-index-"))
            .and_then(|s| s.split_once('-'))
        else {
            continue;
        };
        if !stamp.is_empty()
            && stamp.bytes().all(|b| b.is_ascii_digit())
            && !owner.is_empty()
            && owner.bytes().all(|b| b.is_ascii_digit())
            && entry.file_type().is_ok_and(|kind| kind.is_file())
            && let Ok(file) = fs::OpenOptions::new().write(true).open(entry.path())
        {
            drop(IndexCopy::lock(entry.path().with_extension(""), file, None));
        }
    }
}

impl Drop for IndexCopy {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_file(self.path.with_added_extension("lock"));
        let _ = fs::remove_file(self.path.with_added_extension("guard"));
    }
}

/// The branch that `origin/HEAD` names in the clone.
pub fn origin_default(root: &Path) -> Result<Option<String>, GitError> {
    remote_default(root, "origin")
}

/// Those of the commits that nothing in `held` reaches. A name of `held` that this clone does not know counts for nothing.
pub(crate) fn unreached<'c>(
    root: &Path,
    commits: &[&'c str],
    held: &[&str],
) -> Result<Vec<&'c str>, GitError> {
    if commits.is_empty() {
        return Ok(Vec::new());
    }
    let args = [
        &["rev-list", "--ignore-missing"],
        commits,
        &["--not"],
        held,
        &["--"],
    ]
    .concat();
    let out = git(root, &args, None)?;
    let left: BTreeSet<&str> = utf8(&out)?.lines().collect();
    let is_left = |id: &&&str| left.contains(**id);
    Ok(commits.iter().filter(is_left).copied().collect())
}

/// The commit that each name stands for, from one start of Git.
pub(crate) fn commits_named(root: &Path, names: &[&str]) -> Result<Vec<Option<String>>, GitError> {
    objects_named(root, names, "commit")
}

/// The tree of each name, from one start of Git.
pub(crate) fn trees_named(root: &Path, names: &[&str]) -> Result<Vec<Option<String>>, GitError> {
    objects_named(root, names, "tree")
}

fn objects_named(root: &Path, names: &[&str], kind: &str) -> Result<Vec<Option<String>>, GitError> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let args = ["cat-file", "--batch-check=%(objectname)"];
    let asked: String = names
        .iter()
        .map(|name| format!("{name}^{{{kind}}}\n"))
        .collect();
    let out = succeeded(&args, fed(root, &args, asked)?)?;
    // For a name of no such object Git writes the name and a word.
    let found = utf8(&out)?.lines();
    Ok(found
        .map(|line| (!line.contains(' ')).then(|| line.to_owned()))
        .collect())
}

/// The branch that `refs/remotes/<remote>/HEAD` names.
pub(crate) fn remote_default(root: &Path, remote: &str) -> Result<Option<String>, GitError> {
    let head = format!("refs/remotes/{remote}/HEAD");
    let args = ["symbolic-ref", "--quiet", &head];
    let output = git_output(root, &args, None)?;
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    let named = succeeded(&args, output)?;
    let branch = utf8(&named)?
        .trim()
        .strip_prefix(&format!("refs/remotes/{remote}/"));
    Ok(branch.map(str::to_owned))
}

/// The messages of the commits after `from`; without `merges`, of those that are no merge commit.
pub(crate) fn messages(root: &Path, from: &str, merges: bool) -> Result<String, GitError> {
    let range = format!("{from}..HEAD");
    let mut args = vec!["log", "--format=%B"];
    args.extend((!merges).then_some("--no-merges"));
    args.extend(["--end-of-options", &range, "--"]);
    Ok(utf8(&git(root, &args, None)?)?.to_owned())
}

/// The first line of each commit after `from` that is no merge commit.
pub(crate) fn subjects(root: &Path, from: &str) -> Result<String, GitError> {
    let range = format!("{from}..HEAD");
    let args = [
        "log",
        "--format=%s",
        "--no-merges",
        "--end-of-options",
        &range,
        "--",
    ];
    Ok(utf8(&git(root, &args, None)?)?.to_owned())
}

/// The value of one setting; none when it is not set.
pub(crate) fn setting(root: &Path, key: &str) -> Result<Option<String>, GitError> {
    let args = ["config", "--get", key];
    let output = git_output(root, &args, None)?;
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    Ok(Some(utf8(&succeeded(&args, output)?)?.trim().to_owned()))
}

/// Each branch that names the base of its request in the setting `gh pr create` reads, with that base.
pub(crate) fn request_bases(root: &Path) -> Result<Vec<(String, String)>, GitError> {
    let args = ["config", "--get-regexp", r"^branch\..*\.gh-merge-base$"];
    let output = git_output(root, &args, None)?;
    if output.status.code() == Some(1) {
        return Ok(Vec::new());
    }
    let listed = succeeded(&args, output)?;
    let found = utf8(&listed)?.lines().filter_map(|line| {
        let (key, base) = line.split_once(' ')?;
        let name = key
            .strip_prefix("branch.")?
            .strip_suffix(".gh-merge-base")?;
        Some((name.to_owned(), base.trim().to_owned()))
    });
    // As Git and `gh` do, the last value of a name counts.
    Ok(found.collect::<BTreeMap<_, _>>().into_iter().collect())
}

/// The address of each remote.
pub(crate) fn remote_addresses(root: &Path) -> Result<Vec<String>, GitError> {
    let listed = git(root, &["remote", "-v"], None)?;
    let lines = utf8(&listed)?.lines();
    let addresses = lines.filter_map(|line| line.split_whitespace().nth(1));
    Ok(addresses.map(str::to_owned).collect())
}

pub(crate) fn has_remote(root: &Path, remote: &str) -> Result<bool, GitError> {
    let names = git(root, &["remote"], None)?;
    Ok(utf8(&names)?.lines().any(|name| name == remote))
}

/// Whether a branch of the remote is known here.
pub(crate) fn has_remote_branches(root: &Path, remote: &str) -> Result<bool, GitError> {
    let under = format!("refs/remotes/{remote}/");
    let out = git(root, &["for-each-ref", "--count=1", &under], None)?;
    Ok(!out.is_empty())
}

/// Whether the clone knows the branch, as its own or as one of a remote. Also from a Git folder.
pub(crate) fn has_branch(folder: &Path, name: &str) -> Result<bool, GitError> {
    let [own, tracked, under] =
        ["heads", "remotes", "remotes/*"].map(|at| format!("refs/{at}/{name}"));
    let args = ["for-each-ref", "--count=1", &own, &tracked, &under];
    Ok(!finished(person_git(&trusted_git(folder)?, folder), &args)?.is_empty())
}

/// Whether a push or a fetch names each branch of each remote here. A clone of one branch does not.
pub(crate) fn follows_all_branches(folder: &Path) -> Result<bool, GitError> {
    let args = ["config", "--get-regexp", r"^remote\..*\.(url|fetch)$"];
    // Git ends with 1 when there is no remote.
    let said = finished(person_git(&trusted_git(folder)?, folder), &args).unwrap_or_default();
    let said = utf8(&said)?;
    let of = |end: &str| said.lines().filter(|line| line.contains(end)).count();
    Ok(of(" +refs/heads/*:refs/remotes/") >= of(".url "))
}

/// Whether a branch of any remote, as it is known here, holds the commit.
pub(crate) fn is_on_a_remote(root: &Path, commit: &str) -> Result<bool, GitError> {
    let holds = format!("--contains={commit}");
    let args = ["for-each-ref", "--count=1", &holds, "refs/remotes/"];
    Ok(!git(root, &args, None)?.is_empty())
}

/// The names of the variables with which Git points a child at a repository.
pub(crate) fn local_vars(root: &Path) -> Result<Vec<String>, GitError> {
    let mut command = person_git(&trusted_git(root)?, root);
    command.args(["rev-parse", "--local-env-vars"]);
    let out = finished(command, &[])?;
    Ok(utf8(&out)?.lines().map(str::to_owned).collect())
}

/// Git names the commits where the history of a clone is cut in one file. Its folder is mostly known, so no other Git starts.
pub(crate) fn is_shallow(root: &Path) -> bool {
    let kept = common_dir(root).map(|common| std::fs::metadata(common.join("shallow")));
    matches!(kept, Ok(Ok(file)) if file.len() > 0)
}

pub fn tree_of(root: &Path, rev: &str) -> Result<String, GitError> {
    peeled(git_command(root)?, rev, "tree")
}

const UNNAMED: &str = "hard-eng@example.invalid";

/// True when one of the commits since `base` was made by `unnamed_commit`.
pub(crate) fn has_unnamed(root: &Path, base: &str, head: &str) -> Result<bool, GitError> {
    let author = format!("--author=<{UNNAMED}>");
    let out = git(
        root,
        &["rev-list", "-1", &author, head, &format!("^{base}"), "--"],
        None,
    )?;
    Ok(!out.is_empty())
}

/// A commit of a tree that no name points to. The same words give the same commit every time.
pub(crate) fn unnamed_commit(
    root: &Path,
    tree: &str,
    parent: Option<&str>,
) -> Result<String, GitError> {
    let mut command = git_command(root)?;
    for side in ["AUTHOR", "COMMITTER"] {
        command
            .env(format!("GIT_{side}_NAME"), "hard-eng")
            .env(format!("GIT_{side}_EMAIL"), UNNAMED)
            .env(format!("GIT_{side}_DATE"), "@0 +0000");
    }
    let mut args = vec!["commit-tree", tree, "-m", "hard-eng batch"];
    args.extend(parent.iter().flat_map(|parent| ["-p", *parent]));
    written_id(command, &args)
}

fn written_id(command: Command, args: &[&str]) -> Result<String, GitError> {
    Ok(utf8(&finished(command, args)?)?.trim().to_owned())
}

pub fn prefix(root: &Path) -> Result<String, GitError> {
    let out = git(root, &["rev-parse", "--show-prefix"], None)?;
    Ok(utf8(&out)?.trim().to_owned())
}

/// The first file that differs between two trees, or none for the same tree.
pub(crate) fn first_change(root: &Path, from: &str, to: &str) -> Option<String> {
    if from == to {
        return None;
    }
    let changed = changed_between(root, from, to, "").unwrap_or_default();
    let more = changed.len().saturating_sub(1);
    Some(match changed.into_iter().next() {
        Some(first) if more > 0 => format!("{first} and {more} more"),
        Some(first) => first,
        None => "a file".to_owned(),
    })
}

pub fn changed_between(
    root: &Path,
    from: &str,
    to: &str,
    under: &str,
) -> Result<Vec<String>, GitError> {
    let pathspec = format!(":(top){under}");
    let out = git(
        root,
        &[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--ignore-submodules=none",
            from,
            to,
            "--",
            &pathspec,
        ],
        None,
    )?;
    split_nul(&out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeBaseError {
    BadCommit,
    None,
    Several,
    Git(GitError),
}

pub fn merge_base(root: &Path, a: &str, b: &str) -> Result<String, MergeBaseError> {
    if !forms::is_object_id(a) || !forms::is_object_id(b) {
        return Err(MergeBaseError::BadCommit);
    }
    let command = git_command(root).map_err(MergeBaseError::Git)?;
    let found = merge_bases(command, a, b).map_err(MergeBaseError::Git)?;
    match found.as_slice() {
        [] => Err(MergeBaseError::None),
        [one] => Ok(one.clone()),
        _ => Err(MergeBaseError::Several),
    }
}

/// Where the base branch stood before the first push of this clone since `since`, or `start` when
/// that push made the branch. None when no push moved it: the commits of a fetch are of others.
pub(crate) fn before_push(root: &Path, branch: &str, since: u64, start: &str) -> Option<String> {
    let name = format!("refs/remotes/origin/{branch}");
    let form = "--format=%H%x00%gd%x00%gs";
    let args = ["reflog", "show", "--date=unix", form, &name, "--"];
    let text = git(root, &args, None).ok()?;
    let mut before = None;
    let mut is_after_push = false;
    for line in utf8(&text).ok()?.lines() {
        let mut parts = line.splitn(3, '\0');
        let (commit, at, how) = (parts.next()?, parts.next()?, parts.next()?);
        if is_after_push {
            before = Some(commit.to_owned());
        }
        let time = at.rsplit_once("@{")?.1.trim_end_matches('}');
        is_after_push = how == "update by push" && time.parse::<u64>().ok()? >= since;
    }
    if is_after_push {
        before = Some(start.to_owned());
    }
    before
}

/// An empty list: the two commits share no commit.
fn merge_bases(mut command: Command, a: &str, b: &str) -> Result<Vec<String>, GitError> {
    let args = ["merge-base", "--all", a, b];
    let output = booking::output(command.args(args), Stdio::null()).map_err(cannot_start)?;
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(vec![]);
    }
    if !output.status.success() {
        return Err(git_failed(&args, &output));
    }
    let found: Vec<String> = utf8(&output.stdout)?.lines().map(str::to_owned).collect();
    if found.is_empty() {
        return Err(GitError("git merge-base printed no commit".into()));
    }
    Ok(found)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Between {
    Added(Vec<(u32, String)>),
    Deleted,
    Unknown,
}

/// The names start at the top of the repository, in the plain path form.
pub fn added_between(
    root: &Path,
    from: &str,
    to: &str,
) -> Result<BTreeMap<String, Between>, GitError> {
    added_between_matching(root, from, to, |_| true)
}

pub(crate) fn added_between_matching(
    root: &Path,
    from: &str,
    to: &str,
    include: impl Fn(&str) -> bool,
) -> Result<BTreeMap<String, Between>, GitError> {
    let text = |object: &str| -> Result<Option<String>, GitError> {
        let blob = git(root, &["cat-file", "blob", object], None)?;
        Ok(String::from_utf8(blob)
            .ok()
            .filter(|text| !text.contains('\0')))
    };
    let mut found = BTreeMap::new();
    for (entry, object) in entries_between(root, from, to)? {
        if !include(&entry.path) {
            continue;
        }
        let change = if entry.status == 'D' {
            Between::Deleted
        } else if has_no_lines(&entry) {
            Between::Unknown
        } else {
            let before = if entry.status == 'M' {
                text(&entry.src_sha)?
            } else {
                Some(String::new())
            };
            let source = match (before, text(&object)?) {
                (Some(before), Some(head)) => Source::Changed(before, head),
                _ => Source::Unknown,
            };
            source_lines(&source).map_or(Between::Unknown, Between::Added)
        };
        found.insert(entry.path, change);
    }
    Ok(found)
}

/// A changed file as text on both sides. A new file has an empty `before`.
pub(crate) struct ChangedText {
    /// From the top of the repository, in the plain path form.
    pub(crate) path: String,
    pub(crate) text: String,
    before: String,
}

impl ChangedText {
    pub(crate) fn before(&self) -> &str {
        &self.before
    }

    pub(crate) fn added(&self) -> BTreeSet<u32> {
        inserted_lines(&self.before, &self.text)
    }
}

/// The wanted files that a change adds or changes. A file that only moved is not among them.
fn filled(entries: &[(Entry, String)], is_wanted: impl Fn(&str) -> bool) -> Vec<&(Entry, String)> {
    let gone: BTreeSet<&str> = entries
        .iter()
        .filter(|(entry, _)| entry.status == 'D')
        .map(|(entry, _)| entry.src_sha.as_str())
        .collect();
    let is_filled = |(entry, object): &&(Entry, String)| {
        !has_no_lines(entry)
            && is_wanted(&entry.path)
            && !(entry.status == 'A' && gone.contains(object.as_str()))
    };
    entries.iter().filter(is_filled).collect()
}

/// The path and the new bytes of each wanted file of a change.
pub(crate) fn blobs_between(
    root: &Path,
    from: &str,
    to: &str,
    is_wanted: impl Fn(&str) -> bool,
) -> Result<Vec<(String, Vec<u8>)>, GitError> {
    let entries = entries_between(root, from, to)?;
    let wanted = filled(&entries, is_wanted);
    let ids: Vec<&str> = wanted.iter().map(|(_, object)| object.as_str()).collect();
    let paths = wanted.iter().map(|(entry, _)| entry.path.clone());
    Ok(paths.zip(blobs(root, &ids)?).collect())
}

/// The wanted files of a change that hold text.
pub(crate) fn texts_between(
    root: &Path,
    from: &str,
    to: &str,
    is_wanted: impl Fn(&str) -> bool,
) -> Result<Vec<ChangedText>, GitError> {
    let entries = entries_between(root, from, to)?;
    let wanted = filled(&entries, is_wanted);
    let ids: Vec<&str> = wanted
        .iter()
        .flat_map(|(entry, object)| {
            let before = (entry.status == 'M').then_some(entry.src_sha.as_str());
            before.into_iter().chain([object.as_str()])
        })
        .collect();
    let mut texts = blobs(root, &ids)?.into_iter().map(|blob| {
        String::from_utf8(blob)
            .ok()
            .filter(|text| !text.contains('\0'))
    });
    let mut found = Vec::new();
    for (entry, _) in wanted {
        let before = if entry.status == 'M' {
            texts.next().flatten()
        } else {
            Some(String::new())
        };
        if let (Some(before), Some(text)) = (before, texts.next().flatten()) {
            let path = entry.path.clone();
            found.push(ChangedText { path, text, before });
        }
    }
    Ok(found)
}

/// The wanted files of text that a change removes or turns into a link, each with its text. A file that only
/// moved to another wanted path is not among them.
pub(crate) fn removed_between(
    root: &Path,
    from: &str,
    to: &str,
    is_wanted: impl Fn(&str) -> bool,
) -> Result<Vec<(String, String)>, GitError> {
    let entries = entries_between(root, from, to)?;
    let came: BTreeSet<&str> = entries
        .iter()
        .filter(|(entry, _)| entry.status == 'A' && is_wanted(&entry.path))
        .map(|(_, object)| object.as_str())
        .collect();
    let opaque = |mode: &str| mode == GITLINK || mode == SYMLINK;
    let gone: Vec<&Entry> = entries
        .iter()
        .map(|(entry, _)| entry)
        .filter(|entry| {
            let is_gone = match entry.status {
                'D' => !came.contains(entry.src_sha.as_str()),
                'T' => opaque(&entry.dst_mode),
                _ => false,
            };
            is_gone && !opaque(&entry.src_mode) && is_wanted(&entry.path)
        })
        .collect();
    let ids: Vec<&str> = gone.iter().map(|entry| entry.src_sha.as_str()).collect();
    let texts = blobs(root, &ids)?;
    Ok(gone
        .iter()
        .zip(texts)
        .filter_map(|(entry, blob)| {
            let text = String::from_utf8(blob).ok()?;
            (!text.contains('\0')).then(|| (entry.path.clone(), text))
        })
        .collect())
}

pub(crate) fn paths_between(root: &Path, from: &str, to: &str) -> Result<Vec<String>, GitError> {
    Ok(paths_of(entries_between(root, from, to)?))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// From the top of the repository, in the plain path form.
    pub path: String,
    /// A regular file on each side that has one.
    pub is_plain: bool,
    /// Only the content differs.
    pub is_edit: bool,
    /// The added and the removed lines, or none for a file that Git takes as binary.
    pub lines: Option<(usize, usize)>,
}

/// A renamed file is one deleted and one added file.
pub(crate) fn edits_between(root: &Path, from: &str, to: &str) -> Result<Vec<Edit>, GitError> {
    let entries = entries_between(root, from, to)?;
    let args = [
        "diff",
        "--numstat",
        "-z",
        "--no-renames",
        "--no-relative",
        "--no-ext-diff",
        "--no-textconv",
        "--ignore-submodules=none",
        from,
        to,
        "--",
    ];
    let out = git(root, &args, None)?;
    let mut lines = BTreeMap::new();
    for row in out.split(|byte| *byte == 0) {
        let mut parts = row.splitn(3, |byte| *byte == b'\t');
        if let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next())
        {
            let count = |text: &[u8]| utf8(text).ok()?.parse().ok();
            lines.insert(plain_path(path), count(added).zip(count(removed)));
        }
    }
    let is_file = |mode: &str| mode.starts_with("100");
    let edits = entries.into_iter().map(|(entry, _)| Edit {
        is_plain: [&entry.src_mode, &entry.dst_mode]
            .iter()
            .all(|mode| is_file(mode) || *mode == "000000"),
        is_edit: entry.src_mode == entry.dst_mode,
        lines: lines.get(&entry.path).copied().flatten(),
        path: entry.path,
    });
    Ok(edits.collect())
}

/// The folder and the branch of each working tree of the clone that stands at this commit.
pub(crate) fn branches_checked_out(
    root: &Path,
    head: &str,
) -> Result<Vec<(PathBuf, String)>, GitError> {
    let out = git(root, &["worktree", "list", "--porcelain", "-z"], None)?;
    let (mut found, mut folder, mut is_here) = (Vec::new(), PathBuf::new(), false);
    for line in out.split(|byte| *byte == 0) {
        if let Some(path) = line.strip_prefix(b"worktree ") {
            folder = PathBuf::from(OsStr::from_bytes(path));
        } else if let Some(id) = line.strip_prefix(b"HEAD ") {
            is_here = id == head.as_bytes();
        } else if let Some(branch) = line.strip_prefix(b"branch refs/heads/")
            && is_here
            && folder.is_dir()
        {
            found.push((folder.clone(), utf8(branch)?.to_owned()));
        }
    }
    Ok(found)
}

/// A working tree that the clone knows, also one whose folder is gone.
#[derive(Debug)]
pub(crate) struct Worktree {
    pub folder: PathBuf,
    pub branch: Option<String>,
    pub is_locked: bool,
}

pub(crate) fn worktrees(root: &Path) -> Result<Vec<Worktree>, GitError> {
    let out = git(root, &["worktree", "list", "--porcelain", "-z"], None)?;
    let mut found: Vec<Worktree> = Vec::new();
    for line in out.split(|byte| *byte == 0) {
        if let Some(path) = line.strip_prefix(b"worktree ") {
            found.push(Worktree {
                folder: PathBuf::from(OsStr::from_bytes(path)),
                branch: None,
                is_locked: false,
            });
        } else if let Some(tree) = found.last_mut() {
            if let Some(name) = line.strip_prefix(b"branch refs/heads/") {
                tree.branch = Some(utf8(name)?.to_owned());
            }
            tree.is_locked |= line == b"locked" || line.starts_with(b"locked ");
        }
    }
    Ok(found)
}

/// Whether the folder of a working tree of the clone is gone.
pub(crate) fn has_lost_worktree(root: &Path) -> Result<bool, GitError> {
    let out = git(root, &["worktree", "list", "--porcelain", "-z"], None)?;
    let mut folders = out
        .split(|byte| *byte == 0)
        .filter_map(|line| line.strip_prefix(b"worktree "));
    Ok(folders.any(|folder| !Path::new(OsStr::from_bytes(folder)).is_dir()))
}

/// Git as the person starts it in this project, with the hooks.
pub(crate) fn own_git(root: &Path) -> Result<Command, GitError> {
    let mut command = Command::new(trusted_git(root)?);
    command.current_dir(root).env("GIT_TERMINAL_PROMPT", "0");
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(name);
    }
    Ok(command)
}

fn with_list(root: &Path, args: &[&str], list: &Path) -> Result<(), GitError> {
    let mut command = own_git(root)?;
    command.env("GIT_LITERAL_PATHSPECS", "1");
    let from = format!("--pathspec-from-file={}", path_text(list)?);
    finished(command, &[args, &[&from, "--pathspec-file-nul"]].concat()).map(drop)
}

/// One commit of the files that `list` names, as the person makes it. A hook can add to the index.
pub(crate) fn commit_files(
    root: &Path,
    message: &str,
    changed: Option<&Path>,
    added: Option<&Path>,
) -> Result<(), GitError> {
    if let Some(list) = changed {
        with_list(root, &["add", "--update"], list)?;
    }
    if let Some(list) = added {
        with_list(root, &["add"], list)?;
    }
    finished(own_git(root)?, &["commit", "--quiet", "--message", message]).map(drop)
}

/// The files that `list` names stand in the index as in HEAD again.
pub(crate) fn take_from_index(root: &Path, list: &Path) -> Result<(), GitError> {
    with_list(root, &["reset", "--quiet"], list)
}

pub(crate) fn staged(root: &Path) -> Result<Vec<String>, GitError> {
    split_nul(&git(
        root,
        &["diff", "--cached", "--name-only", "-z"],
        None,
    )?)
}

/// The work of Git that waits for its end, also with no open change.
pub(crate) fn in_progress(root: &Path) -> Result<Option<&'static str>, GitError> {
    let out = git(root, &["rev-parse", "--absolute-git-dir"], None)?;
    let folder = Path::new(OsStr::from_bytes(out.strip_suffix(b"\n").unwrap_or(&out)));
    Ok(half_done_in(folder))
}

/// The work that waits for its end in the Git folder of one working tree.
pub(crate) fn half_done_in(folder: &Path) -> Option<&'static str> {
    [
        ("rebase-merge", "a rebase"),
        ("rebase-apply", "a rebase"),
        ("MERGE_HEAD", "a merge"),
        ("CHERRY_PICK_HEAD", "a cherry-pick"),
        ("REVERT_HEAD", "a revert"),
        ("sequencer", "a cherry-pick or a revert"),
        ("BISECT_LOG", "a bisect"),
    ]
    .into_iter()
    .find_map(|(file, work)| folder.join(file).exists().then_some(work))
}

/// The branch that HEAD names, or none for a detached HEAD.
pub(crate) fn branch(root: &Path) -> Result<Option<String>, GitError> {
    let args = ["symbolic-ref", "--quiet", "HEAD"];
    let output = git_output(root, &args, None)?;
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(None);
    }
    let name = succeeded(&args, output)?;
    Ok(utf8(&name)?
        .trim_end_matches('\n')
        .strip_prefix("refs/heads/")
        .map(str::to_owned))
}

/// The local branches whose tip is HEAD.
pub(crate) fn branches_at_head(root: &Path) -> Result<Vec<String>, GitError> {
    let args = "for-each-ref --points-at HEAD --format=%(refname:lstrip=2) refs/heads";
    let out = git(root, &args.split(' ').collect::<Vec<_>>(), None)?;
    Ok(utf8(&out)?.lines().map(str::to_owned).collect())
}

/// The branch of a repository that no remote knows yet, when its name is one that Git gives to a first branch.
pub(crate) fn first_branch(root: &Path) -> Result<Option<String>, GitError> {
    if !git(root, &["remote"], None)?.is_empty() {
        return Ok(None);
    }
    let set = setting(root, "init.defaultBranch")?;
    let is_first =
        |name: &String| ["main", "master"].contains(&name.as_str()) || Some(name) == set.as_ref();
    Ok(branch(root)?.filter(is_first))
}

/// The branch that the file `HEAD` of this working tree names, read with no start of Git.
pub(crate) fn branch_on_disk(root: &Path) -> Option<String> {
    let index = accepted(&trusted_git(root).ok()?, root).ok()?.index;
    let head = fs::read_to_string(index.with_file_name("HEAD")).ok()?;
    let name = head.strip_prefix("ref:")?.trim();
    name.strip_prefix("refs/heads/").map(str::to_owned)
}

/// Whether the word is the whole name of a tag, or of a local or remote branch not named `own`.
pub(crate) fn names_another_ref(root: &Path, word: &str, own: &str) -> Result<bool, GitError> {
    const KINDS: [&str; 3] = ["refs/heads/", "refs/remotes/", "refs/tags/"];
    let args = [
        "rev-parse",
        "--symbolic-full-name",
        "--verify",
        "--quiet",
        "--end-of-options",
        word,
    ];
    let output = git_output(root, &args, None)?;
    let full = utf8(&output.stdout)?.trim_end_matches('\n');
    let is_word = |start: &&str| full.strip_prefix(*start) == Some(word);
    let is_pushed = full.starts_with("refs/remotes/") && full.ends_with(&format!("/{own}"));
    Ok(full != format!("refs/heads/{own}")
        && !is_pushed
        && KINDS.iter().any(|kind| full.starts_with(kind))
        && ["", "refs/"].iter().chain(&KINDS).any(is_word))
}

/// Whether a rebase has stopped in this working tree.
pub(crate) fn is_rebasing(root: &Path) -> Result<bool, GitError> {
    let out = git(root, &["rev-parse", "--absolute-git-dir"], None)?;
    let folder = Path::new(OsStr::from_bytes(out.strip_suffix(b"\n").unwrap_or(&out)));
    Ok(["rebase-merge", "rebase-apply/rebasing"]
        .iter()
        .any(|state| folder.join(state).exists()))
}

/// The same with no Git program of its own.
pub(crate) fn is_rebasing_on_disk(root: &Path) -> bool {
    let place = trusted_git(root).and_then(|git| accepted(&git, root));
    place.is_ok_and(|place| {
        ["rebase-merge", "rebase-apply/rebasing"]
            .iter()
            .any(|state| place.index.with_file_name(state).exists())
    })
}

/// The work that has stopped halfway in this working tree, in words.
pub(crate) fn half_done(root: &Path) -> Option<&'static str> {
    if is_rebasing(root).ok()? {
        return Some("a rebase");
    }
    let top = repository(root).ok()?;
    let unmerged = git(&top, &["ls-files", "--unmerged"], None).ok()?;
    (!unmerged.is_empty()).then_some("a merge with conflicts")
}

/// Each point where the branch stood, the newest first, with the words that Git wrote about the move there.
pub(crate) fn branch_moves(root: &Path, branch: &str) -> Result<Vec<(String, String)>, GitError> {
    let name = format!("refs/heads/{branch}");
    let args = ["reflog", "show", "--format=%H%x00%gs", &name, "--"];
    let out = git(root, &args, None)?;
    let moves = utf8(&out)?.lines().map(|line| {
        let (tip, how) = line.split_once('\0').unwrap_or((line, ""));
        (tip.to_owned(), how.to_owned())
    });
    Ok(moves.collect())
}

/// The commits that the tips reach and the base commit does not.
pub(crate) fn commits_outside(
    root: &Path,
    base: &str,
    tips: &[&str],
) -> Result<BTreeSet<String>, GitError> {
    let hidden = format!("^{base}");
    let args = [&["rev-list", &hidden], tips, &["--"]].concat();
    let out = git(root, &args, None)?;
    Ok(utf8(&out)?.lines().map(str::to_owned).collect())
}

fn paths_of(entries: Vec<(Entry, String)>) -> Vec<String> {
    entries.into_iter().map(|(entry, _)| entry.path).collect()
}

/// A regular file that `to` adds or changes, with the lines that `from` lacks, or none when they
/// are not known. The name starts at the top of the repository.
pub(crate) struct Written {
    pub(crate) path: String,
    pub(crate) bytes: Vec<u8>,
    pub(crate) lines: Option<Vec<(u32, String)>>,
}

pub(crate) fn written_between(root: &Path, from: &str, to: &str) -> Result<Vec<Written>, GitError> {
    let is_file = |mode: &str| mode.starts_with("100");
    let entries: Vec<(Entry, String)> = entries_between(root, from, to)?
        .into_iter()
        .filter(|(entry, _)| is_file(&entry.dst_mode))
        .collect();
    let had_file = |entry: &Entry| entry.status != 'A' && is_file(&entry.src_mode);
    let ids: Vec<&str> = entries
        .iter()
        .flat_map(|(entry, now)| {
            let before = had_file(entry).then_some(entry.src_sha.as_str());
            before.into_iter().chain([now.as_str()])
        })
        .collect();
    let mut found = blobs(root, &ids)?.into_iter();
    let gone = || GitError("git cat-file gave too few blobs".into());
    entries
        .iter()
        .map(|(entry, _)| {
            let before = if had_file(entry) {
                String::from_utf8(found.next().ok_or_else(gone)?).ok()
            } else {
                Some(String::new())
            };
            let bytes = found.next().ok_or_else(gone)?;
            let lines = before
                .zip(String::from_utf8(bytes.clone()).ok())
                .and_then(|(before, now)| source_lines(&Source::Changed(before, now)));
            let path = name_of(&entry.path)
                .ok_or_else(|| GitError(format!("{} is not a UTF-8 name", entry.path)))?;
            Ok(Written { path, bytes, lines })
        })
        .collect()
}

/// The entries of each range that was read while a `KeptRanges` lives. Two commit names stand for the same
/// changes each time.
static RANGES: Mutex<Option<Ranges>> = Mutex::new(None);

type Ranges = BTreeMap<(PathBuf, String, String), Vec<(Entry, String)>>;

/// While this lives, Git reads the entries of each range once.
pub(crate) struct KeptRanges;

impl KeptRanges {
    pub(crate) fn start() -> KeptRanges {
        *RANGES.lock().unwrap_or_else(PoisonError::into_inner) = Some(Ranges::new());
        KeptRanges
    }
}

impl Drop for KeptRanges {
    fn drop(&mut self) {
        *RANGES.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

fn entries_between(root: &Path, from: &str, to: &str) -> Result<Vec<(Entry, String)>, GitError> {
    if !forms::is_object_id(from) || !forms::is_object_id(to) {
        return Err(GitError(
            "a commit is named by 40 or 64 lower-case hex digits".into(),
        ));
    }
    let range = (root.to_owned(), from.to_owned(), to.to_owned());
    let read = || RANGES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = read().as_ref().and_then(|ranges| ranges.get(&range)) {
        return Ok(known.clone());
    }
    let entries = changed_entries(git_command(root)?, from, to)?;
    if let Some(ranges) = read().as_mut() {
        ranges.insert(range, entries.clone());
    }
    Ok(entries)
}

fn changed_entries(
    command: Command,
    from: &str,
    to: &str,
) -> Result<Vec<(Entry, String)>, GitError> {
    let out = finished(
        command,
        &[
            "diff",
            "--raw",
            "-z",
            "--no-renames",
            "--no-relative",
            "--ignore-submodules=none",
            "--no-abbrev",
            from,
            to,
            "--",
        ],
    )?;
    let words = out.split(|byte| *byte == 0).filter(|word| !word.is_empty());
    let words = words.enumerate().map(|(place, word)| {
        if place % 2 == 0 {
            utf8(word).map(str::to_owned)
        } else {
            Ok(plain_path(word))
        }
    });
    parse_entries(words.collect::<Result<_, _>>()?)
}

/// The commits that `head` has and `base` lacks, each with its parents, oldest first. With no base
/// each commit that `head` has.
pub(crate) fn commits(
    root: &Path,
    base: Option<&str>,
    head: &str,
) -> Result<Vec<(String, Vec<String>)>, GitError> {
    let hidden = base.map(|base| format!("^{base}"));
    let mut args = vec![
        "rev-list",
        "--topo-order",
        "--reverse",
        "--parents",
        "--end-of-options",
        head,
    ];
    args.extend(hidden.as_deref());
    args.push("--");
    let out = git(root, &args, None)?;
    let commit = |line: &str| {
        let mut ids = line.split(' ').map(str::to_owned);
        ids.next().map(|id| (id, ids.collect()))
    };
    Ok(utf8(&out)?.lines().filter_map(commit).collect())
}

/// Who made a commit, and what it says.
pub(crate) struct Signature {
    pub(crate) id: String,
    /// Of the author and of the committer.
    pub(crate) emails: [String; 2],
    pub(crate) message: String,
}

/// The signatures of the commits that `head` has and `base` lacks.
pub(crate) fn signatures(
    root: &Path,
    base: Option<&str>,
    head: &str,
) -> Result<Vec<Signature>, GitError> {
    let hidden = base.map(|base| format!("^{base}"));
    let mut args = vec![
        "log",
        "-z",
        "--no-show-signature",
        "--encoding=UTF-8",
        "--format=%H%n%ae%n%ce%n%B",
        "--end-of-options",
        head,
    ];
    args.extend(hidden.as_deref());
    args.push("--");
    let out = git(root, &args, None)?;
    let commits = out
        .split(|byte| *byte == 0)
        .filter(|commit| !commit.is_empty());
    commits
        .map(|commit| {
            // The words that are looked for are ASCII, so a byte in another encoding hides none.
            let text = plain_words(commit);
            let mut parts = text.splitn(4, '\n').map(str::to_owned);
            match (parts.next(), parts.next(), parts.next()) {
                (Some(id), Some(author), Some(committer)) => Ok(Signature {
                    id,
                    emails: [author, committer],
                    message: parts.next().unwrap_or_default(),
                }),
                _ => Err(GitError("git log gave a commit that cannot be read".into())),
            }
        })
        .collect()
}

/// A text with `?` for each part that is not UTF-8.
fn plain_words(bytes: &[u8]) -> String {
    let mut text = String::new();
    for chunk in bytes.utf8_chunks() {
        text.push_str(chunk.valid());
        if !chunk.invalid().is_empty() {
            text.push('?');
        }
    }
    text
}

/// The newest commit of `start` that a landed branch holds, also when `start` is a commit of a change itself.
pub(crate) fn landed_start(root: &Path, start: &str, asked: &str) -> Result<String, GitError> {
    let first = origin_default(root)?;
    // The change itself must not say where it lands.
    let second = first.as_ref().and_then(|name| {
        crate::project::Project::base_branch_at(root, &format!("refs/remotes/origin/{name}"))
    });
    let named: Vec<String> = first.into_iter().chain(second).collect();
    let mut refs: Vec<String> = named
        .iter()
        .map(|name| format!("refs/remotes/origin/{name}"))
        .chain(asked.starts_with("origin/").then(|| asked.to_owned()))
        .collect();
    if named.is_empty() {
        refs.extend(["main", "master"].map(|name| format!("refs/heads/{name}")));
    }
    let refs: Vec<&str> = refs.iter().map(String::as_str).collect();
    let tips: Vec<String> = commits_named(root, &refs)?.into_iter().flatten().collect();
    if tips.is_empty() {
        return Ok(start.to_owned());
    }
    // With several tips Git gives the base of the first commit and all of them together.
    let mut args = vec!["merge-base", start];
    args.extend(tips.iter().map(String::as_str));
    let told = fed(root, &args, String::new())?;
    let found = utf8(&told.stdout)?.trim().to_owned();
    Ok(if told.status.success() && !found.is_empty() {
        found
    } else {
        start.to_owned()
    })
}

/// The commits of `head` that neither `base` nor a landed branch of `origin` holds.
pub(crate) fn unlanded(
    root: &Path,
    base: Option<&str>,
    head: &str,
) -> Result<BTreeSet<String>, GitError> {
    let named = crate::project::Project::base_branch(root).ok().flatten();
    let landed = named.into_iter().chain(origin_default(root)?);
    let mut hidden: Vec<String> = landed
        .filter_map(|name| resolve(root, &format!("refs/remotes/origin/{name}")).ok())
        .map(|tip| format!("^{tip}"))
        .collect();
    hidden.extend(base.map(|base| format!("^{base}")));
    let mut args = vec!["rev-list", "--end-of-options", head];
    args.extend(hidden.iter().map(String::as_str));
    args.push("--");
    Ok(utf8(&git(root, &args, None)?)?
        .lines()
        .map(str::to_owned)
        .collect())
}

/// Stands for the commit of a text that is only staged.
pub(crate) const STAGED: &str = "0000000000000000000000000000000000000000";

/// A file as a commit of the branch wrote it or as it is staged, when the working tree does not
/// hold it in that state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Passed {
    /// It starts at `root`.
    pub(crate) path: String,
    pub(crate) commit: String,
    /// The file in each parent of the commit.
    pub(crate) before: Vec<String>,
    pub(crate) after: String,
}

impl Passed {
    /// The text and what it replaced, without the commit: a rebase on the host gives it another id.
    pub(crate) fn text(&self) -> String {
        format!("{:?}", (&self.path, &self.before, &self.after))
    }
}

/// Branches that several people build on, by their usual names.
const SHARED: [&str; 11] = [
    "dev",
    "develop",
    "development",
    "main",
    "master",
    "next",
    "prod",
    "production",
    "stage",
    "staging",
    "trunk",
];

/// The shared branches of the remote, each as a side that `git log` leaves out. `named` is the one
/// that the project names. `pushed` is the one that this run judges after a push: it holds HEAD, and
/// its new commits are the change.
fn shared_branches(
    root: &Path,
    named: Option<&str>,
    pushed: Option<&str>,
) -> Result<Vec<String>, GitError> {
    let args = ["for-each-ref", "--format=%(refname)", "refs/remotes/"];
    let is_shared = |name: &&str| {
        let branch = name.strip_prefix("refs/remotes/");
        let branch = branch.and_then(|name| Some(name.split_once('/')?.1));
        branch.is_some_and(|branch| {
            pushed != Some(branch) && (SHARED.contains(&branch) || named == Some(branch))
        })
    };
    let out = git(root, &args, None)?;
    let names = utf8(&out)?.lines().filter(is_shared);
    Ok(names.map(|name| format!("^{name}")).collect())
}

/// A clone with a part of the history can lack a commit of the branch, and nothing would say so. A
/// commit at its edge is fine when each of its parents is a commit that the range leaves out.
fn refuse_cut(root: &Path, base: &str, range: &[String]) -> Result<(), GitError> {
    if !is_shallow(root) {
        return Ok(());
    }
    let listed = |range: &[String], extra: &[&str]| -> Result<BTreeSet<String>, GitError> {
        let mut args = vec!["rev-list"];
        args.extend(extra);
        args.push("--end-of-options");
        args.extend(range.iter().map(String::as_str));
        args.push("--");
        let out = git(root, &args, None)?;
        Ok(utf8(&out)?.lines().map(str::to_owned).collect())
    };
    let edge = listed(range, &["--max-parents=0"])?;
    if edge.is_empty() {
        return Ok(());
    }
    let mut outside = vec![base.to_owned()];
    outside.extend(
        range
            .iter()
            .filter_map(|one| Some(one.strip_prefix('^')?.to_owned())),
    );
    let known = listed(&outside, &[])?;
    for commit in &edge {
        let text = git(root, &["cat-file", "commit", commit], None)?;
        let mut head = text
            .split(|byte| *byte == b'\n')
            .take_while(|line| !line.is_empty());
        let lost = head.find(|line| {
            let parent = line.strip_prefix(b"parent ");
            parent.is_some_and(|parent| !str::from_utf8(parent).is_ok_and(|id| known.contains(id)))
        });
        if lost.is_some() {
            return Err(GitError(format!(
                "this clone lacks a commit before {commit}, so what the branch wrote there is not read. Next step: run `git fetch --unshallow`, then the same command again."
            )));
        }
    }
    Ok(())
}

/// What the commits after `base` wrote, or what is staged, and the working tree does not hold: a
/// push sends it too, and no comparison with the files shows it. The oldest commit names a state
/// that several hold. A merge counts for the files that it made itself. What a shared branch of the
/// remote holds is left out: nobody may write it again. `has_commits`: HEAD is not `base`.
pub(crate) fn passed(root: &Path, base: &str, has_commits: bool) -> Result<Vec<Passed>, GitError> {
    let (staged, commits) = std::thread::scope(|scope| {
        let commits = has_commits.then(|| scope.spawn(|| of_commits(root, base)));
        let staged = only_staged(root);
        (staged, commits.map_or_else(|| Ok(Vec::new()), joined))
    });
    let mut found = commits?;
    for one in staged? {
        let is_known = |other: &Passed| other.path == one.path && other.after == one.after;
        if !found.iter().any(is_known) {
            found.push(one);
        }
    }
    if !found.is_empty() {
        // What the base holds is sent already, also under another name.
        let base = blob_ids(root, base)?;
        let sent: BTreeSet<&str> = base.values().map(String::as_str).collect();
        found.retain(|one| !sent.contains(one.after.as_str()));
    }
    Ok(found)
}

/// The staged texts that neither HEAD nor the working tree holds. With no commit yet each staged text
/// is one that HEAD does not hold.
fn only_staged(root: &Path) -> Result<Vec<Passed>, GitError> {
    let staged = compared_entries(root, &["--cached"])?;
    if staged.is_empty() {
        return Ok(Vec::new());
    }
    let edited: BTreeSet<String> = compared_entries(root, &[])?
        .into_iter()
        .map(|(entry, _)| entry.path)
        .collect();
    // A link, a submodule and an unmerged entry hold no text of a file.
    let has_text = |entry: &Entry| entry.dst_mode.starts_with("100");
    Ok(staged
        .into_iter()
        .filter(|(entry, _)| has_text(entry) && edited.contains(&entry.path))
        .map(|(entry, after)| Passed {
            path: entry.path,
            commit: STAGED.to_owned(),
            before: files_of(&[&entry.src_mode], &[&entry.src_sha]),
            after,
        })
        .collect())
}

/// Git writes zeros where a side has no object.
fn is_no_object(id: &str) -> bool {
    id.bytes().all(|digit| digit == b'0')
}

fn of_commits(root: &Path, base: &str) -> Result<Vec<Passed>, GitError> {
    // The settings of the change itself count for nothing here, or it could excuse itself.
    let named = Project::base_branch_at(root, base);
    let mut range = vec![format!("{base}..HEAD")];
    let pushed = crate::origin::pushed_branch();
    range.extend(shared_branches(root, named.as_deref(), pushed.as_deref())?);
    refuse_cut(root, base, &range)?;
    let mut args = vec![
        "log",
        "--no-show-signature",
        "--no-relative",
        "-z",
        "-c",
        "--raw",
        "--reverse",
        "--topo-order",
        "--no-renames",
        "--no-abbrev",
        "--format=%H",
        "--end-of-options",
    ];
    args.extend(range.iter().map(String::as_str));
    args.push("--");
    let mut found = passed_rows(&split_nul(&git(root, &args, None)?)?)?;
    if found.is_empty() {
        return Ok(found);
    }
    let prefix = prefix(root)?;
    let head = blob_ids(root, "HEAD")?;
    let edited: BTreeSet<String> = raw_entries(root, "HEAD")?
        .into_iter()
        .map(|entry| entry.path)
        .collect();
    let mut seen = BTreeSet::new();
    found.retain_mut(|one| {
        let Some(path) = one.path.strip_prefix(&prefix) else {
            return false;
        };
        one.path = path.to_owned();
        let is_here = head.get(&one.path) == Some(&one.after) && !edited.contains(&one.path);
        !is_here && seen.insert((one.path.clone(), one.after.clone()))
    });
    Ok(found)
}

/// The objects that are files. That of a submodule is a commit of another repository.
fn files_of(modes: &[&str], objects: &[&str]) -> Vec<String> {
    let each = modes.iter().zip(objects);
    each.filter(|(mode, _)| **mode != GITLINK)
        .map(|(_, id)| (*id).to_owned())
        .collect()
}

/// A row starts with one colon for each parent, then has the modes and the objects of the parents,
/// each followed by those of the commit.
fn passed_rows(words: &[String]) -> Result<Vec<Passed>, GitError> {
    let mut found = Vec::new();
    let mut commit = "";
    let mut words = words.iter().map(|word| word.trim_start_matches('\n'));
    while let Some(word) = words.next() {
        let fields = word.trim_start_matches(':');
        let parents = word.len() - fields.len();
        if parents == 0 {
            commit = word;
            continue;
        }
        let fields: Vec<&str> = fields.split(' ').collect();
        let (Some(path), true) = (words.next(), fields.len() == 2 * parents + 3) else {
            return Err(GitError(format!(
                "git log printed a record that cannot be read: {word}"
            )));
        };
        let (modes, objects) = fields.split_at(parents + 1);
        // A link or a submodule holds no file content of its own.
        if modes.last().is_some_and(|mode| mode.starts_with("100"))
            && let Some((after, before)) = objects.get(..=parents).and_then(<[&str]>::split_last)
        {
            found.push(Passed {
                path: path.to_owned(),
                commit: commit.to_owned(),
                before: files_of(modes, before),
                after: (*after).to_owned(),
            });
        }
    }
    Ok(found)
}

pub(crate) struct Earlier {
    pub(crate) path: String,
    pub(crate) commit: String,
    pub(crate) content: Vec<u8>,
    /// The lines that this commit added and that neither the base nor the working tree holds in the
    /// same file.
    /// `None`: the content has no lines.
    pub(crate) lines: Option<BTreeSet<u32>>,
    /// The text of the same file in the base, which is sent already.
    pub(crate) sent: Arc<str>,
}

pub(crate) fn earlier(
    root: &Path,
    base: &str,
    passed: &[Passed],
    changes: &[Change],
) -> Result<Vec<Earlier>, GitError> {
    if passed.is_empty() {
        return Ok(Vec::new());
    }
    let old = blob_ids(root, base)?;
    // The folder can hold a file that Git ignores now, and nobody reads that one.
    let read: BTreeSet<&str> = changes
        .iter()
        .filter(|change| !change.deleted)
        .map(|change| change.path.as_str())
        .collect();
    let mut ids = BTreeSet::new();
    for one in passed {
        ids.insert(one.after.as_str());
        ids.extend(old.get(&one.path).map(String::as_str));
        let before = one.before.iter().map(String::as_str);
        ids.extend(before.filter(|id| !is_no_object(id)));
    }
    let ids: Vec<&str> = ids.into_iter().collect();
    let contents: BTreeMap<&str, Vec<u8>> = ids.iter().copied().zip(blobs(root, &ids)?).collect();
    let text = |id: &str| {
        let text = str::from_utf8(contents.get(id)?).ok()?;
        (!text.contains('\0')).then_some(text)
    };
    let added = |one: &Passed| {
        let after = text(&one.after)?;
        let here = read
            .contains(one.path.as_str())
            .then(|| read_project_file(root, &one.path));
        let here = here.flatten().unwrap_or_default();
        let here = str::from_utf8(&here).unwrap_or_default();
        let base = old.get(&one.path).and_then(|id| text(id));
        let known = base.unwrap_or_default().lines().chain(here.lines());
        let known: BTreeSet<&str> = known.collect();
        let mut lines: BTreeSet<u32> = (1..)
            .zip(after.lines())
            .filter(|(_, line)| !known.contains(line))
            .map(|(number, _)| number)
            .collect();
        for before in &one.before {
            let inserted = inserted_lines(text(before).unwrap_or_default(), after);
            lines.retain(|line| inserted.contains(line));
        }
        Some(lines)
    };
    let mut sent: BTreeMap<&str, Arc<str>> = BTreeMap::new();
    let mut found = Vec::new();
    for one in passed {
        let lines = added(one);
        if lines.as_ref().is_none_or(|lines| !lines.is_empty()) {
            found.push(Earlier {
                path: one.path.clone(),
                commit: one.commit.clone(),
                content: contents
                    .get(one.after.as_str())
                    .cloned()
                    .unwrap_or_default(),
                lines,
                sent: sent
                    .entry(&one.path)
                    .or_insert_with(|| {
                        let base = old.get(&one.path).and_then(|id| text(id));
                        base.unwrap_or_default().into()
                    })
                    .clone(),
            });
        }
    }
    Ok(found)
}

/// Old and new path of each file that Git reads as moved.
pub(crate) fn renames(
    root: &Path,
    from: &str,
    to: &str,
) -> Result<Vec<(String, String)>, GitError> {
    let args = [
        "diff-tree",
        "-r",
        "-z",
        "--find-renames",
        "--diff-filter=R",
        "--name-status",
        "--relative",
        from,
        to,
    ];
    let words = split_nul(&git(root, &args, None)?)?;
    Ok(words
        .as_chunks::<3>()
        .0
        .iter()
        .map(|[_, old, new]| (old.clone(), new.clone()))
        .collect())
}

/// `path` starts at `root`.
pub(crate) fn blob_at(root: &Path, rev: &str, path: &str) -> Result<Vec<u8>, GitError> {
    git(
        root,
        &["cat-file", "blob", &format!("{rev}:./{path}")],
        None,
    )
}

/// `path` starts at the top of the repository, as a scan of the history names it.
pub(crate) fn blob_from_top(root: &Path, rev: &str, path: &str) -> Result<Vec<u8>, GitError> {
    git(root, &["cat-file", "blob", &format!("{rev}:{path}")], None)
}

/// The objects of a tree, to tell whether bytes are the ones of a file in it.
pub(crate) struct Held<'a> {
    root: &'a Path,
    tree: &'a str,
    ids: BTreeMap<Vec<u8>, String>,
    /// The files that are other than in the tree by what the index knows of them, read one time.
    edited: std::cell::OnceCell<BTreeSet<String>>,
}

pub(crate) enum Match {
    Same,
    Other,
    /// A filter of the person made this object of the file, and the next push sends the object.
    Filtered(Vec<u8>),
}

impl<'a> Held<'a> {
    pub(crate) fn of(root: &'a Path, tree: &'a str) -> Result<Held<'a>, GitError> {
        let out = git(root, &["ls-tree", "-r", "-z", tree], None)?;
        let mut ids = BTreeMap::new();
        for row in out.split(|byte| *byte == 0).filter(|row| !row.is_empty()) {
            let mut halves = row.splitn(2, |byte| *byte == b'\t');
            let facts = utf8(halves.next().unwrap_or_default())?;
            if let (Some(id), Some(name)) = (facts.split(' ').nth(2), halves.next()) {
                ids.insert(name.to_owned(), id.to_owned());
            }
        }
        let edited = std::cell::OnceCell::new();
        Ok(Held {
            root,
            tree,
            ids,
            edited,
        })
    }

    /// A file that the tree lacks counts as the same. A filter or `core.autocrlf` can stand between
    /// a file and its object, so Git tells the object of bytes that differ.
    pub(crate) fn compare(&self, path: &str, bytes: &[u8]) -> Result<Match, GitError> {
        let Some(id) = self.ids.get(path.as_bytes()) else {
            return Ok(Match::Same);
        };
        // The same text with other line ends needs no start of Git.
        if object_id(bytes, id.len()) == *id || object_id(&without_returns(bytes), id.len()) == *id
        {
            return Ok(Match::Same);
        }
        let args = ["hash-object", "--stdin", "--path", path];
        let now = succeeded(&args, fed(self.root, &args, bytes)?)?;
        if utf8(&now)?.trim() == id {
            return Ok(Match::Same);
        }
        if !self.is_as_filtered(path)? {
            return Ok(Match::Other);
        }
        let object = git(self.root, &["cat-file", "blob", id], None)?;
        Ok(Match::Filtered(object))
    }

    /// Git here never runs a filter of the person, such as that of Git LFS, so no bytes give the object
    /// that it made. The tree has that object from the index, and the index knows the file by its times.
    fn is_as_filtered(&self, path: &str) -> Result<bool, GitError> {
        let told = git(self.root, &["check-attr", "-z", "filter", "--", path], None)?;
        let value = told.split(|byte| *byte == 0).nth(2).unwrap_or_default();
        if matches!(value, b"" | b"unspecified" | b"unset") {
            return Ok(false);
        }
        let edited = match self.edited.get() {
            Some(edited) => edited,
            None => {
                let entries = compared_entries(self.root, &[self.tree])?.into_iter();
                let paths = entries.map(|(entry, _)| entry.path).collect();
                self.edited.get_or_init(|| paths)
            }
        };
        Ok(!edited.contains(path))
    }
}

/// The name that Git gives to a file with these bytes. Its length tells the kind of the repository.
fn object_id(bytes: &[u8], length: usize) -> String {
    fn hashed<D: sha2::Digest>(bytes: &[u8]) -> String {
        let head = format!("blob {}\0", bytes.len());
        let hash = D::new().chain_update(head).chain_update(bytes).finalize();
        hash.iter().map(|byte| format!("{byte:02x}")).collect()
    }
    if length == 64 {
        hashed::<sha2::Sha256>(bytes)
    } else {
        hashed::<sha1::Sha1>(bytes)
    }
}

fn without_returns(bytes: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    if !bytes.windows(2).any(|pair| pair == b"\r\n") {
        return bytes.into();
    }
    let next = bytes.iter().skip(1).map(Some).chain([None]);
    let kept = bytes.iter().zip(next);
    kept.filter(|(byte, next)| **byte != b'\r' || *next != Some(&b'\n'))
        .map(|(byte, _)| *byte)
        .collect()
}

/// The bytes of each file at `rev`, in the same order, from one start of Git.
pub(crate) fn bytes_at(root: &Path, rev: &str, paths: &[&str]) -> Result<Vec<Vec<u8>>, GitError> {
    // Git takes one name for each line and drops a carriage return at its end, so such a name goes alone.
    let is_alone = |path: &str| path.contains('\n') || path.ends_with('\r');
    let names: String = paths
        .iter()
        .filter(|path| !is_alone(path))
        .map(|path| format!("{rev}:./{path}\n"))
        .collect();
    let args = ["cat-file", "--batch"];
    let told = if names.is_empty() {
        Vec::new()
    } else {
        succeeded(&args, fed(root, &args, names)?)?
    };
    let mut rest = told.as_slice();
    paths
        .iter()
        .map(|path| {
            if is_alone(path) {
                return blob_at(root, rev, path);
            }
            let id = rest.split(|byte| *byte == b' ').next();
            id.and_then(|id| std::str::from_utf8(id).ok())
                .and_then(|id| next_object(&mut rest, id, "blob"))
                .map(<[u8]>::to_owned)
                .ok_or_else(|| GitError(format!("git cat-file gave no blob for {rev}:{path}")))
        })
        .collect()
}

/// The regular files under `root` at `rev`, in the plain path form from `root`, each with its blob.
pub(crate) fn blobs_at(root: &Path, rev: &str) -> Result<BTreeMap<String, String>, GitError> {
    let out = git(root, &["ls-tree", "-r", "-z", rev, "--", "."], None)?;
    let mut blobs = BTreeMap::new();
    for row in out.split(|byte| *byte == 0).filter(|row| !row.is_empty()) {
        let mut halves = row.splitn(2, |byte| *byte == b'\t');
        let facts = utf8(halves.next().unwrap_or_default())?;
        let facts: Vec<&str> = facts.split(' ').collect();
        match (facts.as_slice(), halves.next()) {
            ([mode, "blob", blob], Some(name)) if mode.starts_with("100") => {
                blobs.insert(plain_path(name), (*blob).to_owned());
            }
            ([_, _, _], Some(_)) => {}
            _ => {
                return Err(GitError(
                    "git ls-tree printed a row that cannot be read".into(),
                ));
            }
        }
    }
    Ok(blobs)
}

pub(crate) fn blob(root: &Path, id: &str) -> Result<Vec<u8>, GitError> {
    git(root, &["cat-file", "blob", id], None)
}

/// The blobs that `git add` of the person would store now for these files of the working tree, by name.
/// A filter, `core.autocrlf` and the line ends that the index already holds decide it, so the files go into a copy of the index.
pub(crate) fn blobs_here(
    root: &Path,
    names: &[String],
) -> Result<BTreeMap<String, String>, GitError> {
    if names.is_empty() {
        return Ok(BTreeMap::new());
    }
    let program = trusted_git(root)?;
    accepted(&program, root)?;
    let failed = |error: std::io::Error| GitError(format!("the index cannot be copied: {error}"));
    let folder = PrivateFolder::create(&temp_dir(), "hard-eng-index-").map_err(failed)?;
    let copy = folder.path().join("index");
    let real = git(root, &["rev-parse", "--git-path", "index"], None)?;
    let real = root.join(utf8(&real)?.trim());
    copy_index(&real, &copy).map_err(failed)?;
    // The new texts go into a store of their own, so the one of the project can be read only.
    let objects = folder.path().join("objects");
    let real = git(root, &["rev-parse", "--git-path", "objects"], None)?;
    let mut shared = root.canonicalize().map_err(failed)?.into_os_string();
    shared.push("/");
    let real = std::ffi::OsStr::from_bytes(real.strip_suffix(b"\n").unwrap_or(&real));
    let shared = PathBuf::from(shared).join(real);
    let mut line = shared.into_os_string();
    line.push("\n");
    fs::create_dir_all(objects.join("info"))
        .and_then(|()| fs::write(objects.join("info/alternates"), line.as_bytes()))
        .map_err(failed)?;
    let run = |args: &[&str]| {
        let mut command = person_git(&program, root);
        command
            .env("GIT_INDEX_FILE", &copy)
            .env("GIT_OBJECT_DIRECTORY", &objects)
            .env("GIT_LITERAL_PATHSPECS", "1");
        let names = names.iter().map(String::as_str);
        let args: Vec<&str> = args.iter().copied().chain(["--"]).chain(names).collect();
        finished(command, &args)
    };
    run(&["add", "--force", "--sparse"])?;
    // Git leaves a file with one of these marks as it is, and says nothing.
    let marked = run(&["ls-files", "-v", "-z"])?;
    refuse_each_hidden(root, &hidden_of(&tagged(&marked)?))?;
    let mut blobs = BTreeMap::new();
    for row in split_nul(&run(&["ls-files", "--stage", "-z"])?)? {
        let (facts, name) = row.split_once('\t').unwrap_or_default();
        if let Some(blob) = facts.split(' ').nth(1) {
            blobs.insert(name.to_owned(), blob.to_owned());
        }
    }
    Ok(blobs)
}

/// The newest commits up to `rev`, at most 50, that added or removed `word` in `path`, which starts at `root`.
pub(crate) fn commits_with(
    root: &Path,
    rev: &str,
    word: &str,
    path: &str,
) -> Result<Vec<String>, GitError> {
    let find = format!("-S{word}");
    let path = format!("./{path}");
    let args = [
        "--literal-pathspecs",
        "log",
        "-50",
        "--no-show-signature",
        "--format=%H",
        "--no-renames",
        &find,
        "--end-of-options",
        rev,
        "--",
        &path,
    ];
    let out = git(root, &args, None)?;
    let ids = utf8(&out)?.lines().filter(|id| forms::is_object_id(id));
    Ok(ids.map(str::to_owned).collect())
}

/// The lines with one of these words in the texts for people and agents at `rev`, a commit ID, each with the plain path of its file from the top.
pub(crate) fn text_lines_with(
    top: &Path,
    rev: &str,
    words: &[&str],
) -> Result<Vec<(String, String)>, GitError> {
    let mut args = vec![
        "grep",
        "-z",
        "-a",
        "-F",
        "--full-name",
        "--no-color",
        "--no-line-number",
        "--no-column",
    ];
    args.extend(words.iter().flat_map(|word| ["-e", word]));
    args.extend([
        rev,
        "--",
        ":(icase)*.md",
        ":(icase)*.mdc",
        // `.cursorrules` and its like.
        ":(icase)*rules",
        ":(icase).gemini/*",
        ":(icase)*/.gemini/*",
    ]);
    let output = git_output(top, &args, None)?;
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(Vec::new());
    }
    let from = format!("{rev}:");
    let out = succeeded(&args, output)?;
    let lines = out
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty());
    lines
        .map(|line| {
            let mut parts = line.splitn(2, |byte| *byte == 0);
            let name = parts
                .next()
                .and_then(|name| name.strip_prefix(from.as_bytes()));
            let (Some(name), Some(text)) = (name, parts.next()) else {
                return Err(GitError("git grep printed a line of another form".into()));
            };
            // A name in ASCII stays as it is in a line of another encoding.
            let text = std::str::from_utf8(text)
                .map_or_else(|_| text.escape_ascii().to_string(), str::to_owned);
            Ok((plain_path(name), text))
        })
        .collect()
}

/// Each commit after `from` up to `to` with each file under `root` that fits `pattern` and that it changes. A merge
/// commit and a name that Git has to quote are left out.
pub(crate) fn touched(
    root: &Path,
    from: &str,
    to: &str,
    pattern: &str,
) -> Result<Vec<(String, String)>, GitError> {
    let hidden = format!("^{from}");
    let args = [
        "log",
        "--no-show-signature",
        "--format=%H",
        "--name-only",
        "--relative",
        "--no-renames",
        "--no-merges",
        "--end-of-options",
        to,
        &hidden,
        "--",
        pattern,
    ];
    let out = git(root, &args, None)?;
    let mut commit = String::new();
    let mut found = Vec::new();
    for line in utf8(&out)?.lines().filter(|line| !line.is_empty()) {
        if forms::is_object_id(line) {
            line.clone_into(&mut commit);
        } else if !line.starts_with('"') {
            found.push((commit.clone(), line.to_owned()));
        }
    }
    Ok(found)
}

/// `rev` is a commit ID, because Git before 2.45 takes no `--end-of-options` here.
/// The files under `root` whose bytes at `rev` hold one of the words, in the names that Git gives from `root`.
pub(crate) fn files_holding<'a>(
    root: &Path,
    rev: &str,
    words: impl Iterator<Item = &'a str>,
    places: &'a str,
) -> Result<Vec<String>, GitError> {
    let mut args = vec![
        "grep",
        "-l",
        "-z",
        "-a",
        "-F",
        "--no-full-name",
        "--no-color",
    ];
    for word in words {
        args.extend(["-e", word]);
    }
    args.extend([rev, "--", places]);
    let output = git_output(root, &args, None)?;
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(Vec::new());
    }
    let from = format!("{rev}:");
    split_nul(&succeeded(&args, output)?)?
        .iter()
        .map(|name| {
            name.strip_prefix(&from).map(str::to_owned).ok_or_else(|| {
                GitError("git grep printed a name that does not start with the commit".into())
            })
        })
        .collect()
}

/// Which of the words stand whole in a file of `rev` outside `but`.
pub(crate) fn words_standing<'a>(
    root: &Path,
    rev: &str,
    words: impl Iterator<Item = &'a str>,
    but: &str,
) -> Result<BTreeSet<String>, GitError> {
    let mut args = vec!["grep", "-h", "-o", "-w", "-I", "-F", "--no-color"];
    for word in words {
        args.extend(["-e", word]);
    }
    args.extend([rev, "--", ".", but]);
    let output = git_output(root, &args, None)?;
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(BTreeSet::new());
    }
    let told = succeeded(&args, output)?;
    let lines = told.split(|byte| *byte == b'\n');
    let names = lines.filter_map(|line| std::str::from_utf8(line).ok());
    Ok(names.map(str::to_owned).collect())
}

/// The files of the working tree under `root` that hold one of the words, also new ones that Git does not ignore.
pub(crate) fn files_now_holding(
    root: &Path,
    words: &[&str],
    places: &[&str],
) -> Result<Vec<String>, GitError> {
    let mut args = vec![
        "grep",
        "-l",
        "-z",
        "-a",
        "-F",
        "--untracked",
        "--no-full-name",
        "--no-color",
    ];
    args.extend(words.iter().flat_map(|word| ["-e", word]));
    args.push("--");
    args.extend(places);
    let output = git_output(root, &args, None)?;
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(Vec::new());
    }
    split_nul(&succeeded(&args, output)?)
}

/// The name that `plain_path` wrote as `text`.
pub(crate) fn name_of(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut bytes = parts.next()?.as_bytes().to_vec();
    for part in parts {
        bytes.push(u8::from_str_radix(part.get(..2)?, 16).ok()?);
        bytes.extend_from_slice(part.get(2..)?.as_bytes());
    }
    String::from_utf8(bytes).ok()
}

#[test]
fn a_plain_path_gives_its_file_name_back() {
    for name in ["a/b.test.ts", " a% b /ü\t.ts", "[id]/100%25.ts"] {
        assert_eq!(name_of(&plain_path(name.as_bytes())).as_deref(), Some(name));
    }
    for text in ["a%", "a%2", "a%ZZ", "a%FF"] {
        assert_eq!(name_of(text), None, "{text}");
    }
}

/// A byte outside the plain path set, a percent sign and a space at the edge of a part become `%XX`.
pub(crate) fn plain_path(name: &[u8]) -> String {
    let part = |part: &[u8]| -> String {
        let last = part.len().saturating_sub(1);
        part.iter()
            .enumerate()
            .map(|(place, byte)| {
                let inner_space = *byte == b' ' && place != 0 && place != last;
                let marks = b"._-+@~#=,()[]{}!$&'";
                if byte.is_ascii_alphanumeric() || marks.contains(byte) || inner_space {
                    char::from(*byte).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect()
    };
    let parts: Vec<String> = name.split(|byte| *byte == b'/').map(part).collect();
    parts.join("/")
}

/// The mode and the object of a path in one tree.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Side {
    mode: String,
    object: String,
}

impl Side {
    /// No file, as Git writes it: only zeros, as many as `object` has signs.
    fn absent(object: &str) -> Side {
        Side {
            mode: "000000".to_owned(),
            object: "0".repeat(object.len()),
        }
    }

    fn kind(&self) -> Option<&'static str> {
        match self.mode.as_str() {
            "000000" => None,
            GITLINK => Some("commit"),
            _ => Some("blob"),
        }
    }
}

/// One changed path of a diff.
#[derive(Debug, Clone)]
pub(crate) struct Sides {
    pub(crate) path: String,
    pub(crate) before: Side,
    pub(crate) after: Side,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TreeJoin {
    Tree(String),
    Conflict,
}

/// Git in a bare folder of its own that shares only the objects of a repository. No setting and no
/// attribute file of the clone, the person or the machine takes part.
pub(crate) struct ObjectGit {
    program: PathBuf,
    objects: PathBuf,
    folder: crate::work::TempFolder,
    empty: &'static str,
}

impl ObjectGit {
    /// Only this step starts Git in the clone, to find the objects and the length of their ids.
    pub(crate) fn open(root: &Path) -> Result<ObjectGit, GitError> {
        let program = trusted_git(root)?;
        let questions = [
            "--show-object-format",
            "--path-format=absolute",
            "--git-common-dir",
        ];
        let output = succeeded(&questions, asked(&program, root, &questions)?)?;
        // The path of a repository can hold any byte. Git refuses a format that is not its own word.
        let mut words = output.splitn(2, |byte| *byte == b'\n');
        let format = words.next().and_then(|word| std::str::from_utf8(word).ok());
        let common = words.next().unwrap_or_default();
        let common = OsStr::from_bytes(common.strip_suffix(b"\n").unwrap_or(common));
        let folder = crate::work::TempFolder::create("hard-eng-objects")
            .map_err(|error| GitError(error.to_string()))?;
        let args = [
            "init",
            "-q",
            "--bare",
            "--template=",
            "--object-format",
            format.unwrap_or_default(),
        ];
        finished(closed_git(&program, folder.path()), &args)?;
        let empty = if format == Some("sha256") {
            crate::packages::EMPTY_TREE_SHA256
        } else {
            EMPTY_TREE
        };
        Ok(ObjectGit {
            program,
            objects: Path::new(common).join("objects"),
            folder,
            empty,
        })
    }

    /// The tree with no entry, which Git knows in each repository of its object format without writing it.
    pub(crate) fn empty_tree(&self) -> &str {
        self.empty
    }

    fn command(&self) -> Command {
        let mut command = closed_git(&self.program, self.folder.path());
        command
            .env("GIT_DIR", self.folder.path())
            .env("GIT_OBJECT_DIRECTORY", &self.objects)
            .env("GIT_ATTR_NOSYSTEM", "1");
        command
    }

    pub(crate) fn tree_of(&self, commit: &str) -> Result<String, GitError> {
        peeled(self.command(), commit, "tree")
    }

    pub(crate) fn merge_bases(&self, a: &str, b: &str) -> Result<Vec<String>, GitError> {
        merge_bases(self.command(), a, b)
    }

    pub(crate) fn paths_between(&self, from: &str, to: &str) -> Result<Vec<String>, GitError> {
        Ok(paths_of(changed_entries(self.command(), from, to)?))
    }

    /// What the clone lacks of a change: the content of files, or a tree without which Git lists no file.
    pub(crate) fn lacks(&self, from: &str, to: &str) -> Result<Option<String>, GitError> {
        let Ok(entries) = changed_entries(self.command(), from, to) else {
            return Ok(Some("folder lists".into()));
        };
        let sides = entries
            .iter()
            .flat_map(|(entry, sha)| [(&entry.src_mode, &entry.src_sha), (&entry.dst_mode, sha)]);
        let ids: BTreeSet<&str> = sides
            .filter(|(mode, sha)| *mode != GITLINK && sha.contains(|c| c != '0'))
            .map(|(_, sha)| sha.as_str())
            .collect();
        let words: String = ids.iter().map(|id| format!("{id}\n")).collect();
        let args = ["cat-file", "--batch-check"];
        let asked =
            booking::fed(self.command().args(args), words.into_bytes()).map_err(cannot_start)?;
        let out = succeeded(&args, asked)?;
        let rows = out.split(|byte| *byte == b'\n');
        let count = rows.filter(|row| row.ends_with(b" missing")).count();
        Ok((count > 0).then(|| format!("{count} file contents")))
    }

    /// The changed files, each with its state before and after.
    pub(crate) fn sides_between(&self, from: &str, to: &str) -> Result<Vec<Sides>, GitError> {
        let entries = changed_entries(self.command(), from, to)?;
        let sides = entries.into_iter().map(|(entry, object)| Sides {
            path: entry.path,
            before: Side {
                mode: entry.src_mode,
                object: entry.src_sha,
            },
            after: Side {
                mode: entry.dst_mode,
                object,
            },
        });
        Ok(sides.collect())
    }

    /// Git's own join of one file, as `join_read` does it, or none for a conflict.
    pub(crate) fn join_side(
        &self,
        empty: &str,
        change: [&Side; 3],
    ) -> Result<Option<Side>, GitError> {
        const NAME: &str = "file";
        let rows: String = change
            .iter()
            .map(|side| match side.kind() {
                Some(kind) => format!("{} {kind} {}\t{NAME}\n\n", side.mode, side.object),
                None => "\n".to_owned(),
            })
            .collect();
        let args = ["mktree", "--batch"];
        let fed =
            booking::fed(self.command().args(args), rows.into_bytes()).map_err(cannot_start)?;
        let out = succeeded(&args, fed)?;
        let trees: Vec<&str> = utf8(&out)?.lines().collect();
        let [from, onto, head] = trees[..] else {
            return Err(GitError(
                "git mktree gave not one tree for each side".into(),
            ));
        };
        let TreeJoin::Tree(joined) = self.join_read(empty, [from, onto, head])? else {
            return Ok(None);
        };
        let found = self.sides_between(empty, &joined)?;
        Ok(match &found[..] {
            [] => Some(Side::absent(&change[0].object)),
            [file] if file.path == NAME => Some(file.after.clone()),
            _ => None,
        })
    }

    /// The tree of `from` with this state of these files. A path that is not UTF-8 is left out.
    pub(crate) fn tree_with<'a>(
        &self,
        from: &str,
        files: impl Iterator<Item = (&'a String, &'a Side)>,
    ) -> Result<String, GitError> {
        let mut rows = String::new();
        for (path, side) in files {
            if let Some(name) = name_of(path) {
                // Git takes the mode 0 as the word to remove the file.
                let mode = side.kind().map_or("0", |_| &side.mode);
                rows.push_str(&format!("{mode} {}\t{name}\0", side.object));
            }
        }
        let index = self.folder.path().join("part-index");
        let command = || {
            let mut command = self.command();
            command.env("GIT_INDEX_FILE", &index);
            command
        };
        finished(command(), &["read-tree", from])?;
        let args = ["update-index", "-z", "--index-info"];
        let fed = booking::fed(command().args(args), rows.into_bytes()).map_err(cannot_start)?;
        succeeded(&args, fed)?;
        written_id(command(), &["write-tree"])
    }

    /// The whole text of a change. No attribute file can hide a text file as binary here.
    pub(crate) fn patch(&self, from: &str, to: &str) -> Result<Vec<u8>, GitError> {
        let args = ["diff", "--no-renames", from, to];
        finished(self.command(), &[&args[..], &["--"]].concat())
    }

    /// The changed files whose content `patch` does not show, in the plain path form.
    pub(crate) fn binaries(&self, from: &str, to: &str) -> Result<Vec<String>, GitError> {
        let args = ["diff", "--numstat", "-z", "--no-renames", from, to, "--"];
        let out = finished(self.command(), &args)?;
        Ok(out
            .split(|byte| *byte == 0)
            .filter_map(|row| row.strip_prefix(b"-\t-\t"))
            .map(plain_path)
            .collect())
    }

    /// The join of a change that a reviewer read. With `empty`, the empty tree, no attribute such as `merge=union`
    /// hides a conflict. A line that the base adds to a renamed file is a conflict, because no brief showed it.
    pub(crate) fn join_read(
        &self,
        empty: &str,
        [from, onto, head]: [&str; 3],
    ) -> Result<TreeJoin, GitError> {
        let mut command = self.command();
        command.args(["-c", "merge.renames=false"]);
        self.merged(command, empty, Some(from), [onto, head])
    }

    /// Git's own merge of two commits, on the merge bases that it finds. No attribute hides a conflict.
    pub(crate) fn join_parents(
        &self,
        empty: &str,
        parents: [&str; 2],
    ) -> Result<TreeJoin, GitError> {
        self.merged(self.command(), empty, None, parents)
    }

    /// Merges `head` into each of `ontos` in one start of Git, and gives the tree of each merge, or none with a conflict.
    pub(crate) fn join_each(
        &self,
        empty: &str,
        head: &str,
        ontos: &[&str],
    ) -> Result<Vec<Option<String>>, GitError> {
        let args = [
            "merge-tree",
            "--write-tree",
            "--stdin",
            "-z",
            "--name-only",
            "--no-messages",
        ];
        let mut command = self.command();
        command.arg(format!("--attr-source={empty}")).args(args);
        let words: String = ontos
            .iter()
            .map(|onto| format!("{onto} {head}\n"))
            .collect();
        let output = booking::fed(&mut command, words.into_bytes()).map_err(cannot_start)?;
        let told = succeeded(&args, output)?;
        let mut words = told.split(|byte| *byte == 0);
        ontos
            .iter()
            .map(|_| {
                let clean = words.next() == Some(b"1".as_slice());
                let tree = words.next().map(utf8).transpose()?;
                // The names of the files with a conflict end with an empty word.
                words.by_ref().find(|word| word.is_empty());
                Ok(tree.filter(|_| clean).map(str::to_owned))
            })
            .collect()
    }

    fn merged(
        &self,
        mut command: Command,
        attributes: &str,
        from: Option<&str>,
        [onto, head]: [&str; 2],
    ) -> Result<TreeJoin, GitError> {
        let merge_base = from.map(|from| format!("--merge-base={from}"));
        let mut args = vec![
            "merge-tree",
            "--write-tree",
            "-z",
            "--name-only",
            "--no-messages",
        ];
        args.extend(merge_base.as_deref());
        args.extend([onto, head]);
        command
            .arg(format!("--attr-source={attributes}"))
            .args(&args);
        let output = booking::output(&mut command, Stdio::null()).map_err(cannot_start)?;
        let conflict = output.status.code() == Some(1);
        let mut words = output.stdout.split(|byte| *byte == 0);
        let tree = words.next().map(utf8).transpose()?;
        let (true, Some(tree)) = (conflict || output.status.success(), tree) else {
            return Err(git_failed(&args, &output));
        };
        if conflict {
            Ok(TreeJoin::Conflict)
        } else {
            Ok(TreeJoin::Tree(tree.to_owned()))
        }
    }
}

pub struct DetachedCheckout {
    root: PathBuf,
    path: PathBuf,
}

impl DetachedCheckout {
    pub fn new(root: &Path, path: &Path, rev: &str) -> Result<DetachedCheckout, GitError> {
        let target = path_text(path)?;
        git(root, &["worktree", "add", "--detach", target, rev], None)?;
        Ok(DetachedCheckout {
            root: root.to_owned(),
            path: path.to_owned(),
        })
    }

    /// A checkout to read text from: the filters of the repository do not run, so none can fail or fetch.
    pub(crate) fn unfiltered(root: &Path, path: &Path, rev: &str) -> Result<Self, GitError> {
        let list = ["config", "--name-only", "-z", "--get-regexp", "^filter\\."];
        let told = git_output(root, &list, None)?;
        let mut off = Vec::new();
        for key in split_nul(&told.stdout)? {
            if let Some((filter, _)) = key.rsplit_once('.') {
                for (part, value) in [("smudge", ""), ("process", ""), ("required", "false")] {
                    off.extend(["-c".to_owned(), format!("{filter}.{part}={value}")]);
                }
            }
        }
        let target = path_text(path)?;
        let mut args: Vec<&str> = off.iter().map(String::as_str).collect();
        args.extend(["worktree", "add", "--detach", target, rev]);
        git(root, &args, None)?;
        Ok(Self {
            root: root.to_owned(),
            path: path.to_owned(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The files that the commit does not hold and that Git does not ignore.
    pub(crate) fn untracked(&self) -> Result<BTreeSet<String>, GitError> {
        let words = ["ls-files", "-z", "--others", "--exclude-standard"];
        let listed = git(&self.path, &words, None)?;
        // A name that is not UTF-8 is left out.
        let names = listed.split(|byte| *byte == 0);
        Ok(names
            .filter(|name| !name.is_empty())
            .filter_map(|name| utf8(name).ok().map(str::to_owned))
            .collect())
    }

    /// Takes back what a run did to the files, apart from the ones that Git ignores. `kept` stood there before.
    pub(crate) fn restore(&self, kept: &BTreeSet<String>) -> Result<(), GitError> {
        git(&self.path, &["checkout", "-q", "--force", "HEAD"], None)?;
        for name in self.untracked()?.difference(kept) {
            // What stays makes the next run fail in the open.
            let _ = fs::remove_file(self.path.join(name));
        }
        Ok(())
    }
}

/// Removes a checkout whose run was killed, also one that Git was still making.
pub(crate) fn forget_checkout(tree: &Path) -> Result<(), GitError> {
    removed_by_git(tree).or_else(|error| forget_half_made(tree).ok_or(error))
}

/// Git cannot read a checkout that lacks a file, so it does not remove it, and its entry in the
/// repository stays locked. The entry must name this folder, or it belongs to another checkout.
fn forget_half_made(tree: &Path) -> Option<()> {
    let link = fs::read_to_string(tree.join(".git")).ok()?;
    let entry = Path::new(link.strip_prefix("gitdir: ")?.trim_end_matches('\n'));
    let named = fs::read_to_string(entry.join("gitdir")).ok()?;
    let named = Path::new(named.trim_end_matches('\n')).parent()?;
    let is_its_own = entry.is_absolute()
        && entry.parent()?.ends_with("worktrees")
        && fs::symlink_metadata(entry).ok()?.is_dir()
        && named.canonicalize().ok()? == tree.canonicalize().ok()?;
    is_its_own.then(|| fs::remove_dir_all(entry).ok())?
}

fn removed_by_git(tree: &Path) -> Result<(), GitError> {
    let program = trusted_git(tree)?;
    let target = path_text(tree)?;
    let trust = format!("safe.directory={target}");
    let args = ["-c", &trust, "rev-parse", "--path-format=absolute"];
    let args = [&args[..], &["--git-common-dir"]].concat();
    let common = finished(closed_git(&program, tree), &args)?;
    let common = Path::new(utf8(&common)?.trim_end_matches('\n'));
    // Another account can own the repository. Then the settings of the person must name it.
    let command = match common.parent().map(git_command) {
        Some(Ok(command)) if common.ends_with(".git") => command,
        _ => closed_git(&program, common),
    };
    finished(
        command,
        &["worktree", "remove", "--force", "--force", target],
    )
    .map(drop)
}

impl Drop for DetachedCheckout {
    fn drop(&mut self) {
        if let Ok(target) = path_text(&self.path) {
            let _ = git(&self.root, &["worktree", "remove", "--force", target], None);
        }
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn a_setting_of_git_does_not_change_the_paths_that_hold_a_text()
-> Result<(), Box<dyn std::error::Error>> {
    let folder = crate::work::TempFolder::create("git-full-name")?;
    let top = folder.path();
    fs::create_dir_all(top.join("app"))?;
    fs::write(top.join("app/a.ts"), "a word\n")?;
    let made = crate::work::tool_command(Path::new("git"), top)
        .args(["init", "-q"])
        .status()?;
    assert!(made.success());
    git(top, &["config", "grep.fullName", "true"], None)?;
    assert_eq!(paths_with(&top.join("app"), &["a word"])?, ["a.ts"]);
    Ok(())
}
