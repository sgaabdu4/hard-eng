//! Brings the lock file of a release into a project: one commit on the remote base, in a folder
//! of its own, so no open work is touched. It pushes nothing.

use crate::booking;
use crate::git::{self, own_git, shell_word, shown};
use crate::hook;
use crate::install::pin::{LOCK, PROGRAM};
use crate::old::HOTFIX_BRANCH;
use crate::old_tools::{self, Removal};
use crate::pin::{Builds, TAG, builds, refuse_older, release};
use crate::plain::one_line;
use crate::tools::platform;
use crate::work::{CheckError, io};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output, Stdio};

pub(crate) const USAGE: &str =
    "usage: hard-eng pin move <lock file> --into <new folder> [--base <branch>] [--root <dir>]";
/// The last lines of each stream of a program that failed. The reason stands there.
const TOLD: usize = 12;

struct Asked {
    lock: PathBuf,
    into: PathBuf,
    base: Option<String>,
    root: PathBuf,
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let Some(asked) = parse(words) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match arrive(&asked) {
        Ok(lines) => {
            for line in lines {
                println!("{}", one_line(&line));
            }
            ExitCode::SUCCESS
        }
        Err(CheckError(why)) => {
            for line in format!("hard-eng pin move: {why}").lines() {
                eprintln!("{}", one_line(line));
            }
            ExitCode::FAILURE
        }
    }
}

fn parse(words: &[&str]) -> Option<Asked> {
    let (mut lock, mut into, mut base, mut root) = (None, None, None, None);
    let mut rest = words.iter();
    while let Some(word) = rest.next() {
        let (slot, value) = match *word {
            "--into" => (&mut into, *rest.next()?),
            "--base" => (&mut base, *rest.next()?),
            "--root" => (&mut root, *rest.next()?),
            flag if flag.starts_with('-') => return None,
            file => (&mut lock, file),
        };
        if value.is_empty() || slot.replace(value).is_some() {
            return None;
        }
    }
    Some(Asked {
        lock: lock?.into(),
        into: into?.into(),
        base: base.map(str::to_owned),
        root: root.unwrap_or(".").into(),
    })
}

/// A name of its own for each version and each base, so two of them never meet on one branch.
/// The job `release source` takes only a hotfix branch beside the work base.
pub(crate) fn branch_name(builds: &Builds, base: &str, is_work_base: bool) -> String {
    let kind = if is_work_base { "" } else { HOTFIX_BRANCH };
    let version = release(builds).map(|(_, version)| version);
    let named = version.unwrap_or_else(|_| {
        let first = builds.values().next().map(|build| build.program.as_str());
        first
            .and_then(|all| all.get(..12))
            .unwrap_or_default()
            .to_owned()
    });
    format!("{kind}{TAG}{named}-into-{}", base.replace('/', "-"))
}

fn base_of(root: &Path, asked: &Asked) -> Result<String, CheckError> {
    let named = match &asked.base {
        Some(named) => Some(named.clone()),
        None => hook::base_branch(root).map_err(CheckError)?,
    };
    named.ok_or_else(|| {
        CheckError("the base branch of this project is not known. Next step: run `git ls-remote --symref origin HEAD`, which names it, then this command with --base <branch>".into())
    })
}

/// The base as the remote holds it now.
fn fetched(root: &Path, base: &str) -> Result<String, CheckError> {
    let from = format!("refs/remotes/origin/{base}");
    let mut fetch = own_git(root)?;
    fetch.args(["fetch", "--quiet", "--no-tags", "origin"]);
    fetch.arg(format!("+refs/heads/{base}:{from}"));
    let out = booking::output(&mut fetch, Stdio::null()).map_err(io)?;
    if !out.status.success() {
        return Err(CheckError(format!(
            "the branch {base} of origin cannot be fetched, so nothing is written. Next step: repair what Git says here, then run this command again.\n{}",
            last_lines(&out)
        )));
    }
    Ok(git::resolve(root, &from)?)
}

/// The branch on the remote is the one change of this version for all clones. A failed check of
/// its request stands there, so another run would only try the same version again.
fn refuse_branch_of_origin(root: &Path, branch: &str, base: &str) -> Result<(), CheckError> {
    let mut asked = own_git(root)?;
    asked.args(["ls-remote", "origin", &format!("refs/heads/{branch}")]);
    let out = booking::output(&mut asked, Stdio::null()).map_err(io)?;
    if !out.status.success() {
        return Err(CheckError(format!(
            "origin cannot be asked for the branch {branch}, so nothing is written. Next step: repair what Git says here, then run this command again.\n{}",
            last_lines(&out)
        )));
    }
    if out.stdout.is_empty() {
        return Ok(());
    }
    Err(CheckError(format!(
        "origin holds the branch {branch} already, so this version is brought there. Next step: finish the request of that branch into {base}, or open it: a check of it that failed is named there. When nothing in the branch is wanted, remove it from origin, then run this command again"
    )))
}

