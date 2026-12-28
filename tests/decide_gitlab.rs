mod fake_gitlab;
mod fake_host;
mod scratch;
mod ws;

use fake_gitlab::{
    CHECK_JOB, PIPELINE, PROJECT, PROJECT_ID, VERIFY_JOB, World, include, job, lint, pipeline,
    project, request, start,
};
use fake_host::{Fake, Reply, serve};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::{Cursor, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use ws::{Repo, command, git, hard_eng, program, ready, repo, text};

type Tested = Result<(), Box<dyn Error>>;

const TOKEN: &str = "not-a-real-token";
const HEAD_REF: &str = "refs/merge-requests/7/head";
const PIPELINE_FILE: &str =
    "include:\n  - local: /ci/checks.yml\n  - template: Jobs/SAST.gitlab-ci.yml\n";
const ADDITION: &str =
    "\nexport function negateCents(value: Cents): Cents {\n  return -value;\n}\n";

struct Case {
    repo: Repo,
    project: PathBuf,
    head: String,
    tree: String,
    jobs: Vec<String>,
}

fn case_from(
    mut repo: Repo,
    pipeline_file: &str,
    change: impl FnOnce(&Repo) -> Tested,
) -> Result<Case, Box<dyn Error>> {
    fs::create_dir_all(repo.root.join("ci"))?;
    fs::write(repo.root.join(".gitlab-ci.yml"), pipeline_file)?;
    for name in ["ci/checks.yml", "ci/child.yml", "ci/extra.yml"] {
        fs::write(repo.root.join(name), "job:\n  script:\n    - run\n")?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "pipeline"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    change(&repo)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "change"])?;
    let head = git(&repo.root, &["rev-parse", "HEAD"])?;
    let tree = git(&repo.root, &["rev-parse", "HEAD^{tree}"])?;
    let project = repo.root.clone();
    let out = hard_eng(&project, &["jobs", "--base", &repo.base])?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let value: Value = serde_json::from_slice(&out.stdout)?;
    let jobs = value["jobs"]
        .as_array()
        .ok_or("no jobs list")?
        .iter()
        .filter_map(|item| item["job"].as_str().map(str::to_owned))
        .collect();
    git(&repo.root, &["checkout", "-q", "--detach", &repo.base])?;
    Ok(Case {
        project,
        repo,
        head,
        tree,
        jobs,
    })
}

fn case(name: &str) -> Result<Case, Box<dyn Error>> {
    let case = case_from(repo(name, false)?, PIPELINE_FILE, |repo| {
        repo.append("packages/shared/src/money.ts", ADDITION)
    })?;
    assert!(case.jobs.len() >= 4, "{:?}", case.jobs);
    Ok(case)
}

fn host_of(job: &str) -> &'static str {
    if ["js-test", "changed-lines-covered", "test-rules"].contains(&job) {
        "verify"
    } else {
        "check"
    }
}

fn zip_of(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        writer.start_file(
            name,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )?;
        writer.write_all(bytes)?;
    }
    Ok(writer.finish()?.into_inner())
}

fn writer(job: u64) -> Value {
    json!({
        "type": "gitlab_job",
        "project": PROJECT,
        "pipeline": PIPELINE.to_string(),
        "job": job.to_string(),
    })
}

fn archive(case: &Case, host: &str, writer: &Value) -> Result<Vec<u8>, Box<dyn Error>> {
    zip_of(&records(case, host, writer, "hard-eng-records"))
}

fn records(case: &Case, host: &str, writer: &Value, folder: &str) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for name in case.jobs.iter().filter(|name| host_of(name) == host) {
        let record = json!({
            "kind": {"type": "check_job", "job": name},
            "writer": writer,
            "subject": {"tree": case.tree, "base": case.repo.base, "paths": []},
            "inputs": "key",
            "result": "success",
            "evidence": {"type": "tool_report", "path": "report"},
        });
        files.push((
            format!("{folder}/{}/{name}.json", case.tree),
            record.to_string().into_bytes(),
        ));
    }
    files
}

fn standard(case: &Case) -> Result<World, Box<dyn Error>> {
    let includes = vec![
        include("local", "/ci/checks.yml"),
        include("template", "Jobs/SAST.gitlab-ci.yml"),
    ];
    let head = &case.head;
    Ok(World {
        project: project(),
        requests: vec![request(head, &case.repo.base)],
        lint: BTreeMap::from([
            (head.clone(), lint(includes.clone())),
            (case.repo.base.clone(), lint(includes)),
        ]),
        listed: vec![json!({"id": PIPELINE, "sha": head, "ref": HEAD_REF})],
        pipelines: BTreeMap::from([(
            PIPELINE,
            pipeline(PIPELINE, head, "merge_request_event", HEAD_REF),
        )]),
        variables: (200, json!([])),
        variables_link: None,
        jobs: vec![
            job(CHECK_JOB, "check", head, PIPELINE, "success"),
            job(VERIFY_JOB, "verify", head, PIPELINE, "success"),
        ],
        jobs_link: None,
        artifacts: BTreeMap::from([
            (CHECK_JOB, archive(case, "check", &writer(CHECK_JOB))?),
            (VERIFY_JOB, archive(case, "verify", &writer(VERIFY_JOB))?),
        ]),
        redirect_host: None,
        status: None,
    })
}

