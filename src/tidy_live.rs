//! Who uses a worktree now.
use crate::plain::one_line;
use crate::private::parts;
use crate::tidy_lsof;
use crate::tidy_work::{Why, unread, why};
use std::fs::{self, File, TryLockError};
use std::path::Path;

const LATER: &str = "run `hard-eng tidy` again when that is done";

/// Refuses a worktree with a live process in it, a booking or a lock of this program.
pub(crate) fn refuse_in_use(root: &Path, tree: &Path, branch: Option<&str>) -> Result<(), Why> {
    if let Some(process) = process_in(tree)? {
        return Err(why(
            format!("{process} works in it"),
            "stop it, or run `hard-eng tidy` again when it has ended",
        ));
    }
    let data = crate::tools::data_dir_from_env().map_err(|error| unread(error.to_string()))?;
    if let Some(job) = crate::booking::holder(&data, tree)
        .map_err(|error| unread(format!("the booking table cannot be read: {error}")))?
    {
        return Err(why(format!("a booking of {job} names it"), LATER));
    }
    if let Some(branch) = branch
        && crate::review_run::is_reviewing(root, branch).map_err(unread)?
    {
        return Err(why("a review of its branch holds its lock", LATER));
    }
    if is_of_a_run(tree) {
        return Err(why("a run of hard-eng holds its folder", LATER));
    }
    Ok(())
}

/// A scratch checkout lies in a temporary folder that its run keeps locked.
fn is_of_a_run(tree: &Path) -> bool {
    tree.ancestors().any(|folder| {
        let is_ours = folder
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(parts)
            .is_some_and(|(prefix, _)| prefix.starts_with("hard-eng-"));
        is_ours
            && File::open(folder)
                .is_ok_and(|one| matches!(one.try_lock(), Err(TryLockError::WouldBlock)))
    })
}

/// A process of another account does not show its working folder and is not seen.
fn process_in(tree: &Path) -> Result<Option<String>, Why> {
    let unknown = || {
        why(
            "this system does not show the working folder of a process, so it may be in use",
            "remove it with `git worktree remove` when no program works in it",
        )
    };
    if cfg!(target_os = "macos") {
        return tidy_lsof::process_in(tidy_lsof::ON_A_MAC, tree).map_err(|problem| {
            why(
                format!(
                    "the processes of this machine are not known ({problem}), so it may be in use"
                ),
                "remove it with `git worktree remove` when no program works in it",
            )
        });
    }
    if !cfg!(target_os = "linux") || fs::read_link("/proc/self/cwd").is_err() {
        return Err(unknown());
    }
    let own = std::process::id();
    let entries = fs::read_dir("/proc").map_err(|_| unknown())?;
    let found = entries
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| *pid != own)
        .find(|pid| {
            fs::read_link(format!("/proc/{pid}/cwd")).is_ok_and(|folder| folder.starts_with(tree))
        });
    Ok(found.map(|pid| {
        let name = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
        format!("the process {pid} ({})", one_line(name.trim()))
    }))
}
