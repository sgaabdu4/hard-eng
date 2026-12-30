//! The jobs of a project on GitLab: a pipeline file that its own one includes, and the script that both jobs run.

use super::pin::{STAMP, Step, is_changed, own_file, stamp};
use super::{InstallError, Target, failed, read};
use crate::git;
use crate::jobs::WORKFLOW;
use std::fs;
use std::path::Path;
use yaml_serde::{Mapping, Value};

pub(crate) const PIPELINE: &str = ".he/gitlab-ci.yml";
pub(crate) const SCRIPT: &str = ".he/gitlab.sh";
/// The file that GitLab reads. The project keeps its own jobs there.
pub(crate) const TOP: &str = ".gitlab-ci.yml";
const TOP_TEXT: &str = "# Your own jobs can stand here too.
include:
  - local: .he/gitlab-ci.yml
";
/// Each mark stands where YAML and the shell allow it, so the checks of this repository can read both files.
const PIPELINE_TEXT: &str = include_str!("../../text/gitlab.yml");
const SCRIPT_TEXT: &str = include_str!("../../text/gitlab.sh");
const IMAGE: &str = "buildpack-deps:trixie-scm";
/// It holds the libraries of the browsers, and an install of them takes longer than its download.
const SCREENS_IMAGE: &str = "mcr.microsoft.com/playwright:v1.66.1-noble";
const BROWSER: &str = r#"    command -v google-chrome google-chrome-stable chromium chromium-browser || .he/hard-eng tools install chrome-headless-shell
    .he/hard-eng tools install webkit
    if [ "$COMMAND" = verify ] && [ "$(id -u)" -eq 0 ]; then
        bash "$(dirname "$(.he/hard-eng tools path webkit)")/../install-dependencies.sh" --autoinstall
    fi
"#;
const SCRIPTS: &str =
    "if [ \"$COMMAND\" = check ]; then .he/hard-eng scripts --base \"$base\"; fi\n";
/// The programs beside Git and curl that a step can call and a small image lacks.
const CALLED: [&str; 3] = ["jq", "unzip", "xz"];
/// A push, and each way to start the pipeline of a branch with none, as to deploy again.
const STARTS: &str = "push|web|schedule|api|trigger";
const END: &str = "HARD_ENG_STEP";
/// An own job with one of these runs something else.
const REPLACES: [&str; 4] = ["script", "extends", "run", "trigger"];
/// What a project may set for a job of install: where and how long it runs, and what it gets.
const HARMLESS: [&str; 11] = [
    "stage",
    "tags",
    "image",
    "services",
    "timeout",
    "retry",
    "variables",
    "secrets",
    "id_tokens",
    "cache",
    "resource_group",
];

/// Whether the project runs its jobs on GitLab: install wrote them for it, or its remote is one, or it has a pipeline.
pub(super) fn is_host(root: &Path) -> Result<bool, InstallError> {
    if git::repository(root).is_err() {
        return Ok(false);
    }
    if let Some(is_gitlab) = of_files(root) {
        return Ok(is_gitlab);
    }
    let addresses = git::remote_addresses(root).map_err(failed)?;
    let hosts: Vec<String> = addresses.iter().map(|address| host(address)).collect();
    if hosts.iter().any(|host| host.contains("gitlab"))
        && !hosts.iter().any(|host| host == "github.com")
    {
        return Ok(true);
    }
    Ok(fs::symlink_metadata(root.join(TOP)).is_ok())
}

/// What starts the workflow for GitHub where the remote is on a host of another name.
pub(super) fn told_of_other_host(root: &Path) -> Result<Option<String>, InstallError> {
    if git::repository(root).is_err() {
        return Ok(None);
    }
    let addresses = git::remote_addresses(root).map_err(failed)?;
    let hosts: Vec<String> = addresses.iter().map(|address| host(address)).collect();
    // A folder on this machine has no host, and a short name of SSH says nothing of the place.
    let is_named = |host: &String| host.trim_matches('.').contains('.');
    if hosts.iter().any(|host| host.contains("github")) {
        return Ok(None);
    }
    Ok(hosts.into_iter().find(is_named).map(|host| {
        format!(
            "{host} is not GitHub or GitLab by its name, and install writes jobs only for these two: {WORKFLOW} may never start there, and then only the push hook checks. Is it GitLab? Remove {WORKFLOW}, add an empty {TOP}, and run install again. Else start `check` and `verify` in the jobs of that host."
        )
    }))
}

