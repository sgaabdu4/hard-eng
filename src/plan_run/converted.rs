//! Whether a checkout can have put other bytes on the disk than a commit holds. Only files are read, so no Git starts.

use crate::git;
use crate::work::CheckError;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// The attributes that change the bytes of a file on its way to the disk. Line ends are told by the bytes.
const CHANGES_BYTES: [&str; 2] = ["filter=", "working-tree-encoding="];

/// The folders of the settings of the machine, by the ways that Git is installed.
const MACHINE: [&str; 5] = [
    "/etc",
    "/usr/local/etc",
    "/opt/homebrew/etc",
    "/Library/Developer/CommandLineTools/usr/etc",
    "/Applications/Xcode.app/Contents/Developer/usr/etc",
];

/// Whether an attributes file that Git reads for `name` gives a conversion, or a setting names one more such file.
pub(super) fn may_be_converted(root: &Path, name: &str) -> Result<bool, CheckError> {
    let top = git::repository(root)?;
    let common = git::common_dir(root)?;
    let place = root.join(name);
    let folders = place.ancestors().skip(1);
    let mut attributes: Vec<PathBuf> = folders
        .take_while(|folder| folder.starts_with(&top))
        .map(|folder| folder.join(".gitattributes"))
        .collect();
    attributes.push(common.join("info/attributes"));
    attributes.extend(of_the_person("git/attributes"));
    attributes.extend(MACHINE.map(|folder| Path::new(folder).join("gitattributes")));
    Ok(attributes.iter().any(|file| gives_a_conversion(file)) || names_a_file(&common))
}

/// A file in the settings folder of the person.
fn of_the_person(file: &str) -> Option<PathBuf> {
    let set = |name: &str| env::var_os(name).filter(|value| !value.is_empty());
    let folder = set("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|home| Path::new(&home).join(".config")))?;
    Some(folder.join(file))
}

fn gives_a_conversion(file: &Path) -> bool {
    let text = fs::read(file).unwrap_or_default();
    text.split(|byte| *byte == b'\n').any(|line| {
        after_the_pattern(line.trim_ascii())
            .split(u8::is_ascii_whitespace)
            .any(|word| {
                word == b"ident"
                    || word.starts_with(b"ident=")
                    || CHANGES_BYTES
                        .iter()
                        .any(|one| word.starts_with(one.as_bytes()))
            })
    })
}

/// The attributes of one line. A comment has none, and a pattern in quotes can hold a space.
fn after_the_pattern(line: &[u8]) -> &[u8] {
    let end = match line.first() {
        Some(b'#') | None => None,
        Some(b'"') => {
            let mut is_escaped = false;
            let closing = line.iter().skip(1).position(|byte| {
                let is_end = *byte == b'"' && !is_escaped;
                is_escaped = *byte == b'\\' && !is_escaped;
                is_end
            });
            closing.map(|at| at + 2)
        }
        Some(_) => line.iter().position(u8::is_ascii_whitespace),
    };
    end.and_then(|end| line.get(end..)).unwrap_or_default()
}

/// Whether a settings file that Git reads names an attributes file of its own.
fn names_a_file(common: &Path) -> bool {
    let set = |name: &str| env::var_os(name).map(PathBuf::from);
    let mut settings = vec![common.join("config"), common.join("config.worktree")];
    match set("GIT_CONFIG_GLOBAL") {
        Some(file) => settings.push(file),
        None => {
            settings.extend(set("HOME").map(|home| home.join(".gitconfig")));
            settings.extend(of_the_person("git/config"));
        }
    }
    if env::var_os("GIT_CONFIG_NOSYSTEM").is_none() {
        match set("GIT_CONFIG_SYSTEM") {
            Some(file) => settings.push(file),
            None => settings.extend(MACHINE.map(|folder| Path::new(folder).join("gitconfig"))),
        }
    }
    settings.iter().any(|file| {
        let mut text = fs::read(file).unwrap_or_default();
        text.make_ascii_lowercase();
        let word = b"attributesfile";
        text.windows(word.len()).any(|part| part == word)
    })
}
