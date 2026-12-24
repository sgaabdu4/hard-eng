use crate::git::{self, DetachedCheckout};
use crate::work::{self, CheckError, TempFolder};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

    /// A personal `.bunfig.toml` can leave packages out with exit 0. The sign-in of `.npmrc` stays in use.
    fn leave_personal_settings(&self, install: &mut Command) -> Result<(), CheckError> {
        let home = self.folder.path().join("home");
        std::fs::create_dir(&home).map_err(work::io)?;
        if let Some(own) = std::env::var_os("HOME").map(PathBuf::from) {
            install.env("BUN_INSTALL_CACHE_DIR", own.join(".bun/install/cache"));
            let registry = own.join(".npmrc");
            if registry.is_file() {
                std::os::unix::fs::symlink(registry, home.join(".npmrc")).map_err(work::io)?;
            }
        }
        install.env("HOME", home);
        Ok(())
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
}
