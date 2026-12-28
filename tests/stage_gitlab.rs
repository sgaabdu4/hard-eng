mod fake_host;
mod scratch;
mod sealed;

use fake_host::{Fake, Reply, serve};
use hard_eng::check::Keys;
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use hard_eng::stage_passed::answer;
use hard_eng::stage_run::{Event, Fault, Listed, Owners, Place, Push, event, report};
use hard_eng::stage_source::GitlabJobs;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

type Tested = Result<(), Box<dyn Error>>;
type Edit = fn(&mut World);

const REPO: &str = "group/deep/app";
const API: &str = "/api/v4/projects/group%2Fdeep%2Fapp";
const TOKEN: &str = "job-token-that-must-stay-hidden";
const JOBS: [&str; 2] = ["js-lint", "js-test"];

struct Repo {
    root: PathBuf,
    before: String,
    head: String,
    pushed: String,
    tree: String,
}

fn git(root: &Path, words: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = sealed::own_git(root).args(words).output()?;
    assert!(out.status.success(), "{words:?}: {:?}", out.stderr);
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn commit(root: &Path, file: &str, text: &str) -> Result<String, Box<dyn Error>> {
    fs::write(root.join(file), text)?;
    git(root, &["add", "-A"])?;
    git(root, &["commit", "-q", "-m", file])?;
    git(root, &["rev-parse", "HEAD"])
}

/// A request with one commit, merged into `develop` with a merge commit.
fn repo(name: &str) -> Result<Repo, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    git(&root, &["init", "-q", "-b", "develop"])?;
    fs::create_dir(root.join(".he"))?;
    fs::write(root.join(".he/hard-eng.lock"), "hard-eng-lock 1\n")?;
    let before = commit(&root, ".he/gitlab-ci.yml", "check: {}\n")?;
    git(&root, &["checkout", "-q", "-b", "task"])?;
    let head = commit(&root, "a.txt", "one\n")?;
    git(&root, &["checkout", "-q", "develop"])?;
    git(&root, &["merge", "-q", "--no-ff", "-m", "merged", "task"])?;
    let pushed = git(&root, &["rev-parse", "HEAD"])?;
    let tree = git(&root, &["rev-parse", "HEAD^{tree}"])?;
    Ok(Repo {
        root,
        before,
        head,
        pushed,
        tree,
    })
}

struct World {
    request: Value,
    jobs: Value,
    writer: Writer,
    /// The host of another address that holds the archives.
    elsewhere: Option<String>,
    /// How many files of its own the job of the project keeps beside the records.
    others: usize,
}

fn world(repo: &Repo) -> World {
    let job = |id: u64, name: &str| {
        json!({
            "id": id, "name": name, "status": "success", "duration": 3.5,
            "commit": {"id": repo.head}, "pipeline": {"id": 200},
            "artifacts": [{"file_type": "trace"}, {"file_type": "archive"}]
        })
    };
    World {
        request: json!({
            "iid": 7, "sha": repo.head, "source_branch": "task", "target_branch": "develop",
            "source_project_id": 1, "target_project_id": 1, "merged_at": "2026-12-22T01:34:10Z",
            "head_pipeline": {
                "id": 200, "sha": repo.head, "status": "success", "source": "merge_request_event"
            }
        }),
        jobs: json!([job(11, "check"), job(12, "verify")]),
        writer: Writer::GitlabJob {
            project: REPO.into(),
            pipeline: "200".into(),
            job: "11".into(),
        },
        elsewhere: None,
        others: 0,
    }
}

fn archive(repo: &Repo, writer: &Writer, others: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for index in 0..others {
        zip.start_file(format!("coverage/page-{index}.html"), options)?;
        zip.write_all(b"<p>one page</p>")?;
    }
    for job in JOBS {
        let record = Record {
            kind: Kind::CheckJob { job: job.into() },
            writer: writer.clone(),
            subject: Subject {
                tree: repo.tree.clone(),
                base: repo.before.clone(),
                paths: vec!["a.txt".into()],
            },
            inputs: key(job),
            result: Outcome::Success,
            evidence: Evidence::ToolReport {
                path: "report".into(),
            },
        };
        zip.start_file(
            format!("hard-eng-records/{}/{job}.json", repo.tree),
            options,
        )?;
        zip.write_all(record.to_json()?.as_bytes())?;
    }
    Ok(zip.finish()?.into_inner())
}

