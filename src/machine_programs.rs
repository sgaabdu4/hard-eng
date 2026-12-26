//! The programs of the machine that a test can start by name. `PATH` says where they are, and an update can put
//! another version at the same place.

use crate::tools::sha256_hex;
use crate::{git, origin};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

const NAMES: [&str; 2] = ["node", "python3"];
/// Below the home folder: where version managers write which version their one file starts, and the folders that
/// get another entry when they install one.
const IN_HOME: [&str; 13] = [
    ".tool-versions",
    ".config/mise/config.toml",
    ".config/mise/conf.d",
    ".local/share/mise/installs/node",
    ".local/share/mise/installs/python",
    ".asdf/installs/nodejs",
    ".asdf/installs/python",
    ".nodenv/version",
    ".nodenv/versions",
    ".pyenv/version",
    ".pyenv/versions",
    ".volta/tools/user/platform.json",
    ".volta/tools/image/node",
];
/// The same choice for all projects below one folder.
const ABOVE: [&str; 7] = [
    ".tool-versions",
    "mise.toml",
    "mise.local.toml",
    ".mise.toml",
    ".config/mise.toml",
    ".node-version",
    ".python-version",
];

/// Names each program by its file and starts none. A run in CI has no names: it reads no stored result, and a
/// job on another machine asks for its key.
pub(crate) fn named(root: &Path) -> Vec<String> {
    let is_ci = |writer| origin::in_ci(&writer, std::env::var_os("CI"));
    if origin::current().is_ok_and(is_ci) {
        return Vec::new();
    }
    NAMES.iter().map(|name| of(name, root)).collect()
}

fn of(name: &str, root: &Path) -> String {
    let file = git::on_path(name).and_then(|file| file.canonicalize().ok());
    let Some((file, found)) = file.and_then(|file| Some((fs::metadata(&file).ok()?, file))) else {
        return format!("{name} none");
    };
    let state = (
        &found,
        file.len(),
        file.ino(),
        (file.mtime(), file.mtime_nsec()),
    );
    // The file of a version manager stays the same when it starts another version.
    let own = found.file_name().map(OsStr::as_encoded_bytes);
    let is_own = own.is_some_and(|own| own.starts_with(name.as_bytes()));
    let is_shim = !is_own || found.iter().any(|part| part == "shims");
    let choices = if is_shim { choices(root) } else { Vec::new() };
    format!("{name} {state:?} {choices:?}")
}

fn choices(root: &Path) -> Vec<String> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let in_home = home
        .iter()
        .flat_map(|home| IN_HOME.map(|name| home.join(name)));
    let folders = root.ancestors().skip(1);
    let above = folders.flat_map(|folder| ABOVE.map(|name| folder.join(name)));
    in_home
        .chain(above)
        .filter_map(|place| chosen(&place))
        .collect()
}

/// A settings file can hold a secret, so only its digest goes into the text of a key.
fn chosen(place: &Path) -> Option<String> {
    let found = fs::metadata(place).ok()?;
    let state = if found.is_dir() {
        let files = fs::read_dir(place)
            .ok()?
            .flatten()
            .map(|entry| entry.path());
        let mut files: Vec<_> = files
            .filter(|file| file.is_file())
            .filter_map(|file| chosen(&file))
            .collect();
        files.sort();
        // Another version is another folder in here, and that changes the time.
        format!("{} {} {files:?}", found.mtime(), found.mtime_nsec())
    } else {
        sha256_hex(&fs::read(place).ok()?)
    };
    Some(format!("{} {state}", git::shown(place)))
}
