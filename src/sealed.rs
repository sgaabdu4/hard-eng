//! A file that the program made for itself from another one. A cut file, one that another build made
//! in another way, or one made from something else would hide a finding, so it does not count.
use crate::private::{account, is_own};
use crate::store::Store;
use crate::tools::sha256_hex;
use std::fs;
use std::io::Read;
use std::path::Path;

const BUILD: &str = env!("PROGRAM_BUILD");

fn seal(build: &str, source: &str, content: &[u8]) -> String {
    sha256_hex(&[format!("{build}\n{source}\n").as_bytes(), content].concat())
}

/// `source` names what the content was made from. A file that cannot be stored is made again.
pub(crate) fn keep(file: &Path, source: &str, content: &[u8]) {
    let text = [seal(BUILD, source, content).as_bytes(), b"\n", content].concat();
    let _ = Store::save_stats(file, &text);
}

/// Anybody can make the seal, so a file that another account can write does not count.
pub(crate) fn kept(file: &Path, source: &str) -> Option<Vec<u8>> {
    let mut file = fs::File::open(file).ok()?;
    if !is_own(&file.metadata().ok()?, account()) {
        return None;
    }
    let mut text = Vec::new();
    file.read_to_end(&mut text).ok()?;
    let end = text.iter().position(|byte| *byte == b'\n')?;
    let content = text.split_off(end + 1);
    (text.strip_suffix(b"\n")? == seal(BUILD, source, &content).as_bytes()).then_some(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::private::PrivateFolder;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_file_of_another_build_or_source_does_not_count() -> Result<(), Box<dyn std::error::Error>>
    {
        let folder = PrivateFolder::create(&std::env::temp_dir(), "hard-eng-sealed-test")?;
        let file = folder.path().join("file");
        keep(&file, "list one", b"a\nb");
        assert_eq!(kept(&file, "list one").as_deref(), Some(&b"a\nb"[..]));
        assert_eq!(kept(&file, "list two"), None);
        for (mode, is_kept) in [(0o664, false), (0o646, false), (0o644, true)] {
            fs::set_permissions(&file, fs::Permissions::from_mode(mode))?;
            assert_eq!(kept(&file, "list one").is_some(), is_kept, "{mode:o}");
        }
        let other = seal("another build", "list one", b"a\nb");
        fs::write(&file, format!("{other}\na\nb"))?;
        assert_eq!(kept(&file, "list one"), None);
        Ok(())
    }
}
