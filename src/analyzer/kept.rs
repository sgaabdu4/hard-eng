//! The folder in which the analyzer keeps what it worked out, as `dart analyze` does by itself. Each entry is named by the content that it comes from.

use super::Sdk;
use crate::tools::{self, sha256_hex};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const FOLDER: &str = "hard-eng/analyzer";
/// Written at each use.
const USED: &str = "used";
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
        fs::create_dir_all(&path).ok()?;
        if is_new {
            remove_old(&all);
        }
        let mut inside = fs::read_dir(&path).ok()?.flatten();
        let is_filled = inside.any(|entry| entry.file_name() != USED);
        fs::write(path.join(USED), "").ok()?;
        Some(Self { path, is_filled })
    }

    pub(super) fn remove(self) {
        let _ = fs::remove_dir_all(self.path);
    }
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
