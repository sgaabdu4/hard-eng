use super::scratch::scratch;
use super::ws::{FIXTURE, hard_eng, text};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

fn copy_tree(from: &Path, to: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if fs::hard_link(entry.path(), &target).is_err() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

pub fn real_data() -> Result<PathBuf, Box<dyn Error>> {
    let found = hard_eng(Path::new(FIXTURE), &["tools", "path", "bun"])?;
    let path = PathBuf::from(text(&found.stdout).trim());
    let tool = path.ancestors().find(|dir| {
        dir.parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == "tools")
    });
    Ok(tool
        .and_then(Path::parent)
        .and_then(Path::parent)
        .ok_or("the data folder cannot be found")?
        .to_owned())
}

pub fn data_with(name: &str, keep: &[&str]) -> Result<PathBuf, Box<dyn Error>> {
    let real = real_data()?;
    let xdg = scratch(name)?.join("xdg");
    let data = xdg.join("hard-eng");
    for tool in keep {
        copy_tree(
            &real.join("tools").join(tool),
            &data.join("tools").join(tool),
        )?;
    }
    Ok(xdg)
}
