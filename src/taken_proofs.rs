//! Rows of criteria files that a change takes away or makes weaker. A person can have a good reason for it, so nothing
//! is refused here. The answer names them, so that nobody reads "verified" and misses it.

use crate::forms;
use crate::git;
use crate::plan_run;
use crate::regression_run;
use crate::stored_proof::is_criteria;
use crate::test_calls::{self, Calls};
use crate::verify::is_test_file;
use crate::work::CheckError;
use std::collections::BTreeSet;
use std::path::Path;

const KINDS: [&str; 6] = ["test", "journey", "pin", "regression", "rule", "service"];

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Row {
    plan: String,
    id: String,
    kind: &'static str,
    file: String,
    test: String,
}

impl Row {
    fn is_like(&self, other: &Row) -> bool {
        let is_same_test =
            !self.test.is_empty() && (&self.file, &self.test) == (&other.file, &other.test);
        is_same_test || (&self.plan, &self.id) == (&other.plan, &other.id)
    }
}

pub(crate) fn lines(root: &Path, start: &str, head: &str) -> Result<Vec<String>, CheckError> {
    let changed = regression_run::changed(root, start, head)?;
    let touched = git::touched(root, start, head, "*.json")?;
    let plans: BTreeSet<&str> = changed
        .iter()
        .map(String::as_str)
        .filter(|file| file.ends_with(".json"))
        .chain(touched.iter().map(|(_, file)| file.as_str()))
        .collect();
    let (mut landed, mut now) = (Vec::new(), Vec::new());
    for plan in plans {
        landed.extend(rows(root, start, plan)?);
        now.extend(rows(root, head, plan)?);
    }
    let mut found = Vec::new();
    for row in &landed {
        if !is_test_file(&row.file) || !holds(root, start, row)? || holds(root, head, row)? {
            continue;
        }
        // A new title or place of the test leaves the row as good as before. Another test that was there does not.
        let mut is_kept = false;
        for other in now
            .iter()
            .filter(|other| other.kind == row.kind && other.is_like(row))
        {
            is_kept |= !holds(root, start, other)?;
        }
        if !is_kept {
            found.push(format!(
                "Taken away, so no check asks for it now: row {} ({}) of {}, whose test is gone from {}",
                row.id, row.kind, row.plan, row.file
            ));
        }
    }
    let mut own = BTreeSet::new();
    for (commit, plan) in &touched {
        let rows = rows(root, commit, plan)?;
        own.extend(rows.into_iter().filter(|row| row.kind == "regression"));
    }
    own.retain(|row| !landed.contains(row));
    for row in own {
        let like: Vec<&Row> = now.iter().filter(|other| other.is_like(&row)).collect();
        if like.iter().any(|other| other.kind == row.kind) {
            continue;
        }
        let end = like
            .first()
            .map_or("is gone".into(), |other| format!("is {}", other.kind));
        found.push(format!(
            "Weaker than in an earlier commit of this branch: row {} of {} was regression and {end}",
            row.id, row.plan
        ));
    }
    let mut seen = BTreeSet::new();
    found.retain(|line| seen.insert(line.clone()));
    Ok(found)
}

/// Only names and paths of the right form come back, because the answer prints them.
fn rows(root: &Path, commit: &str, plan: &str) -> Result<Vec<Row>, CheckError> {
    let bytes = git::file_at(root, commit, &git::name_of(plan).unwrap_or_default())?;
    let Some(bytes) = bytes.filter(|bytes| is_criteria(plan, bytes) && forms::is_path(plan)) else {
        return Ok(Vec::new());
    };
    let text = String::from_utf8(bytes).unwrap_or_default();
    let row = |value: &serde_json::Value| {
        let word = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_owned();
        let kind = word(&value["proof"]["kind"]);
        let row = Row {
            plan: plan.to_owned(),
            id: word(&value["id"]),
            kind: KINDS.into_iter().find(|known| *known == kind)?,
            file: word(&value["proof"]["file"]),
            test: word(&value["proof"]["test"]),
        };
        let is_plain = row.file.is_empty() || forms::is_path(&row.file);
        (forms::is_name(&row.id) && is_plain).then_some(row)
    };
    Ok(plan_run::rows_of(&text).iter().filter_map(row).collect())
}

/// A file that the parser cannot read shows no test as gone.
fn holds(root: &Path, commit: &str, row: &Row) -> Result<bool, CheckError> {
    let bytes = git::file_at(root, commit, &git::name_of(&row.file).unwrap_or_default())?;
    let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok());
    Ok(text.is_some_and(|text| test_calls::named(&row.file, &text, &row.test) != Ok(Calls::None)))
}
