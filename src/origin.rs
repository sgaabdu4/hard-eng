use crate::forms::is_object_id;
use crate::gitlab::is_project_path;
use crate::host::is_repo_name;
use crate::jobs::WORKFLOW;
use crate::record::{Writer, decimal};
use crate::work::CheckError;

pub fn in_ci(writer: &Writer, ci: Option<std::ffi::OsString>) -> bool {
    is_hosted(writer)
        || ci.is_some_and(|value| !value.is_empty() && value != "false" && value != "0")
}

/// If this run judges a request that is not merged yet. A run of the host after a merge, in a queue
/// or by hand is none, and a machine that says nothing about its run counts as one.
pub fn is_request(get: impl Fn(&str) -> Option<String>) -> bool {
    let holds = |name: &str, value: &str| get(name).as_deref() == Some(value);
    if holds("GITHUB_ACTIONS", "true") {
        return ["pull_request", "pull_request_target"]
            .iter()
            .any(|event| holds("GITHUB_EVENT_NAME", event));
    }
    !holds("GITLAB_CI", "true")
        || holds("CI_PIPELINE_SOURCE", "merge_request_event")
            && !holds("CI_MERGE_REQUEST_EVENT_TYPE", "merge_train")
}

/// The same, but a machine of an unknown host tells of no request.
pub(crate) fn is_known_request(get: impl Fn(&str) -> Option<String>) -> bool {
    let holds = |name: &str| get(name).as_deref() == Some("true");
    (holds("GITHUB_ACTIONS") || holds("GITLAB_CI")) && is_request(get)
}

/// The branch that a run of the host for a request judges.
pub(crate) fn request_branch(get: impl Fn(&str) -> Option<String>) -> Option<String> {
    let holds = |name: &str| get(name).as_deref() == Some("true");
    let name = if holds("GITHUB_ACTIONS") {
        "GITHUB_HEAD_REF"
    } else if holds("GITLAB_CI") {
        "CI_MERGE_REQUEST_SOURCE_BRANCH_NAME"
    } else {
        return None;
    };
    get(name).filter(|name| !name.is_empty())
}

/// If the host runs it, and not the machine of a writer.
pub(crate) fn is_hosted(writer: &Writer) -> bool {
    matches!(writer, Writer::CiRun { .. } | Writer::GitlabJob { .. })
}

/// If a run of the host, and not a person, judges a request here.
pub(crate) fn judges_request(writer: &Writer) -> bool {
    is_hosted(writer) && is_request(|name| std::env::var(name).ok())
}

pub fn current() -> Result<Writer, CheckError> {
    from_lookup(|name| match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(raw)) => Err(refuse(
            name,
            &format!(
                "its value is not valid UTF-8 (bytes {})",
                raw.as_encoded_bytes().escape_ascii()
            ),
        )),
    })
}

/// The default branch as the host tells it to a run. A checkout of the host has no `origin/HEAD`.
pub(crate) fn default_branch() -> Option<String> {
    let get = |name| std::env::var(name).ok();
    if get("GITLAB_CI").as_deref() == Some("true") {
        return get("CI_DEFAULT_BRANCH");
    }
    if get("GITHUB_ACTIONS").as_deref() != Some("true") {
        return None;
    }
    let event = std::fs::read(get("GITHUB_EVENT_PATH")?).ok()?;
    let event: serde_json::Value = serde_json::from_slice(&event).ok()?;
    let branch = event["repository"]["default_branch"].as_str()?;
    Some(branch.to_owned())
}

/// The branch whose push started this run of the host.
pub(crate) fn pushed_branch() -> Option<String> {
    let is = |name: &str, value: &str| std::env::var(name).is_ok_and(|found| found == value);
    if is("GITLAB_CI", "true") {
        let is_push = is("CI_PIPELINE_SOURCE", "push");
        return is_push.then(|| std::env::var("CI_COMMIT_BRANCH").ok())?;
    }
    if !is("GITHUB_ACTIONS", "true") || !is("GITHUB_EVENT_NAME", "push") {
        return None;
    }
    let reference = std::env::var("GITHUB_REF").ok()?;
    reference.strip_prefix("refs/heads/").map(str::to_owned)
}

