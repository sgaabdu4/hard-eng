use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;

/// The folder of this run, so two runs in one checkout never share one. A test that starts its own program again shares the folder with it.
static RUN: LazyLock<PathBuf> = LazyLock::new(|| {
    if let Some(given) = std::env::var_os("HARD_ENG_TEST_SCRATCH") {
        return PathBuf::from(given);
    }
    let all = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let parent = all.join(format!("run.{}", std::os::unix::process::parent_id()));
    if parent.is_dir() {
        return parent;
    }
    let _ = Command::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sweep.sh"))
        .arg(all)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    all.join(format!("run.{}", std::process::id()))
});

/// The folder with this name. Each test file has its own, so one name in two files is two folders.
pub fn path(name: &str) -> PathBuf {
    let file = module_path!().rsplit("::").nth(1).unwrap_or_default();
    RUN.join(file).join(name)
}

pub fn scratch(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let dir = path(name);
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    Ok(dir)
}
