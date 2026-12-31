pub mod merge;

use crate::decide::{self, Config, Ran, Read, Witness, changed_by_request};
use crate::decision::{Found, Reason, RunFact};
use crate::forms::is_object_id;
use crate::git;
use crate::host::{self, Job, Next, Pull, PullSide, RepoName};
use crate::jobs;
use crate::pipeline;
use crate::record::Packed;
use crate::tools;
use crate::work::CheckError;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use ureq::tls::TlsConfig;
use yaml_serde::Value;

/// The program that the jobs start.
const PINNED: &str = ".he/";
const PIPELINE_FILE: &str = ".gitlab-ci.yml";
const PAGES: u64 = 10;
const PIPELINES_READ: usize = 20;
const MAX_BODY: u64 = 64 * 1024 * 1024;
/// The address of a GitLab instance. Plain http counts only for this machine.
pub struct Address {
    api: String,
    /// The host without its port, because `glab` takes no port.
    pub(crate) host: String,
    loopback: bool,
}

pub fn address(given: &str) -> Result<Address, String> {
    let wrong = || {
        format!(
            "--gitlab is {given:?}, and only the https address of a GitLab instance is understood, with an optional path and with no user, query or fragment"
        )
    };
    let url = url::Url::parse(given).map_err(|_| wrong())?;
    let loopback = url.scheme() == "http" && url.host_str() == Some("127.0.0.1");
    let plain = url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && url.host_str().is_some();
    if !plain || !(url.scheme() == "https" || loopback) {
        return Err(wrong());
    }
    Ok(Address {
        api: format!("{}/api/v4", url.as_str().trim_end_matches('/')),
        host: url.host_str().unwrap_or_default().to_owned(),
        loopback,
    })
}

/// A project path: a group, any subgroups and the project.
pub fn is_project_path(path: &str) -> bool {
    path.contains('/')
        && path.split('/').all(|part| {
            !matches!(part, "" | "." | "..")
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        })
}

pub struct Gitlab {
    address: Address,
    token: String,
    /// The header that takes this kind of token.
    header: &'static str,
    agent: ureq::Agent,
    project: OnceLock<u64>,
}

struct Answer {
    status: u16,
    location: Option<String>,
    next: Next,
    body: Vec<u8>,
}

#[derive(Deserialize)]
struct Project {
    id: u64,
    path_with_namespace: String,
    ci_config_path: Option<String>,
}

#[derive(Deserialize)]
struct MergeRequest {
    state: String,
    sha: Option<String>,
    source_branch: String,
    source_project_id: Option<u64>,
    target_project_id: u64,
    diff_refs: Option<DiffRefs>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct DiffRefs {
    base_sha: Option<String>,
    head_sha: Option<String>,
}

#[derive(Deserialize)]
struct Lint {
    valid: bool,
    errors: Vec<String>,
    merged_yaml: Option<String>,
    includes: Option<Vec<Include>>,
}

#[derive(Deserialize)]
struct Include {
    #[serde(rename = "type")]
    kind: String,
    location: String,
    context_project: Option<String>,
}

#[derive(Deserialize)]
struct Listed {
    id: u64,
}

#[derive(Deserialize)]
struct Pipeline {
    sha: String,
    #[serde(rename = "ref")]
    git_ref: String,
    source: String,
    status: String,
}

#[derive(Deserialize)]
struct Variable {
    key: String,
}

#[derive(Deserialize)]
struct PipelineJob {
    id: u64,
    name: String,
    status: String,
    commit: Option<Commit>,
    pipeline: Option<Listed>,
    started_at: Option<String>,
    finished_at: Option<String>,
}

#[derive(Deserialize)]
struct Commit {
    id: String,
}

fn cut(path: &str) -> CheckError {
    CheckError(format!(
        "GET {path}: the host names more items than were read, so the answer is not read in full."
    ))
}

fn denied(path: &str, status: u16) -> CheckError {
    let why = match status {
        401 => "the token is not accepted. Next step: set GITLAB_TOKEN to a token that is valid and has the scope read_api.".into(),
        403 | 404 => format!("the host answered {status}: there is no such project or the token may not see it. Next step: check --gitlab, --repo, --pr and the token's role in the project."),
        _ => format!("the host answered {status}."),
    };
    CheckError(format!("GET {path}: {why}"))
}

fn parsed<T: DeserializeOwned>(path: &str, body: &[u8]) -> Result<T, CheckError> {
    serde_json::from_slice(body).map_err(|error| {
        CheckError(format!(
            "GET {path}: the answer is not in a shape the program knows: {error}"
        ))
    })
}

impl Gitlab {
    pub fn new(address: Address, token: String) -> Result<Gitlab, CheckError> {
        let mut config = host::client(address.loopback);
        if let Some((_, roots)) = tools::named_roots().map_err(|e| CheckError(e.to_string()))? {
            config = config.tls_config(TlsConfig::builder().root_certs(roots).build());
        }
        Ok(Gitlab {
            address,
            token,
            header: "Authorization",
            agent: config.build().into(),
            project: OnceLock::new(),
        })
    }