/// The full path of the new folder. In the checkout it would be a change, unless Git ignores it.
fn new_folder(root: &Path, into: &Path) -> Result<PathBuf, CheckError> {
    if fs::symlink_metadata(into).is_ok() {
        return Err(CheckError(format!(
            "{} is there already, so nothing is written. Next step: name a new folder with --into",
            shown(into)
        )));
    }
    let full = std::path::absolute(into).map_err(io)?;
    let parent = full.parent().and_then(|parent| parent.canonicalize().ok());
    let (Some(parent), Some(name)) = (parent, full.file_name()) else {
        return Err(CheckError(format!(
            "the folder above {} is not there. Next step: name a new folder in one that is there with --into",
            shown(into)
        )));
    };
    let place = parent.join(name);
    let top = git::repository(root)?.canonicalize().map_err(io)?;
    if place.starts_with(&top) && !git::is_ignored(&top, &place)? {
        return Err(CheckError(format!(
            "{} is inside the project, where it is a change of this checkout. Next step: name a new folder beside the project with --into",
            shown(into)
        )));
    }
    Ok(place)
}

fn refuse_branch(root: &Path, branch: &str) -> Result<(), CheckError> {
    let Ok(head) = git::resolve(root, &format!("refs/heads/{branch}")) else {
        return Ok(());
    };
    let held = git::branches_checked_out(root, &head)?;
    let folder = held.into_iter().find(|(_, held)| held == branch);
    let step = folder.map_or_else(
        || format!("git worktree add <new folder> {branch}, and finish it there"),
        |(folder, _)| format!("finish it in {}, which holds that branch", shown(&folder)),
    );
    Err(CheckError(format!(
        "the branch {branch} is there already, and it stays as it is. Next step: {step}. When nothing in it is wanted, remove it, then run this command again"
    )))
}

fn last_lines(out: &Output) -> String {
    let mut told = String::new();
    for bytes in [&out.stdout, &out.stderr] {
        let text = git::escaped(bytes);
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let from = lines.len().saturating_sub(TOLD);
        for line in lines.iter().skip(from) {
            told += &format!("  {line}\n");
        }
    }
    told
}

fn done(mut command: Command) -> Result<Result<Output, String>, CheckError> {
    let out = booking::output(&mut command, Stdio::null()).map_err(io)?;
    Ok(if out.status.success() {
        Ok(out)
    } else {
        Err(last_lines(&out))
    })
}

fn git_done(folder: &Path, words: &[&str]) -> Result<Result<Output, String>, CheckError> {
    let mut command = own_git(folder)?;
    command.args(words);
    done(command)
}

/// The new folder as the base commit has it. Git ends with the code of a post-checkout hook, after
/// the folder is made.
fn fresh(root: &Path, into: &Path, add: &[&str]) -> Result<(), CheckError> {
    const FAULT: &str = "so nothing is kept. Next step: a hook that needs more than a fresh checkout, or that writes a file which Git does not ignore, is a fault of the project. Repair it on the base branch";
    git_done(root, add)?.map_err(|why| {
        CheckError(format!(
            "git worktree add failed, {FAULT}.{}\n{why}",
            whose_hooks(root)
        ))
    })?;
    let status = git_done(into, &["status", "--porcelain"])?;
    let status = status.map_err(|why| CheckError(format!("git status failed.\n{why}")))?;
    if status.stdout.is_empty() {
        return Ok(());
    }
    Err(CheckError(format!(
        "the new folder is not as the base commit, {FAULT}.\n{}",
        last_lines(&status)
    )))
}

/// A start of the program that the lock file of this folder names.
fn of_new(project: &Path, word: &str) -> Result<Result<Output, String>, CheckError> {
    let mut command = Command::new("sh");
    command.args([PROGRAM, word]).current_dir(project);
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(name);
    }
    done(command)
}