/// The host of the only jobs that install wrote. None where it wrote none, or some for both hosts.
fn of_files(root: &Path) -> Option<bool> {
    let has_workflow = super::pin::is_written(root);
    (has_workflow != is_written(root)).then_some(!has_workflow)
}

/// Whether the address of the remote makes this a project on GitLab. No file of the project says that then,
/// so a stored answer has to name it.
pub(crate) fn is_by_address(root: &Path) -> bool {
    fs::symlink_metadata(root.join(super::pin::LOCK)).is_ok()
        && of_files(root).is_none()
        && is_host(root).unwrap_or_default()
}

/// The host of `https://user@host:port/path` and of `user@host:path`.
fn host(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let place = rest.split('/').next().unwrap_or(rest);
    let host = place.rsplit_once('@').map_or(place, |(_, host)| host);
    host.split(':').next().unwrap_or(host).to_ascii_lowercase()
}

/// Whether install wrote the jobs of this project for GitLab.
pub(crate) fn is_written(root: &Path) -> bool {
    fs::read_to_string(root.join(PIPELINE)).is_ok_and(|text| text.starts_with(STAMP))
}

/// The branch beside `base` whose pushes the written file names.
pub(super) fn pushed(root: &Path, base: &str) -> Option<String> {
    let text = fs::read_to_string(root.join(PIPELINE)).ok()?;
    let said: Value = yaml_serde::from_str(&text).ok()?;
    let rules = said.get(".hard-eng")?.get("rules")?.as_sequence()?;
    let named = rules.iter().filter_map(|rule| {
        let (_, branch) = rule
            .get("if")?
            .as_str()?
            .split_once("$CI_COMMIT_BRANCH == \"")?;
        Some(branch.trim_end_matches('"').to_owned())
    });
    named.into_iter().find(|branch| branch != base)
}

/// What is missing in the project's own pipeline, so that GitLab runs both jobs.
pub(crate) fn gap(root: &Path) -> Result<Option<String>, InstallError> {
    let Some(top) = own(root)? else {
        return Ok(None);
    };
    let is_taken = match top.get("include") {
        Some(Value::Sequence(all)) => all.iter().any(is_ours),
        Some(one) => is_ours(one),
        None => false,
    };
    if !is_taken {
        return Ok(Some(format!(
            "{TOP} does not include {PIPELINE}, which holds the jobs of Hard Eng for GitLab. It needs this entry:\n\ninclude:\n  - local: {PIPELINE}\n\nNext step: put it at the top of {TOP}, and keep each other entry below the same `include:`. It holds no `rules` or other key, because these can leave the jobs out. Jobs `check` and `verify` that an older version wrote there go out"
        )));
    }
    let own = ["check", "verify"]
        .into_iter()
        .filter_map(|name| Some((name, top.get(name)?)));
    Ok(own.into_iter().find_map(|(name, job)| over(name, job)))
}

/// What the project puts over a job of install, when that can take its place or leave it out.
fn over(name: &str, job: &Value) -> Option<String> {
    let Value::Mapping(job) = job else {
        return Some(format!(
            "{TOP} empties the job `{name}`, which Hard Eng needs. Next step: take the key `{name}` out"
        ));
    };
    if REPLACES.iter().any(|key| job.contains_key(*key)) {
        return Some(format!(
            "{TOP} has an own job `{name}`, which takes the place of the one that Hard Eng needs. Next step: take it out when an older version of Hard Eng wrote it, else give it another name"
        ));
    }
    let is_harmless = |key: &&Value| key.as_str().is_some_and(|key| HARMLESS.contains(&key));
    let key = job.keys().find(|key| !is_harmless(key))?;
    let key = key.as_str().unwrap_or("a key that is no text");
    Some(format!(
        "{TOP} sets `{key}` in the job `{name}`, which can leave out what Hard Eng runs there or its answer. Next step: take it out. That job may hold only these keys: {}",
        HARMLESS.join(", ")
    ))
}

/// `local: x`, `x` alone, and both with a slash in front name the same file. Another key, such as
/// `rules`, can keep GitLab from taking it.
pub(crate) fn is_ours(entry: &Value) -> bool {
    let alone = || {
        entry
            .as_mapping()
            .filter(|entry| entry.len() == 1)?
            .get("local")?
            .as_str()
    };
    let path = entry.as_str().or_else(alone);
    path.is_some_and(|path| path.trim_start_matches('/') == PIPELINE)
}

