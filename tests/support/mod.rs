use std::error::Error;
use std::fs;
use std::path::Path;

pub fn write(root: &Path, relative: &str, text: &str) -> Result<(), Box<dyn Error>> {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, text)?;
    Ok(())
}