/// The writer of the job after this one.
fn next(writer: &Writer) -> Writer {
    match writer {
        Writer::GitlabJob {
            project,
            pipeline,
            job,
        } if job == "11" => Writer::GitlabJob {
            project: project.clone(),
            pipeline: pipeline.clone(),
            job: "12".into(),
        },
        other => other.clone(),
    }
}

fn key(job: &str) -> String {
    hard_eng::tools::sha256_hex(job.as_bytes())
}

fn host(repo: &Repo, world: World) -> Result<Fake, Box<dyn Error>> {
    let archives = [
        archive(repo, &world.writer, world.others)?,
        archive(repo, &next(&world.writer), world.others)?,
    ];
    let listed = format!("/repository/commits/{}/merge_requests", repo.pushed);
    Ok(serve(move |seen, _| {
        let path = seen.target.split('?').next().unwrap_or_default();
        let Some(rest) = path.strip_prefix(API) else {
            return Reply::missing();
        };
        match rest {
            "/merge_requests/7" => Reply::json(&world.request),
            "/pipelines/200/jobs" => Reply::json(&world.jobs),
            "/jobs/11/artifacts" | "/jobs/12/artifacts" => match &world.elsewhere {
                Some(address) => Reply::redirect(format!("{address}{rest}")),
                None => Reply::bytes(archives[usize::from(rest.contains("12"))].clone()),
            },
            _ if rest == listed => Reply::json(&json!([world.request])),
            _ => Reply::missing(),
        }
    })?)
}

fn vars(before: &str, after: &str) -> BTreeMap<&'static str, String> {
    BTreeMap::from([
        ("GITLAB_CI", "true"),
        ("CI_PIPELINE_SOURCE", "push"),
        ("CI_COMMIT_BRANCH", "develop"),
        ("CI_PROJECT_PATH", REPO),
        ("CI_PIPELINE_ID", "300"),
        ("CI_COMMIT_SHA", after),
        ("CI_COMMIT_BEFORE_SHA", before),
    ])
    .into_iter()
    .map(|(name, value)| (name, value.to_owned()))
    .collect()
}

fn asked(vars: &BTreeMap<&'static str, String>, base: &str) -> Result<Event, Vec<Fault>> {
    event(&|name| vars.get(name).cloned(), &|_| None, "develop", base)
}

fn push(repo: &Repo, pushed: &str) -> Result<Push, Box<dyn Error>> {
    match asked(&vars(&repo.before, pushed), &repo.before) {
        Ok(Event::Push(push)) => Ok(push),
        other => Err(format!("no push: {other:?}").into()),
    }
}

/// The last word of the report, and its lines.
fn told(repo: &Repo, world: World) -> Result<(String, Vec<String>), Box<dyn Error>> {
    let fake = host(repo, world)?;
    let source = GitlabJobs::new(&fake.address(), TOKEN.into(), &repo.root, &repo.pushed)?;
    let keys = || {
        Ok(Keys {
            tree: repo.tree.clone(),
            jobs: JOBS.map(|job| (job.to_owned(), Ok(key(job)))).into(),
            refused: None,
        })
    };
    let owners = Owners {
        check: &|_, _| keys(),
        verify: &|_, _, _| keys(),
    };
    let place = Place {
        top: &repo.root,
        project: &repo.root,
    };
    let listed = Listed::of(Some(JOBS.to_vec()));
    let (lines, parts) = report(&push(repo, &repo.pushed)?, &place, &source, listed, owners);
    assert!(lines.iter().all(|line| !line.contains(TOKEN)));
    for seen in fake.targets() {
        assert_eq!(seen.header("JOB-TOKEN").as_deref(), Some(TOKEN));
        assert_eq!(seen.header("PRIVATE-TOKEN"), None);
    }
    Ok((parts.to_string(), lines))
}

