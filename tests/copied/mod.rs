use std::fs;
use std::io;
use std::path::Path;

/// The files of a tool for one test. A link in the place of a copy changes the time of the linked file, so a run that
/// reads the tool at that moment takes it for a damaged one.
pub fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}
