use super::{files_at, is_file, text_of};
use crate::graph;
use crate::regression_run;
use crate::test_calls::is_test_file;
use crate::work::CheckError;
use std::collections::BTreeSet;
use std::path::Path;

/// The new scripts that the test of the head brings with it. One that reaches a fix file, or that a fix file
/// needs, is code of the change.
pub(super) fn helpers(
    root: &Path,
    (commit, head): (&str, &str),
    test: &str,
    fixes: &BTreeSet<String>,
) -> Result<BTreeSet<String>, CheckError> {
    let old: BTreeSet<String> = files_at(root, commit)?;
    let changed = regression_run::changed(root, commit, head)?;
    let is_new = |file: &&String| *file != test && !old.contains(*file);
    let mut new: BTreeSet<String> = changed.iter().filter(is_new).cloned().collect();
    let source = text_of(root, test).unwrap_or_default();
    let is_named = |file: &&String| graph::imports_file(test, &source, file);
    let named: BTreeSet<String> = new.iter().filter(is_named).cloned().collect();
    if named.is_empty() {
        return Ok(named);
    }
    let edges = graph::script_edges(root, &files_at(root, head)?);
    let is_read =
        edges.unknown.contains(test) || edges.imports.iter().any(|(from, _)| from == test);
    // Code of the change with an import that nobody can read may use each new file.
    let is_unclear = |file: &String| edges.unknown.contains(file) && !is_test_file(file);
    if !is_read || changed.iter().any(is_unclear) {
        return Ok(BTreeSet::new());
    }
    let of_test = edges.sources(named);
    let of_change = edges.consumers(fixes.union(&edges.unknown).cloned().collect());
    let of_fix = edges.sources(fixes.clone());
    if !of_fix.is_disjoint(&edges.unknown) {
        return Ok(BTreeSet::new());
    }
    // Code that is no test and no helper itself uses it, so it belongs to the change.
    let is_product = |file: &String| {
        let users = edges.imports.iter().filter(|(_, to)| to == file);
        users
            .into_iter()
            .any(|(from, _)| !of_test.contains(from) && !is_test_file(from))
    };
    let is_free = |file: &String| {
        Path::new(file).ancestors().all(|one| !is_file(&old, one))
            && !old.iter().any(|one| Path::new(one).starts_with(file))
    };
    new.retain(|file| {
        of_test.contains(file)
            && !of_change.contains(file)
            && !of_fix.contains(file)
            && !is_product(file)
            && is_free(file)
    });
    Ok(new)
}
