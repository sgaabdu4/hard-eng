use super::{Gitlab, parsed};
use crate::decide::{self, Config};
use crate::forms::is_object_id;
use crate::git;
use crate::host_write::url_path;
use crate::merge::{Method, not_merged, passed, stood_in};
use crate::merged_branch::{Judged, Stands, Step, lasting};
use crate::work::CheckError;
use serde::Deserialize;
use std::path::Path;

type Told = Result<String, Vec<String>>;

/// The fields of a merge request that decide if it can be merged and what the merge made.
#[derive(Deserialize)]
struct Request {
    state: String,
    #[serde(default)]
    draft: bool,
    detailed_merge_status: Option<String>,
    target_branch: Option<String>,
    merge_commit_sha: Option<String>,
    squash_commit_sha: Option<String>,
}

#[derive(Deserialize)]
struct Settings {
    merge_method: String,
    squash_option: String,
}

#[derive(Deserialize)]
struct Branch {
    name: String,
    commit: Tip,
}

#[derive(Deserialize)]
struct Tip {
    id: String,
}

#[derive(Deserialize)]
struct Compared {
    commits: Vec<serde_json::Value>,
    diffs: Vec<serde_json::Value>,
    compare_timeout: bool,
}

#[derive(Deserialize)]
struct Said {
    message: serde_json::Value,
}

enum Put {
    Merged(Request),
    Refused(u16, String),
    /// The merge can have happened, and the text says what was read.
    Unclear(String),
}

struct Landing<'a> {
    host: &'a Gitlab,
    config: &'a Config,
    method: Method,
    head: &'a str,
}

pub fn run(config: &Config, method: Method, host: &Gitlab) -> crate::merge::Landed {
    let judged = decide::run(config, host).map_err(|error| not_merged(error.0))?;
    passed(&judged.decision)?;
    let landing = Landing {
        host,
        config,
        method,
        head: &judged.head,
    };
    let (branch, fast_forward) = landing.may_start(&judged.base).map_err(not_merged)?;
    let request = landing.merged_request()?;
    let told = landing.read_back(&request, &branch, fast_forward)?;
    let line = told + &stood_in(&judged.settled);
    Ok((line, judged.head, judged.base))
}

/// The cause that the state of a merge request names, or none when the host would take the merge.
fn stopped(found: &Request) -> Option<String> {
    let status = found.detailed_merge_status.as_deref();
    if found.draft || status == Some("draft_status") {
        return Some("draft: the merge request is a draft. Next step: mark it as ready, then run the command again.".into());
    }
    Some(match status {
        Some("mergeable") => return None,
        Some("discussions_not_resolved") => "open-discussions: a thread of the merge request is not resolved, and the project asks for that. Next step: resolve each thread, then run the command again.".into(),
        Some("need_rebase") => "behind: the host says that the source branch must be rebased. Next step: rebase it on the target branch, push, let the pipeline run, then run the command again.".into(),
        Some("conflict") => "conflict: the source and the target branch conflict. Next step: resolve the conflict, push, let the pipeline run, then run the command again.".into(),
        Some(
            "unchecked" | "checking" | "preparing" | "approvals_syncing",
        )
        | None => "not-computed: the host has not yet worked out if the merge request can be merged. Next step: run the command again.".into(),
        Some(
            status @ ("ci_must_pass" | "ci_still_running" | "commits_status"
            | "jira_association_missing" | "merge_request_blocked" | "merge_time" | "not_approved"
            | "not_open" | "requested_changes" | "security_policy_pipeline_check"
            | "security_policy_violations" | "status_checks_must_pass" | "locked_paths"
            | "locked_lfs_files" | "title_regex"),
        ) => format!("blocked: the host gives the merge status {status:?}. Next step: open the merge request's page, meet what it names, then run the command again."),
        Some(other) => format!("state-unknown: the host gives the merge status {other:?}, which hard-eng does not know. Next step: open the merge request's page."),
    })
}

/// Whether to squash, or why the project's settings do not allow the method.
fn squash(method: Method, settings: &Settings) -> Result<bool, String> {
    let Settings {
        merge_method,
        squash_option,
    } = settings;
    let refused = |setting: &str, value: &str| {
        Err(format!(
            "method-not-allowed: --method {} is not allowed by the project ({setting} {value:?}). Next step: use a --method that the project allows, or change the setting of the project.",
            method.word()
        ))
    };
    if !matches!(merge_method.as_str(), "merge" | "rebase_merge" | "ff") {
        return refused("merge_method", merge_method);
    }
    if !matches!(
        squash_option.as_str(),
        "never" | "always" | "default_on" | "default_off"
    ) {
        return refused("squash_option", squash_option);
    }
    let squashed = method == Method::Squash;
    if method == Method::Rebase && merge_method != "ff"
        || method == Method::Merge && merge_method == "ff"
    {
        return refused("merge_method", merge_method);
    }
    if squashed && squash_option == "never" || !squashed && squash_option == "always" {
        return refused("squash_option", squash_option);
    }
    Ok(squashed)
}