/// The project's own pipeline. None where the file is not there or says nothing.
fn own(root: &Path) -> Result<Option<Mapping>, InstallError> {
    let Some(old) = read(&root.join(TOP), TOP)? else {
        return Ok(None);
    };
    let broken = |why: String| {
        InstallError::new(
            format!("{TOP} cannot be read: {why}."),
            format!("repair {TOP}"),
        )
    };
    match yaml_serde::from_str(&old.text).map_err(|why| broken(why.to_string()))? {
        Value::Null if old.text.trim().is_empty() => Ok(None),
        Value::Null => Ok(Some(Mapping::new())),
        Value::Mapping(top) => Ok(Some(top)),
        _ => Err(broken("it is no mapping".into())),
    }
}

pub(super) struct Needs<'a> {
    pub(super) branches: &'a [String],
    pub(super) steps: &'a [Step],
    pub(super) has_packages: bool,
    pub(super) has_screens: bool,
}

/// The files of the jobs, and what the project itself has to do.
pub(super) fn files(
    root: &Path,
    needs: &Needs<'_>,
) -> Result<(Vec<Target>, Option<String>), InstallError> {
    let top = own(root)?;
    // The first stage, so that each later one of the project waits for both jobs.
    let stage = top.as_ref().and_then(|top| {
        let first = top.get("stages")?.as_sequence()?.first()?;
        first.as_str().map(str::to_owned)
    });
    let mut files = vec![
        written(root, &pipeline(needs, stage.as_deref()))?,
        own_file(root, SCRIPT, &script(needs), 0o644)?,
    ];
    if top.is_none() {
        files.push(own_file(root, TOP, TOP_TEXT, 0o644)?);
    }
    Ok((files, gap(root)?))
}

fn quoted(text: &str) -> String {
    Value::from(text)
        .as_str()
        .map(|text| serde_json::Value::from(text).to_string())
        .unwrap_or_default()
}

fn pipeline(needs: &Needs<'_>, stage: Option<&str>) -> String {
    let image = if needs.has_screens {
        SCREENS_IMAGE
    } else {
        IMAGE
    };
    let stage = stage.map(|stage| format!("  stage: {}\n", quoted(stage)));
    let pushed = needs.branches.iter().map(|branch| {
        let rule =
            format!("$CI_PIPELINE_SOURCE =~ /^({STARTS})$/ && $CI_COMMIT_BRANCH == \"{branch}\"");
        format!("    - if: {}\n", quoted(&rule))
    });
    PIPELINE_TEXT
        .replace("\"@IMAGE@\"", image)
        .replace("  # @STAGE@\n", stage.as_deref().unwrap_or_default())
        .replace("    # @PUSHED@\n", &pushed.collect::<String>())
}

fn script(needs: &Needs<'_>) -> String {
    let steps: String = needs.steps.iter().map(Step::shell).collect();
    let calls = |program: &&str| {
        let mut words = steps.split(|c: char| !c.is_ascii_alphanumeric());
        words.any(|word| word == *program)
    };
    let called: Vec<&str> = CALLED.into_iter().filter(calls).collect();
    // The image of the browsers lacks it, and the other one holds it.
    let python = if needs.has_screens { "python3 " } else { "" };
    let needed = format!("need git curl {python}{}", called.join(" "));
    let browser = if needs.has_screens { BROWSER } else { "" };
    let scripts = if needs.has_packages { SCRIPTS } else { "" };
    SCRIPT_TEXT
        .replace("need git curl @NEEDS@", needed.trim_end())
        .replace(
            "    :\n    # @STEPS@\n",
            if steps.is_empty() { "    :\n" } else { &steps },
        )
        .replace("    # @BROWSER@\n", browser)
        .replace("# @SCRIPTS@\n", scripts)
}

impl Step {
    fn shell(&self) -> String {
        let name = self.name.replace('\'', r"'\''");
        let asked = self
            .variables
            .iter()
            .map(|name| format!("export {name}=\"${{{name}-}}\"\n"));
        let lines = self.lines.iter().map(|line| format!("{line}\n"));
        let text: String = asked.chain(lines).collect();
        format!("    step '{name}' <<'{END}'\n{text}{END}\n")
    }
}

/// A formatter may change the file as long as it says the same.
fn written(root: &Path, body: &str) -> Result<Target, InstallError> {
    let first = stamp(body);
    let mut file = own_file(root, PIPELINE, &format!("{first}\n{body}"), 0o644)?;
    let is_same = file.old.as_ref().is_some_and(|old| {
        !is_changed(&old.text) && old.text.lines().next().map(str::trim_end) == Some(&first)
    });
    if is_same {
        file.new = None;
    }
    Ok(file)
}