    fn sent(&self) -> String {
        if self.header == "Authorization" {
            format!("Bearer {}", self.token)
        } else {
            self.token.clone()
        }
    }

    pub(crate) fn name(&self) -> &str {
        &self.address.host
    }

    /// With the token that a job gets. It reads less than the one of a person.
    pub(crate) fn of_job(address: Address, token: String) -> Result<Gitlab, CheckError> {
        let host = Gitlab::new(address, token)?;
        Ok(Gitlab {
            header: "JOB-TOKEN",
            ..host
        })
    }

    fn once(&self, url: &str, shown: &str, token: bool) -> Result<Answer, CheckError> {
        let failed =
            |why: String| CheckError(format!("GET {shown}: no whole answer was read ({why})."));
        let mut request = self.agent.get(url);
        if token {
            request = request.header(self.header, self.sent());
        }
        let mut response = request.call().map_err(|error| failed(error.to_string()))?;
        let headers = response.headers();
        let next = Next::of(headers);
        let location = host::location(headers);
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_vec()
            .map_err(|error| failed(error.to_string()))?;
        Ok(Answer {
            status,
            location,
            next,
            body,
        })
    }

    fn send(&self, url: &str, shown: &str, token: bool) -> Result<Answer, CheckError> {
        let first = self.once(url, shown, token)?;
        if !(500..600).contains(&first.status) {
            return Ok(first);
        }
        std::thread::sleep(host::READ_AGAIN);
        self.once(url, shown, token)
    }

    fn api(&self, path: &str) -> Result<Answer, CheckError> {
        self.send(&format!("{}{path}", self.address.api), path, true)
    }

    fn page<T: DeserializeOwned>(&self, path: &str) -> Result<(T, Next), CheckError> {
        let answer = self.api(path)?;
        if answer.status != 200 {
            return Err(denied(path, answer.status));
        }
        Ok((parsed(path, &answer.body)?, answer.next))
    }

    pub(crate) fn json<T: DeserializeOwned>(&self, path: &str) -> Result<T, CheckError> {
        self.page(path).map(|(value, _)| value)
    }

    pub(crate) fn all<T: DeserializeOwned>(&self, path: &str) -> Result<Vec<T>, CheckError> {
        let mut all = Vec::new();
        for page in 1..=PAGES {
            let path = format!("{path}?per_page={}&page={page}", host::PAGE);
            let (items, next): (Vec<T>, Next) = self.page(&path)?;
            all.extend(items);
            match next {
                Next::No => return Ok(all),
                Next::Yes => {}
                Next::Unread => return Err(cut(&path)),
            }
        }
        Err(cut(path))
    }

    fn project_path(config: &Config) -> String {
        format!("/projects/{}", config.repo.replace('/', "%2F"))
    }

    /// Reads the project once, and gives its number.
    fn project(&self, config: &Config) -> Read<u64> {
        if let Some(id) = self.project.get() {
            return Ok(Ok(*id));
        }
        let found: Project = self.json(&Self::project_path(config))?;
        if found.path_with_namespace != config.repo {
            return Ok(Err(Reason::OtherRepository(found.path_with_namespace)));
        }
        let file = found.ci_config_path.unwrap_or_default();
        if !file.is_empty() && file != PIPELINE_FILE {
            return Ok(Err(Reason::ConfigElsewhere(file)));
        }
        Ok(Ok(*self.project.get_or_init(|| found.id)))
    }

    fn lint(&self, config: &Config, commit: &str) -> Read<(Vec<Include>, String)> {
        let project = Self::project_path(config);
        let lint: Lint = self.json(&format!("{project}/ci/lint?content_ref={commit}"))?;
        match (lint.valid, lint.merged_yaml, lint.includes) {
            (true, Some(merged), Some(includes)) => Ok(Ok((includes, merged))),
            _ => Ok(Err(Reason::ConfigInvalid {
                commit: commit.to_owned(),
                why: lint.errors.join("; "),
            })),
        }
    }