/// Puts the lock file in its place and lets the program that it names write its files. The inner
/// error is what the new version refuses in the project, which only a change beside the new lock
/// file can repair.
fn written(project: &Path, lock: &str) -> Result<Result<String, String>, CheckError> {
    fs::write(project.join(LOCK), lock).map_err(io)?;
    match of_new(project, "install")? {
        Ok(out) => Ok(Ok(git::escaped(&out.stdout))),
        Err(why) if of_new(project, "--version")?.is_ok() => Ok(Err(why)),
        Err(why) => Err(CheckError(format!(
            "the program of the new version cannot start here, so nothing is kept. Next step: repair what it says here, then run this command again.\n{why}"
        ))),
    }
}

/// The hooks that ran are not always those of the new folder: Git copies the settings of a worktree.
fn whose_hooks(folder: &Path) -> String {
    match git::hooks_path(folder) {
        Ok(Some(path))
            if Path::new(&path).is_absolute() && !Path::new(&path).starts_with(folder) =>
        {
            format!(
                " The hooks came from {path}, which is outside that folder: core.hooksPath names it."
            )
        }
        _ => String::new(),
    }
}

fn arrive(asked: &Asked) -> Result<Vec<String>, CheckError> {
    let root = asked.root.canonicalize().map_err(io)?;
    let file = shown(&asked.lock);
    let lock = fs::read_to_string(&asked.lock)
        .map_err(|error| CheckError(format!("{file} cannot be read: {}", error.kind())))?;
    let new = builds(&lock).map_err(|why| {
        CheckError(format!("{file} is not a lock file of Hard Eng: {why}. Next step: take the hard-eng.lock of a release"))
    })?;
    let here =
        platform().ok_or_else(|| CheckError("this platform has no build of the program".into()))?;
    if !new.contains_key(here) {
        return Err(CheckError(format!(
            "{file} has no line for {here}, so its program cannot start here. Next step: take the hard-eng.lock of a release as it is"
        )));
    }
    let base = base_of(&root, asked)?;
    let tip = fetched(&root, &base)?;
    let at_base = |name: &str| git::file_at(&root, &tip, name);
    let Some(there) = at_base(LOCK)?.filter(|_| at_base(PROGRAM).is_ok_and(|it| it.is_some()))
    else {
        return Err(CheckError(format!(
            "origin/{base} holds no {LOCK} with its {PROGRAM} in this folder, so there is no version to move. Next step: put the lock file of a release at {LOCK}, run `hard-eng install` and commit both files"
        )));
    };
    let there = String::from_utf8(there)
        .ok()
        .and_then(|text| builds(&text).ok());
    if there.as_ref() == Some(&new) {
        return Ok(vec![format!(
            "hard-eng pin move: origin/{base} names this program already, so there is nothing to do"
        )]);
    }
    if let Some(there) = there {
        refuse_older(&there, &new)
            .map_err(|why| CheckError(format!("{why}. Nothing is written")))?;
    }
    let is_work_base = asked.base.is_none()
        || hook::base_branch(&root)
            .map_err(CheckError)?
            .is_none_or(|own| own == base);
    let branch = branch_name(&new, &base, is_work_base);
    refuse_branch(&root, &branch)?;
    refuse_branch_of_origin(&root, &branch, &base)?;
    let into = new_folder(&root, &asked.into)?;
    let folder = git::path_text(&into)?;
    let prefix = git::prefix(&root)?;
    let add = ["worktree", "add", "--quiet", "--detach", folder, &tip];
    let made = fresh(&root, &into, &add).and_then(|()| {
        let said = written(&into.join(&prefix), &lock)?;
        for words in [
            &["add", "--all"][..],
            &["switch", "--quiet", "--create", &branch],
        ] {
            git_done(&into, words)?
                .map_err(|why| CheckError(format!("git {} failed.\n{why}", words.join(" "))))?;
        }
        Ok(said)
    });
    let installed = match made {
        Ok(said) => said,
        Err(why) if fs::symlink_metadata(&into).is_err() => return Err(why),
        Err(why) => {
            let remove = ["worktree", "remove", "--force", folder];
            git_done(&root, &remove)?.map_err(|left| {
                CheckError(format!("{}\n{folder} is left there.\n{left}", why.0))
            })?;
            return Err(why);
        }
    };
    let place = shell_word(&into);
    let installed = installed.map_err(|why| {
        let project = shell_word(&into.join(&prefix));
        CheckError(format!(
            "`{PROGRAM} install` of the new version refuses something in the project, so there is no commit yet. The branch {branch} in {place} holds origin/{base} with the new lock file. Next step: cd {project}, repair there what it says here, run {PROGRAM} install, and make one commit of all of it. Then {PROGRAM} pin --base origin/{base}, git push -u origin {branch}, and open a request into {base}. The repair comes with the new version, because the version before it can refuse the repaired file.\n{why}"
        ))
    })?;
    let title = branch.split_once("-into-").map_or(&*branch, |(one, _)| one);
    let message = format!(
        "chore: move Hard Eng to {}",
        title.rsplit_once(TAG).map_or(title, |(_, version)| version)
    );
    git_done(&into, &["commit", "--quiet", "--message", &message])?.map_err(|why| {
        CheckError(format!(
            "the commit was refused. The files of the new version are ready in {place}, on the branch {branch}.{} Next step: repair what it says here, then commit in that folder. A hook that needs more than a fresh checkout is a fault of the project, so repair it on the base branch. Never go around the hook.\n{why}",
            whose_hooks(&into)
        ))
    })?;
    let mut lines: Vec<String> = installed.lines().map(str::to_owned).collect();
    let tools = old_tools_out(&into, &prefix, &tip);
    let (is_taken, told) = match tools {
        Ok(taken) => taken,
        Err(CheckError(why)) => {
            let why = why.lines().collect::<Vec<_>>().join(" ");
            (
                false,
                vec![format!(
                    "old tools not taken out: {why}. The move is ready alone"
                )],
            )
        }
    };
    lines.extend(told);
    let held = if is_taken {
        "two commits on origin/{base}: the move, and old tools that nothing starts"
    } else {
        "one commit on origin/{base}"
    };
    let held = held.replace("{base}", &base);
    lines.push(format!(
        "hard-eng pin move: the branch {branch} in {place} holds {held}. Your checkouts are as they were, and nothing is pushed"
    ));
    lines.push(format!(
        "Next step: cd {place}, then {PROGRAM} pin --base origin/{base}. When it asks for nothing more: git push -u origin {branch}, and open a request into {base}"
    ));
    if is_taken {
        lines.push(format!(
            "If a check of the request refuses only the second commit: in {place}, git reset --hard HEAD~1, then push. After a push: git reset --hard HEAD~1, then git push --force-with-lease origin {branch}, and the new head needs a new review round"
        ));
    }
    Ok(lines)
}

