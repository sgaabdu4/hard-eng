use super::scratch::scratch;
use super::ws::{FIXTURE, hard_eng, text};
use std::error::Error;
use std::path::{Path, PathBuf};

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
        super::ws::command::link_tree(
            &real.join("tools").join(tool),
            &data.join("tools").join(tool),
        )?;
    }
    Ok(xdg)
}