    pub(crate) fn redirected(&self, path: &str) -> Result<Option<Vec<u8>>, CheckError> {
        let first = self.api(path)?;
        let location = match first.status {
            200 => return Ok(Some(first.body)),
            404 => return Ok(None),
            301 | 302 | 303 | 307 | 308 => first
                .location
                .ok_or_else(|| CheckError(format!("GET {path}: the redirect has no location")))?,
            status => return Err(denied(path, status)),
        };
        let safe = location.starts_with("https://")
            || (self.address.loopback && location.starts_with("http://127.0.0.1:"));
        if !safe {
            return Err(CheckError(format!(
                "GET {path}: the redirect leads to an address that is not https"
            )));
        }
        let second = self.send(&location, &format!("signed:{path}"), false)?;
        if second.status != 200 {
            return Err(CheckError(format!(
                "GET {path}: the download answered {}",
                second.status
            )));
        }
        Ok(Some(second.body))
    }
}

/// The path of a `local` entry from the top of the repository. A pattern or a variable is not one file.
fn one_file(location: &str) -> Option<&str> {
    let path = location.trim_start_matches('/');
    let plain = !path.contains(['*', '$']) && path.split('/').all(|part| part != "..");
    plain.then_some(path)
}

fn elsewhere(what: &str) -> Reason {
    Reason::IncludeElsewhere(what.to_owned())
}

/// The local files of one answer of the lint. Every other source but a template of GitLab is refused.
fn locals(includes: &[Include], project: &str) -> Result<BTreeSet<String>, Reason> {
    let mut files = BTreeSet::new();
    for include in includes {
        match include.kind.as_str() {
            "template" => {}
            "local" if include.context_project.as_deref() == Some(project) => {
                let file =
                    one_file(&include.location).ok_or_else(|| elsewhere(&include.location))?;
                files.insert(file.to_owned());
            }
            kind => return Err(elsewhere(&format!("{kind} {}", include.location))),
        }
    }
    Ok(files)
}

fn listed(value: &Value) -> &[Value] {
    match value {
        Value::Sequence(values) => values,
        value => std::slice::from_ref(value),
    }
}

/// The local files that the `trigger:include` of a job names.
fn triggered(merged: &str) -> Result<BTreeSet<String>, Reason> {
    let unread = || elsewhere("a trigger:include that the program cannot read");
    let whole: Value = yaml_serde::from_str(merged).map_err(|_| unread())?;
    let mut files = BTreeSet::new();
    let jobs = whole.as_mapping().ok_or_else(unread)?;
    let includes = jobs
        .iter()
        .filter_map(|(_, job)| job.get("trigger")?.get("include"))
        .filter(|include| !include.is_null());
    for entry in includes.flat_map(listed) {
        let local = match entry {
            Value::String(_) => entry,
            Value::Mapping(map) => {
                let known = |key: &Value| {
                    matches!(
                        key.as_str(),
                        Some("local" | "template" | "inputs" | "rules")
                    )
                };
                if !map.iter().all(|(key, value)| value.is_null() || known(key)) {
                    return Err(unread());
                }
                let given = |key| pipeline::given(map, key);
                match (given("local"), given("template")) {
                    (Some(local), None) => local,
                    (None, Some(_)) => continue,
                    _ => return Err(unread()),
                }
            }
            _ => return Err(unread()),
        };
        for file in listed(local) {
            let file = file.as_str().and_then(one_file).ok_or_else(unread)?;
            files.insert(file.to_owned());
        }
    }
    Ok(files)
}

/// The lint reads with no merge request, so an include with a condition can be left out of its answer.
fn has_condition(text: &[u8]) -> bool {
    for document in yaml_serde::Deserializer::from_slice(text) {
        let Ok(mut value) = Value::deserialize(document) else {
            return true;
        };
        if pipeline::resolve(&mut value, 0).is_err() {
            return true;
        }
        let Some(include) = value.get("include").filter(|include| !include.is_null()) else {
            continue;
        };
        let conditional = listed(include).iter().any(|entry| match entry {
            Value::String(path) => path.contains('$'),
            Value::Mapping(map) => map.iter().any(|(key, value)| {
                key.as_str() == Some("rules") && !value.is_null()
                    || value.as_str().is_some_and(|v| v.contains('$'))
            }),
            _ => true,
        });
        if conditional {
            return true;
        }
    }
    false
}

fn job_of(found: PipelineJob) -> Job {
    let (status, conclusion) = match found.status.as_str() {
        "success" => ("completed", Some("success")),
        "failed" => ("completed", Some("failure")),
        "skipped" => ("completed", Some("skipped")),
        "canceled" => ("completed", Some("cancelled")),
        other => (other, None),
    };
    Job {
        id: Some(found.id),
        name: found.name,
        head_sha: found.commit.map(|commit| commit.id).unwrap_or_default(),
        run_attempt: None,
        status: status.to_owned(),
        conclusion: conclusion.map(str::to_owned),
        steps: None,
        run_id: None,
        head_branch: None,
        started_at: found.started_at,
        completed_at: found.finished_at,
    }
}

impl Witness for Gitlab {
    fn pull(&self, config: &Config) -> Read<Pull> {
        let id = match self.project(config)? {
            Ok(id) => id,
            Err(reason) => return Ok(Err(reason)),
        };
        let found: MergeRequest = self.json(&format!(
            "{}/merge_requests/{}",
            Self::project_path(config),
            config.pull
        ))?;
        let name = |project: Option<u64>| {
            let full_name = match project {
                Some(other) if other != id => format!("project {other}"),
                _ => config.repo.clone(),
            };
            project.map(|_| RepoName {
                full_name,
                id: project,
            })
        };
        let state = if found.state == "opened" {
            "open".to_owned()
        } else {
            found.state
        };
        let readable =
            state == "open" && found.source_project_id == Some(id) && found.target_project_id == id;
        let (head, base) = match (found.sha, found.diff_refs) {
            (
                Some(sha),
                Some(DiffRefs {
                    base_sha: Some(base),
                    head_sha: Some(head),
                }),
            ) if sha == head && is_object_id(&head) && is_object_id(&base) => (head, base),
            _ if readable => return Ok(Err(Reason::NotReady)),
            _ => (String::new(), String::new()),
        };
        Ok(Ok(Pull {
            state,
            head: PullSide {
                git_ref: Some(found.source_branch),
                sha: head,
                repo: name(found.source_project_id),
            },
            base: PullSide {
                git_ref: None,
                sha: base,
                repo: name(Some(found.target_project_id)),
            },
            body: found.description,
            mergeable_state: None,
        }))
    }

