use crate::record::Writer;
use crate::work::CheckError;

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

pub fn from_lookup(
    get: impl Fn(&str) -> Result<Option<String>, CheckError>,
) -> Result<Writer, CheckError> {
    match get("GITHUB_ACTIONS")?.as_deref() {
        None | Some("false") => Ok(Writer::DeveloperMachine {}),
        Some("true") => in_actions(&get),
        Some(other) => Err(refuse(
            "GITHUB_ACTIONS",
            &format!("it is {other:?}, and only \"true\" or \"false\" is understood"),
        )),
    }
}

fn in_actions(
    get: &impl Fn(&str) -> Result<Option<String>, CheckError>,
) -> Result<Writer, CheckError> {
    let workflow_ref = required(get, "GITHUB_WORKFLOW_REF")?;
    let workflow = workflow_path(&workflow_ref).ok_or_else(|| {
        refuse(
            "GITHUB_WORKFLOW_REF",
            &format!(
                "{workflow_ref:?} is not <owner>/<repo>/.github/workflows/<file>@<ref> with a .yml or .yaml file"
            ),
        )
    })?;
    let run_id = required(get, "GITHUB_RUN_ID")?;
    if !is_number(&run_id) {
        return Err(refuse(
            "GITHUB_RUN_ID",
            &format!("{run_id:?} is not a number made of digits"),
        ));
    }
    let attempt_text = required(get, "GITHUB_RUN_ATTEMPT")?;
    let attempt = attempt_text
        .parse::<u32>()
        .ok()
        .filter(|number| *number >= 1 && is_number(&attempt_text) && !attempt_text.starts_with('0'))
        .ok_or_else(|| {
            refuse(
                "GITHUB_RUN_ATTEMPT",
                &format!("{attempt_text:?} is not a number of 1 or more"),
            )
        })?;
    let sha = required(get, "GITHUB_SHA")?;
    if !matches!(sha.len(), 40 | 64)
        || !sha
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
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

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

pub fn workflow_path(workflow_ref: &str) -> Option<String> {
    let (location, _) = workflow_ref.split_once('@')?;
    let mut parts = location.splitn(3, '/');
    let owner = parts.next().filter(|part| !part.is_empty())?;
    let repo = parts.next().filter(|part| !part.is_empty())?;
    let path = parts.next()?;
    let file = path.strip_prefix(".github/workflows/")?;
    let named = file
        .strip_suffix(".yml")
        .or_else(|| file.strip_suffix(".yaml"))
        .filter(|stem| !stem.is_empty())?;
    let plain = named
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        && !named.contains("..");
    (plain && !owner.contains('@') && !repo.contains('@')).then(|| path.to_owned())
}
