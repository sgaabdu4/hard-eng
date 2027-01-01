//! The newest public version of Hard Eng: the release that its host names as the latest. A run beside a session start
//! fetches it once an hour, so no session and no command waits for the host.
use super::rule::{DAY, order};
use crate::git;
use crate::hook;
use crate::install::pin::LOCK;
use crate::pin::{self, Builds};
use crate::pin_arrive::branch_name;
use crate::plain::one_line;
use crate::store::Store;
use crate::tools::{Fetch as _, Https, data_dir_from_env};
use crate::version_only::number::Version;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::UNIX_EPOCH;

pub(crate) const JOB: &str = "ask-newest";
/// In seconds. How long no session asks again when no answer came, and how long an answer holds.
const PAUSE: u64 = 3600;
/// The file beside the copy whose time is that of the last answer that named the version of the copy.
const SAME: &str = "same";
/// After how many days without an answer a session says so.
const SILENT: u64 = 30;

#[derive(Clone)]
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

    fn at(root: &Path, branch: &str) -> Option<Pinned> {
        let bytes = git::file_at(root, branch, LOCK).ok()??;
        Pinned::read(str::from_utf8(&bytes).ok()?)
    }
}

/// One file for each repository of the program, which `pin move` takes as it is.
fn place(repo: &str) -> Option<PathBuf> {
    let data = data_dir_from_env().ok()?;
    Some(data.join("newest").join(repo).join("hard-eng.lock"))
}

/// Starts a run of its own when the last answer is an hour old. Its answer is for the next message or session.
pub(crate) fn ask(root: &Path) {
    let Some(file) = Pinned::here(root).and_then(|own| place(&own.repo)) else {
        return;
    };
    let file = file.as_path();
    #[cfg(debug_assertions)]
    if std::env::var_os("HARD_ENG_TEST_NEWEST").is_none() {
        return;
    }
    if !is_due(file) {
        return;
    }
    let asked = file.with_file_name("asked");
    // The first question on this machine keeps its time, so that a host that never answers is seen.
    let first = first_asked(&asked).or_else(|| Some(UNIX_EPOCH.elapsed().ok()?.as_secs()));
    let first = first.map(|at| at.to_string()).unwrap_or_default();
    if Store::save_stats(&asked, first.as_bytes()).is_ok() {
        hook::outlive(root, JOB);
    }
}

/// Whether the last answer is an hour old, and no question went out in that hour.
fn is_due(copy: &Path) -> bool {
    let is_younger = |age: Option<u64>| age.is_some_and(|age| age < PAUSE);
    !is_younger(answered(copy)) && !is_younger(age(&copy.with_file_name("asked")))
}

/// In seconds, since the host last answered: an answer with the version of the copy leaves the copy as it is, so
/// that no message reads it again, and only marks the time.
fn answered(copy: &Path) -> Option<u64> {
    let same = age(&copy.with_file_name(SAME));
    match (age(copy), same) {
        (Some(copy), Some(same)) => Some(copy.min(same)),
        (copy, same) => copy.or(same),
    }
}

/// In seconds.
fn age(file: &Path) -> Option<u64> {
    let written = fs::metadata(file).and_then(|found| found.modified()).ok()?;
    Some(written.elapsed().ok()?.as_secs())
}

fn first_asked(asked: &Path) -> Option<u64> {
    fs::read_to_string(asked).ok()?.parse().ok()
}

/// What the copy holds, read once, so that its version and the news come from the same answer.
pub(crate) fn read(copy: &Path) -> Option<String> {
    fs::read_to_string(copy).ok()
}

/// A copy, read and understood one time.
pub(crate) struct Answer(Pinned);

impl Answer {
    pub(crate) fn of(text: &str) -> Option<Answer> {
        Pinned::read(text).map(Answer)
    }

    pub(crate) fn version(&self) -> &str {
        &self.0.version
    }
}

/// The pin of a project and the place of its copy, read one time for all that a start says.
pub(crate) struct Pin {
    own: Pinned,
    pub(crate) copy: PathBuf,
}

impl Pin {
    pub(crate) fn here(root: &Path) -> Option<Pin> {
        let own = Pinned::here(root)?;
        let copy = place(&own.repo)?;
        Some(Pin { own, copy })
    }

    /// The newest version, and what the main session has to do, when the project and its base branch are behind it.
    pub(crate) fn news(&self, root: &Path, answer: Answer) -> Option<(String, String)> {
        let behind = behind_of(root, self.own.clone(), &self.copy, answer.0)?;
        let line = behind.line()?;
        Some((behind.there.version, line))
    }

    /// What a session hears at its start when no answer came for long.
    pub(crate) fn silent(&self) -> Option<String> {
        let since = if self.copy.exists() {
            answered(&self.copy)?
        } else {
            let first = first_asked(&self.copy.with_file_name("asked"))?;
            UNIX_EPOCH.elapsed().ok()?.as_secs().checked_sub(first)?
        };
        (since >= SILENT * DAY).then(|| {
            format!(
                " This machine got no answer on newer versions of Hard Eng for {SILENT} days, so a newer one can be out unseen. Next step for the main session: tell the person that https://github.com/{}/releases/latest names the newest one.",
                self.own.repo
            )
        })
    }
}

