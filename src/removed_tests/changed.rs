use super::{Judge, Paths};
use crate::git;
use crate::graph;
use crate::verify::{self, is_test_file};
use crate::work::{self, CheckError};

impl Judge<'_> {
    /// Whether the test, or code that it imports, names a changed file that is no code, such as a workflow that it reads as text.
    pub(super) fn reads_changed_text(&self, file: &str) -> Result<bool, CheckError> {
        let changes = self
            .loaded
            .changes
            .iter()
            .map(|change| change.path.as_str());
        let texts: Vec<&str> = changes
            .filter(|path| !crate::tsc::is_source(path) && !work::has_modules_folder(path))
            .collect();
        if texts.is_empty() {
            return Ok(false);
        }
        let used = self.base.sources(Paths::from([file.to_owned()]));
        let used: Vec<&str> = used.iter().map(String::as_str).collect();
        let sources = git::bytes_at(&self.loaded.root, &self.loaded.base, &used)?;
        let names = |source: Vec<u8>| {
            String::from_utf8(source)
                .is_ok_and(|source| texts.iter().any(|text| verify::tells(&source, text)))
        };
        Ok(sources.into_iter().any(names))
    }

    /// Bun cannot load a test of Deno, so its relative imports are read from its text. Imports of those files are not followed.
    pub(super) fn deno_imports_changed(&self, file: &str) -> Result<bool, CheckError> {
        if !crate::languages::deno::is_of_deno(&self.loaded.root, file) {
            return Ok(false);
        }
        let bytes = git::blob_at(&self.loaded.root, &self.loaded.base, file)?;
        let Some(imported) = String::from_utf8(bytes)
            .ok()
            .and_then(|source| graph::relative_imports(file, &source))
        else {
            return Ok(false);
        };
        let is_code = |path: &str| !is_test_file(path) && !self.support.contains(path);
        Ok(self
            .loaded
            .changes
            .iter()
            .any(|change| is_code(&change.path) && imported.contains(&change.path)))
    }
}
