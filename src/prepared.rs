use crate::git::{self, DetachedCheckout};
use crate::work::{self, CheckError, TempFolder};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// One commit in a folder of its own, with the packages of its own lock file.
pub(crate) struct Prepared {
    _checkout: DetachedCheckout,
    _folder: TempFolder,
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
            _folder: folder,
            root: inner,
        };
        if !git::is_project_file(&prepared.root, "package.json") {
            return Ok(prepared);
        }
        let mut install = work::tool_command(bun, &prepared.root);
        install.args(["install", "--frozen-lockfile", "--ignore-scripts"]);
        let output = start(install).map_err(work::bun_error)?;
        if !output.status.success() {
            return Err(CheckError(format!(
                "the packages of the commit {commit} cannot be installed from its lock file. Next step: check out that commit in another folder with git worktree add, and run bun install --frozen-lockfile --ignore-scripts there to see the reason."
            )));
        }
        Ok(prepared)
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
}
