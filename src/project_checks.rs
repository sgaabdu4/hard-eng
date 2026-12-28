//! The checks of a head commit that Hard Eng did not start: other workflows, other apps, other services.

use crate::decision::{Reason, is_green};
use crate::host::Run;
use crate::host::checks::{State, Suite};
use crate::jobs::WORKFLOW;
use std::collections::BTreeMap;

/// A run by hand, by a clock or by another program is a trial of its own. Each other event belongs to the commit.
const NOT_BY_COMMIT: [&str; 3] = ["repository_dispatch", "schedule", "workflow_dispatch"];
const ACTIONS: &str = "github-actions";

/// The file of the workflow that runs this program, from `<owner>/<name>/<file>@<ref>`.
fn own_workflow(repo: &str) -> Option<String> {
    let named = std::env::var("GITHUB_WORKFLOW_REF").ok()?;
    let file = named.strip_prefix(repo)?.strip_prefix('/')?;
    Some(file.split_once('@')?.0.to_owned())
}

/// The newest run of each other workflow that says something, when it is red or not completed.
pub(crate) fn others(repo: &str, runs: &[Run]) -> Vec<Reason> {
    // The run that asks for the decision cannot end before it, and an earlier one of its workflow is red because
    // that decision was no.
    let own = own_workflow(repo);
    let id = std::env::var("GITHUB_RUN_ID").ok();
    let is_own = |run: &Run| {
        own.as_deref() == Some(run.path.as_str())
            || id.as_deref() == Some(run.id.to_string().as_str())
    };
    // A skipped or cancelled run tested nothing, so it takes no place of one that did.
    let is_empty = |run: &Run| {
        let ended = run.conclusion.as_deref();
        run.status == "completed" && matches!(ended, Some("skipped" | "cancelled"))
    };
    let rank = |run: &Run| {
        let is_cancelled = run.conclusion.as_deref() == Some("cancelled");
        (!is_empty(run), is_cancelled, run.id)
    };
    let mut newest: BTreeMap<(&str, &str), &Run> = BTreeMap::new();
    let counted = runs
        .iter()
        .filter(|run| !NOT_BY_COMMIT.contains(&run.event.as_str()))
        .filter(|run| run.path != WORKFLOW || run.event != "pull_request")
        .filter(|run| !is_own(run));
    for run in counted {
        let kept = newest.entry((&run.path, &run.event)).or_insert(run);
        if rank(kept) < rank(run) {
            *kept = run;
        }
    }
    // A push and its request often cancel each other, so one that ended well or still runs stands for both.
    let is_elsewhere = |run: &Run| {
        let mut passed = runs.iter().filter(|one| one.path == run.path);
        let mut kept = newest.values().filter(|one| one.path == run.path);
        passed.any(|one| one.conclusion.as_deref() == Some("success"))
            || kept.any(|one| one.status != "completed")
    };
    newest
        .values()
        .filter(|run| run.conclusion.as_deref() != Some("cancelled") || !is_elsewhere(run))
        .filter_map(|run| {
            let check = format!(
                "the workflow {} (run {})",
                run.path.escape_default(),
                run.id
            );
            reason(check, Some(&run.status), run.conclusion.as_deref())
        })
        .collect()
}

/// The checks of other apps, and the states that other services gave the commit.
pub(crate) fn outside(suites: Vec<Suite>, states: Vec<State>) -> Vec<Reason> {
    let mut by_app: BTreeMap<String, Suite> = BTreeMap::new();
    for suite in suites {
        let slug = suite.app.as_ref().and_then(|app| app.slug.clone());
        let slug = slug.unwrap_or_else(|| "an unknown app".into());
        // The host opens an empty suite for each app, and most apps never fill it.
        if slug == ACTIONS || suite.latest_check_runs_count == 0 {
            continue;
        }
        if by_app.get(&slug).is_none_or(|kept| kept.id < suite.id) {
            by_app.insert(slug, suite);
        }
    }
    let apps = by_app.into_iter().filter_map(|(slug, suite)| {
        let check = format!("the check of the app {}", slug.escape_default());
        reason(check, suite.status.as_deref(), suite.conclusion.as_deref())
    });
    let services = states.into_iter().filter_map(|one| {
        let check = format!("the check {}", one.context.escape_default());
        match one.state.as_str() {
            "pending" => reason(check, Some("pending"), None),
            ended => reason(check, Some("completed"), Some(ended)),
        }
    });
    apps.chain(services).collect()
}

fn reason(check: String, status: Option<&str>, conclusion: Option<&str>) -> Option<Reason> {
    if status != Some("completed") {
        let status = status.unwrap_or("in an unknown state").to_owned();
        return Some(Reason::ProjectOpen { check, status });
    }
    let ended = conclusion.unwrap_or("no result");
    (!is_green(ended)).then(|| Reason::ProjectRed {
        check,
        ended: ended.to_owned(),
    })
}
