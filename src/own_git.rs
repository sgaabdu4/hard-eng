use crate::booking;
use crate::git;
use crate::work::tool_command;
use std::path::Path;
use std::process::Stdio;

/// What Git prints for a question about the clone, with no setting from outside it.
pub(crate) fn told(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    // It refuses a Git that stands in the project folder, so the name alone is safe below.
    let top = git::repository(root).map_err(|error| error.0)?;
    let mut safe = std::ffi::OsString::from("safe.directory=");
    safe.push(&top);
    let mut command = tool_command(Path::new("git"), root);
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .arg("-c")
        .arg(safe)
        .args(args);
    let out = booking::output(&mut command, Stdio::null()).map_err(|error| {
        let stopped = booking::stopped_by_limit(&error);
        stopped.unwrap_or_else(|| format!("git cannot start: {}", error.kind()))
    })?;
    if !out.status.success() {
        let name = args.first().copied().unwrap_or_default();
        return Err(format!("git {name} failed"));
    }
    Ok(out.stdout)
}