    fn head_ref(&self, number: u64) -> String {
        format!("refs/merge-requests/{number}/head")
    }

    fn judge_changed(&self, config: &Config, base: &str, head: &str) -> Read<()> {
        let changed = changed_by_request(config, base, head)?;
        let judge = |files: &BTreeSet<String>| {
            let touched: Vec<String> = changed
                .iter()
                .filter(|file| files.contains(*file) || file.starts_with(PINNED))
                .cloned()
                .collect();
            if touched.is_empty() {
                Ok(())
            } else {
                Err(Reason::WorkflowChanged(touched))
            }
        };
        if let Err(reason) = judge(&BTreeSet::from([PIPELINE_FILE.to_owned()])) {
            return Ok(Err(reason));
        }
        let (includes, merged) = match self.lint(config, head)? {
            Ok(read) => read,
            Err(reason) => return Ok(Err(reason)),
        };
        let found = locals(&includes, &config.repo).and_then(|mut files| {
            judge(&files)?;
            judge(&triggered(&merged)?)?;
            files.insert(PIPELINE_FILE.to_owned());
            Ok(files)
        });
        let files = match found {
            Ok(files) => files,
            Err(reason) => return Ok(Err(reason)),
        };
        let faults = pipeline::judge_merged(&merged, &pipeline::HOSTS);
        if !faults.is_empty() {
            let told = faults.iter().map(ToString::to_string).collect();
            return Ok(Err(Reason::PipelineFault(told)));
        }
        let top = config
            .root
            .join("../".repeat(git::prefix(&config.root)?.matches('/').count()));
        for file in &files {
            let text = git::file_at(&top, head, file)?;
            if text.is_none_or(|text| has_condition(&text)) {
                return Ok(Err(elsewhere(&format!(
                    "{file} holds an include with a condition or a variable, or cannot be read"
                ))));
            }
        }
        // A file that only the base includes leaves no trace in the answer for the head.
        Ok(match self.lint(config, base)? {
            Ok((includes, _)) => locals(&includes, &config.repo).and_then(|files| judge(&files)),
            Err(reason) => Err(reason),
        })
    }

