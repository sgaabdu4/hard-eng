//! The folder in which the analyzer keeps what it worked out, as `dart analyze` does by itself. Each entry is named by the content that it comes from.

use super::Sdk;
use crate::tools::{self, sha256_hex};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) const FOLDER: &str = "analyzer";
/// Written at each use.
const USED: &str = "used";
/// One mark for each set of packages.
const KNOWS: &str = "knows-";
const OLD: Duration = Duration::from_secs(30 * 24 * 60 * 60);

pub(super) struct Folder {
    pub(super) path: PathBuf,
    /// An earlier run left something there.
    pub(super) is_filled: bool,
}

impl Folder {
    /// None when the SDK names no version or the folder cannot be written.
    pub(super) fn of(sdk: &Sdk) -> Option<Self> {
        let version = fs::read(sdk.0.join("version")).ok()?;
        let revision = fs::read(sdk.0.join("revision")).unwrap_or_default();
        let name = sha256_hex(&[version, revision].concat());
        let all = tools::data_dir_from_env().ok()?.join(FOLDER);
        let path = all.join(name);
        let is_new = !path.exists();
        crate::private::shut_folder(&path).ok()?;
        if is_new {
            remove_old(&all);
        }
        let mut inside = fs::read_dir(&path).ok()?.flatten();
        let is_filled = inside.any(|entry| entry.file_name() != USED);
        fs::write(path.join(USED), "").ok()?;
        Some(Self { path, is_filled })
    }

    /// Whether a whole run with the packages of this root ended here.
    pub(super) fn knows(&self, root: &Path) -> bool {
        self.mark(root).is_none_or(|mark| mark.is_file())
    }

    pub(super) fn learnt(&self, root: &Path) {
        if let Some(mark) = self.mark(root) {
            let _ = fs::write(mark, "");
        }
    }

    fn mark(&self, root: &Path) -> Option<PathBuf> {
        let names = ["pubspec.lock", super::CONFIG];
        let packages = names
            .iter()
            .find_map(|name| fs::read(root.join(name)).ok())?;
        Some(self.path.join(format!("{KNOWS}{}", sha256_hex(&packages))))
    }

    /// None while another run fills it.
    pub(super) fn lock(&self) -> Option<File> {
        let file = File::create(self.path.join("filling")).ok()?;
        file.try_lock().ok()?;
        Some(file)
    }

    pub(super) fn remove(self) {
        let _ = fs::remove_dir_all(self.path);
    }
}

/// Takes the marks of what an SDK's folder knows, so `fill` looks again.
pub(crate) fn forget(sdk: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(sdk)? {
        let entry = entry?;
        if entry
            .file_name()
            .as_encoded_bytes()
            .starts_with(KNOWS.as_bytes())
        {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// The folders of other SDKs that no run used for a month.
fn remove_old(all: &Path) {
    for entry in fs::read_dir(all).into_iter().flatten().flatten() {
        let used = fs::metadata(entry.path().join(USED)).and_then(|used| used.modified());
        if used.is_ok_and(|used| used.elapsed().is_ok_and(|age| age > OLD)) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