/// A branch that pins an older version than its base branch: its checks are not those that its request will get. A
/// helper hears it too, because helpers start from older commits most, but leaves the merge to the main session. A
/// detached checkout, as a reader's, is left alone.
pub(crate) fn drift(root: &Path, base: &str, is_helper: bool) -> Option<String> {
    git::branch_on_disk(root)?;
    let own = Pinned::here(root)?;
    let there = format!("origin/{base}");
    let newer = Pinned::at(root, &format!("refs/remotes/{there}"))?;
    (newer.repo == own.repo && newer.order > own.order).then(|| {
        let next = if is_helper {
            "tell the main session, and merge nothing yourself".to_owned()
        } else {
            format!(
                "merge {} into this branch before more work, so that its checks are the ones that its request gets",
                git::shell_word(Path::new(&there))
            )
        };
        format!(
            " This branch is on Hard Eng {}, and the base branch {} is on {}. Next step: {next}.",
            own.version,
            one_line(&there),
            newer.version
        )
    })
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
    if fs::read(&file).is_ok_and(|held| held == text.as_bytes()) {
        return Store::save_stats(&file.with_file_name(SAME), b"")
            .map_err(|error| error.to_string());
    }
    Store::save_stats(&file, text.as_bytes()).map_err(|error| error.to_string())
}

fn latest(repo: &str) -> Result<Vec<u8>, String> {
    #[cfg(debug_assertions)]
    if let Some(file) = std::env::var_os("HARD_ENG_TEST_NEWEST") {
        return fs::read(file).map_err(|error| error.to_string());
    }
    let address = format!("https://github.com/{repo}/releases/latest/download/hard-eng.lock");
    Https.get(&address).map_err(|error| error.to_string())
}

/// How far a project is behind.
pub(crate) struct Behind {
    own: Pinned,
    there: Pinned,
    root: PathBuf,
    /// The command that makes a checkout with the newest version.
    step: String,
}

pub(crate) fn behind(root: &Path) -> Option<Behind> {
    let pin = Pin::here(root)?;
    let there = Pinned::read(&read(&pin.copy)?)?;
    behind_of(root, pin.own, &pin.copy, there)
}

/// The same with the pin and the copy read already.
fn behind_of(root: &Path, own: Pinned, file: &Path, there: Pinned) -> Option<Behind> {
    if there.repo != own.repo || there.order <= own.order {
        return None;
    }
    let here = Path::new(".").canonicalize().ok();
    // Nothing where the command starts in the project itself.
    let flag = if here.is_some() && here == root.canonicalize().ok() {
        String::new()
    } else {
        git::root_flag(root)
    };
    let step = format!(
        "`hard-eng pin move {} --into <new folder>{flag}`",
        git::shell_word(file)
    );
    Some(Behind {
        own,
        there,
        root: root.to_owned(),
        step,
    })
}

/// The names of a branch that has the newest version.
enum Found {
    Base(String),
    /// The branch of the move, and where it stands.
    Move(String, String),
    Nowhere,
}

impl Behind {
    /// Where the newest version is in this project already.
    fn found(&self) -> Found {
        let has_it = |branch: &str| {
            Pinned::at(&self.root, branch).is_some_and(|found| found.order >= self.there.order)
        };
        let Some(base) = hook::base_branch(&self.root).ok().flatten() else {
            return Found::Nowhere;
        };
        let there = format!("origin/{base}");
        if has_it(&format!("refs/remotes/{there}")) {
            return Found::Base(there);
        }
        let branch = branch_name(&self.there.builds, &base, true);
        let there = format!("origin/{branch}");
        if has_it(&format!("refs/remotes/{there}")) {
            Found::Move(branch, there)
        } else if has_it(&format!("refs/heads/{branch}")) {
            Found::Move(branch.clone(), branch)
        } else {
            Found::Nowhere
        }
    }

    /// What the main session has to do, when the base branch is behind too.
    fn line(&self) -> Option<String> {
        let next = match self.found() {
            Found::Base(_) => return None,
            Found::Move(branch, _) => format!(
                "finish the request of the branch {}, which moves it",
                one_line(&branch)
            ),
            Found::Nowhere => format!("{}, and open the request that it names", self.step),
        };
        Some(format!(
            " This project is on Hard Eng {}, and {} is out. Next step for the main session, after its own work is handed over: {next}.",
            self.own.version, self.there.version
        ))
    }

    /// Why an issue of Hard Eng waits: the newest version can have the repair already. A text that names it was tried there.
    pub(crate) fn untried(&self, text: &str) -> Option<String> {
        let mut words = text.split(|c: char| !c.is_ascii_alphanumeric() && c != '.');
        if words.any(|word| word.trim_matches('.').trim_start_matches('v') == self.there.version) {
            return None;
        }
        let step = match self.found() {
            Found::Base(there) | Found::Move(_, there) => format!(
                "`git worktree add --detach <new folder> {}`",
                git::shell_word(Path::new(&there))
            ),
            Found::Nowhere => self.step.clone(),
        };
        Some(format!(
            "This project is on Hard Eng {}, and {} is out, which can have the repair already. Next step: run {}, try the fault in that folder, and send the issue only when it is still there, with the words `seen on {}`.",
            self.own.version, self.there.version, step, self.there.version
        ))
    }
}