const COVERED: &str = "check covered, verify covered";

#[test]
fn a_push_of_gitlab_is_read_only_from_facts_in_their_one_form() -> Tested {
    let (before, after) = ("b".repeat(40), "a".repeat(40));
    let good = vars(&before, &after);
    let Ok(Event::Push(push)) = asked(&good, &before) else {
        return Err("the push is not read".into());
    };
    assert_eq!(push.run_id, "300");
    assert_eq!(
        (push.before.as_deref(), &push.after),
        (Some(&*before), &after)
    );
    let zeros = "0".repeat(40);
    let Ok(Event::Push(first)) = asked(&vars(&zeros, &after), &zeros) else {
        return Err("a new branch is not read".into());
    };
    assert_eq!(first.before, None);
    for (name, value, want) in [
        (
            "CI_PIPELINE_SOURCE",
            "merge_request_event",
            Ok("pull-request"),
        ),
        ("CI_PIPELINE_SOURCE", "web", Ok("other-event")),
        ("CI_COMMIT_BRANCH", "main", Ok("other-branch")),
        ("CI_PROJECT_PATH", "app", Err(Fault::Project)),
        ("CI_PIPELINE_ID", "0", Err(Fault::Pipeline)),
        ("CI_COMMIT_SHA", &zeros, Err(Fault::Commit)),
        ("CI_COMMIT_BEFORE_SHA", "main", Err(Fault::CommitBefore)),
        ("CI_COMMIT_BEFORE_SHA", &after, Err(Fault::BaseFlag)),
    ] {
        let mut vars = good.clone();
        vars.insert(name, value.to_owned());
        let base = if value == "main" { value } else { &before };
        let got = asked(&vars, base);
        let want = want.map(Event::Other).map_err(|fault| vec![fault]);
        assert_eq!(got, want, "{name} {value}");
    }
    Ok(())
}

#[test]
fn a_merge_whose_request_passed_covers_both_jobs() -> Tested {
    let repo = repo("covered")?;
    let (parts, lines) = told(&repo, world(&repo))?;
    assert_eq!(parts, COVERED, "{lines:#?}");
    Ok(())
}

#[test]
fn many_files_of_a_job_hide_none_of_its_records_from_the_stage() -> Tested {
    let repo = repo("many-files")?;
    let mut world = world(&repo);
    world.others = 600;
    let (parts, lines) = told(&repo, world)?;
    assert_eq!(parts, COVERED, "{lines:#?}");
    Ok(())
}

#[test]
fn a_doubtful_fact_of_the_request_lets_the_jobs_run() -> Tested {
    let repo = repo("doubtful")?;
    let cases: [(&str, Edit, &str); 15] = [
        (
            "not merged",
            |w| w.request["merged_at"] = Value::Null,
            "check run, verify run",
        ),
        (
            "another branch",
            |w| w.request["target_branch"] = json!("main"),
            "check run, verify run",
        ),
        (
            "a fork",
            |w| w.request["source_project_id"] = json!(2),
            "check run, verify run",
        ),
        (
            "no pipeline",
            |w| w.request["head_pipeline"] = Value::Null,
            "check run, verify run",
        ),
        (
            "a red pipeline",
            |w| w.request["head_pipeline"]["status"] = json!("failed"),
            "check run, verify run",
        ),
        (
            "a running pipeline",
            |w| w.request["head_pipeline"]["status"] = json!("running"),
            "check run, verify run",
        ),
        (
            "a pipeline of the branch",
            |w| w.request["head_pipeline"]["source"] = json!("push"),
            "check run, verify run",
        ),
        (
            "a pipeline of another commit",
            |w| w.request["head_pipeline"]["sha"] = json!("c".repeat(40)),
            "check run, verify run",
        ),
        (
            "a red job",
            |w| w.jobs[0]["status"] = json!("failed"),
            "check run, verify covered",
        ),
        (
            "a job of another commit",
            |w| w.jobs[1]["commit"]["id"] = json!("c".repeat(40)),
            "check covered, verify run",
        ),
        (
            "a job that never ran",
            |w| w.jobs[1]["duration"] = Value::Null,
            "check covered, verify run",
        ),
        (
            "no archive",
            |w| w.jobs[0]["artifacts"] = json!([]),
            "check run, verify covered",
        ),
        (
            "records of another project",
            |w| {
                w.writer = Writer::GitlabJob {
                    project: "group/other".into(),
                    pipeline: "200".into(),
                    job: "11".into(),
                }
            },
            "check run, verify run",
        ),
        (
            "records of another pipeline",
            |w| {
                w.writer = Writer::GitlabJob {
                    project: REPO.into(),
                    pipeline: "199".into(),
                    job: "11".into(),
                }
            },
            "check run, verify run",
        ),
        (
            "records of another job",
            |w| {
                w.writer = Writer::GitlabJob {
                    project: REPO.into(),
                    pipeline: "200".into(),
                    job: "10".into(),
                }
            },
            "check run, verify run",
        ),
    ];
    for (name, edit, want) in cases {
        let mut world = world(&repo);
        edit(&mut world);
        let (parts, lines) = told(&repo, world)?;
        assert_eq!(parts, want, "{name}: {lines:#?}");
    }
    Ok(())
}

