//! Old findings of js-lint in a changed file.
use crate::git::Change;
use crate::jobs;
use crate::old_lines::{self, Before};
use crate::report::{Location, Outcome};
use crate::work::CheckError;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// The entry of the report with the old findings.
const COUNT: &str = "old_findings";

/// The lint report without the old findings, which it only counts. `lint` judges these files in
/// another folder. None leaves the report as it is.
pub(crate) fn without_old(
    root: &Path,
    base: &str,
    changes: &[Change],
    (report, found): (&[u8], &[Location]),
    tidied: &BTreeMap<String, String>,
    lint: impl FnOnce(&Path, &[String]) -> Result<Outcome, CheckError>,
) -> Result<Option<Vec<u8>>, CheckError> {
    let Some(before) = Before::of(root, base, changes, found, tidied)? else {
        return Ok(None);
    };
    let Outcome::Findings { locations, .. } = lint(before.folder(), &before.files())? else {
        return Ok(None);
    };
    let old = before.old(found, &locations);
    let read = |error: serde_json::Error| CheckError(format!("the lint report: {error}"));
    let mut body: serde_json::Value = serde_json::from_slice(report).map_err(read)?;
    let Some(all) = body["diagnostics"].as_array_mut() else {
        return Ok(None);
    };
    if old.is_empty() || all.len() != found.len() {
        return Ok(None);
    }
    let mut number = 0..;
    all.retain(|_| number.next().is_none_or(|number| !old.contains(&number)));
    let places = old_lines::named(found, &old);
    body[COUNT] = serde_json::json!({ "count": old.len(), "places": places });
    Ok(Some(serde_json::to_vec(&body).map_err(read)?))
}

/// The line about the findings that the report only counts. It is in the report, so a stored report
/// tells it again.
pub(crate) fn note(report: &Path) -> Option<String> {
    let body: serde_json::Value = serde_json::from_slice(&fs::read(report).ok()?).ok()?;
    let told = body.get(COUNT)?;
    let count = usize::try_from(told.get("count")?.as_u64()?).ok()?;
    let places = told.get("places")?.as_array()?;
    let places: Vec<&str> = places.iter().filter_map(|one| one.as_str()).collect();
    Some(old_lines::told(jobs::LINT, count, &places))
}