/// Takes out the old tools that nothing in the base starts, as a second commit on the move. The removal is worked
/// out from the base alone, so the checks can work out the same one again. Says whether it made the commit.
fn old_tools_out(into: &Path, prefix: &str, tip: &str) -> Result<(bool, Vec<String>), CheckError> {
    let removal = old_tools::removal(into, prefix, tip)?;
    if removal.is_empty() {
        let told = removal.kept.iter().chain(&removal.left).cloned().collect();
        return Ok((false, told));
    }
    let moved = git::resolve(into, "HEAD")?;
    match second_commit(into, &removal) {
        Ok(()) => {
            let all = [&removal.gone, &removal.left, &removal.kept];
            Ok((true, all.into_iter().flatten().cloned().collect()))
        }
        Err(why) => {
            git_done(into, &["reset", "--quiet", "--hard", &moved])?.map_err(|left| {
                CheckError(format!(
                    "{}. git reset failed too, so look at {}.\n{left}",
                    why.0,
                    shown(into)
                ))
            })?;
            Err(why)
        }
    }
}

fn second_commit(into: &Path, removal: &Removal) -> Result<(), CheckError> {
    for path in &removal.deleted {
        fs::remove_file(into.join(path)).map_err(io)?;
    }
    for (path, text) in &removal.written {
        fs::write(into.join(path), text).map_err(io)?;
    }
    let paths: Vec<String> = removal
        .deleted
        .iter()
        .chain(removal.written.keys())
        .map(|path| format!(":(top,literal){path}"))
        .collect();
    let mut add = vec!["add", "--all", "--"];
    add.extend(paths.iter().map(String::as_str));
    git_done(into, &add)?.map_err(|why| CheckError(format!("git add failed.\n{why}")))?;
    let mut message = format!(
        "chore: take out old tools nothing starts\n\n{}",
        removal.gone.join("\n")
    );
    if !removal.left.is_empty() {
        message = format!("{message}\n\n{}", removal.left.join("\n"));
    }
    git_done(into, &["commit", "--quiet", "--message", &message])?
        .map_err(|why| CheckError(format!("the commit was refused.\n{why}")))?;
    Ok(())
}
