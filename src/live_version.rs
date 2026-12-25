//! The project's own commands that say which commit is live, started after a merge.

use crate::booking;
use crate::decide::Config;
use crate::forms::is_object_id;
use crate::git;
use crate::project::{Delivery, Project};
use crate::work::{self, CheckError};
use serde::Deserialize;
use std::process::Command;

const JOB: &str = "delivered";
/// A command says which commit is live in one line of JSON.
const MOST: usize = 1 << 16;
const SHOWN: usize = 300;

#[derive(Deserialize)]
struct Report {
    status: String,
    revision: String,
}

/// The commands for a merge into this branch.
pub(crate) fn steps(config: &Config, base: &str) -> Result<Vec<Delivery>, CheckError> {
    let project = Project::optional(&config.root).map_err(|why| {
        CheckError(format!(
            "settings-not-read: {why}. Next step: repair hard-eng.json."
        ))
    })?;
    let Some(project) = project else {
        return Ok(Vec::new());
    };
    let own = project.base_branch;
    let is_here = |step: &Delivery| {
        let branch = step.branch.as_ref().or(own.as_ref());
        branch.is_none_or(|branch| branch == base)
    };
    Ok(project.delivery.into_iter().filter(is_here).collect())
}

/// The commit that the command saw live, or why its answer counts as none.
pub(crate) fn seen(
    config: &Config,
    step: &Delivery,
    merge: &str,
) -> Result<Result<String, String>, CheckError> {
    let Some((program, words)) = step.command.split_first() else {
        return Ok(Err("it names no program".into()));
    };
    let root = git::repository(&config.root)?;
    let output = booking::run(&root, JOB, [&step.name], |lease| {
        let mut command = Command::new(program);
        command
            .args(words)
            .current_dir(&root)
            .envs(work::TOOL_ENV)
            .env("HE_SHIP_REVISION", merge)
            .env(
                "HE_SHIP_PR_URL",
                format!("https://github.com/{}/pull/{}", config.repo, config.pull),
            );
        Ok(lease.output(command))
    })?;
    let output = match output {
        Ok(output) => output,
        Err(error) => return Ok(Err(format!("`{program}` did not end: {error}"))),
    };
    if !output.status.success() {
        let said = std::str::from_utf8(&output.stderr).unwrap_or("its message is no UTF-8 text");
        let last = said.lines().rev().find(|line| !line.trim().is_empty());
        let last: String = last.unwrap_or_default().chars().take(SHOWN).collect();
        return Ok(Err(format!(
            "it ended with {}: {}",
            output.status,
            last.escape_default()
        )));
    }
    Ok(answer(&output.stdout))
}

fn answer(bytes: &[u8]) -> Result<String, String> {
    const FORM: &str =
        r#"it did not print {"status": "passed", "revision": "<the full ID of the live commit>"}"#;
    let report = (bytes.len() <= MOST)
        .then(|| serde_json::from_slice::<Report>(bytes).ok())
        .flatten()
        .ok_or(FORM)?;
    if report.status != "passed" {
        let status: String = report.status.chars().take(SHOWN).collect();
        return Err(format!("its status is {}", status.escape_default()));
    }
    if !is_object_id(&report.revision) {
        return Err(FORM.into());
    }
    Ok(report.revision)
}