struct Answer {
    code: Option<i32>,
    out: String,
    err: String,
}

fn command(case: &Case, address: &str) -> Result<std::process::Command, Box<dyn Error>> {
    let root = hard_eng::git::path_text(&case.project)?.to_owned();
    let mut command = program()?;
    command
        .args(["decide", "--repo", PROJECT, "--pr", "7", "--root", &root])
        .args(["--gitlab", address])
        .current_dir(&case.repo.root)
        .env_remove("GITLAB_CI")
        .env("GITLAB_TOKEN", TOKEN);
    Ok(command)
}

fn output(mut command: std::process::Command) -> Result<Answer, Box<dyn Error>> {
    let out = command.output()?;
    Ok(Answer {
        code: out.status.code(),
        out: text(&out.stdout),
        err: text(&out.stderr),
    })
}

fn ask(case: &Case, fake: &Fake) -> Result<Answer, Box<dyn Error>> {
    output(command(case, &format!("{}/gl/", fake.address()))?)
}

fn judged(case: &Case, world: World) -> Result<Answer, Box<dyn Error>> {
    ask(case, &start(world)?)
}

fn allows(answer: &Answer) {
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert!(
        answer
            .out
            .starts_with("hard-eng decide: allow merge request 7"),
        "{}",
        answer.out
    );
}

fn refused(answer: &Answer, word: &str) {
    assert_eq!(answer.code, Some(1), "{}{}", answer.out, answer.err);
    let wanted = format!("{word}: ");
    assert!(
        answer.err.lines().any(|line| line.starts_with(&wanted)),
        "{wanted:?} not in {}",
        answer.err
    );
}

fn told(answer: &Answer, words: &str) {
    assert_eq!(answer.code, Some(1), "{}{}", answer.out, answer.err);
    assert!(
        answer.err.contains(words),
        "{words:?} not in {}",
        answer.err
    );
}

fn paths(fake: &Fake) -> Vec<String> {
    fake.targets().into_iter().map(|call| call.target).collect()
}

#[test]
fn a_subgroup_project_with_matching_records_is_allowed() -> Tested {
    let case = case("gitlab-allow")?;
    let fake = start(standard(&case)?)?;
    allows(&ask(&case, &fake)?);
    for call in fake.targets() {
        let token = call.header("private-token");
        if call.target.starts_with("/blob/") {
            assert_eq!(token, None, "{call:?}");
        } else {
            assert!(call.target.starts_with(fake_gitlab::PREFIX), "{call:?}");
            assert_eq!(token.as_deref(), Some(TOKEN), "{call:?}");
        }
    }
    Ok(())
}

#[test]
fn a_record_of_the_whole_run_is_left_out_and_replaces_none() -> Tested {
    let case = case("gitlab-whole-records")?;
    let from = writer(CHECK_JOB);
    let own = records(&case, "check", &from, "hard-eng-records");
    let whole = records(&case, "check", &from, "hard-eng-records/whole");

    let mut world = standard(&case)?;
    world
        .artifacts
        .insert(CHECK_JOB, zip_of(&[own, whole.clone()].concat())?);
    allows(&judged(&case, world)?);

    let mut world = standard(&case)?;
    world.artifacts.insert(CHECK_JOB, zip_of(&whole)?);
    refused(&judged(&case, world)?, "no-record");
    Ok(())
}

#[test]
fn a_retried_check_job_with_its_own_record_is_allowed() -> Tested {
    let case = case("gitlab-retried")?;
    let mut world = standard(&case)?;
    world.jobs[0] = job(911, "check", &case.head, PIPELINE, "success");
    world
        .artifacts
        .insert(911, archive(&case, "check", &writer(911))?);
    allows(&judged(&case, world)?);
    Ok(())
}

#[test]
fn a_record_of_the_job_before_the_retry_is_refused() -> Tested {
    let case = case("gitlab-old-job")?;
    let mut world = standard(&case)?;
    world.jobs[0] = job(911, "check", &case.head, PIPELINE, "success");
    world
        .artifacts
        .insert(911, archive(&case, "check", &writer(CHECK_JOB))?);
    refused(&judged(&case, world)?, "older-attempt");
    Ok(())
}

#[test]
fn a_record_of_another_writer_is_refused() -> Tested {
    let case = case("gitlab-writer")?;
    let mut other_pipeline = writer(CHECK_JOB);
    other_pipeline["pipeline"] = json!("499");
    let mut other_project = writer(CHECK_JOB);
    other_project["project"] = json!("group/name");
    for (value, word) in [
        (json!({"type": "developer_machine"}), "forged-writer"),
        (
            json!({"type": "ci_run", "workflow": ".github/workflows/ci.yml", "run_id": "500", "attempt": 1}),
            "forged-writer",
        ),
        (other_project, "forged-writer"),
        (writer(999), "forged-writer"),
        (other_pipeline, "other-run"),
    ] {
        let mut world = standard(&case)?;
        world
            .artifacts
            .insert(CHECK_JOB, archive(&case, "check", &value)?);
        refused(&judged(&case, world)?, word);
    }
    Ok(())
}

