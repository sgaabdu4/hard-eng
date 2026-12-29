//! The newest public version of Hard Eng: the release that its host names as the latest. A run beside a session start
//! fetches it once a day, so no session and no command waits for the host.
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

pub(crate) const JOB: &str = "ask-newest";
/// In seconds. How long no session asks again when no answer came.
const PAUSE: u64 = 3600;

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
        let branch = format!("refs/remotes/origin/{branch}");
        let bytes = git::file_at(root, &branch, LOCK).ok()??;
        Pinned::read(str::from_utf8(&bytes).ok()?)
    }
}

/// One file for each repository of the program, which `pin move` takes as it is.
fn place(repo: &str) -> Option<PathBuf> {
    let data = data_dir_from_env().ok()?;
    Some(data.join("newest").join(repo).join("hard-eng.lock"))
}

/// Starts a run of its own when the copy is a day old. Its answer is for the next session.
pub(crate) fn ask(root: &Path) {
    let Some(file) = Pinned::here(root).and_then(|own| place(&own.repo)) else {
        return;
    };
    #[cfg(debug_assertions)]
    if std::env::var_os("HARD_ENG_TEST_NEWEST").is_none() {
        return;
    }
    let is_younger = |file: &Path, seconds: u64| {
        let written = fs::metadata(file).and_then(|found| found.modified());
        let age = written.ok().and_then(|at| at.elapsed().ok());
        age.is_some_and(|age| age.as_secs() < seconds)
    };
    let asked = file.with_file_name("asked");
    if !is_younger(&file, DAY)
        && !is_younger(&asked, PAUSE)
        && Store::save_stats(&asked, b"").is_ok()
    {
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
    let own = Pinned::here(root)?;
    let file = place(&own.repo)?;
    let there = Pinned::read(&fs::read_to_string(&file).ok()?)?;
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
        git::shell_word(&file)
    );
    Some(Behind {
        own,
        there,
        root: root.to_owned(),
        step,
    })
}

impl Behind {
    /// What the main session has to do, when the base branch is behind too.
    pub(crate) fn line(&self) -> Option<String> {
        let base = hook::base_branch(&self.root).ok()??;
        let has_it = |branch: &str| {
            Pinned::at(&self.root, branch).is_some_and(|found| found.order >= self.there.order)
        };
        if has_it(&base) {
            return None;
        }
        let branch = branch_name(&self.there.builds, &base, true);
        let next = if has_it(&branch) {
            format!(
                "finish the request of the branch {}, which moves it",
                one_line(&branch)
            )
        } else {
            format!("{}, and open the request that it names", self.step)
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
        Some(format!(
            "This project is on Hard Eng {}, and {} is out, which can have the repair already. Next step: run {}, try the fault in that folder, and send the issue only when it is still there, with the words `seen on {}`.",
            self.own.version, self.there.version, self.step, self.there.version
        ))
    }
}
