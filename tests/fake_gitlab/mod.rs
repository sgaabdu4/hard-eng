use super::fake_host::{Fake, Reply, Seen, serve};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const PROJECT: &str = "group/sub/name";
pub const PROJECT_ID: u64 = 31;
pub const PREFIX: &str = "/gl/api/v4/projects/group%2Fsub%2Fname";
pub const PIPELINE: u64 = 500;
pub const CHECK_JOB: u64 = 901;
pub const VERIFY_JOB: u64 = 902;

pub const MERGED_YAML: &str = "---\ncheck:\n  needs: []\n  script:\n  - hard-eng check\nverify:\n  needs: []\n  script:\n  - hard-eng verify\nchild:\n  trigger:\n    include:\n    - local: ci/child.yml\n";

pub struct World {
    pub project: Value,
    /// The answers to each read of the merge request, in turn.
    pub requests: Vec<Value>,
    /// The answer of the lint for each commit.
    pub lint: BTreeMap<String, Value>,
    pub listed: Vec<Value>,
    pub pipelines: BTreeMap<u64, Value>,
    pub variables: (u16, Value),
    pub variables_link: Option<String>,
    pub jobs: Vec<Value>,
    pub jobs_link: Option<String>,
    pub artifacts: BTreeMap<u64, Vec<u8>>,
    pub redirect_host: Option<String>,
    pub status: Option<u16>,
}

pub fn project() -> Value {
    json!({"id": PROJECT_ID, "path_with_namespace": PROJECT, "ci_config_path": null})
}

pub fn request(head: &str, base: &str) -> Value {
    json!({
        "state": "opened",
        "sha": head,
        "source_branch": "task/change",
        "source_project_id": PROJECT_ID,
        "target_project_id": PROJECT_ID,
        "diff_refs": {"base_sha": base, "head_sha": head, "start_sha": base},
    })
}

pub fn include(kind: &str, location: &str) -> Value {
    json!({"type": kind, "location": location, "context_project": PROJECT})
}

pub fn lint(includes: Vec<Value>) -> Value {
    json!({"valid": true, "errors": [], "merged_yaml": MERGED_YAML, "includes": includes})
}

pub fn pipeline(id: u64, head: &str, source: &str, reference: &str) -> Value {
    json!({"id": id, "sha": head, "ref": reference, "source": source, "status": "success"})
}

pub fn job(id: u64, name: &str, head: &str, pipeline: u64, status: &str) -> Value {
    json!({
        "id": id,
        "name": name,
        "status": status,
        "commit": {"id": head},
        "pipeline": {"id": pipeline},
    })
}

/// GitLab takes a login token only as a Bearer token, so the fake refuses one sent as PRIVATE-TOKEN.
pub fn login_token_refused(seen: &Seen) -> Option<Reply> {
    seen.header("private-token").map(|_| Reply {
        status: 401,
        ..Reply::missing()
    })
}

pub fn route(world: &World, reads: &AtomicUsize, seen: &Seen, port: u16) -> Reply {
    if let Some(refused) = login_token_refused(seen) {
        return refused;
    }
    let (path, query) = seen
        .target
        .split_once('?')
        .unwrap_or((seen.target.as_str(), ""));
    if let Some(id) = path.strip_prefix("/blob/") {
        return id
            .parse()
            .ok()
            .and_then(|id: u64| world.artifacts.get(&id))
            .map_or_else(Reply::missing, |bytes| Reply::bytes(bytes.clone()));
    }
    if let Some(status) = world.status {
        return Reply {
            status,
            ..Reply::missing()
        };
    }
    let Some(rest) = path.strip_prefix(PREFIX) else {
        return Reply::missing();
    };
    let parts: Vec<&str> = rest.split('/').skip(1).collect();
    let number = |text: &str| text.parse::<u64>().ok();
    match parts.as_slice() {
        [] => Reply::json(&world.project),
        ["merge_requests", "7"] => {
            let at = reads
                .fetch_add(1, Ordering::SeqCst)
                .min(world.requests.len() - 1);
            Reply::json(&world.requests[at])
        }
        ["merge_requests", "7", "pipelines"] => Reply::json(&json!(world.listed)),
        ["ci", "lint"] => query
            .split('&')
            .find_map(|pair| pair.strip_prefix("content_ref="))
            .and_then(|sha| world.lint.get(sha))
            .map_or_else(Reply::missing, Reply::json),
        ["pipelines", id] => number(id)
            .and_then(|id| world.pipelines.get(&id))
            .map_or_else(Reply::missing, Reply::json),
        ["pipelines", _, "variables"] => Reply {
            status: world.variables.0,
            links: world.variables_link.iter().cloned().collect(),
            ..Reply::json(&world.variables.1)
        },
        ["pipelines", id, "jobs"] if *id == PIPELINE.to_string() => Reply {
            links: world.jobs_link.iter().cloned().collect(),
            ..Reply::json(&json!(world.jobs))
        },
        ["jobs", id, "artifacts"] => match number(id) {
            Some(id) if world.artifacts.contains_key(&id) => {
                let host = world
                    .redirect_host
                    .clone()
                    .unwrap_or_else(|| format!("http://127.0.0.1:{port}"));
                Reply::redirect(format!("{host}/blob/{id}"))
            }
            _ => Reply::missing(),
        },
        _ => Reply::missing(),
    }
}

pub fn start(world: World) -> std::io::Result<Fake> {
    let reads = AtomicUsize::new(0);
    serve(move |seen, port| route(&world, &reads, seen, port))
}