#[test]
fn a_change_of_the_own_checks_is_left_to_a_person() -> Tested {
    let entry = r#"{"check": ".githooks/pre-commit", "why": "it reads the licences first", "minutes": 1, "caught": "one bad licence in May"}"#;
    for (name, before, after, is_left) in [
        ("gitlab-new-check", "", entry, true),
        ("gitlab-same-check", entry, entry, false),
    ] {
        let mut repo = repo(name, false)?;
        let file = repo.root.join("hard-eng.json");
        let plain = fs::read_to_string(&file)?;
        let with = |list: &str, more: &str| {
            plain.replacen('{', &format!("{{{more}\"own_checks\": [{list}], "), 1)
        };
        fs::create_dir_all(repo.root.join(".githooks"))?;
        fs::write(repo.root.join(".githooks/pre-commit"), "make licences\n")?;
        fs::write(&file, with(before, ""))?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-q", "-m", "checks"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        let changed = with(after, "\n");
        let case = case_from(repo, PIPELINE_FILE, |repo| {
            repo.append("packages/shared/src/money.ts", ADDITION)?;
            Ok(fs::write(&file, changed)?)
        })?;
        let answer = judged(&case, standard(&case)?)?;
        let is_told =
            answer.err.contains("workflow-changed") && answer.err.contains("hard-eng.json");
        assert_eq!(is_told, is_left, "{name}: {}", answer.err);
    }
    Ok(())
}

#[test]
fn a_changed_pipeline_file_or_local_include_goes_to_a_person() -> Tested {
    let files = [
        ".gitlab-ci.yml",
        "ci/checks.yml",
        "ci/child.yml",
        ".he/hard-eng.lock",
    ];
    for (number, file) in files.into_iter().enumerate() {
        let case = case_from(
            repo(&format!("gitlab-judge-{number}"), false)?,
            PIPELINE_FILE,
            |repo| {
                fs::create_dir_all(repo.root.join(".he"))?;
                let file = repo.root.join(file);
                let old = fs::read_to_string(&file).unwrap_or_default();
                Ok(fs::write(&file, old + "# changed\n")?)
            },
        )?;
        refused(&judged(&case, standard(&case)?)?, "workflow-changed");
    }
    Ok(())
}

#[test]
fn a_text_that_names_claude_is_refused_where_the_settings_turn_that_off() -> Tested {
    let case = case_from(repo("gitlab-names-claude", false)?, PIPELINE_FILE, |repo| {
        fs::create_dir_all(repo.root.join(".claude"))?;
        let off = "{\"attribution\": {\"pr\": \"\"}}\n";
        fs::write(repo.root.join(".claude/settings.json"), off)?;
        repo.append("packages/shared/src/money.ts", ADDITION)
    })?;
    let answer = judged(&case, standard(&case)?)?;
    assert!(!answer.err.contains("text-refused: "), "{}", answer.err);
    let mut world = standard(&case)?;
    world.requests[0]["description"] =
        json!("Adds it.\n\n_Generated by [Claude Code](https://claude.ai/code)_");
    refused(&judged(&case, world)?, "text-refused");
    Ok(())
}

#[test]
fn a_removed_file_that_only_the_base_includes_goes_to_a_person() -> Tested {
    let case = case_from(repo("gitlab-removed", false)?, PIPELINE_FILE, |repo| {
        Ok(fs::remove_file(repo.root.join("ci/extra.yml"))?)
    })?;
    let mut world = standard(&case)?;
    world.lint.insert(
        case.repo.base.clone(),
        lint(vec![include("local", "ci/extra.yml")]),
    );
    refused(&judged(&case, world)?, "workflow-changed");
    Ok(())
}

#[test]
fn an_include_from_elsewhere_or_with_a_rule_is_refused() -> Tested {
    let case = case("gitlab-elsewhere")?;
    let mut other_project = include("local", "ci/checks.yml");
    other_project["context_project"] = json!("group/other");
    let kinds = ["file", "remote", "component", "artifact", "new-word"];
    let entries = kinds
        .into_iter()
        .map(|kind| include(kind, "a.yml"))
        .chain([other_project, include("local", "ci/*.yml")]);
    for entry in entries {
        let mut world = standard(&case)?;
        world.lint.insert(case.head.clone(), lint(vec![entry]));
        refused(&judged(&case, world)?, "include-elsewhere");
    }
    for trigger in [
        "{project: group/other, file: a.yml}",
        "{remote: 'https://example.invalid/a.yml'}",
        "{artifact: a.yml, job: make}",
        "{new-word: a.yml}",
    ] {
        let mut world = standard(&case)?;
        let mut answer = lint(Vec::new());
        answer["merged_yaml"] = json!(format!(
            "check:\n  needs: []\nverify:\n  needs: []\nchild:\n  trigger:\n    include:\n    - {trigger}\n"
        ));
        world.lint.insert(case.head.clone(), answer);
        refused(&judged(&case, world)?, "include-elsewhere");
    }
    let mut world = standard(&case)?;
    let mut invalid = lint(Vec::new());
    invalid["valid"] = json!(false);
    invalid["errors"] = json!(["jobs config is missing"]);
    world.lint.insert(case.head.clone(), invalid);
    refused(&judged(&case, world)?, "config-invalid");
    let ruled = case_from(
        repo("gitlab-ruled", false)?,
        "include:\n  - local: ci/checks.yml\n    rules:\n      - if: $CI_PIPELINE_SOURCE == \"merge_request_event\"\n",
        |repo| repo.append("packages/shared/src/money.ts", ADDITION),
    )?;
    refused(&judged(&ruled, standard(&ruled)?)?, "include-elsewhere");
    Ok(())
}

