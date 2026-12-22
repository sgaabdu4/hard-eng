mod fake_host;
mod scratch;

use fake_host::{Reply, serve};
use hard_eng::host::Host;
use serde_json::json;
use std::error::Error;

const REPO: &str = "owner/name";
const HEAD: &str = "1111111111111111111111111111111111111111";

#[test]
fn the_host_keeps_each_reply_with_its_status_and_never_the_download_address()
-> Result<(), Box<dyn Error>> {
    let runs = json!({"total_count": 0, "workflow_runs": []}).to_string();
    let refused = br#"{"message":"Resource not accessible by integration"}"#.to_vec();
    let blob = b"PK archive bytes".to_vec();
    let served = (runs.clone(), refused.clone(), blob.clone());
    let fake = serve(move |seen, port| {
        let path = seen.target.split('?').next().unwrap_or("");
        match path {
            "/repos/owner/name/actions/runs" => Reply::bytes(served.0.clone().into_bytes()),
            "/repos/owner/name/commits/1111111111111111111111111111111111111111/pulls" => Reply {
                status: 403,
                location: None,
                body: served.1.clone(),
            },
            "/repos/owner/name/actions/artifacts/9/zip" => Reply::redirect(format!(
                "http://127.0.0.1:{port}/blob/9?sig=secret-signature"
            )),
            "/blob/9" => Reply::bytes(served.2.clone()),
            _ => Reply::missing(),
        }
    })?;
    let dir = scratch::scratch("stage-run-keep")?.join("replies");
    let host = Host::new(fake.address(), true, "token".into()).keeping(dir.clone());
    assert_eq!(host.runs(REPO, HEAD)?, Vec::new());
    assert!(host.commit_pulls(REPO, HEAD).is_err());
    assert_eq!(host.download(REPO, 9)?, blob);
    assert_eq!(host.kept(), Some((4, 0)));
    let index = std::fs::read_to_string(dir.join("index.tsv"))?;
    assert_eq!(
        index.lines().collect::<Vec<_>>(),
        vec![
            format!(
                "0001\t200\tjson\t/repos/owner/name/actions/runs?head_sha={HEAD}&event=pull_request&per_page=100"
            ),
            format!("0002\t403\tjson\t/repos/owner/name/commits/{HEAD}/pulls?per_page=100"),
            "0003\t302\tredirect\t/repos/owner/name/actions/artifacts/9/zip".to_owned(),
            "0004\t200\tzip\t/repos/owner/name/actions/artifacts/9/zip".to_owned(),
        ]
    );
    assert_eq!(std::fs::read(dir.join("0001.json"))?, runs.into_bytes());
    assert_eq!(std::fs::read(dir.join("0002.json"))?, refused);
    assert_eq!(std::fs::read(dir.join("0003.redirect"))?, Vec::<u8>::new());
    assert_eq!(std::fs::read(dir.join("0004.zip"))?, blob);
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let path = entry?.path();
        let text = String::from_utf8_lossy(&std::fs::read(&path)?).into_owned();
        assert!(
            !text.contains("secret-signature") && !text.contains("/blob/"),
            "{} holds the download address",
            path.display()
        );
        names.push(
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned()),
        );
    }
    names.sort();
    assert_eq!(names.len(), 5);
    Ok(())
}

#[test]
fn a_host_that_keeps_nothing_writes_nothing() -> Result<(), Box<dyn Error>> {
    let fake = serve(|_, _| Reply::json(&json!({"total_count": 0, "workflow_runs": []})))?;
    let host = Host::new(fake.address(), true, "token".into());
    assert_eq!(host.runs(REPO, HEAD)?, Vec::new());
    assert_eq!(host.kept(), None);
    Ok(())
}

#[test]
fn the_requests_of_a_commit_are_read_with_their_heads_bases_and_merge_times()
-> Result<(), Box<dyn Error>> {
    let fake = serve(|seen, _| {
        let path = seen.target.split('?').next().unwrap_or("");
        match path {
            "/repos/owner/name/commits/1111111111111111111111111111111111111111/pulls" => {
                Reply::json(&json!([
                    {
                        "number": 7, "state": "closed", "merged_at": "2026-12-22T01:34:10Z",
                        "head": {"ref": "task", "sha": HEAD, "repo": {"id": 5}},
                        "base": {"ref": "develop", "sha": "2222222222222222222222222222222222222222", "repo": {"id": 5}}
                    },
                    {
                        "number": 8, "state": "open", "merged_at": null,
                        "head": {"ref": "other", "sha": HEAD, "repo": null},
                        "base": {"ref": "main", "sha": "3333333333333333333333333333333333333333", "repo": {"id": 5}}
                    }
                ]))
            }
            "/repos/owner/name/commits/4444444444444444444444444444444444444444/pulls" => {
                Reply::json(&json!([{"number": 9}]))
            }
            _ => Reply::missing(),
        }
    })?;
    let host = Host::new(fake.address(), true, "token".into());
    let pulls = host.commit_pulls(REPO, HEAD)?;
    let read: Vec<_> = pulls
        .iter()
        .map(|pull| {
            (
                pull.number,
                pull.merged_at.is_some(),
                pull.head.git_ref.as_str(),
                pull.head.sha.as_str(),
                pull.head.repo.as_ref().and_then(|repo| repo.id),
                pull.base.git_ref.as_str(),
                pull.base.sha.as_str(),
            )
        })
        .collect();
    assert_eq!(
        read,
        vec![
            (
                7,
                true,
                "task",
                HEAD,
                Some(5),
                "develop",
                "2222222222222222222222222222222222222222"
            ),
            (
                8,
                false,
                "other",
                HEAD,
                None,
                "main",
                "3333333333333333333333333333333333333333"
            ),
        ]
    );
    assert!(
        host.commit_pulls(REPO, "4444444444444444444444444444444444444444")
            .is_err()
    );
    assert!(
        host.commit_pulls(REPO, "5555555555555555555555555555555555555555")
            .is_err()
    );
    let targets: Vec<String> = fake.targets().into_iter().map(|seen| seen.target).collect();
    assert_eq!(
        targets,
        vec![
            format!("/repos/owner/name/commits/{HEAD}/pulls?per_page=100"),
            "/repos/owner/name/commits/4444444444444444444444444444444444444444/pulls?per_page=100"
                .to_owned(),
            "/repos/owner/name/commits/5555555555555555555555555555555555555555/pulls?per_page=100"
                .to_owned(),
        ]
    );
    Ok(())
}
