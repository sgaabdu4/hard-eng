//! The old version of Hard Eng kept one type file in its own folder, which goes away with that version. It gives text from outside the type `unknown`.

use crate::git;
use crate::setup::Change;
use crate::tsc::is_settings;
use crate::work::{CheckError, has_modules_folder};
use std::collections::BTreeMap;
use std::path::Path;

const TEXT: &str = include_str!("../text/untrusted-input.d.ts");
const OLD: &str = ".hooks/untrusted-input.d.ts";
const NEW: &str = "untrusted-input.d.ts";

/// The file as the program or its old version wrote it. A formatter of the project changes only its spaces.
pub(crate) fn is_own(path: &str, text: &str) -> bool {
    let plain = |text: &str| {
        text.split_ascii_whitespace()
            .flat_map(str::chars)
            .collect::<String>()
    };
    path == OLD || path == NEW && plain(text) == plain(TEXT)
}

/// The place of the file, when it lies there as the program wrote it.
pub(crate) fn place(root: &Path) -> Option<&'static str> {
    let text = String::from_utf8(git::read_project_file(root, NEW)?).ok()?;
    is_own(NEW, &text).then_some(NEW)
}

/// Puts the file into the top folder of the project, and names it there in each settings file that reads it.
pub(crate) fn repair(
    root: &Path,
    changes: &mut BTreeMap<String, Change>,
    lines: &mut Vec<String>,
) -> Result<(), CheckError> {
    let files = git::tree_files(root, "")?;
    let settings = files
        .iter()
        .filter(|file| is_settings(file) && !has_modules_folder(file));
    let mut readers = Vec::new();
    for file in settings {
        let Some(old) = git::read_project_file(root, file) else {
            continue;
        };
        let Ok(text) = std::str::from_utf8(&old) else {
            continue;
        };
        let up = "../".repeat(file.matches('/').count());
        let new = text
            .replace(&format!("\"{up}{OLD}\""), &format!("\"{up}{NEW}\""))
            .replace(&format!("\"./{up}{OLD}\""), &format!("\"./{up}{NEW}\""));
        if new != text {
            let new = new.into_bytes();
            let old = Some(old);
            changes.insert(file.clone(), Change { old, new });
            readers.push(file.as_str());
        }
    }
    if readers.is_empty() {
        return Ok(());
    }
    lines.push(format!(
        "{NEW}: the types for text from outside, in place of {OLD}, for {}",
        readers.join(", ")
    ));
    if root.join(NEW).symlink_metadata().is_err() {
        let new = TEXT.as_bytes().to_vec();
        changes.insert(NEW.into(), Change { old: None, new });
    }
    Ok(())
}