impl Landing<'_> {
    fn project(&self) -> String {
        Gitlab::project_path(self.config)
    }

    fn request_path(&self) -> String {
        format!("{}/merge_requests/{}", self.project(), self.config.pull)
    }

    fn request(&self) -> Result<Request, CheckError> {
        self.host.json(&self.request_path())
    }

    /// The target branch, and whether the project merges by fast-forward.
    fn may_start(&self, base: &str) -> Result<(String, bool), String> {
        const UPDATE: &str = "Next step: bring the branch up to date with its target branch, push, let the pipeline run, then run the command again.";
        let found = self.request().map_err(|error| error.0)?;
        if let Some(why) = stopped(&found) {
            return Err(why);
        }
        let settings: Settings = self.host.json(&self.project()).map_err(|error| error.0)?;
        squash(self.method, &settings)?;
        let branch = found
            .target_branch
            .ok_or("the merge request names no target branch")?;
        let path = format!(
            "{}/repository/branches/{}",
            self.project(),
            url_path(&branch).replace('/', "%2F")
        );
        let tip: Branch = self.host.json(&path).map_err(|error| error.0)?;
        if tip.name != branch {
            return Err(format!("GET {path}: the host answered for another branch."));
        }
        let tip = tip.commit.id;
        if tip != base {
            return Err(format!(
                "base-moved: the target branch {branch:?} is at {tip:?}, and the checks ran against {base}. {UPDATE}"
            ));
        }
        if !git::merge_base(&self.config.root, base, self.head).is_ok_and(|shared| shared == base) {
            return Err(format!(
                "behind: this checkout does not show that the head {} holds the base commit {base}, so the merge could give a tree that no check judged. If the checkout does not hold the whole history, fetch it with git fetch --unshallow. {UPDATE}",
                self.head
            ));
        }
        Ok((branch, settings.merge_method == "ff"))
    }

    fn put(&self) -> Put {
        let url = format!("{}{}/merge", self.host.address.api, self.request_path());
        let body = serde_json::json!({ "sha": self.head, "squash": self.method == Method::Squash });
        let answer = self
            .host
            .agent
            .put(url)
            .header("PRIVATE-TOKEN", &self.host.token)
            .header("Content-Type", "application/json")
            .send(body.to_string());
        let mut response = match answer {
            Ok(response) => response,
            Err(error) => {
                return Put::Unclear(format!("the merge request got no answer ({error})"));
            }
        };
        let status = response.status().as_u16();
        let Ok(body) = response.body_mut().read_to_vec() else {
            return Put::Unclear("the answer to the merge request was not read whole".into());
        };
        let message = serde_json::from_slice::<Said>(&body).map_or_else(
            |_| "no message that the program can read".to_owned(),
            |said| format!("the message {}", said.message),
        );
        match status {
            200 => match parsed::<Request>("merge", &body) {
                Ok(request) if request.state == "merged" => Put::Merged(request),
                _ => Put::Unclear(
                    "the host answered 200 and did not say that the merge request is merged".into(),
                ),
            },
            400..=405 | 409 | 422 => Put::Refused(status, message),
            _ => Put::Unclear(format!("the host answered {status} with {message}")),
        }
    }

    /// One request to merge, and then the merge request as the host has it.
    fn merged_request(&self) -> Result<Request, Vec<String>> {
        let (unclear, refused) = match self.put() {
            Put::Merged(request) => return Ok(request),
            Put::Refused(status, message) => (
                format!("the host answered {status} with {message}"),
                Some(status),
            ),
            Put::Unclear(what) => (what, None),
        };
        let read = format!("GET {}", self.request_path());
        let found = self.request().map_err(|error| {
            vec![format!(
                "merge-unknown: {unclear}, and the merge request cannot be read ({error}), so it is not known if the merge happened. Next step: read {read} and its state, or open the merge request's page. If it is open, run the command again."
            )]
        })?;
        if found.state == "merged" {
            return Ok(found);
        }
        let Some(status) = refused else {
            return Err(not_merged(format!(
                "merge-not-seen: {unclear}, and the merge request says that it is not merged. The host can still finish a request that it took. Next step: read {read} and its state; if it is still open, run the command again."
            )));
        };
        let cause = stopped(&found).filter(|_| status == 405);
        let mut lines = vec![format!("merge-refused: {unclear}: {}", step(status))];
        lines.extend(cause);
        Err(not_merged(lines.join("\n")))
    }

    fn compare(&self, from: &str, to: &str, how: &str) -> Result<Compared, CheckError> {
        let path = format!(
            "{}/repository/compare?from={}&to={to}{how}",
            self.project(),
            url_path(from)
        );
        let compared: Compared = self.host.json(&path)?;
        if compared.compare_timeout {
            return Err(CheckError(format!(
                "GET {path}: the host did not finish the comparison"
            )));
        }
        Ok(compared)
    }

    fn read_back(&self, request: &Request, branch: &str, fast_forward: bool) -> Told {
        let Config { repo, pull, .. } = self.config;
        let head = self.head;
        let unread = |why: String| {
            vec![format!(
                "merged-not-read: The merge happened, and {why}, so it is not known if the target branch holds the tree that the checks judged. Next step: compare the tree of the merged commit on {branch:?} with the tree of {head}."
            )]
        };
        let named = match (fast_forward, self.method) {
            (false, _) => request.merge_commit_sha.as_deref(),
            (true, Method::Squash) => request.squash_commit_sha.as_deref(),
            (true, _) => Some(head),
        };
        let commit = named
            .filter(|id| is_object_id(id))
            .ok_or_else(|| unread("the host names no merged commit".into()))?;
        let held = self
            .compare(branch, commit, "")
            .map_err(|error| unread(error.0))?;
        if !held.commits.is_empty() {
            return Err(vec![format!(
                "merged-not-held: the merge request says that it is merged as {commit}, and the target branch {branch:?} does not hold that commit. Next step: open the merge request's page and the branch."
            )]);
        }
        let same = commit == head || {
            let trees = self
                .compare(head, commit, "&straight=true")
                .map_err(|error| unread(error.0))?;
            trees.diffs.is_empty()
        };
        if !same {
            return Err(vec![format!(
                "merged-other-tree: The merge happened as {commit}, and the target branch now holds a tree that no check judged. Next step: run the checks on the target branch now, and revert the merge if they fail."
            )]);
        }
        Ok(format!(
            "hard-eng merge: merge request {pull} of {repo} is merged into {branch} as {commit}; its tree is the tree that the checks judged, the tree of {head}"
        ))
    }
}

