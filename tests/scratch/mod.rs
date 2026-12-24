use std::error::Error;
use std::fs;
use std::path::PathBuf;

/// The folder with this name. Each test file has its own, so one name in two files is two folders.
pub fn path(name: &str) -> PathBuf {
    let file = module_path!().rsplit("::").nth(1).unwrap_or_default();
    PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(file)
        .join(name)
}

pub fn scratch(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let dir = path(name);
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    Ok(dir)
}
