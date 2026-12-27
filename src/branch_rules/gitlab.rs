//! The same question for a project on GitLab: can work reach a branch without a merge request whose pipeline passed.

use super::{Report, quoted};
use crate::gitlab::Gitlab;
use crate::host_write::url_path;
use crate::work::CheckError;
use serde::Deserialize;

/// The level that GitLab calls "No one".
const NO_ONE: u64 = 0;
const MAINTAINER: u64 = 40;

#[derive(Deserialize)]
struct Project {
    default_branch: Option<String>,
    only_allow_merge_if_pipeline_succeeds: Option<bool>,
    allow_merge_on_skipped_pipeline: Option<bool>,
    only_allow_merge_if_all_discussions_are_resolved: Option<bool>,
    merge_pipelines_enabled: Option<bool>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct Protected {
    name: String,
    push_access_levels: Vec<Level>,
    merge_access_levels: Vec<Level>,
    allow_force_push: bool,
}

#[derive(Deserialize)]
struct Level {
    access_level: Option<u64>,
    access_level_description: Option<String>,
    user_id: Option<u64>,
    group_id: Option<u64>,
    deploy_key_id: Option<u64>,
}

impl Level {
    fn is_role(&self) -> bool {
        self.user_id.is_none() && self.group_id.is_none() && self.deploy_key_id.is_none()
    }

    fn is_no_one(&self) -> bool {
        self.is_role() && self.access_level == Some(NO_ONE)
    }