fn step(status: u16) -> &'static str {
    match status {
        400 => {
            "the host asks for the head commit or refuses the request. Next step: read the message."
        }
        401 | 403 => {
            "the token's user may not merge this merge request. Next step: use a token with the scope api of a user whom the protected target branch lets merge."
        }
        404 => {
            "there is no such merge request, or the token may not see it. Next step: check --repo, --pr and the token."
        }
        405 => {
            "the merge request cannot be merged. Next step: open its page and meet what it names."
        }
        409 => {
            "the judged commit is not the head of the source branch any more. Next step: let the pipeline run on the newest head, then run the command again."
        }
        _ => "the merge failed. Next step: read the message and open the merge request's page.",
    }
}

#[derive(Deserialize)]
struct Merged {
    state: String,
    sha: Option<String>,
    source_branch: String,
    target_branch: String,
    source_project_id: Option<u64>,
    target_project_id: u64,
}

#[derive(Deserialize)]
struct Standing {
    default: bool,
    protected: bool,
}

#[derive(Deserialize)]
struct Numbered {
    iid: u64,
}

/// GitLab can delete no branch on the condition that it did not move, so this only reads what GitLab itself did with it.
pub(crate) fn settle(
    host: &Gitlab,
    root: &Path,
    (repo, pull, head): (&str, u64, &str),
    says: &dyn Fn(Step),
) -> Result<Judged, String> {
    let project = format!("/projects/{}", repo.replace('/', "%2F"));
    let path = format!("{project}/merge_requests/{pull}");
    let found: Merged = host.json(&path).map_err(|error| error.0)?;
    let branch = found.source_branch.clone();
    says(Step::Named(branch.clone()));
    let stands = judged(host, root, &project, &found, head).unwrap_or_else(Stands::Needed);
    Ok((branch, stands))
}

fn judged(
    host: &Gitlab,
    root: &Path,
    project: &str,
    found: &Merged,
    head: &str,
) -> Result<Stands, String> {
    let branch = &found.source_branch;
    if let Some(lasting) = lasting(root, (&found.target_branch, branch, head)) {
        return Ok(lasting);
    }
    if found.state != "merged" || found.sha.as_deref() != Some(head) {
        return Ok(Stands::Needed(
            "the host does not say that this head is merged".into(),
        ));
    }
    if found.source_project_id != Some(found.target_project_id) {
        return Ok(Stands::NotOurs(String::new()));
    }
    let name = url_path(branch).replace('/', "%2F").replace('&', "%26");
    let onto = format!("{project}/merge_requests?state=opened&target_branch={name}&per_page=1");
    let onto: Vec<Numbered> = host.json(&onto).map_err(|error| error.0)?;
    if let Some(open) = onto.first() {
        let why = format!("the open merge request {} is built on it", open.iid);
        return Ok(Stands::Needed(why));
    }
    let path = format!("{project}/repository/branches/{name}");
    let answer = host.api(&path).map_err(|error| error.0)?;
    if answer.status == 404 {
        return Ok(Stands::Gone);
    }
    if answer.status != 200 {
        return Err(super::denied(&path, answer.status).0);
    }
    let now: Standing = parsed(&path, &answer.body).map_err(|error| error.0)?;
    if now.default || now.protected {
        return Ok(Stands::Lasting(None));
    }
    Ok(Stands::NotOurs(
        "GitLab deletes it by itself only when the merge request says so".into(),
    ))
}