pub fn from_lookup(
    get: impl Fn(&str) -> Result<Option<String>, CheckError>,
) -> Result<Writer, CheckError> {
    let gitlab = match get("GITLAB_CI")?.as_deref() {
        None | Some("false") => false,
        Some("true") => true,
        Some(other) => {
            return Err(refuse_gitlab(
                "GITLAB_CI",
                &format!("it is {other:?}, and only \"true\" or \"false\" is understood"),
            ));
        }
    };
    match get("GITHUB_ACTIONS")?.as_deref() {
        None | Some("false") if gitlab => in_gitlab(&get),
        Some("true") if gitlab => Err(refuse_gitlab(
            "GITHUB_ACTIONS",
            "it is \"true\" too, and one run has one CI system",
        )),
        None | Some("false") => Ok(Writer::DeveloperMachine {}),
        Some("true") => in_actions(&get),
        Some(other) => Err(refuse(
            "GITHUB_ACTIONS",
            &format!("it is {other:?}, and only \"true\" or \"false\" is understood"),
        )),
    }
}

fn in_gitlab(
    get: &impl Fn(&str) -> Result<Option<String>, CheckError>,
) -> Result<Writer, CheckError> {
    let required = |name: &str, holds: fn(&str) -> bool| {
        let value = get(name)?.ok_or_else(|| refuse_gitlab(name, "it is not set"))?;
        if holds(&value) {
            Ok(value)
        } else {
            Err(refuse_gitlab(
                name,
                &format!("{value:?} is not a value GitLab gives"),
            ))
        }
    };
    let project = required("CI_PROJECT_PATH", is_project_path)?;
    let number = |text: &str| decimal(text).is_some();
    let pipeline = required("CI_PIPELINE_ID", number)?;
    let job = required("CI_JOB_ID", number)?;
    required("CI_JOB_NAME", |name| !name.is_empty())?;
    required("CI_COMMIT_SHA", is_object_id)?;
    Ok(Writer::GitlabJob {
        project,
        pipeline,
        job,
    })
}

fn refuse_gitlab(name: &str, why: &str) -> CheckError {
    CheckError(format!(
        "the run says it is a GitLab job (GITLAB_CI), but {name} is wrong: {why}. Next step: run the command from a GitLab CI job, with the runner's own variables."
    ))
}

fn in_actions(
    get: &impl Fn(&str) -> Result<Option<String>, CheckError>,
) -> Result<Writer, CheckError> {
    let workflow_ref = required(get, "GITHUB_WORKFLOW_REF")?;
    let workflow = workflow_path(&workflow_ref).ok_or_else(|| {
        refuse(
            "GITHUB_WORKFLOW_REF",
            &format!(
                "{workflow_ref:?} is not <owner>/<name>/{WORKFLOW}@<ref> with a ref that is not empty"
            ),
        )
    })?;
    let run_id = required(get, "GITHUB_RUN_ID")?;
    if decimal(&run_id).is_none() {
        return Err(refuse(
            "GITHUB_RUN_ID",
            &format!("{run_id:?} is not a whole number in plain decimal spelling"),
        ));
    }
    let attempt_text = required(get, "GITHUB_RUN_ATTEMPT")?;
    let attempt = decimal(&attempt_text)
        .and_then(|number| u32::try_from(number).ok())
        .filter(|number| *number >= 1)
        .ok_or_else(|| {
            refuse(
                "GITHUB_RUN_ATTEMPT",
                &format!(
                    "{attempt_text:?} is not a whole number of 1 or more in plain decimal spelling"
                ),
            )
        })?;
    let sha = required(get, "GITHUB_SHA")?;
    if !is_object_id(&sha) {
        return Err(refuse(
            "GITHUB_SHA",
            &format!("{sha:?} is not a commit id of 40 or 64 lowercase hex digits"),
        ));
    }
    Ok(Writer::CiRun {
        workflow,
        run_id,
        attempt,
    })
}

fn required(
    get: &impl Fn(&str) -> Result<Option<String>, CheckError>,
    name: &str,
) -> Result<String, CheckError> {
    get(name)?.ok_or_else(|| refuse(name, "it is not set"))
}

fn refuse(name: &str, why: &str) -> CheckError {
    CheckError(format!(
        "the run says it is a GitHub Actions run (GITHUB_ACTIONS), but {name} is wrong: {why}. Next step: run the command from a GitHub Actions job step, with the runner's own variables."
    ))
}

pub fn workflow_path(workflow_ref: &str) -> Option<String> {
    let (location, reference) = workflow_ref.split_once('@')?;
    let repository = location.strip_suffix(WORKFLOW)?.strip_suffix('/')?;
    (!reference.is_empty() && is_repo_name(repository)).then(|| WORKFLOW.to_owned())
}
