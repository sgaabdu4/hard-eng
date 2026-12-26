use hard_eng::work::TempFolder;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Stand-ins for the pinned scanners. A program with no debug assertions does not read the variable.
pub const SCANNERS: (&str, &str) = (
    "HARD_ENG_TEST_SCANNERS",
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/scanners"),
);

pub fn link_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            link_tree(&entry.path(), &target)?;
        } else if !target.try_exists()? && fs::hard_link(entry.path(), &target).is_err() {
            // A copy onto a link of the same file would empty the installed tool.
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

pub fn bun_dir() -> io::Result<PathBuf> {
    if let Some(home) = std::env::var_os("HARD_ENG_TEST_DATA_HOME") {
        return Ok(PathBuf::from(home).join("hard-eng/tools/bun"));
    }
    Ok(hard_eng::tools::data_dir_from_env()
        .map_err(io::Error::other)?
        .join("tools/bun"))
}

/// The programs that a `check` or a `verify` of a test starts for real.
pub fn link_tools(tools: &Path) -> io::Result<()> {
    let bun = bun_dir()?;
    for name in [
        "bun",
        "fallow",
        "ruff",
        "pyrefly",
        "actionlint",
        "zizmor",
        "shellcheck",
        "opengrep",
        "semgrep-rules",
        "click",
        "coverage",
        "deno",
        "deptry",
        "iniconfig",
        "jscpd",
        "packaging",
        "pluggy",
        "pygments",
        "pytest",
        "requirements-parser",
        "vulture",
        "dart-decimate",
        "flutter_skill_lints",
        "react-doctor",
    ] {
        let from = bun.with_file_name(name);
        if from.try_exists()? {
            link_tree(&from, &tools.join(name))?;
        }
    }
    Ok(())
}

fn data() -> io::Result<TempFolder> {
    let data = TempFolder::create("hard-eng-test-data").map_err(io::Error::other)?;
    link_tools(&data.path().join("hard-eng/tools"))?;
    Ok(data)
}

pub fn program() -> io::Result<Command> {
    thread_local! {
        static DATA: io::Result<TempFolder> = data();
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_hard-eng"));
    // As from the `PATH`: a start by a path puts that path into each printed command.
    std::os::unix::process::CommandExt::arg0(&mut command, "hard-eng");
    DATA.with(|data| {
        let dir = data.as_ref().map_err(|e| io::Error::other(e.to_string()))?;
        command.env("XDG_DATA_HOME", dir.path());
        Ok::<_, io::Error>(())
    })?;
    command.env_remove("CI").env(SCANNERS.0, SCANNERS.1);
    for (name, _) in std::env::vars_os() {
        let bytes = name.as_encoded_bytes();
        if bytes.starts_with(b"GITHUB_") || bytes.starts_with(b"RUNNER_") || bytes == b"GITLAB_CI" {
            command.env_remove(&name);
        }
    }
    Ok(command)
}
