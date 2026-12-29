use crate::booking;
use crate::git;
use crate::work::tool_command;
use std::path::Path;
use std::process::{Command, Stdio};

const REACH: [&str; 6] = [
    "HTTPS_PROXY",
    "https_proxy",
    "NO_PROXY",
    "no_proxy",
    "SSL_CERT_FILE",
    "GIT_SSL_CAINFO",
];

/// Brings one name of `origin` into the clone.
pub(crate) fn fetched(root: &Path, name: &str) -> Result<(), String> {
    let args = ["fetch", "--quiet", "--no-tags", "origin", name];
    of_host(root, &args).map(|_| ())
}

/// The default branch as `origin` names it now. The clone's own note of it can be set by anyone here.
pub(crate) fn default_now(root: &Path) -> Result<Option<String>, String> {
    let said = of_host(root, &["ls-remote", "--symref", "origin", "HEAD"])?;
    let said = String::from_utf8(said).map_err(|_| "git named no branch".to_owned())?;
    let mut names = said.lines().filter_map(|line| {
        let (name, _) = line.strip_prefix("ref: refs/heads/")?.split_once('\t')?;
        Some(name.to_owned())
    });
    Ok(names.next())
}

/// The way out of this machine, which `tool_command` gives no program.
pub(crate) fn reach(command: &mut Command) {
    for name in REACH {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
}

/// What Git says after a call to the host, with the access that the clone itself has.
fn of_host(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut command = tool_command(Path::new("git"), root);
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        // A question for a sign-in ends at once: nobody is there to answer it.
        .env("GIT_ASKPASS", "false")
        .env("SSH_ASKPASS", "false")
        .env("SSH_ASKPASS_REQUIRE", "force")
        .args(args);
    reach(&mut command);
    let out = booking::output(&mut command, Stdio::null())
        .map_err(|error| format!("git cannot start: {}", error.kind()))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let name = args.first().copied().unwrap_or_default();
        Err(format!("git {name} failed"))
    }
}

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