#[test]
fn a_merged_configuration_that_weakens_a_host_job_is_refused() -> Tested {
    let case = case("gitlab-weakened")?;
    let verify = "verify:\n  needs: []\n  script:\n  - hard-eng verify\n";
    for (check, fault) in [
        (
            "check:\n  needs: []\n  variables:\n    BASH_ENV: ci/env.sh\n",
            "forbidden-variable",
        ),
        (
            "check:\n  needs: []\n  script:\n  - export A=1 PATH=ci/bin\n",
            "PATH",
        ),
        ("check:\n  script:\n  - hard-eng check\n", "job-input"),
        (
            "other:\n  script:\n  - run\n",
            "`check` is not in the pipeline",
        ),
    ] {
        let mut world = standard(&case)?;
        let mut answer = lint(Vec::new());
        answer["merged_yaml"] = json!(format!("{check}{verify}"));
        world.lint.insert(case.head.clone(), answer);
        let out = judged(&case, world)?;
        refused(&out, "pipeline-fault");
        told(&out, fault);
    }
    Ok(())
}

#[test]
fn a_project_whose_pipeline_file_is_elsewhere_is_refused() -> Tested {
    let case = case("gitlab-config")?;
    for path in ["ci/main.yml", ".gitlab-ci.yml@group/other"] {
        let mut world = standard(&case)?;
        world.project["ci_config_path"] = json!(path);
        refused(&judged(&case, world)?, "config-elsewhere");
    }
    for path in ["", ".gitlab-ci.yml"] {
        let mut world = standard(&case)?;
        world.project["ci_config_path"] = json!(path);
        allows(&judged(&case, world)?);
    }
    Ok(())
}

#[test]
fn a_merged_results_pipeline_is_refused_by_name() -> Tested {
    let case = case("gitlab-merged-results")?;
    for reference in ["refs/merge-requests/7/merge", "refs/merge-requests/7/train"] {
        let mut world = standard(&case)?;
        let merged = pipeline(PIPELINE, &case.repo.base, "merge_request_event", reference);
        world.pipelines.insert(PIPELINE, merged);
        refused(&judged(&case, world)?, "merged-results");
    }
    Ok(())
}

#[test]
fn a_branch_pipeline_of_the_same_commit_does_not_count() -> Tested {
    let case = case("gitlab-branch")?;
    let mut world = standard(&case)?;
    let branch = pipeline(PIPELINE, &case.head, "push", "task/change");
    world.pipelines.insert(PIPELINE, branch);
    refused(&judged(&case, world)?, "no-run");
    let mut world = standard(&case)?;
    world
        .listed
        .push(json!({"id": 600, "sha": case.head, "ref": "task/change"}));
    world
        .pipelines
        .insert(600, pipeline(600, &case.head, "push", "task/change"));
    allows(&judged(&case, world)?);
    Ok(())
}

#[test]
fn a_job_of_a_child_pipeline_does_not_count() -> Tested {
    let case = case("gitlab-child")?;
    let mut world = standard(&case)?;
    world.jobs[0] = job(CHECK_JOB, "check", &case.head, 501, "success");
    refused(&judged(&case, world)?, "job-missing");
    Ok(())
}

#[test]
fn only_one_successful_host_job_of_a_whole_list_counts() -> Tested {
    let case = case("gitlab-jobs")?;
    for (status, word) in [
        ("failed", "job-failed"),
        ("skipped", "job-skipped"),
        ("canceled", "job-cancelled"),
        ("manual", "job-not-finished"),
    ] {
        let mut world = standard(&case)?;
        world.jobs[0] = job(CHECK_JOB, "check", &case.head, PIPELINE, status);
        refused(&judged(&case, world)?, word);
    }
    let mut world = standard(&case)?;
    world
        .jobs
        .push(job(903, "check", &case.head, PIPELINE, "success"));
    refused(&judged(&case, world)?, "job-ambiguous");
    let mut world = standard(&case)?;
    world.jobs_link = Some("<http://127.0.0.1/next>; rel=\"next\"".into());
    told(&judged(&case, world)?, "not read in full");
    Ok(())
}

#[test]
fn a_pipeline_started_with_a_forbidden_variable_is_refused() -> Tested {
    let case = case("gitlab-variables")?;
    for name in [
        "HARD_ENG_X",
        "GITHUB_ACTIONS",
        "CI",
        "CI_PROJECT_PATH",
        "GITLAB_CI",
        "PATH",
        "HOME",
        "BASH_ENV",
        "ENV",
        "LD_PRELOAD",
        "SSL_CERT_DIR",
        "BUN_OPTIONS",
        "NODE_OPTIONS",
        "GIT_DIR",
        "XDG_DATA_HOME",
        "TMPDIR",
        "GIT_STRATEGY",
    ] {
        let mut world = standard(&case)?;
        world.variables = (200, json!([{"key": name, "value": "x"}]));
        refused(&judged(&case, world)?, "forbidden-variable");
    }
    for status in [403, 404] {
        let mut world = standard(&case)?;
        world.variables = (status, json!({}));
        refused(&judged(&case, world)?, "variables-unread");
    }
    let mut world = standard(&case)?;
    world.variables = (
        200,
        json!([{"key": "DEPLOY_TO", "value": "x"}, {"key": "CIRCLE", "value": "x"}]),
    );
    allows(&judged(&case, world)?);
    let mut world = standard(&case)?;
    world.variables_link = Some("<https://example.invalid/2>; rel=\"next\"".to_owned());
    told(&judged(&case, world)?, "not read in full");
    Ok(())
}

