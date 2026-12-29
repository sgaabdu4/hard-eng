//! The version that is approved for all projects: the release that the host of Hard Eng names as
//! its latest. No session and no push waits for the host.
use super::rule::{DAY, order};
use super::tell::date;
use crate::git;
use crate::hook;
use crate::install::pin::LOCK;
use crate::pin::{self, Builds};
use crate::pin_arrive::branch_name;
use crate::plain::one_line;
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::version_only::number::Version;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub(crate) const JOB: &str = "ask-approved";
/// In seconds. An open move that is older is told again.
const WAITS: u64 = 2 * DAY;

struct Pinned {
    repo: String,
    version: String,
    order: Version,
    builds: Builds,
}

impl Pinned {
    fn read(text: &str) -> Option<Pinned> {
        let builds = pin::builds(text).ok()?;
        let (repo, version) = pin::release(&builds).ok()?;
        let order = order(&version).filter(Version::is_release)?;
        Some(Pinned {
            repo,
            version,
            order,
            builds,
        })
    }

    fn here(root: &Path) -> Option<Pinned> {
        Pinned::read(&git::project_text(root, LOCK)?)
    }

    fn at(root: &Path, commit: &str) -> Option<Pinned> {
        let bytes = git::file_at(root, commit, LOCK).ok()??;
        Pinned::read(str::from_utf8(&bytes).ok()?)
    }
}

/// One file for each repository of the program, which `pin move` takes as it is.
fn place(repo: &str) -> Option<PathBuf> {
    let data = data_dir_from_env().ok()?;
    Some(data.join("approved").join(repo).join("hard-eng.lock"))
}

fn is_young(file: &Path) -> bool {
    let written = fs::metadata(file).and_then(|found| found.modified());
    let age = written.ok().and_then(|at| at.elapsed().ok());
    age.is_some_and(|age| age.as_secs() < DAY)
}

/// Starts a run of its own when the copy is a day old. Its answer is for the next session or push.
pub(crate) fn ask(root: &Path) {
    let Some(file) = Pinned::here(root).and_then(|own| place(&own.repo)) else {
        return;
    };
    #[cfg(debug_assertions)]
    if std::env::var_os("HARD_ENG_TEST_APPROVED").is_none() {
        return;
    }
    if !is_young(&file) {
        hook::outlive(root, JOB);
    }
}

pub(crate) fn fill() -> ExitCode {
    match stored(Path::new(".")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{}", one_line(&why));
            ExitCode::FAILURE
        }
    }
}

fn stored(root: &Path) -> Result<(), String> {
    let own = Pinned::here(root).ok_or_else(|| format!("{LOCK} names no release"))?;
    let file = place(&own.repo).ok_or("the data folder is not known")?;
    let text = String::from_utf8(latest(&own.repo)?).map_err(|_| "the answer is no text")?;
    let there = Pinned::read(&text).ok_or("the answer names no release")?;
    if there.repo != own.repo {
        return Err("the answer names a release of another repository".into());
    }
    Store::save_stats(&file, text.as_bytes()).map_err(|error| error.to_string())
}

fn latest(repo: &str) -> Result<Vec<u8>, String> {
    const TIME: std::time::Duration = std::time::Duration::from_secs(20);
    const MOST: u64 = 64 * 1024;
    #[cfg(debug_assertions)]
    if let Some(file) = std::env::var_os("HARD_ENG_TEST_APPROVED") {
        return fs::read(file).map_err(|error| error.to_string());
    }
    let address = format!("https://github.com/{repo}/releases/latest/download/hard-eng.lock");
    crate::tools::download(&address, TIME, MOST).map_err(|error| error.to_string())
}

/// Nothing where the command starts in the project itself.
fn flag(root: &Path) -> String {
    let here = Path::new(".").canonicalize().ok();
    if here.is_some() && here == root.canonicalize().ok() {
        return String::new();
    }
    git::root_flag(root)
}

/// What the main session has to do, when the approved version is newer than that of this checkout
/// and of the base branch.
pub(crate) fn line(root: &Path) -> Option<String> {
    told(root).map(|(_, line)| line)
}

fn told(root: &Path) -> Option<(Pinned, String)> {
    let own = Pinned::here(root)?;
    let file = place(&own.repo)?;
    let there = Pinned::read(&fs::read_to_string(&file).ok()?)?;
    if there.repo != own.repo || there.order <= own.order {
        return None;
    }
    let base = hook::base_branch(root).ok()??;
    let of_origin = |branch: &str| format!("refs/remotes/origin/{branch}");
    if Pinned::at(root, &of_origin(&base)).is_some_and(|base| base.order >= there.order) {
        return None;
    }
    let branch = branch_name(&there.builds, &base, true);
    // Another project of the repository can hold the branch of the same name.
    let is_moved = |to: &Pinned| to.order >= there.order;
    let open = Pinned::at(root, &of_origin(&branch)).filter(is_moved);
    let line = match open.and_then(|_| git::committed_at(root, &of_origin(&branch))) {
        Some(at) if at.saturating_add(WAITS) > super::now().ok()? => return None,
        Some(at) => format!(
            " The move of this project to Hard Eng {} waits on the branch {} since {}. Next step for the main session, after its own work is handed over: finish the request of that branch. When origin no longer has it, run `git fetch --prune origin`.",
            there.version,
            one_line(&branch),
            date(at / DAY)
        ),
        None => format!(
            " This project is on Hard Eng {}, and {} is approved for all projects. Next step for the main session, after its own work is handed over: `hard-eng pin move {} --into <new folder>{}`, and open the request that it names.",
            own.version,
            there.version,
            git::shell_word(&file),
            flag(root)
        ),
    };
    Some((there, line))
}

/// The same for a thread that started before the answer came, one time a day for each project of a clone.
pub(crate) fn at_push(root: &Path) -> Option<String> {
    ask(root);
    let (there, line) = told(root)?;
    let clone = git::common_dir(root).ok()?;
    let project = format!("{}\n{}", git::shown(&clone), git::prefix(root).ok()?);
    let name = sha256_hex(project.as_bytes());
    let note = place(&there.repo)?.with_file_name(format!("told-{name}"));
    let is_told = fs::read_to_string(&note).is_ok_and(|told| told == there.version);
    if is_told && is_young(&note) {
        return None;
    }
    Store::save_stats(&note, there.version.as_bytes()).ok()?;
    Some(line)
}
