use crate::git::{self, DetachedCheckout};
use crate::work::{self, CheckError, TempFolder};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// What the person signs in with to a package registry or a Git host.
const SIGN_IN: [&str; 4] = [".npmrc", ".gitconfig", ".git-credentials", ".netrc"];

/// One commit in a folder of its own, with the packages of its own lock file.
pub(crate) struct Prepared {
    _checkout: DetachedCheckout,
    folder: TempFolder,
    root: PathBuf,
}

impl Prepared {
    /// `start` runs the package install, so the caller decides who books its memory.
    pub(crate) fn new(
        root: &Path,
        commit: &str,
        bun: &Path,
        start: impl FnOnce(Command) -> std::io::Result<Output>,
    ) -> Result<Prepared, CheckError> {
        let folder = TempFolder::create("hard-eng-commit")?;
        let checkout = DetachedCheckout::new(root, &folder.path().join("tree"), commit)?;
        let inner = checkout.path().join(git::prefix(root)?);
        let prepared = Prepared {
            _checkout: checkout,
            folder,
            root: inner,
        };
        if !git::is_project_file(&prepared.root, "package.json") {
            return Ok(prepared);
        }
        let mut install = work::tool_command(bun, &prepared.root);
        install.args(["install", "--frozen-lockfile", "--ignore-scripts"]);
        prepared.leave_personal_settings(&mut install)?;
        let output = start(install).map_err(work::bun_error)?;
        if !output.status.success() {
            return Err(CheckError(format!(
                "the packages of the commit {commit} cannot be installed from its lock file. Next step: check out that commit in another folder with git worktree add, and run bun install --frozen-lockfile --ignore-scripts there to see the reason."
            )));
        }
        Ok(prepared)
    }

    /// A personal `.bunfig.toml` can leave packages out with exit 0. The files of `SIGN_IN` stay in use.
    fn leave_personal_settings(&self, install: &mut Command) -> Result<(), CheckError> {
        let home = self.folder.path().join("home");
        std::fs::create_dir(&home).map_err(work::io)?;
        if let Some(own) = std::env::var_os("HOME").map(PathBuf::from) {
            install.env("BUN_INSTALL_CACHE_DIR", own.join(".bun/install/cache"));
            for name in SIGN_IN {
                let kept = own.join(name);
                if kept.is_file() {
                    std::os::unix::fs::symlink(kept, home.join(name)).map_err(work::io)?;
                }
            }
        }
        install.env("HOME", home);
        Ok(())
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
}

const SOURCES: [&str; 10] = [
    "cjs", "cts", "dart", "js", "json", "jsx", "mjs", "mts", "ts", "tsx",
];

/// More files than this are a build or a cache, and not the input of a test.
const MOST_COPIES: usize = 2_000;

/// The source files of the project that Git ignores, as a generator wrote them. A new checkout has none of them.
pub(crate) fn ignored_sources(root: &Path) -> Result<Vec<String>, CheckError> {
    let mut found = git::ignored_files(root)?;
    found.retain(|file| {
        let is_source = file
            .rsplit_once('.')
            .is_some_and(|(_, end)| SOURCES.contains(&end));
        let is_hidden = file.split('/').any(|part| part.starts_with('.'));
        is_source
            && !is_hidden
            && !work::has_modules_folder(file)
            && git::is_project_file(root, file)
    });
    found.sort();
    if found.len() > MOST_COPIES {
        found.clear();
    }
    Ok(found)
}

/// A file of the commit stays as it is.
pub(crate) fn copy_into(root: &Path, checkout: &Path, files: &[String]) -> Result<(), CheckError> {
    for file in files {
        let place = checkout.join(file);
        if std::fs::symlink_metadata(&place).is_ok() {
            continue;
        }
        if let Some(folder) = place.parent() {
            std::fs::create_dir_all(folder).map_err(work::io)?;
        }
        std::fs::copy(root.join(file), place).map_err(work::io)?;
    }
    Ok(())
}