#[test]
fn a_fork_is_refused_before_its_files_are_read() -> Tested {
    let case = case("gitlab-fork")?;
    let mut world = standard(&case)?;
    world.requests[0]["source_project_id"] = json!(PROJECT_ID + 1);
    let fake = start(world)?;
    refused(&ask(&case, &fake)?, "fork");
    assert_eq!(paths(&fake).len(), 2, "{:?}", paths(&fake));
    Ok(())
}

#[test]
fn a_merge_request_that_is_closed_not_ready_or_moving_is_refused() -> Tested {
    let case = case("gitlab-state")?;
    let change = |edit: &dyn Fn(&mut Value)| {
        let mut value = request(&case.head, &case.repo.base);
        edit(&mut value);
        value
    };
    for (word, first) in [
        (
            "not-open",
            change(&|value| value["state"] = json!("merged")),
        ),
        (
            "not-ready",
            change(&|value| value["diff_refs"] = json!(null)),
        ),
        (
            "not-ready",
            change(&|value| value["diff_refs"]["head_sha"] = json!(case.repo.base)),
        ),
    ] {
        let mut world = standard(&case)?;
        world.requests = vec![first];
        refused(&judged(&case, world)?, word);
    }
    for (word, later) in [
        ("head-moved", request(&case.repo.base, &case.repo.base)),
        ("base-moved", request(&case.head, &case.head)),
    ] {
        let mut world = standard(&case)?;
        world.requests.push(later);
        refused(&judged(&case, world)?, word);
    }
    let mut world = standard(&case)?;
    world.project["path_with_namespace"] = json!("group/other");
    refused(&judged(&case, world)?, "other-repository");
    Ok(())
}

#[test]
fn the_token_never_reaches_the_redirect_host() -> Tested {
    let case = case("gitlab-redirect")?;
    let mut world = standard(&case)?;
    let blobs = world.artifacts.clone();
    let other = serve(move |seen, _| {
        seen.target
            .strip_prefix("/blob/")
            .and_then(|id| id.parse::<u64>().ok())
            .and_then(|id| blobs.get(&id))
            .map_or_else(Reply::missing, |bytes| Reply::bytes(bytes.clone()))
    })?;
    world.redirect_host = Some(other.address());
    allows(&judged(&case, world)?);
    assert_eq!(other.targets().len(), 2);
    for call in other.targets() {
        assert!(!call.request.contains(TOKEN), "{call:?}");
        assert_eq!(call.header("private-token"), None, "{call:?}");
    }
    let again = serve(|_, _| Reply::redirect("http://127.0.0.1:1/blob/1".into()))?;
    let mut world = standard(&case)?;
    world.redirect_host = Some(again.address());
    told(&judged(&case, world)?, "302");
    let mut world = standard(&case)?;
    world.redirect_host = Some("http://example.invalid".into());
    told(&judged(&case, world)?, "not https");
    Ok(())
}

#[test]
fn a_signed_out_token_is_told_as_such() -> Tested {
    let case = case("gitlab-signed-out")?;
    for (status, words) in [
        (401, "the token is not accepted"),
        (404, "no such project or the token may not see it"),
    ] {
        let mut world = standard(&case)?;
        world.status = Some(status);
        told(&judged(&case, world)?, words);
    }
    let fake = start(standard(&case)?)?;
    let mut unsigned = command(&case, &fake.address())?;
    unsigned.env_remove("GITLAB_TOKEN").env("CI_JOB_TOKEN", "x");
    told(&output(unsigned)?, "GITLAB_TOKEN is not set");
    assert!(fake.targets().is_empty());
    Ok(())
}

#[test]
fn an_address_that_is_not_https_and_a_command_without_gitlab_support_are_refused() -> Tested {
    let case = case("gitlab-words")?;
    for address in [
        "http://gitlab.example.invalid",
        "gitlab.example.invalid",
        "https://user:pw@gitlab.example.invalid",
        "https://gitlab.example.invalid/?a=1",
    ] {
        let answer = output(command(&case, address)?)?;
        assert_eq!(answer.code, Some(2), "{address} {}", answer.err);
        assert!(answer.err.contains("--gitlab"), "{address} {}", answer.err);
    }
    for words in [
        &["delivered", "--pr", "7"][..],
        &["batch", "--pr", "7", "--pr", "8"][..],
    ] {
        let mut args = words.to_vec();
        args.extend([
            "--repo",
            "owner/name",
            "--gitlab",
            "https://example.invalid",
        ]);
        let out = hard_eng(&case.repo.root, &args)?;
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            text(&out.stderr).contains("--gitlab is not a flag of"),
            "{}",
            text(&out.stderr)
        );
    }
    Ok(())
}

