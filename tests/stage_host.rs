mod fake_host;

use fake_host::{Reply, serve};
use hard_eng::host::Host;
use serde_json::json;
use std::error::Error;

const REPO: &str = "owner/name";

fn host_at(address: String) -> Host {
    Host::new(address, true, "token".into())
}

#[test]
fn a_run_names_its_tree_and_request_and_a_job_its_steps() -> Result<(), Box<dyn Error>> {
    let fake = serve(|seen, _| {
        let path = seen.target.split('?').next().unwrap_or("");
        match path {
            "/repos/owner/name/actions/runs" => Reply::json(&json!({
                "total_count": 2,
                "workflow_runs": [
                    {
                        "id": 5, "path": ".github/workflows/ci.yml", "head_sha": "head-1",
                        "event": "pull_request", "run_attempt": 1, "status": "completed",
                        "conclusion": "success", "head_branch": "task",
                        "head_repository": {"full_name": REPO},
                        "head_commit": {"id": "head-1", "tree_id": "tree-1"},
                        "pull_requests": [{
                            "number": 3,
                            "head": {"ref": "task", "sha": "head-1"},
                            "base": {"ref": "main", "sha": "base-1"}
                        }]
                    },
                    {
                        "id": 6, "path": ".github/workflows/ci.yml", "head_sha": "head-1",
                        "event": "pull_request", "run_attempt": 1, "status": "completed",
                        "conclusion": "success", "head_repository": {"full_name": REPO}
                    }
                ]
            })),
            "/repos/owner/name/actions/runs/5/attempts/1/jobs" => Reply::json(&json!({
                "total_count": 2,
                "jobs": [
                    {
                        "name": "check", "head_sha": "head-1", "run_attempt": 1,
                        "status": "completed", "conclusion": "success",
                        "steps": [
                            {"name": "Set up", "status": "completed", "conclusion": "success", "number": 1},
                            {"name": "Check", "status": "completed", "conclusion": "skipped", "number": 2}
                        ]
                    },
                    {
                        "name": "verify", "head_sha": "head-1", "run_attempt": 1,
                        "status": "completed", "conclusion": "success"
                    }
                ]
            })),
            "/repos/owner/name/compare/base-1...head-1" => Reply::json(&json!({
                "status": "ahead", "ahead_by": 1, "behind_by": 0, "total_commits": 1,
                "merge_base_commit": {"sha": "base-1"},
                "commits": []
            })),
            _ => Reply::missing(),
        }
    })?;
    let host = host_at(fake.address());
    let runs = host.runs(REPO, "head-1")?;
    let first = &runs[0];
    assert_eq!(
        first
            .head_commit
            .as_ref()
            .map(|commit| commit.tree_id.as_str()),
        Some("tree-1")
    );
    let pulls = first.pull_requests.as_deref().unwrap_or_default();
    assert_eq!(pulls.len(), 1);
    assert_eq!(
        (pulls[0].base.git_ref.as_str(), pulls[0].base.sha.as_str()),
        ("main", "base-1")
    );
    assert_eq!(runs[1].head_commit, None);
    assert_eq!(runs[1].pull_requests, None);
    let jobs = host.jobs(REPO, 5, 1)?;
    let steps = jobs[0].steps.as_deref().unwrap_or_default();
    assert_eq!(
        steps
            .iter()
            .map(|step| (step.status.as_str(), step.conclusion.as_deref()))
            .collect::<Vec<_>>(),
        vec![
            ("completed", Some("success")),
            ("completed", Some("skipped"))
        ]
    );
    assert_eq!(jobs[1].steps, None);
    assert_eq!(host.merge_base(REPO, "base-1", "head-1")?, "base-1");
    assert!(host.merge_base(REPO, "base-2", "head-1").is_err());
    Ok(())
}