/// After a squash the clone of the job lacks the head of the request, and GitLab keeps it under a name of its own.
#[test]
fn the_head_of_a_squashed_request_comes_from_the_name_that_gitlab_keeps() -> Tested {
    let mut repo = repo("squashed")?;
    let origin = repo.root.with_file_name("squashed-origin");
    let clone = repo.root.with_file_name("squashed-clone");
    for old in [&origin, &clone] {
        if old.exists() {
            fs::remove_dir_all(old)?;
        }
    }
    let shown = |path: &Path| hard_eng::git::shown(path);
    git(&repo.root, &["reset", "-q", "--hard", &repo.before])?;
    git(&repo.root, &["merge", "-q", "--squash", "task"])?;
    git(&repo.root, &["commit", "-q", "-m", "squashed"])?;
    repo.pushed = git(&repo.root, &["rev-parse", "HEAD"])?;
    git(&repo.root, &["clone", "-q", "--bare", ".", &shown(&origin)])?;
    git(
        &origin,
        &["update-ref", "refs/merge-requests/7/head", &repo.head],
    )?;
    git(&origin, &["update-ref", "-d", "refs/heads/task"])?;
    let address = format!("file://{}", shown(&origin));
    git(&repo.root, &["clone", "-q", &address, &shown(&clone)])?;
    repo.root = clone;
    assert!(git(&repo.root, &["branch", "-a", "--contains", "HEAD"])?.contains("develop"));
    let (parts, lines) = told(&repo, world(&repo))?;
    assert_eq!(parts, COVERED, "{lines:#?}");
    Ok(())
}

#[test]
fn the_token_of_the_job_never_reaches_the_host_that_holds_the_archives() -> Tested {
    let repo = repo("elsewhere")?;
    let mut world = world(&repo);
    let archives = [
        archive(&repo, &world.writer, 0)?,
        archive(&repo, &next(&world.writer), 0)?,
    ];
    let other = serve(move |seen, _| {
        Reply::bytes(archives[usize::from(seen.target.contains("12"))].clone())
    })?;
    world.elsewhere = Some(other.address());
    let (parts, lines) = told(&repo, world)?;
    assert_eq!(parts, COVERED, "{lines:#?}");
    let seen = other.targets();
    assert!(
        !seen.is_empty() && seen.iter().all(|seen| !seen.request.contains(TOKEN)),
        "{seen:?}"
    );
    Ok(())
}