fn gitlab_env<'a>(head: &'a str, job: &'a str) -> [(&'a str, &'a str); 7] {
    [
        ("GITLAB_CI", "true"),
        ("GITHUB_ACTIONS", "false"),
        ("CI_PROJECT_PATH", PROJECT),
        ("CI_PIPELINE_ID", "500"),
        ("CI_JOB_ID", job),
        ("CI_JOB_NAME", "check"),
        ("CI_COMMIT_SHA", head),
    ]
}

fn collect(root: &Path, dir: &Path, into: &mut Vec<(String, Vec<u8>)>) -> Tested {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(root, &path, into)?;
        } else {
            let name = hard_eng::git::path_text(path.strip_prefix(root)?)?.to_owned();
            into.push((name, fs::read(&path)?));
        }
    }
    Ok(())
}

#[test]
fn records_that_the_real_commands_write_in_gitlab_pass() -> Tested {
    let case = case_from(ready("gitlab-real")?, PIPELINE_FILE, |repo| {
        Ok(fs::write(
            repo.root.join("SUPPORT.md"),
            "words, not code\n",
        )?)
    })?;
    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    for (command, id) in [("check", CHECK_JOB), ("verify", VERIFY_JOB)] {
        let job = id.to_string();
        let out = case
            .repo
            .run_with_env(command, &gitlab_env(&case.head, &job))?;
        assert!(
            out.status.success(),
            "{}{}",
            text(&out.stdout),
            text(&out.stderr)
        );
    }
    let tree = case.repo.records.clone();
    let mut files = Vec::new();
    collect(&tree, &tree, &mut files)?;
    let mut world = standard(&case)?;
    for id in [CHECK_JOB, VERIFY_JOB] {
        world.artifacts.insert(id, zip_of(&files)?);
    }
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    allows(&judged(&case, world)?);
    Ok(())
}

/// One runner: an empty home and a new checkout of the head, with only the cache of the last job.
struct Runner<'a> {
    case: &'a Case,
    home: PathBuf,
}

/// Stands for the fetched program: it installs Bun alone, because no test downloads the other tools.
/// What `downloaded` left comes in with that install, as from a download.
const PROGRAM: &str = r#"#!/bin/sh
if [ "$1 $2" = "tools install" ]; then
  tools="$HOME/.local/share/hard-eng/tools"
  if [ -d "$HOME/download" ]; then mkdir -p "$tools" && cp -R "$HOME/download/." "$tools" && rm -rf "$HOME/download"; fi
  exec "$REAL" tools install bun
fi
exec "$REAL" "$@"
"#;

/// The jobs that install gives a project with a lock file. The test program stands for each build.
fn written(repo: &Repo) -> Result<String, Box<dyn Error>> {
    let sha = program_sha()?;
    let lines: String = ["linux-x64", "darwin-arm64"]
        .map(|name| format!("{name} {sha} {sha} https://example.invalid/hard-eng.gz\n"))
        .concat();
    fs::create_dir_all(repo.root.join(".he"))?;
    fs::write(
        repo.root.join(".he/hard-eng.lock"),
        format!("hard-eng-lock 1\n{lines}"),
    )?;
    fs::write(repo.root.join(".gitlab-ci.yml"), "")?;
    fs::write(
        repo.root.join("hard-eng.json"),
        "{\"schema_version\": 1, \"base_branch\": \"main\"}\n",
    )?;
    let out = hard_eng(&repo.root, &["install"])?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    Ok(fs::read_to_string(repo.root.join(".he/gitlab-ci.yml"))?)
}

fn program_sha() -> Result<String, Box<dyn Error>> {
    let bytes = fs::read(env!("CARGO_BIN_EXE_hard-eng"))?;
    Ok(hard_eng::tools::sha256_hex(&bytes))
}

fn job_case(name: &str) -> Result<(Case, String), Box<dyn Error>> {
    let repo = ready(name)?;
    let pipeline_text = written(&repo)?;
    let own = fs::read_to_string(repo.root.join(".gitlab-ci.yml"))?;
    let case = case_from(repo, &own, |repo| {
        Ok(fs::write(
            repo.root.join("SUPPORT.md"),
            "words, not code\n",
        )?)
    })?;
    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    Ok((case, pipeline_text))
}