    fn run(&self, config: &Config, head: &str) -> Read<Ran> {
        let project = Self::project_path(config);
        let mut listed: Vec<Listed> = self.all(&format!(
            "{project}/merge_requests/{}/pipelines",
            config.pull
        ))?;
        listed.sort_by_key(|item| std::cmp::Reverse(item.id));
        let head_ref = self.head_ref(config.pull);
        let mut newest = None;
        for (read, item) in listed.iter().enumerate() {
            if read == PIPELINES_READ {
                return Err(cut(&format!("{project}/pipelines")));
            }
            let pipeline: Pipeline = self.json(&format!("{project}/pipelines/{}", item.id))?;
            if pipeline.source != "merge_request_event" {
                continue;
            }
            if pipeline.git_ref != head_ref {
                return Ok(Err(Reason::MergedResults(pipeline.git_ref)));
            }
            newest = Some((item.id, pipeline));
            break;
        }
        let Some((id, pipeline)) = newest.filter(|(_, pipeline)| pipeline.sha == head) else {
            return Ok(Ok(Ran::default()));
        };
        let completed = matches!(
            pipeline.status.as_str(),
            "success" | "failed" | "canceled" | "skipped"
        );
        let ended = match pipeline.status.as_str() {
            "failed" => "failure",
            "canceled" => "cancelled",
            other => other,
        }
        .to_owned();
        let mut run = RunFact {
            id,
            head_sha: pipeline.sha,
            attempt: 1,
            status: if completed {
                "completed".to_owned()
            } else {
                pipeline.status
            },
            conclusion: completed.then_some(ended),
            head_repo: Some(config.repo.clone()),
            is_named: true,
            job_ids: Some(BTreeMap::new()),
        };
        if !completed {
            return Ok(Ok(Ran {
                run: Some(run),
                ..Ran::default()
            }));
        }
        let path = format!("{project}/pipelines/{id}/variables");
        let answer = self.api(&path)?;
        match answer.status {
            200 => {}
            403 | 404 => return Ok(Err(Reason::VariablesUnread(answer.status))),
            status => return Err(denied(&path, status)),
        }
        if answer.next != Next::No {
            return Err(cut(&path));
        }
        let variables: Vec<Variable> = parsed(&path, &answer.body)?;
        let named: Vec<String> = variables
            .into_iter()
            .map(|variable| variable.key)
            .filter(|key| key == "GIT_STRATEGY" || pipeline::is_forbidden(key))
            .collect();
        if !named.is_empty() {
            return Ok(Err(Reason::ForbiddenVariable(named)));
        }
        let path = format!("{project}/pipelines/{id}/jobs?per_page={}", host::PAGE);
        let (found, next): (Vec<PipelineJob>, Next) = self.page(&path)?;
        if next != Next::No || found.len() as u64 >= host::PAGE {
            return Err(cut(&path));
        }
        let own: Vec<PipelineJob> = found
            .into_iter()
            .filter(|job| job.pipeline.as_ref().is_some_and(|of| of.id == id))
            .collect();
        run.job_ids = Some(own.iter().map(|job| (job.name.clone(), job.id)).collect());
        let jobs = own.into_iter().map(job_of).collect();
        Ok(Ok(Ran {
            run: Some(run),
            jobs,
            others: Vec::new(),
        }))
    }

    fn records(
        &self,
        config: &Config,
        run: &RunFact,
        expected: &[String],
        jobs_found: &[Job],
    ) -> Result<BTreeMap<String, Found>, CheckError> {
        let mut found = BTreeMap::new();
        let hosts: BTreeSet<&str> = expected
            .iter()
            .filter_map(|name| jobs::host_job(name))
            .collect();
        for host_job in hosts {
            let succeeded = jobs_found
                .iter()
                .any(|job| job.name == host_job && job.conclusion.as_deref() == Some("success"));
            let id = run.job_ids.as_ref().and_then(|ids| ids.get(host_job));
            let Some(id) = id.filter(|_| succeeded) else {
                continue;
            };
            let archive = self.redirected(&format!(
                "{}/jobs/{id}/artifacts",
                Self::project_path(config)
            ))?;
            for name in expected
                .iter()
                .filter(|name| jobs::host_job(name) == Some(host_job))
            {
                let outcome = archive.as_ref().map_or(Found::NoArtifact, |bytes| {
                    decide::open(bytes, Packed::ByGitlab, name)
                });
                found.insert(name.clone(), outcome);
            }
        }
        Ok(found)
    }
}