/// Which commit passed `check` last, from the pipelines of the branch, the newest first.
fn last_passed(repo: &Repo, pipelines: Value) -> Result<Result<String, String>, Box<dyn Error>> {
    let fake = serve(move |seen, _| {
        let Some(rest) = seen.target.strip_prefix(API) else {
            return Reply::missing();
        };
        let all = pipelines.as_array().cloned().unwrap_or_default();
        if let Some(more) = rest.strip_prefix("/pipelines?ref=develop&per_page=100") {
            let is_green = |one: &&Value| more.is_empty() || one["green"] == json!(true);
            let page: Vec<&Value> = all.iter().filter(is_green).take(100).collect();
            return Reply::json(&json!(page));
        }
        let asked = all
            .iter()
            .find(|one| rest.starts_with(&format!("/pipelines/{}/jobs?", one["id"])));
        asked.map_or_else(Reply::missing, |one| Reply::json(&json!([one["job"]])))
    })?;
    let mut vars = vars(&repo.before, &repo.pushed);
    vars.insert("CI_SERVER_URL", fake.address());
    vars.insert("CI_JOB_TOKEN", TOKEN.to_owned());
    let said = answer("check", &repo.root, &|name| vars.get(name).cloned());
    for seen in fake.targets() {
        assert_eq!(seen.header("JOB-TOKEN").as_deref(), Some(TOKEN));
    }
    Ok(said)
}

#[test]
fn the_last_commit_that_passed_is_one_of_the_branch_and_of_no_tag() -> Tested {
    let repo = repo("last-passed")?;
    let pipeline = |id: u64, sha: &str| {
        json!({
            "id": id, "sha": sha,
            "job": {
                "name": "check", "status": "success", "ref": "develop", "tag": false,
                "commit": {"id": sha}
            }
        })
    };
    let good = pipeline(1, &repo.before);
    let said = |newest: Value| last_passed(&repo, json!([newest, good]));
    let newest = pipeline(2, &repo.pushed);
    assert_eq!(said(newest.clone())?, Ok(repo.pushed.clone()));
    for (key, value) in [
        ("status", json!("failed")),
        ("status", json!("running")),
        ("name", json!("verify")),
        ("tag", json!(true)),
        ("tag", Value::Null),
        ("ref", json!("task")),
        ("commit", json!({"id": repo.head})),
    ] {
        let mut newest = newest.clone();
        newest["job"][key] = value;
        assert_eq!(said(newest)?, Ok(repo.before.clone()), "{key}");
    }
    let tree = git(&repo.root, &["rev-parse", "HEAD^{tree}"])?;
    let other = git(&repo.root, &["commit-tree", "-m", "other", &tree])?;
    assert_eq!(said(pipeline(2, &other))?, Ok(repo.before.clone()));
    assert_eq!(said(pipeline(2, "--help"))?, Ok(repo.before.clone()));
    assert_eq!(last_passed(&repo, json!([]))?, Ok("none".to_owned()));
    let denied = last_passed(&repo, json!([{"id": 3}]))?;
    assert!(denied.is_err_and(|why| !why.contains(TOKEN)));
    Ok(())
}

/// A schedule on a red branch makes many pipelines. A cut search is no branch where nothing ever passed.
#[test]
fn a_long_red_branch_still_names_a_commit() -> Tested {
    let repo = repo("long-red")?;
    let pipeline = |id: u64, sha: &str, status: &str, tag: bool| {
        json!({
            "id": id, "sha": sha, "green": status == "success",
            "job": {
                "name": "check", "status": status, "ref": "develop", "tag": tag,
                "commit": {"id": sha}
            }
        })
    };
    let red = |count: u64, tag: bool| -> Vec<Value> {
        let ids = (2..count + 2).rev();
        ids.map(|id| pipeline(id, &repo.pushed, "failed", tag))
            .collect()
    };
    let good = pipeline(1, &repo.before, "success", false);
    let said = |mut newer: Vec<Value>, last: &Value| {
        newer.push(last.clone());
        last_passed(&repo, json!(newer))
    };
    for count in [30, 99, 100, 150] {
        assert_eq!(said(red(count, false), &good)?, Ok(repo.before.clone()));
    }
    let bad = pipeline(1, &repo.before, "failed", false);
    let cut = format!("red {}", repo.pushed);
    assert_eq!(said(red(100, false), &bad)?, Ok(cut));
    assert_eq!(said(red(98, false), &bad)?, Ok("none".to_owned()));
    assert!(said(red(100, true), &bad)?.is_err());
    Ok(())
}