impl Runner<'_> {
    fn new<'a>(case: &'a Case, name: &str) -> Result<Runner<'a>, Box<dyn Error>> {
        let home = case.repo.root.with_file_name(name);
        let folder = home
            .join(".local/share/hard-eng/programs")
            .join(program_sha()?);
        fs::create_dir_all(&folder)?;
        let program = folder.join("hard-eng");
        fs::write(&program, PROGRAM)?;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
        Ok(Runner { case, home })
    }

    /// Runs the lines of the job as a GitLab runner does.
    fn job(&self, pipeline_text: &str, name: &str, id: u64) -> Result<Answer, Box<dyn Error>> {
        let mut top: yaml_serde::Value = yaml_serde::from_str(pipeline_text)?;
        top.apply_merge()?;
        let lines = |key: &str| -> Result<String, Box<dyn Error>> {
            let list = top[name][key].as_sequence().ok_or("no lines")?;
            let lines: Vec<&str> = list.iter().filter_map(|line| line.as_str()).collect();
            assert_eq!(lines.len(), list.len());
            Ok(lines.join("\n"))
        };
        let shell = |script: String| -> Result<Answer, Box<dyn Error>> {
            let mut command = std::process::Command::new("bash");
            command
                .args(["-e", "-c", &script])
                .current_dir(&self.case.repo.root)
                .env_clear()
                .env("PATH", std::env::var_os("PATH").ok_or("no PATH")?)
                .env("HOME", &self.home)
                .env("REAL", env!("CARGO_BIN_EXE_hard-eng"))
                .env(command::SCANNERS.0, command::SCANNERS.1)
                .env("HTTPS_PROXY", "http://127.0.0.1:1")
                .env("CI", "true")
                .env("CI_PROJECT_DIR", &self.case.repo.root)
                .env("CI_PIPELINE_SOURCE", "merge_request_event")
                .env("CI_MERGE_REQUEST_DIFF_BASE_SHA", &self.case.repo.base)
                .envs(gitlab_env(&self.case.head, &id.to_string()));
            output(command)
        };
        // A runner removes what the job before it left in the checkout, and keeps the cache.
        let records = self.case.repo.root.join("hard-eng-records");
        if records.exists() {
            fs::remove_dir_all(records)?;
        }
        for key in ["before_script", "after_script"] {
            assert_eq!(lines(key)?, "");
        }
        // The host stores the folder of a job that has one, and gives it to the next job.
        let (cache, store) = (
            self.case.repo.root.join(".hard-eng-cache"),
            store_of(self.case),
        );
        if store.exists() {
            copied(&store, &cache)?;
        }
        let answer = shell(lines("script")?)?;
        if cache.exists() {
            if store.exists() {
                fs::remove_dir_all(&store)?;
            }
            fs::rename(&cache, &store)?;
        }
        Ok(answer)
    }

    /// What the first install of this runner finds on the network.
    fn downloaded(&self) -> Tested {
        let tools = self.home.join("download");
        fs::create_dir_all(&tools)?;
        // No hard links: the job copies its cache over these files, and would write into the shared ones.
        copied(&command::bun_dir()?, &tools)
    }
}

fn store_of(case: &Case) -> PathBuf {
    case.repo.root.with_file_name("cache")
}

fn copied(from: &Path, to: &Path) -> Tested {
    let mut copy = std::process::Command::new("cp");
    copy.arg("-R").arg(from).arg(to);
    let copied = output(copy)?;
    assert_eq!(copied.code, Some(0), "{}", copied.err);
    Ok(())
}

/// The records that the job left in the project, as GitLab packs them.
fn packed(case: &Case) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut files = Vec::new();
    collect(
        &case.repo.root,
        &case.repo.root.join("hard-eng-records"),
        &mut files,
    )?;
    fs::remove_dir_all(case.repo.root.join("hard-eng-records"))?;
    zip_of(&files)
}

#[test]
fn the_written_jobs_of_a_change_of_documents_leave_records_that_pass() -> Tested {
    let (case, pipeline_text) = job_case("gitlab-written")?;
    let mut archives = BTreeMap::new();
    for (name, id) in [("check", CHECK_JOB), ("verify", VERIFY_JOB)] {
        let runner = Runner::new(&case, &format!("home-{name}"))?;
        runner.downloaded()?;
        let answer = runner.job(&pipeline_text, name, id)?;
        assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
        archives.insert(id, packed(&case)?);
    }
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    let mut world = standard(&case)?;
    world.artifacts = archives;
    for answer in world.lint.values_mut() {
        answer["merged_yaml"] = json!(pipeline_text);
        answer["includes"] = json!([]);
    }
    allows(&judged(&case, world)?);
    Ok(())
}

#[test]
fn a_second_job_takes_the_tools_from_the_cache_and_no_changed_byte_is_started() -> Tested {
    let (case, pipeline_text) = job_case("gitlab-cache")?;
    let cache = store_of(&case);
    let first = Runner::new(&case, "first")?;
    first.downloaded()?;
    let answer = first.job(&pipeline_text, "check", CHECK_JOB)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    let kept: Vec<_> = fs::read_dir(&cache)?
        .map(|entry| Ok(entry?.file_name()))
        .collect::<Result<_, std::io::Error>>()?;
    assert_eq!(kept, ["tools"], "only the checked tools are cached");

    let second = Runner::new(&case, "second")?;
    let answer = second.job(&pipeline_text, "check", CHECK_JOB)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert!(answer.out.contains("already installed"), "{}", answer.out);

    let mut versions = fs::read_dir(cache.join("tools/bun"))?.filter_map(Result::ok);
    // The mark of the last use lies beside the version.
    let version = versions.find(|entry| entry.path().is_dir());
    let binary = version.ok_or("no bun in the cache")?.path().join("bun");
    let mut bytes = fs::read(&binary)?;
    *bytes.last_mut().ok_or("an empty program")? ^= 1;
    fs::remove_file(&binary)?;
    fs::write(&binary, bytes)?;
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755))?;
    let third = Runner::new(&case, "third")?;
    let answer = third.job(&pipeline_text, "check", CHECK_JOB)?;
    assert_ne!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    told_of(&answer, "the download of https://github.com/");
    for name in ["first", "second", "third", "cache"] {
        fs::remove_dir_all(case.repo.root.with_file_name(name))?;
    }
    Ok(())
}