    fn shown(&self) -> String {
        let named = self.access_level_description.as_deref();
        named
            .unwrap_or("an unnamed role")
            .escape_default()
            .to_string()
    }
}

/// `*` in the name of a rule stands for any signs, the slash too.
fn covers(rule: &str, branch: &str) -> bool {
    let mut parts = rule.split('*');
    let Some(mut rest) = branch.strip_prefix(parts.next().unwrap_or_default()) else {
        return false;
    };
    let mut parts: Vec<&str> = parts.collect();
    let Some(last) = parts.pop() else {
        return rest.is_empty();
    };
    for part in parts {
        let Some((_, after)) = rest.split_once(part) else {
            return false;
        };
        rest = after;
    }
    rest.ends_with(last)
}

fn command(host: &str, words: &[&str]) -> String {
    let words: Vec<String> = words.iter().map(|word| quoted(word)).collect();
    format!("  glab api --hostname {host} --method {}", words.join(" "))
}

/// The faults of one branch, with the commands that repair them.
fn judge(
    report: &mut Report,
    host: &str,
    path: &str,
    branch: &str,
    rules: &[Protected],
) -> Vec<String> {
    let shown = branch.escape_default().to_string();
    let of: Vec<&Protected> = rules
        .iter()
        .filter(|rule| covers(&rule.name, branch))
        .collect();
    let create = command(
        host,
        &[
            "POST",
            &format!("{path}/protected_branches"),
            "-f",
            &format!("name={branch}"),
            "-F",
            "push_access_level=0",
            "-F",
            "merge_access_level=40",
            "-F",
            "allow_force_push=false",
        ],
    );
    if of.is_empty() {
        report.fault(
            "merge-request-not-required",
            &shown,
            "the branch is not protected, so a commit can be pushed to it with no merge request",
        );
        return vec![create];
    }
    let mut repairs = Vec::new();
    for rule in of {
        let name = rule.name.escape_default().to_string();
        let pushers: Vec<String> = rule
            .push_access_levels
            .iter()
            .filter(|level| !level.is_no_one())
            .map(Level::shown)
            .collect();
        if !pushers.is_empty() {
            report.fault(
                "merge-request-not-required",
                &shown,
                &format!(
                    "the rule {name:?} lets these push to the branch with no merge request: {}",
                    pushers.join(", ")
                ),
            );
        }
        if rule.allow_force_push {
            report.fault(
                "force-push-allowed",
                &shown,
                &format!("the rule {name:?} takes a force push"),
            );
        }
        if pushers.is_empty() && !rule.allow_force_push {
            continue;
        }
        // The free tier changes who may push only in the settings page or with a new rule.
        let is_plain = rule.name == branch
            && matches!(rule.merge_access_levels.as_slice(), [one] if one.is_role() && one.access_level == Some(MAINTAINER))
            && matches!(rule.push_access_levels.as_slice(), [] | [_]);
        if is_plain {
            let old = format!("{path}/protected_branches/{}", url_path(branch));
            repairs.push(command(host, &["DELETE", &old]));
            repairs.push(create.clone());
        } else {
            repairs.push(format!(
                "  in the settings of the project, Repository, Protected branches, give the rule {name:?} \"Allowed to push and merge: No one\" and no force push"
            ));
        }
    }
    repairs
}

/// `Err` holds why nothing could be judged.
pub(super) fn run(repo: &str, base: Option<&str>, host: &Gitlab) -> Result<Report, String> {
    let told = |error: CheckError| format!("not-checked: {error}");
    let glab = host.name();
    let path = format!("projects/{}", repo.replace('/', "%2F"));
    let project: Project = host.json(&format!("/{path}")).map_err(told)?;
    let Some(default) = project.default_branch else {
        return Err("not-checked: the project has no default branch".into());
    };
    let branches: Vec<Named> = host
        .all(&format!("/{path}/repository/branches"))
        .map_err(told)?;
    let has = |name: &str| branches.iter().any(|branch| branch.name == name);
    let base = match base {
        Some(base) if !has(base) => {
            return Err(format!("not-checked: the project has no branch {base:?}"));
        }
        Some(base) => Some(base),
        None => Some("develop").filter(|name| has(name)),
    };
    let base = base.filter(|base| *base != default);
    let rules: Vec<Protected> = host
        .all(&format!("/{path}/protected_branches"))
        .map_err(told)?;
    let shown = |name: &str| name.escape_default().to_string();
    let work = base.map_or_else(String::new, |base| format!(", {} (work base)", shown(base)));
    let mut report = Report {
        lines: vec![format!(
            "judged: {} (default branch){work}",
            shown(&default)
        )],
        passed: true,
    };
    let mut repairs = Vec::new();
    for branch in [Some(default.as_str()), base].into_iter().flatten() {
        let passed = std::mem::replace(&mut report.passed, true);
        repairs.extend(judge(&mut report, glab, &path, branch, &rules));
        if report.passed {
            report.lines.push(format!(
                "ok: {}: only a merge request changes it, and no force push",
                shown(branch)
            ));
        }
        report.passed &= passed;
    }
    let mut settings = Vec::new();
    if project.only_allow_merge_if_pipeline_succeeds != Some(true) {
        report.fault(
            "pipeline-not-required",
            repo,
            "a merge request with a red pipeline can be merged",
        );
        settings.push("only_allow_merge_if_pipeline_succeeds=true");
    }
    if project.allow_merge_on_skipped_pipeline == Some(true) {
        report.fault(
            "skipped-pipeline-counts",
            repo,
            "a merge request whose pipeline was skipped can be merged",
        );
        settings.push("allow_merge_on_skipped_pipeline=false");
    }
    if project.only_allow_merge_if_all_discussions_are_resolved != Some(true) {
        report.fault(
            "open-remarks-merge",
            repo,
            "a merge request can be merged while a remark of a review is open",
        );
        settings.push("only_allow_merge_if_all_discussions_are_resolved=true");
    }
    if project.merge_pipelines_enabled == Some(true) {
        report.fault(
            "merged-results",
            repo,
            "the pipelines run on a merge that GitLab makes and not on the commit of the request, so `decide` cannot read them",
        );
        settings.push("merge_pipelines_enabled=false");
    }
    if !settings.is_empty() {
        let mut words = vec!["PUT", &path];
        words.extend(settings.iter().flat_map(|one| ["-F", one]));
        repairs.push(command(glab, &words));
    }
    if !repairs.is_empty() {
        report.lines.push("repair: a person does this, because the guard of hard-eng refuses a change of branch rules by an agent. This command changed nothing:".into());
        report.lines.extend(repairs);
    }
    Ok(report)
}