fn told_of(answer: &Answer, words: &str) {
    assert!(
        answer.err.contains(words),
        "{words:?} not in {}{}",
        answer.out,
        answer.err
    );
}

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn a_gitlab_job_writes_its_project_pipeline_and_job() -> Tested {
    let repo = ready("gitlab-origin")?;
    repo.append("packages/shared/src/money.ts", ADDITION)?;
    let out = repo.run_with_env("check", &gitlab_env(COMMIT, "901"))?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let records = repo.records(&["js-types"])?;
    let written = records.get("js-types").ok_or("no record")?;
    assert_eq!(
        serde_json::to_value(&written.writer)?,
        writer(CHECK_JOB),
        "{written:?}"
    );
    let out = repo.run("check")?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    Ok(())
}

#[test]
fn a_gitlab_job_with_a_wrong_variable_writes_no_record() -> Tested {
    let repo = repo("gitlab-wrong", false)?;
    for (name, value) in [
        ("GITHUB_ACTIONS", "true"),
        ("GITLAB_CI", "1"),
        ("CI_PROJECT_PATH", "name"),
        ("CI_PIPELINE_ID", "007"),
        ("CI_JOB_ID", ""),
        ("CI_JOB_NAME", ""),
        ("CI_COMMIT_SHA", "abc"),
    ] {
        let env: Vec<(&str, &str)> = gitlab_env(COMMIT, "901")
            .into_iter()
            .map(|(key, good)| (key, if key == name { value } else { good }))
            .collect();
        let out = repo.run_with_env("check", &env)?;
        let errors = text(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{name} {value:?}: {errors}");
        assert!(errors.contains(name), "{name} {value:?}: {errors}");
        assert!(!repo.records.exists(), "{name} {value:?}");
    }
    Ok(())
}

#[test]
fn a_condition_that_a_merge_key_brings_is_refused() -> Tested {
    let rules = "rules: [{if: $CI_MERGE_REQUEST_ID}]";
    for (name, file) in [
        (
            "gitlab-merged-rule",
            format!(".r: &r {{{rules}}}\ninclude: [{{<<: *r, local: ci/checks.yml}}]\n"),
        ),
        (
            "gitlab-merged-include",
            format!(".r: &r {{include: [{{local: ci/checks.yml, {rules}}}]}}\n<<: *r\n"),
        ),
        (
            "gitlab-merged-nothing",
            "include: [{<<: nothing, local: ci/checks.yml}]\n".to_owned(),
        ),
    ] {
        let case = case_from(repo(name, false)?, &file, |repo| {
            repo.append("packages/shared/src/money.ts", ADDITION)
        })?;
        refused(&judged(&case, standard(&case)?)?, "include-elsewhere");
    }
    Ok(())
}

#[test]
fn extends_that_gitlab_has_applied_is_accepted() -> Tested {
    let case = case("gitlab-extends")?;
    let mut world = standard(&case)?;
    let mut answer = lint(vec![include("local", "ci/checks.yml")]);
    let merged = fake_gitlab::MERGED_YAML.replace("check:\n", "check:\n  extends: .base\n");
    answer["merged_yaml"] = json!(merged);
    world.lint.insert(case.head.clone(), answer);
    allows(&judged(&case, world)?);
    Ok(())
}

#[test]
fn an_empty_value_in_an_include_is_no_condition_and_no_source() -> Tested {
    for (name, file) in [
        ("gitlab-empty-include", "include:\n"),
        (
            "gitlab-empty-rules",
            "include:\n  - local: ci/checks.yml\n    rules:\n",
        ),
    ] {
        let case = case_from(repo(name, false)?, file, |repo| {
            repo.append("packages/shared/src/money.ts", ADDITION)
        })?;
        allows(&judged(&case, standard(&case)?)?);
    }
    let case = case("gitlab-empty-trigger")?;
    for trigger in [
        "include:\n",
        "include:\n    - {local: ci/child.yml, template: , artifact: }\n",
    ] {
        let mut world = standard(&case)?;
        let mut answer = lint(Vec::new());
        let child = format!("other:\n  trigger:\n    {trigger}");
        answer["merged_yaml"] = json!(format!("{}{child}", fake_gitlab::MERGED_YAML));
        world.lint.insert(case.head.clone(), answer);
        allows(&judged(&case, world)?);
    }
    Ok(())
}

#[test]
fn a_proxy_of_the_environment_gets_nothing_that_goes_to_this_machine() -> Tested {
    let case = case("gitlab-proxy")?;
    let fake = start(standard(&case)?)?;
    let proxy = serve(|_, _| Reply::missing())?;
    let mut command = command(&case, &format!("{}/gl/", fake.address()))?;
    for name in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY"] {
        command
            .env(name, proxy.address())
            .env(name.to_lowercase(), proxy.address());
    }
    command.env("NO_PROXY", "").env("no_proxy", "");
    let answer = output(command)?;
    assert_eq!(proxy.targets().len(), 0, "{:?}", proxy.targets());
    allows(&answer);
    Ok(())
}
