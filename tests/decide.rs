mod archives;
mod bump;
mod decide_checks;
mod fake_host;
mod isolated;
mod reviewed;
mod scratch;
mod ws;

use bump::bump;
use fake_host::{Fake, Reply, serve};
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use reviewed::reviewed;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::{Cursor, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use ws::{Repo, git, hard_eng, program, ready, repo, text};

const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const WORKFLOW: &str = ".github/workflows/ci.yml";
const REPO: &str = "owner/name";
const RUN: u64 = 100;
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
    folder: &str,
    change: impl FnOnce(&Repo) -> Result<(), Box<dyn Error>>,
) -> Result<Case, Box<dyn Error>> {
    fs::create_dir_all(repo.root.join(".github/workflows"))?;
    fs::write(repo.root.join(WORKFLOW), "name: ci\non:\n  pull_request:\n")?;
    git(&repo.root, &["add", WORKFLOW])?;
    git(&repo.root, &["commit", "-q", "-m", "workflow"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    change(&repo)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "change"])?;
    let head = git(&repo.root, &["rev-parse", "HEAD"])?;
    let tree = git(&repo.root, &["rev-parse", "HEAD^{tree}"])?;
    let project = repo.root.join(folder);
    let jobs = job_names_in(&project, &repo.base)?;
    Ok(Case {
        project,
        repo,
        head,
        tree,
        jobs,
    })
}

const MUST_FIX: &str = r#"[{"place":{"file":"packages/shared/src/more.ts","line":1},"kind":"must_fix","claim":"The number is wrong.","trigger":"Every call.","remedy":"Use 2."}]"#;

impl Case {
    fn review(&self, findings: &str) -> Result<(), Box<dyn Error>> {
        let root = &self.repo.root;
        reviewed(program()?, root, &self.repo.base, &self.head, findings)
    }

    /// The same pull request after one more commit on its head.
    fn with_commit(mut self, words: &[&str]) -> Result<Case, Box<dyn Error>> {
        let root = &self.repo.root;
        git(root, &["checkout", "-q", "--detach", &self.head])?;
        git(root, &["add", "-A"])?;
        git(root, &[&["commit", "-q"], words].concat())?;
        self.head = git(root, &["rev-parse", "HEAD"])?;
        self.tree = git(root, &["rev-parse", "HEAD^{tree}"])?;
        git(root, &["checkout", "-q", "--detach", &self.repo.base])?;
        Ok(self)
    }

    /// Runs the commands that the refusal prints, word for word, from a folder outside the repository.
    fn follow(&self, line: &str) -> Result<String, Box<dyn Error>> {
        let (_, step) = line.split_once("Next step: ").ok_or("no next step")?;
        let binary = std::path::Path::new(env!("CARGO_BIN_EXE_hard-eng"));
        let folder = hard_eng::git::path_text(binary.parent().ok_or("no folder")?)?;
        let path = format!("{folder}:{}", std::env::var("PATH")?);
        let mut told = String::new();
        for command in step.split('`').skip(1).step_by(2) {
            let mut shell = std::process::Command::new("sh");
            for (name, value) in program()?.get_envs() {
                match value {
                    Some(value) => shell.env(name, value),
                    None => shell.env_remove(name),
                };
            }
            let out = shell
                .args(["-c", command])
                .env("PATH", &path)
                .current_dir(self.repo.root.parent().ok_or("no parent")?)
                .output()?;
            told.push_str(&format!(
                "{command}\n{}{}",
                text(&out.stdout),
                text(&out.stderr)
            ));
        }
        Ok(told)
    }
}

impl Answer {
    fn line(&self, word: &str) -> Result<&str, Box<dyn Error>> {
        assert_eq!(self.code, Some(1), "{}{}", self.out, self.err);
        let mut lines = self.err.lines().filter(|line| line.starts_with(word));
        let line = lines
            .next()
            .ok_or_else(|| format!("no {word}: {}", self.err))?;
        assert_eq!(lines.next(), None);
        Ok(line)
    }

    fn allows(&self, words: &str) {
        assert_eq!(self.code, Some(0), "{}{}", self.out, self.err);
        assert!(
            self.out.starts_with("hard-eng decide: allow"),
            "{}",
            self.out
        );
        assert!(self.out.contains(words), "{words:?} not in {}", self.out);
    }
}

/// A plan at the top of the repository, with a row that asks for no run.
fn planned(repo: &Repo) -> Result<(), Box<dyn Error>> {
    let row = json!({"kind": "test", "file": "packages/shared/src/text.test.ts", "test": "a title becomes a slug"});
    write_all(repo, &[("features/more/criteria.json", &criteria(&row))])
}

/// A pull request that adds a source file, so it needs a review.
fn unread(name: &str) -> Result<Case, Box<dyn Error>> {
    let case = case_from(repo(name, false)?, "", |repo| {
        planned(repo)?;
        Ok(fs::write(
            repo.root.join("packages/shared/src/more.ts"),
            "export const more = 1;\n",
        )?)
    })?;
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    Ok(case)
}

fn judged(case: &Case) -> Result<Answer, Box<dyn Error>> {
    ask(case, &start(standard(case)?)?, &[])
}

fn case(name: &str) -> Result<Case, Box<dyn Error>> {
    let case = case_from(repo(name, false)?, "", |repo| {
        repo.append("packages/shared/src/money.ts", ADDITION)
    })?;
    let base = case.repo.base.clone();
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    assert!(case.jobs.len() >= 4, "{:?}", case.jobs);
    Ok(case)
}

#[test]
fn a_request_that_names_claude_is_refused_where_the_settings_turn_that_off()
-> Result<(), Box<dyn Error>> {
    const FOOTER: &str =
        "Adds it.\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)";
    let case_with = |name: &str, settings: &'static str, message: &'static str| {
        let case = case_from(repo(name, false)?, "", |repo| {
            fs::create_dir_all(repo.root.join(".claude"))?;
            fs::write(repo.root.join(".claude/settings.json"), settings)?;
            git(&repo.root, &["add", "-A"])?;
            git(&repo.root, &["commit", "-q", "-m", message])?;
            repo.append("packages/shared/src/money.ts", ADDITION)
        })?;
        let base = case.repo.base.clone();
        git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
        Ok::<_, Box<dyn Error>>(case)
    };
    let told = |case: &Case, body: &str| {
        let mut world = standard(case)?;
        world.pulls[0]["body"] = json!(body);
        ask(case, &start(world)?, &[])
    };
    let unnamed = |answer: &Answer| {
        assert!(!answer.err.contains("text-refused: "), "{}", answer.err);
        assert!(answer.err.contains("review-missing"), "{}", answer.err);
    };
    let off = "{\"attribution\": {\"commit\": \"\", \"pr\": \"\"}}\n";
    let case = case_with("decide-names-claude", off, "settings")?;
    refused(&told(&case, FOOTER)?, "text-refused", None);
    let answer = told(&case, &["", "Users", "annelise", "shop"].join("/"))?;
    refused(&answer, "text-refused", None);
    unnamed(&told(&case, "Adds no `Generated with [Claude Code](x)`.")?);
    let own = "{\"attribution\": {\"commit\": \"By the team\"}}\n";
    let case = case_with("decide-names-claude-own", own, "settings")?;
    unnamed(&told(&case, FOOTER)?);
    let trailer = "settings\n\nCo-Authored-By: Claude <noreply@anthropic.com>";
    let case = case_with("decide-names-claude-commit", off, trailer)?;
    refused(&told(&case, "Adds it.")?, "text-refused", None);
    Ok(())
}

fn pull(head: &str, base: &str) -> Value {
    json!({
        "state": "open",
        "mergeable_state": "clean",
        "head": {"sha": head, "repo": {"full_name": REPO}},
        "base": {"sha": base, "repo": {"full_name": REPO}},
    })
}

fn run_json(head: &str, attempt: u32, status: &str) -> Value {
    json!({
        "id": RUN,
        "path": WORKFLOW,
        "head_sha": head,
        "event": "pull_request",
        "run_attempt": attempt,
        "status": status,
        "conclusion": "success",
        "run_started_at": at(0),
        "updated_at": at(5),
        "head_repository": {"full_name": REPO},
        "pull_requests": [run_pull(7, "develop", head)],
    })
}

fn run_pull(number: u64, base: &str, head: &str) -> Value {
    json!({
        "number": number,
        "head": {"ref": "work", "sha": head},
        "base": {"ref": base, "sha": head},
    })
}

fn job_json(name: &str, head: &str, attempt: u32, conclusion: &str) -> Value {
    json!({
        "name": name,
        "head_sha": head,
        "run_attempt": attempt,
        "status": "completed",
        "conclusion": conclusion,
        "started_at": at(0),
        "completed_at": at(5),
    })
}

fn record(job: &str, tree: &str, base: &str, writer: Writer, result: Outcome) -> Record {
    Record {
        kind: Kind::CheckJob { job: job.into() },
        writer,
        subject: Subject {
            tree: tree.into(),
            base: base.into(),
            paths: vec!["packages/shared/src/money.ts".into()],
        },
        inputs: "key".into(),
        result,
        evidence: Evidence::ToolReport {
            path: "report".into(),
        },
    }
}

fn ci_writer(run: u64, attempt: u32) -> Writer {
    Writer::CiRun {
        workflow: WORKFLOW.into(),
        run_id: run.to_string(),
        attempt,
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

struct World {
    pulls: Vec<Value>,
    runs: Vec<Value>,
    runs_later: Option<Vec<Value>>,
    /// The finished runs of all commits.
    recent: Vec<Value>,
    /// The jobs of one attempt of a run, for the runs that a test times.
    timed: BTreeMap<(u64, u64), Vec<Value>>,
    runs_link: Option<&'static str>,
    attempt: u32,
    jobs: Vec<Value>,
    artifacts: Vec<Value>,
    blobs: BTreeMap<u64, Vec<u8>>,
    /// The check suites and the states of other services.
    outside: (Value, Value),
    /// The check suites once the runs were read again.
    suites_later: Option<Value>,
}

const HOSTS: [&str; 2] = ["check", "verify"];

fn host_of(job: &str) -> &'static str {
    let of_verify = [
        "js-test",
        "changed-lines-covered",
        "test-rules",
        "dart-test",
        "dart-lines-covered",
        "screens",
    ];
    if of_verify.contains(&job) {
        "verify"
    } else {
        "check"
    }
}

fn artifact_json(id: u64, host: &str, run: u64, head: &str, expired: bool) -> Value {
    artifact_for(id, host, 1, run, head, expired)
}

fn artifact_for(id: u64, host: &str, attempt: u32, run: u64, head: &str, expired: bool) -> Value {
    json!({
        "id": id,
        "name": format!("records-{host}-{attempt}"),
        "expired": expired,
        "workflow_run": {"id": run, "head_sha": head},
    })
}

fn host_archive(
    case: &Case,
    host: &str,
    writer: &Writer,
    base: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut files = Vec::new();
    for job in case.jobs.iter().filter(|job| host_of(job) == host) {
        let body = record(job, &case.tree, base, writer.clone(), Outcome::Success).to_json()?;
        files.push((format!("{}/{job}.json", case.tree), body.into_bytes()));
    }
    zip_of(&files)
}

fn standard(case: &Case) -> Result<World, Box<dyn Error>> {
    let mut world = World {
        pulls: vec![pull(&case.head, &case.repo.base)],
        runs: vec![run_json(&case.head, 1, "completed")],
        runs_later: None,
        recent: Vec::new(),
        timed: BTreeMap::new(),
        runs_link: None,
        attempt: 1,
        jobs: Vec::new(),
        artifacts: Vec::new(),
        blobs: BTreeMap::new(),
        outside: (json!([]), json!([])),
        suites_later: None,
    };
    for (number, host) in HOSTS.iter().enumerate() {
        let id = 1000 + number as u64;
        world.jobs.push(job_json(host, &case.head, 1, "success"));
        world
            .artifacts
            .push(artifact_json(id, host, RUN, &case.head, false));
        world.blobs.insert(
            id,
            host_archive(case, host, &ci_writer(RUN, 1), &case.repo.base)?,
        );
    }
    Ok(world)
}

fn archive(case: &Case, job: &str, writer: Writer) -> Result<Vec<u8>, Box<dyn Error>> {
    archive_with(
        case,
        job,
        writer,
        &case.tree,
        &case.repo.base,
        Outcome::Success,
    )
}

fn archive_with(
    case: &Case,
    job: &str,
    writer: Writer,
    tree: &str,
    base: &str,
    result: Outcome,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let body = record(job, tree, base, writer, result).to_json()?;
    zip_of(&[(format!("{}/{job}.json", case.tree), body.into_bytes())])
}

/// The host gives 100 jobs at once and names the next page.
fn page_of(jobs: &[Value], target: &str) -> Reply {
    let page = target.split("&page=").nth(1);
    let page = page.and_then(|page| page.parse().ok()).unwrap_or(1);
    let some: Vec<&Value> = jobs.iter().skip((page - 1) * 100).take(100).collect();
    let next = "<http://127.0.0.1/next>; rel=\"next\"".to_owned();
    Reply {
        links: (jobs.len() > page * 100)
            .then_some(next)
            .into_iter()
            .collect(),
        ..Reply::json(&json!({"total_count": jobs.len(), "jobs": some}))
    }
}

fn route(world: &World, counts: &(AtomicUsize, AtomicUsize), target: &str, port: u16) -> Reply {
    let count = &counts.0;
    let path = target.split('?').next().unwrap_or(target);
    let prefix = format!("/repos/{REPO}");
    let Some(rest) = path.strip_prefix(&prefix) else {
        return match path
            .strip_prefix("/blob/")
            .and_then(|id| id.parse::<u64>().ok())
        {
            Some(id) => world
                .blobs
                .get(&id)
                .map_or_else(Reply::missing, |bytes| Reply::bytes(bytes.clone())),
            None => Reply::missing(),
        };
    };
    let jobs_path = format!("/actions/runs/{RUN}/attempts/{}/jobs", world.attempt);
    if rest == "/pulls/7" {
        let at = count
            .fetch_add(1, Ordering::SeqCst)
            .min(world.pulls.len() - 1);
        return Reply::json(&world.pulls[at]);
    }
    if rest == "/actions/runs" && target.contains("status=success") {
        return Reply::json(
            &json!({"total_count": world.recent.len(), "workflow_runs": world.recent}),
        );
    }
    if rest == "/actions/runs" {
        let later = counts.1.fetch_add(1, Ordering::SeqCst) > 0;
        let runs = match (&world.runs_later, later) {
            (Some(next), true) => next,
            _ => &world.runs,
        };
        return Reply {
            links: world
                .runs_link
                .iter()
                .map(|link| (*link).to_owned())
                .collect(),
            ..Reply::json(&json!({"total_count": runs.len(), "workflow_runs": runs}))
        };
    }
    let timed = (world.timed.iter())
        .find(|((run, attempt), _)| rest == format!("/actions/runs/{run}/attempts/{attempt}/jobs"));
    if let Some((_, jobs)) = timed {
        return page_of(jobs, target);
    }
    if rest == jobs_path {
        return page_of(&world.jobs, target);
    }
    if rest == format!("/actions/runs/{RUN}/artifacts") {
        return Reply::json(
            &json!({"total_count": world.artifacts.len(), "artifacts": world.artifacts}),
        );
    }
    if rest.starts_with("/commits/") {
        let (suites, states) = &world.outside;
        let later = world.suites_later.as_ref();
        let suites = later
            .filter(|_| counts.1.load(Ordering::SeqCst) > 1)
            .unwrap_or(suites);
        let count = |list: &Value| list.as_array().map(Vec::len);
        return Reply::json(&if rest.ends_with("/status") {
            json!({"total_count": count(states), "statuses": states})
        } else {
            json!({"total_count": count(suites), "check_suites": suites})
        });
    }
    if let Some(id) = rest
        .strip_prefix("/actions/artifacts/")
        .and_then(|tail| tail.strip_suffix("/zip"))
    {
        return Reply::redirect(format!("http://127.0.0.1:{port}/blob/{id}"));
    }
    Reply::missing()
}

fn start(world: World) -> Result<Fake, Box<dyn Error>> {
    let counts = (AtomicUsize::new(0), AtomicUsize::new(0));
    Ok(serve(move |seen, port| {
        route(&world, &counts, &seen.target, port)
    })?)
}

struct Answer {
    code: Option<i32>,
    out: String,
    err: String,
}

fn ask(case: &Case, fake: &Fake, extra: &[&str]) -> Result<Answer, Box<dyn Error>> {
    ask_env(case, fake, extra, &[])
}

fn ask_env(
    case: &Case,
    fake: &Fake,
    extra: &[&str],
    env: &[(&str, &str)],
) -> Result<Answer, Box<dyn Error>> {
    let root = hard_eng::git::path_text(&case.project)?.to_owned();
    let mut command = program()?;
    command
        .args(["decide", "--repo", REPO, "--pr", "7", "--root", &root])
        .args(extra)
        .current_dir(&case.repo.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .env("GITHUB_TOKEN", "test-token")
        .envs(env.iter().copied());
    let out = command.output()?;
    Ok(Answer {
        code: out.status.code(),
        out: text(&out.stdout),
        err: text(&out.stderr),
    })
}

fn refused(answer: &Answer, word: &str, job: Option<&str>) {
    assert_eq!(answer.code, Some(1), "{}{}", answer.out, answer.err);
    let wanted = job.map_or_else(
        || format!("{word}: "),
        |name| format!("{word}: job {name}: "),
    );
    assert!(
        answer.err.lines().any(|line| line.starts_with(&wanted)),
        "{wanted:?} not in {}",
        answer.err
    );
}

#[test]
fn a_run_that_the_host_witnesses_with_matching_records_is_allowed() -> Result<(), Box<dyn Error>> {
    let case = case("decide-allow")?;
    let fake = start(standard(&case)?)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert!(
        answer.out.starts_with("hard-eng decide: allow"),
        "{}",
        answer.out
    );
    let seen = fake.targets();
    assert!(seen.len() >= 5, "{seen:?}");
    for call in &seen {
        if call.target.starts_with("/blob/") {
            assert_eq!(call.authorization, None, "{call:?}");
        } else {
            assert_eq!(
                call.authorization.as_deref(),
                Some("Bearer test-token"),
                "{call:?}"
            );
        }
    }
    let paths: Vec<&str> = seen
        .iter()
        .map(|call| call.target.split('?').next().unwrap_or(""))
        .collect();
    for wanted in [
        "/repos/owner/name/pulls/7",
        "/repos/owner/name/actions/runs",
        "/repos/owner/name/actions/runs/100/attempts/1/jobs",
        "/repos/owner/name/actions/runs/100/artifacts",
        "/repos/owner/name/actions/artifacts/1000/zip",
    ] {
        assert!(paths.contains(&wanted), "{wanted} not in {paths:?}");
    }
    assert_eq!(
        paths
            .iter()
            .filter(|path| **path == "/repos/owner/name/pulls/7")
            .count(),
        2
    );
    Ok(())
}

/// Stores a copy that names an overdue package of the project, where `decide` could read it.
fn store_an_overdue_copy(case: &Case) -> Result<(), Box<dyn Error>> {
    use hard_eng::versions::{rule::Known, store};
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    let known = Known {
        latest: Some("99.0.0".into()),
        releases: [("99.0.0".into(), Some(1))].into(),
        ..Known::default()
    };
    let copy = store::Copy {
        read: now.as_secs(),
        no_faults: None,
        names: [("package @types/bun".into(), Ok(known))].into(),
    };
    let mut command = program()?;
    let data = command
        .get_envs()
        .find(|(name, _)| *name == "XDG_DATA_HOME")
        .and_then(|(_, value)| value.map(PathBuf::from))
        .ok_or("the test has no data folder")?;
    let common = git(
        &case.repo.root,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    let name = hard_eng::tools::sha256_hex(common.as_bytes());
    let file = data.join(format!("hard-eng/versions/{name}.json"));
    store::save(&file, &copy)?;
    let told = command
        .arg("versions")
        .current_dir(&case.project)
        .output()?;
    assert_eq!(told.status.code(), Some(1), "{told:?}");
    assert!(
        text(&told.stdout).starts_with("overdue package"),
        "{told:?}"
    );
    Ok(())
}

#[test]
fn an_overdue_version_changes_no_byte_of_the_decision() -> Result<(), Box<dyn Error>> {
    let case = case("decide-overdue")?;
    let before = judged(&case)?;
    assert_eq!(before.code, Some(0), "{}{}", before.out, before.err);
    store_an_overdue_copy(&case)?;
    let after = judged(&case)?;
    assert_eq!(after.code, before.code);
    assert_eq!((after.out, after.err), (before.out, before.err));
    Ok(())
}

#[test]
fn a_record_that_claims_a_ci_writer_does_not_pass_when_the_host_says_the_job_failed()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-claim")?;
    let mut world = standard(&case)?;
    world.jobs[0] = job_json("check", &case.head, 1, "failure");
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "job-failed", Some(&case.jobs[0]));
    Ok(())
}

#[test]
fn a_record_written_by_a_developer_machine_or_another_workflow_is_a_forged_writer()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-forged")?;
    let job = case.jobs[0].clone();
    for writer in [
        Writer::DeveloperMachine {},
        Writer::CiRun {
            workflow: ".github/workflows/other.yml".into(),
            run_id: RUN.to_string(),
            attempt: 1,
        },
    ] {
        let mut world = standard(&case)?;
        world.blobs.insert(1000, archive(&case, &job, writer)?);
        let fake = start(world)?;
        refused(&ask(&case, &fake, &[])?, "forged-writer", Some(&job));
    }
    Ok(())
}

#[test]
fn a_record_from_another_run_is_refused() -> Result<(), Box<dyn Error>> {
    let case = case("decide-other-run")?;
    let job = case.jobs[0].clone();
    let mut world = standard(&case)?;
    world
        .blobs
        .insert(1000, archive(&case, &job, ci_writer(99, 1))?);
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "other-run", Some(&job));
    Ok(())
}

#[test]
fn a_record_of_an_older_attempt_is_refused() -> Result<(), Box<dyn Error>> {
    let case = case("decide-older")?;
    let job = case.jobs[0].clone();
    let mut world = second_attempt(&case)?;
    world
        .blobs
        .insert(2000, archive(&case, &job, ci_writer(RUN, 1))?);
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    refused(&answer, "older-attempt", Some(&job));
    assert_eq!(
        answer.err.matches("older-attempt").count(),
        1,
        "{}",
        answer.err
    );
    Ok(())
}

#[test]
fn a_job_that_the_host_did_not_end_in_success_is_refused_with_its_own_word()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-conclusions")?;
    let job = case.jobs[0].clone();
    for (conclusion, word) in [
        ("skipped", "job-skipped"),
        ("cancelled", "job-cancelled"),
        ("neutral", "job-neutral"),
        ("failure", "job-failed"),
        ("timed_out", "job-failed"),
        ("surprise", "job-unknown-result"),
    ] {
        let mut world = standard(&case)?;
        world.jobs[0] = job_json("check", &case.head, 1, conclusion);
        let fake = start(world)?;
        refused(&ask(&case, &fake, &[])?, word, Some(&job));
    }
    Ok(())
}

#[test]
fn a_job_that_the_run_does_not_list_is_missing() -> Result<(), Box<dyn Error>> {
    let case = case("decide-missing-job")?;
    let mut world = standard(&case)?;
    world.jobs.remove(0);
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "job-missing", Some(&case.jobs[0]));
    Ok(())
}

#[test]
fn a_missing_or_expired_record_artifact_is_refused() -> Result<(), Box<dyn Error>> {
    let case = case("decide-artifact")?;
    let job = case.jobs[0].clone();
    let mut missing = standard(&case)?;
    missing.artifacts.remove(0);
    let fake = start(missing)?;
    refused(&ask(&case, &fake, &[])?, "no-record", Some(&job));

    let mut expired = standard(&case)?;
    expired.artifacts[0] = artifact_json(1000, "check", RUN, &case.head, true);
    let fake = start(expired)?;
    refused(&ask(&case, &fake, &[])?, "record-expired", Some(&job));

    let mut other = standard(&case)?;
    other.artifacts[0] = artifact_json(1000, "check", 55, &case.head, false);
    let fake = start(other)?;
    refused(&ask(&case, &fake, &[])?, "record-unreadable", Some(&job));
    Ok(())
}

#[test]
fn a_record_for_another_tree_or_base_or_with_a_failed_result_is_refused()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-subject")?;
    let job = case.jobs[0].clone();
    let base = case.repo.base.clone();
    for (tree, base, result, word) in [
        ("0".repeat(40), base.clone(), Outcome::Success, "other-tree"),
        (
            case.tree.clone(),
            "1".repeat(40),
            Outcome::Success,
            "other-base",
        ),
        (
            case.tree.clone(),
            base,
            Outcome::Failure,
            "record-not-success",
        ),
    ] {
        let mut world = standard(&case)?;
        world.blobs.insert(
            1000,
            archive_with(&case, &job, ci_writer(RUN, 1), &tree, &base, result)?,
        );
        let fake = start(world)?;
        refused(&ask(&case, &fake, &[])?, word, Some(&job));
    }
    Ok(())
}

#[test]
fn a_change_to_a_workflow_file_is_left_to_a_person_and_names_the_file() -> Result<(), Box<dyn Error>>
{
    for (name, file) in [
        ("decide-ci-edit", WORKFLOW),
        ("decide-new-workflow", ".github/workflows/decide.yml"),
        ("decide-local-action", ".github/actions/check/action.yml"),
        ("decide-lock-file", "hard-eng.lock"),
        ("decide-pinned-program", ".he/fetch.sh"),
    ] {
        let case = case_from(repo(name, false)?, "", |repo| {
            repo.append("packages/shared/src/money.ts", ADDITION)?;
            let file = repo.root.join(file);
            fs::create_dir_all(file.parent().ok_or("a folder")?)?;
            fs::write(file, "name: changed\non:\n  pull_request:\n")?;
            Ok(())
        })?;
        let base = case.repo.base.clone();
        git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
        let fake = start(standard(&case)?)?;
        let answer = ask(&case, &fake, &[])?;
        refused(&answer, "workflow-changed", None);
        assert!(answer.err.contains("a person decides"), "{}", answer.err);
        assert!(answer.err.contains(file), "{}", answer.err);
    }
    Ok(())
}

#[test]
fn more_time_for_the_way_to_live_is_left_to_a_person() -> Result<(), Box<dyn Error>> {
    for (name, before, after, is_refused) in [
        ("decide-more-time", None, Some(400), true),
        ("decide-other-time", Some(20), Some(400), true),
        ("decide-no-time", Some(20), None, true),
        ("decide-same-time", Some(20), Some(20), false),
    ] {
        let file = "hard-eng.json";
        let mut repo = repo(name, false)?;
        let plain = fs::read_to_string(repo.root.join(file))?;
        let with = |minutes: Option<u64>, more: &str| {
            let time = minutes.map_or_else(String::new, |it| format!("\"way_minutes\": {it}, "));
            plain.replacen('{', &format!("{{{more}{time}"), 1)
        };
        fs::write(repo.root.join(file), with(before, ""))?;
        git(
            &repo.root,
            &["commit", "-q", "-a", "--allow-empty", "-m", "time"],
        )?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        let changed = with(after, "\n");
        let case = case_from(repo, "", |repo| {
            repo.append("packages/shared/src/money.ts", ADDITION)?;
            fs::write(repo.root.join(file), changed)?;
            Ok(())
        })?;
        let base = case.repo.base.clone();
        git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
        let fake = start(standard(&case)?)?;
        let answer = ask(&case, &fake, &[])?;
        let is_told = answer.err.contains("workflow-changed") && answer.err.contains(file);
        assert_eq!(is_told, is_refused, "{name}: {}", answer.err);
    }
    Ok(())
}

/// The project is not at the top of its repository, and the names of its files start there.
#[test]
fn the_judge_of_a_project_in_a_subfolder_is_left_to_a_person() -> Result<(), Box<dyn Error>> {
    let top = scratch::scratch("decide-subfolder")?;
    let root = top.join("apps/shop");
    let put = |file: &str, text: &str| -> Result<(), Box<dyn Error>> {
        let file = root.join(file);
        fs::create_dir_all(file.parent().ok_or("a folder")?)?;
        Ok(fs::write(file, text)?)
    };
    put("hard-eng.json", "{\"schema_version\": 1}\n")?;
    put("notes.txt", "one\n")?;
    git(&top, &["init", "-q", "-b", "main"])?;
    git(&top, &["add", "-A"])?;
    git(&top, &["commit", "-q", "-m", "base"])?;
    let base = git(&top, &["rev-parse", "HEAD"])?;
    for (file, change, is_refused) in [
        (
            "hard-eng.json",
            "{\"schema_version\": 1, \"way_minutes\": 400}\n",
            true,
        ),
        ("hard-eng.json", "{ \"schema_version\": 1}\n", false),
        ("hard-eng.lock", "{}\n", true),
        (".he/fetch.sh", "exit 0\n", true),
        ("notes.txt", "two\n", false),
    ] {
        git(&top, &["checkout", "-q", "--detach", &base])?;
        put(file, change)?;
        git(&top, &["add", "-A"])?;
        git(&top, &["commit", "-q", "-m", "change"])?;
        let head = git(&top, &["rev-parse", "HEAD"])?;
        git(&top, &["checkout", "-q", "--detach", &base])?;
        let pull = pull(&head, &base);
        let fake = serve(move |seen, _| {
            if seen.target.ends_with("/pulls/7") {
                Reply::json(&pull)
            } else {
                Reply::missing()
            }
        })?;
        let out = program()?
            .args(["decide", "--repo", REPO, "--pr", "7", "--root", "."])
            .current_dir(&root)
            .env("GITHUB_ACTIONS", "true")
            .env("GITHUB_API_URL", fake.address())
            .env("GITHUB_TOKEN", "test-token")
            .output()?;
        let answer = text(&out.stderr);
        let is_told =
            answer.contains("workflow-changed") && answer.contains(&format!("apps/shop/{file}"));
        assert_eq!(is_told, is_refused, "{file} {change}: {answer}");
    }
    Ok(())
}

/// A job with the minutes of a day at which it was ready, began and ended.
type Slot = (&'static str, u64, u64, u64);

/// A name, the jobs of the head, those of other commits, and the words of a refusal.
type Pace = (
    &'static str,
    &'static [Slot],
    &'static [&'static [Slot]],
    Option<&'static str>,
);

const SLOW: &str = ".github/workflows/slow.yml";
const OWN: u64 = RUN + 1;

fn at(minute: u64) -> String {
    format!("2026-12-27T{:02}:{:02}:00Z", minute / 60, minute % 60)
}

fn slot((name, ready, start, end): Slot) -> Value {
    let mut job = job_json(name, "", 1, "success");
    job["created_at"] = json!(at(ready));
    job["started_at"] = json!(at(start));
    job["completed_at"] = json!(at(end));
    job
}

/// A run of `head` with the time that the host tells for the whole of it.
fn timed(head: &str, id: u64, jobs: &[Slot]) -> Value {
    let mut run = run_json(head, 1, "completed");
    let ends = jobs.iter().map(|(.., end)| *end);
    let starts = jobs.iter().map(|(_, ready, ..)| *ready);
    run["run_started_at"] = json!(at(starts.min().unwrap_or(0)));
    run["updated_at"] = json!(at(ends.max().unwrap_or(0)));
    run["id"] = json!(id);
    run
}

impl World {
    /// A run of the project's own workflow for the head, beside the one that `decide` reads the records of.
    fn head_ran(&mut self, head: &str, id: u64, jobs: &[Slot]) {
        let mut run = timed(head, id, jobs);
        run["path"] = json!(SLOW);
        self.runs.push(run);
        self.takes(id, jobs);
    }

    /// Green runs of the same workflow for other commits, the newest first.
    fn others_ran(&mut self, runs: &[&[Slot]]) {
        for (at, jobs) in (1000..).zip(runs) {
            let mut run = timed(&format!("{at:040}"), at, jobs);
            run["path"] = json!(SLOW);
            self.recent.push(run);
            self.takes(at, jobs);
        }
    }

    fn takes(&mut self, run: u64, jobs: &[Slot]) {
        let jobs = jobs.iter().map(|job| slot(*job)).collect();
        self.timed.insert((run, 1), jobs);
    }
}

fn paced(base: &Case, world: World) -> Result<Answer, Box<dyn Error>> {
    ask(base, &start(world)?, &[])
}

const LONG: &[Slot] = &[("build", 0, 0, 5), ("browsers", 5, 5, 45)];
const QUICK: &[Slot] = &[("build", 0, 0, 5), ("browsers", 5, 5, 10)];
const SHORT: &[Slot] = &[("a", 0, 0, 5), ("b", 5, 5, 10), ("all", 0, 0, 5)];
const NO_BROWSERS: &[Slot] = &[("build", 0, 0, 2)];

#[test]
fn checks_that_ran_longer_than_the_goal_and_than_usual_are_refused() -> Result<(), Box<dyn Error>> {
    let base = case("decide-real-time")?;
    let rows: [Pace; 10] = [
        ("within the goal", &[("all", 0, 0, 20)], &[QUICK; 5], None),
        (
            "a job got slower",
            LONG,
            &[QUICK; 5],
            Some(
                "worked for 45 minutes one after the other; the goal is 20, and 10 are usual here",
            ),
        ),
        (
            "a long job that none of the others ran",
            LONG,
            &[NO_BROWSERS; 5],
            None,
        ),
        (
            "a rare one that got slower",
            LONG,
            &[NO_BROWSERS, QUICK, NO_BROWSERS, QUICK, QUICK],
            Some("The longest is browsers with 40"),
        ),
        ("slow already", LONG, &[LONG; 3], None),
        (
            "commits that needed none of the long jobs",
            LONG,
            &[
                NO_BROWSERS,
                LONG,
                NO_BROWSERS,
                LONG,
                NO_BROWSERS,
                NO_BROWSERS,
                LONG,
            ],
            None,
        ),
        (
            "long work that was last needed many commits ago",
            LONG,
            &[
                NO_BROWSERS,
                NO_BROWSERS,
                NO_BROWSERS,
                NO_BROWSERS,
                NO_BROWSERS,
                NO_BROWSERS,
                NO_BROWSERS,
                NO_BROWSERS,
                NO_BROWSERS,
                LONG,
                LONG,
                LONG,
            ],
            None,
        ),
        (
            "one slow commit is no habit",
            LONG,
            &[QUICK, QUICK, LONG, QUICK],
            Some("10 are usual here"),
        ),
        (
            "side by side",
            &[("a", 0, 0, 15), ("b", 0, 2, 17), ("c", 0, 0, 15)],
            &[NO_BROWSERS; 5],
            None,
        ),
        (
            "a job that needs another",
            &[("a", 0, 0, 15), ("b", 15, 15, 30)],
            &[SHORT; 5],
            Some("They were a, then b of"),
        ),
    ];
    for (name, own, others, told) in rows {
        let mut world = standard(&base)?;
        world.head_ran(&base.head, OWN, own);
        world.others_ran(others);
        let answer = paced(&base, world)?;
        let is_refused = answer.err.contains("checks-too-slow");
        assert_eq!(is_refused, told.is_some(), "{name}: {}", answer.err);
        let told = told.unwrap_or_default();
        assert!(answer.err.contains(told), "{name}: {}", answer.err);
    }
    Ok(())
}

#[test]
fn a_wait_for_a_machine_or_a_person_is_no_work() -> Result<(), Box<dyn Error>> {
    let base = case("decide-real-time-queue")?;
    let queue: &[Slot] = &[("build", 0, 40, 45), ("browsers", 45, 80, 85)];
    // Four machines are busy with the first parts, so the last ones wait, although nothing they need is missing.
    let parts: &[Slot] = &[("a", 0, 0, 15), ("b", 0, 15, 30), ("c", 0, 30, 45)];
    let short: &[Slot] = &[("a", 0, 0, 1), ("b", 0, 0, 1), ("c", 0, 0, 1)];
    for (own, others) in [(queue, QUICK), (parts, short)] {
        let mut world = standard(&base)?;
        world.head_ran(&base.head, OWN, own);
        world.others_ran(&[others; 5]);
        let answer = paced(&base, world)?;
        assert!(!answer.err.contains("checks-too-slow"), "{}", answer.err);
    }
    Ok(())
}

#[test]
fn a_long_time_in_a_project_with_few_commits_is_told_and_stops_nothing()
-> Result<(), Box<dyn Error>> {
    let base = case("decide-real-time-few")?;
    for others in [&[LONG, LONG][..], &[QUICK, QUICK], &[], &[NO_BROWSERS; 8]] {
        let mut world = standard(&base)?;
        world.head_ran(&base.head, OWN, LONG);
        world.others_ran(others);
        let answer = paced(&base, world)?;
        assert_eq!(answer.code, Some(0), "{}", answer.err);
        let told = "The checks worked for 45 minutes: build, then browsers of";
        assert!(answer.out.contains(told), "{}", answer.out);
    }
    Ok(())
}

/// A matrix can have more jobs than the host gives at once.
#[test]
fn a_workflow_with_more_than_a_hundred_jobs_is_read_in_full() -> Result<(), Box<dyn Error>> {
    let base = case("decide-real-time-many")?;
    let many = |last: &[Slot]| [&[("part", 0, 0, 5); 230][..], last].concat();
    for (head, wanted) in [(LONG, Some(1)), (QUICK, Some(0))] {
        let mut world = standard(&base)?;
        world.head_ran(&base.head, OWN, &many(head));
        let quick = many(QUICK);
        world.others_ran(&[quick.as_slice(); 5]);
        let more = world.jobs[0].clone();
        world.jobs.extend((0..120).map(|at| {
            let mut job = more.clone();
            job["name"] = json!(format!("part {at}"));
            job
        }));
        let answer = paced(&base, world)?;
        assert_eq!(answer.code, wanted, "{}", answer.err);
        assert_eq!(
            answer.err.contains("checks-too-slow"),
            wanted == Some(1),
            "{}",
            answer.err
        );
        assert!(!answer.out.contains("was not compared"), "{}", answer.out);
    }
    Ok(())
}

/// The host keeps no jobs of an old run for ever, and that says nothing about this request.
#[test]
fn a_time_that_the_host_does_not_give_is_told_and_stops_nothing() -> Result<(), Box<dyn Error>> {
    let base = case("decide-real-time-gone")?;
    for gone in [OWN, 1002] {
        let mut world = standard(&base)?;
        world.head_ran(&base.head, OWN, LONG);
        world.others_ran(&[QUICK; 5]);
        world.timed.remove(&(gone, 1));
        let answer = paced(&base, world)?;
        assert_eq!(answer.code, Some(0), "{}", answer.err);
        let told = format!(
            "The time of the checks was not compared: GET /repos/{REPO}/actions/runs/{gone}/"
        );
        assert!(answer.out.contains(&told), "{}", answer.out);
    }
    Ok(())
}

/// The host can leave a time out. Then the jobs tell it, and without theirs nobody knows it.
#[test]
fn a_time_that_the_host_leaves_empty_hides_no_long_run() -> Result<(), Box<dyn Error>> {
    let base = case("decide-real-time-empty")?;
    let told = "The time of the checks was not compared: the host gives no time for the job browsers of run";
    for field in ["run_started_at", "updated_at"] {
        let mut world = standard(&base)?;
        world.head_ran(&base.head, OWN, LONG);
        world.others_ran(&[QUICK; 5]);
        world.runs[1][field] = Value::Null;
        let answer = paced(&base, world)?;
        assert!(answer.err.contains("checks-too-slow"), "{}", answer.err);
    }
    for (run, field) in [
        (OWN, "started_at"),
        (OWN, "completed_at"),
        (1002, "completed_at"),
    ] {
        let mut world = standard(&base)?;
        world.head_ran(&base.head, OWN, LONG);
        world.others_ran(&[QUICK; 5]);
        world.timed.get_mut(&(run, 1)).ok_or("the jobs")?[1][field] = Value::Null;
        let answer = paced(&base, world)?;
        assert_eq!(answer.code, Some(0), "{}", answer.err);
        assert!(
            answer.out.contains(&format!("{told} {run}")),
            "{}",
            answer.out
        );
    }
    Ok(())
}

/// A good request is not refused because a time beside it is empty.
#[test]
fn an_empty_time_of_another_commit_refuses_nobody() -> Result<(), Box<dyn Error>> {
    let base = case("decide-real-time-empty-others")?;
    // Three others took as long, but the host gives no end of their runs.
    let mut world = standard(&base)?;
    world.head_ran(&base.head, OWN, LONG);
    world.others_ran(&[&[QUICK; 8][..], &[LONG; 3][..]].concat());
    for run in &mut world.recent[8..] {
        run["updated_at"] = Value::Null;
    }
    let answer = paced(&base, world)?;
    assert_eq!(answer.code, Some(0), "{}", answer.err);

    Ok(())
}

#[test]
fn an_empty_time_of_a_newer_run_refuses_nobody() -> Result<(), Box<dyn Error>> {
    let base = case("decide-real-time-empty-newer")?;
    // A newer run of the same commit did the long job, and nobody knows how long.
    let mut world = standard(&base)?;
    world.head_ran(&base.head, OWN, LONG);
    world.head_ran(&base.head, OWN + 1, QUICK);
    world.others_ran(&[QUICK; 5]);
    world.timed.get_mut(&(OWN + 1, 1)).ok_or("the jobs")?[1]["completed_at"] = Value::Null;
    let answer = paced(&base, world)?;
    assert_eq!(answer.code, Some(0), "{}", answer.err);
    assert!(
        answer.out.contains("no time for the job browsers"),
        "{}",
        answer.out
    );

    Ok(())
}

#[test]
fn a_second_attempt_gives_the_time_that_the_first_one_did_not() -> Result<(), Box<dyn Error>> {
    let base = case("decide-real-time-empty-attempt")?;
    let mut world = standard(&base)?;
    world.head_ran(&base.head, OWN, QUICK);
    world.runs[1]["run_attempt"] = json!(2);
    let again = world.timed[&(OWN, 1)].clone();
    world.timed.insert((OWN, 2), again);
    world.timed.get_mut(&(OWN, 1)).ok_or("the jobs")?[1]["completed_at"] = Value::Null;
    world.others_ran(&[QUICK; 5]);
    let answer = paced(&base, world)?;
    assert_eq!(answer.code, Some(0), "{}", answer.err);
    assert!(!answer.out.contains("was not compared"), "{}", answer.out);
    Ok(())
}

#[test]
fn a_shorter_run_beside_it_hides_no_long_one() -> Result<(), Box<dyn Error>> {
    let base = case("decide-real-time-hidden")?;
    for ended in ["skipped", "cancelled"] {
        let mut world = standard(&base)?;
        world.head_ran(&base.head, OWN, LONG);
        world.head_ran(&base.head, OWN + 1, &[("browsers", 50, 50, 51)]);
        world.runs[2]["conclusion"] = json!(ended);
        world.others_ran(&[QUICK; 5]);
        let answer = paced(&base, world)?;
        assert!(
            answer.err.contains("checks-too-slow"),
            "{ended}: {}",
            answer.err
        );

        // A newer green run, in which the long job had nothing to do.
        let mut world = standard(&base)?;
        world.head_ran(&base.head, OWN, LONG);
        world.head_ran(&base.head, OWN + 1, NO_BROWSERS);
        world.others_ran(&[QUICK; 5]);
        let answer = paced(&base, world)?;
        assert!(answer.err.contains("checks-too-slow"), "{}", answer.err);

        // The other way round: green in time, then a long one that somebody stopped.
        let mut world = standard(&base)?;
        world.head_ran(&base.head, OWN, QUICK);
        world.head_ran(&base.head, OWN + 1, LONG);
        world.runs[2]["conclusion"] = json!(ended);
        world.others_ran(&[QUICK; 5]);
        let answer = paced(&base, world)?;
        assert!(
            !answer.err.contains("checks-too-slow"),
            "{ended}: {}",
            answer.err
        );
    }
    Ok(())
}

#[test]
fn a_job_that_is_run_again_counts_once_beside_those_of_the_first_attempt()
-> Result<(), Box<dyn Error>> {
    let base = case("decide-real-time-again")?;
    for (first, again, is_refused) in [
        // The second attempt is short, and the first one held the long job.
        (LONG, ("lint", 100, 100, 101), true),
        // The same job twice, each time within the goal.
        (
            &[("build", 0, 0, 5), ("browsers", 5, 5, 20)][..],
            ("browsers", 100, 100, 115),
            false,
        ),
    ] {
        let mut world = standard(&base)?;
        world.head_ran(&base.head, OWN, first);
        let run = &mut world.runs[1];
        run["run_attempt"] = json!(2);
        run["run_started_at"] = json!(at(100));
        run["updated_at"] = json!(at(116));
        // The host lists the jobs that it takes over once more, as made after their own start.
        let taken = first.iter().filter(|(name, ..)| *name != again.0);
        let taken = taken.map(|(name, _, start, end)| slot((name, 100, *start, *end)));
        let jobs = taken.chain([slot(again)]).collect();
        world.timed.insert((OWN, 2), jobs);
        world.others_ran(&[QUICK; 5]);
        let answer = paced(&base, world)?;
        let said = answer.err.contains("checks-too-slow");
        assert_eq!(said, is_refused, "{}", answer.err);
    }
    Ok(())
}

#[test]
fn a_project_that_was_given_more_time_is_measured_against_it() -> Result<(), Box<dyn Error>> {
    let file = "hard-eng.json";
    let mut repo = repo("decide-real-time-given", false)?;
    let plain = fs::read_to_string(repo.root.join(file))?;
    let given = plain.replacen('{', "{\"way_minutes\": 40, ", 1);
    fs::write(repo.root.join(file), given)?;
    git(&repo.root, &["commit", "-q", "-a", "-m", "time"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let case = case_from(repo, "", |repo| {
        repo.append("packages/shared/src/money.ts", ADDITION)
    })?;
    let base = case.repo.base.clone();
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    for (minutes, is_refused) in [(40, false), (41, true)] {
        let mut world = standard(&case)?;
        world.head_ran(&case.head, OWN, &[("all", 0, 0, minutes)]);
        world.others_ran(&[SHORT; 5]);
        let answer = paced(&case, world)?;
        let said = answer.err.contains("checks-too-slow");
        assert_eq!(said, is_refused, "{}", answer.err);
        assert_eq!(
            said,
            answer.err.contains("the goal is 40"),
            "{}",
            answer.err
        );
    }
    Ok(())
}

#[test]
fn more_time_that_a_person_gave_meanwhile_is_no_change_of_the_request() -> Result<(), Box<dyn Error>>
{
    let file = "hard-eng.json";
    let repo = repo("decide-time-meanwhile", false)?;
    let plain = fs::read_to_string(repo.root.join(file))?;
    let root = repo.root.clone();
    let mut case = case_from(repo, "", |repo| {
        repo.append("packages/shared/src/money.ts", ADDITION)?;
        Ok(fs::write(
            repo.root.join(file),
            plain.replacen('{', "{\n", 1),
        )?)
    })?;
    git(&root, &["checkout", "-q", "--detach", &case.repo.base])?;
    let given = plain.replacen('{', "{\"way_minutes\": 40, ", 1);
    fs::write(root.join(file), given)?;
    git(&root, &["commit", "-q", "-a", "-m", "time"])?;
    case.repo.base = git(&root, &["rev-parse", "HEAD"])?;
    let answer = ask(&case, &start(standard(&case)?)?, &[])?;
    assert!(!answer.err.contains("workflow-changed"), "{}", answer.err);
    Ok(())
}

#[test]
fn a_workflow_that_only_the_base_changed_is_no_change_of_the_pull_request()
-> Result<(), Box<dyn Error>> {
    let mut case = case("decide-base-workflow")?;
    let root = case.repo.root.clone();
    git(&root, &["checkout", "-q", "--detach", &case.repo.base])?;
    fs::write(root.join(WORKFLOW), "name: newer\non:\n  pull_request:\n")?;
    git(&root, &["commit", "-q", "-a", "-m", "the base moves"])?;
    case.repo.base = git(&root, &["rev-parse", "HEAD"])?;
    let fake = start(standard(&case)?)?;
    let answer = ask(&case, &fake, &[])?;
    assert!(!answer.err.contains("workflow-changed"), "{}", answer.err);
    Ok(())
}

#[test]
fn a_head_that_moved_after_the_run_is_refused() -> Result<(), Box<dyn Error>> {
    let case = case("decide-head-moved")?;
    let mut world = standard(&case)?;
    world.pulls.push(pull(&"2".repeat(40), &case.repo.base));
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "head-moved", None);
    Ok(())
}

#[test]
fn a_base_that_moved_is_refused_in_the_host_and_in_the_record() -> Result<(), Box<dyn Error>> {
    let case = case("decide-base-moved")?;
    let mut world = standard(&case)?;
    world.pulls.push(pull(&case.head, &"3".repeat(40)));
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "base-moved", None);

    let again = world_with_other_base(&case)?;
    let fake = start(again)?;
    refused(&ask(&case, &fake, &[])?, "other-base", Some(&case.jobs[0]));
    Ok(())
}

fn world_with_other_base(case: &Case) -> Result<World, Box<dyn Error>> {
    let mut world = standard(case)?;
    for (number, host) in HOSTS.iter().enumerate() {
        world.blobs.insert(
            1000 + number as u64,
            host_archive(case, host, &ci_writer(RUN, 1), &"4".repeat(40))?,
        );
    }
    Ok(world)
}

#[test]
fn a_pull_request_from_a_fork_is_refused_before_anything_of_it_is_read()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-fork")?;
    let mut fork = pull(&"5".repeat(40), &case.repo.base);
    fork["head"]["repo"] = json!({"full_name": "someone/name"});
    let mut world = standard(&case)?;
    world.pulls = vec![fork];
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    refused(&answer, "fork", None);
    assert!(answer.err.contains("someone/name"), "{}", answer.err);
    assert_eq!(fake.targets().len(), 1, "{:?}", fake.targets());

    let mut gone = pull(&"5".repeat(40), &case.repo.base);
    gone["head"]["repo"] = Value::Null;
    let mut world = standard(&case)?;
    world.pulls = vec![gone];
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "fork", None);
    Ok(())
}

#[test]
fn a_closed_pull_request_a_pending_run_and_a_pull_request_with_no_run_are_refused()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-states")?;
    let mut closed = standard(&case)?;
    closed.pulls[0]["state"] = json!("closed");
    let fake = start(closed)?;
    refused(&ask(&case, &fake, &[])?, "not-open", None);

    let mut running = standard(&case)?;
    running.runs = vec![run_json(&case.head, 1, "in_progress")];
    let fake = start(running)?;
    refused(
        &ask(&case, &fake, &["--wait", "0"])?,
        "run-not-finished",
        None,
    );

    let mut none = standard(&case)?;
    none.runs = Vec::new();
    let fake = start(none)?;
    refused(&ask(&case, &fake, &[])?, "no-run", None);

    let mut other = standard(&case)?;
    other.runs[0]["path"] = json!(".github/workflows/other.yml");
    let fake = start(other)?;
    refused(&ask(&case, &fake, &[])?, "no-run", None);
    Ok(())
}

#[test]
fn a_missing_token_a_foreign_api_address_and_an_unknown_shape_are_refused_by_name()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-config")?;
    let fake = start(standard(&case)?)?;
    let mut command = program()?;
    let no_token = command
        .args(["decide", "--repo", REPO, "--pr", "7"])
        .current_dir(&case.repo.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .output()?;
    assert_eq!(no_token.status.code(), Some(1));
    assert!(text(&no_token.stderr).contains("GITHUB_TOKEN"));

    for address in [
        "https://evil.example",
        "http://127.0.0.1.evil.example:80",
        "http://localhost:80",
    ] {
        let answer = ask_env(&case, &fake, &[], &[("GITHUB_API_URL", address)])?;
        assert_eq!(answer.code, Some(1), "{address}");
        assert!(
            answer.err.contains("GITHUB_API_URL"),
            "{address}: {}",
            answer.err
        );
    }

    let mut odd = standard(&case)?;
    odd.pulls = vec![json!({"state": 5})];
    let fake = start(odd)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(1));
    assert!(answer.err.contains("/pulls/7"), "{}", answer.err);
    assert!(answer.err.contains("shape"), "{}", answer.err);
    Ok(())
}

#[test]
fn a_runs_reply_with_an_unread_link_header_is_refused_with_its_own_words()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-link")?;
    let mut world = standard(&case)?;
    world.runs_link = Some("<https://example.invalid/2>; rel=\"next");
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(1), "{}{}", answer.out, answer.err);
    assert!(
        answer
            .err
            .contains("the Link header of the host cannot be read"),
        "{}",
        answer.err
    );
    assert!(!answer.err.contains("names a next page"), "{}", answer.err);
    assert!(!answer.err.contains("reduce the items"), "{}", answer.err);
    Ok(())
}

#[test]
fn a_bad_command_line_prints_the_usage() -> Result<(), Box<dyn Error>> {
    let case = case("decide-usage")?;
    let out = hard_eng(
        &case.repo.root,
        &["decide", "--records", "x", "--base", "y"],
    )?;
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("usage: "));
    Ok(())
}

#[test]
fn a_number_that_is_not_in_plain_decimal_spelling_is_refused_by_the_name_of_its_flag()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-numbers")?;
    for (flag, value) in [
        ("--pr", "+7"),
        ("--pr", "007"),
        ("--pr", "0"),
        ("--pr", "7x"),
        ("--pr", "-7"),
        ("--wait", "+00"),
        ("--wait", "00"),
        ("--wait", "1.5"),
    ] {
        let mut args = vec!["decide", "--repo", REPO, "--pr", "7"];
        if flag == "--pr" {
            args[4] = value;
        } else {
            args.extend(["--wait", value]);
        }
        let out = hard_eng(&case.repo.root, &args)?;
        assert_eq!(out.status.code(), Some(2), "{flag} {value}");
        assert!(
            text(&out.stderr).contains(flag),
            "{flag} {value}: {}",
            text(&out.stderr)
        );
    }
    Ok(())
}

#[test]
fn a_run_path_with_a_ref_suffix_is_not_the_supported_workflow_path() -> Result<(), Box<dyn Error>> {
    let case = case("decide-path-suffix")?;
    let mut world = standard(&case)?;
    world.runs[0]["path"] = json!(".github/workflows/ci.yml@refs/pull/7/merge");
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "no-run", None);
    Ok(())
}

#[test]
fn records_that_the_real_commands_write_in_actions_pass_the_decision() -> Result<(), Box<dyn Error>>
{
    let case = case_from(ready("decide-real")?, "", |repo| {
        fs::write(repo.root.join("SUPPORT.md"), "words, not code\n")?;
        Ok(())
    })?;
    let workflow_ref = format!("{REPO}/{WORKFLOW}@refs/pull/7/merge");
    let env = [
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_WORKFLOW_REF", workflow_ref.as_str()),
        ("GITHUB_RUN_ID", "100"),
        ("GITHUB_RUN_ATTEMPT", "1"),
        ("GITHUB_SHA", case.head.as_str()),
    ];
    let names: Vec<&str> = case.jobs.iter().map(String::as_str).collect();
    let base = case.repo.base.clone();

    let by_hand = case
        .repo
        .run_with_env("check", &[("GITHUB_ACTIONS", "false")])?;
    assert!(by_hand.status.success(), "{}", text(&by_hand.stderr));
    let by_hand_verify = case.repo.run("verify")?;
    assert!(
        by_hand_verify.status.success(),
        "{}",
        text(&by_hand_verify.stderr)
    );
    let written = case.repo.records(&names)?;
    assert_eq!(written.len(), names.len(), "{:?}", written.keys());
    let mut files = Vec::new();
    collect(
        &case.repo.records.join(&case.tree),
        &case.repo.records.join(&case.tree),
        &mut files,
    )?;
    let mut forged = standard(&case)?;
    for number in 0..HOSTS.len() {
        forged.blobs.insert(1000 + number as u64, zip_of(&files)?);
    }
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    let fake = start(forged)?;
    refused(
        &ask(&case, &fake, &[])?,
        "forged-writer",
        Some(&case.jobs[0]),
    );
    drop(fake);

    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    let mut world = standard(&case)?;
    let root = hard_eng::git::path_text(&case.project)?.to_owned();
    for (number, command) in ["check", "verify"].into_iter().enumerate() {
        let folder = scratch::scratch(&format!("decide-real-records-{command}"))?;
        let out = program()?
            .args([
                command,
                "--base",
                &base,
                "--root",
                &root,
                "--records",
                hard_eng::git::path_text(&folder)?,
            ])
            .envs(env.iter().copied())
            .current_dir(&case.repo.root)
            .output()?;
        assert!(
            out.status.success(),
            "{}{}",
            text(&out.stdout),
            text(&out.stderr)
        );
        let mut files = Vec::new();
        collect(&folder, &folder, &mut files)?;
        assert!(
            files
                .iter()
                .any(|(name, _)| name.ends_with(".evidence.json")),
            "no evidence file was written"
        );
        world.blobs.insert(1000 + number as u64, zip_of(&files)?);
    }
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    Ok(())
}

fn moved_repo(name: &str) -> Result<Repo, Box<dyn Error>> {
    let flat = repo(name, false)?;
    let moved = fs::read_dir(&flat.root)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<Vec<_>, _>>()?;
    fs::create_dir_all(flat.root.join("project"))?;
    for name in moved {
        if name != ".git" && name != "project" {
            git(
                &flat.root,
                &[
                    "mv",
                    name.to_str().ok_or("a name that is not UTF-8")?,
                    "project/",
                ],
            )?;
        }
    }
    git(&flat.root, &["commit", "-q", "-m", "move the project"])?;
    Ok(flat)
}

#[test]
fn a_project_in_a_folder_of_the_repository_is_judged_by_its_own_jobs() -> Result<(), Box<dyn Error>>
{
    let case = case_from(moved_repo("decide-folder")?, "project", |repo| {
        repo.append("project/packages/shared/src/money.ts", ADDITION)
    })?;
    let base = case.repo.base.clone();
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    let fake = start(standard(&case)?)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    Ok(())
}

#[test]
fn a_pull_request_that_reaches_no_project_file_gets_its_own_result_and_exit_zero()
-> Result<(), Box<dyn Error>> {
    let case = case_from(moved_repo("decide-outside")?, "project", |repo| {
        fs::write(repo.root.join("OUTSIDE.md"), "not the project\n")?;
        Ok(())
    })?;
    assert!(case.jobs.is_empty(), "{:?}", case.jobs);
    let base = case.repo.base.clone();
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    let fake = start(standard(&case)?)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert!(
        answer
            .out
            .contains("no check job is expected for these paths"),
        "{}",
        answer.out
    );
    assert!(!answer.out.contains("allow"), "{}", answer.out);
    let calls: Vec<String> = fake
        .targets()
        .iter()
        .map(|call| call.target.clone())
        .collect();
    assert!(
        calls
            .iter()
            .all(|call| call.starts_with("/repos/owner/name/pulls/7")),
        "{calls:?}"
    );
    Ok(())
}

#[test]
fn a_pull_request_that_reaches_no_project_file_is_still_refused_when_the_head_moved()
-> Result<(), Box<dyn Error>> {
    let case = case_from(moved_repo("decide-outside-moved")?, "project", |repo| {
        fs::write(repo.root.join("OUTSIDE.md"), "not the project\n")?;
        Ok(())
    })?;
    let base = case.repo.base.clone();
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    let mut world = standard(&case)?;
    world.pulls.push(pull(&"2".repeat(40), &case.repo.base));
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "head-moved", None);
    Ok(())
}

fn job_names_in(project: &std::path::Path, base: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let out = hard_eng(project, &["jobs", "--base", base])?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let value: Value = serde_json::from_slice(&out.stdout)?;
    Ok(value
        .get("jobs")
        .and_then(Value::as_array)
        .ok_or("no jobs list")?
        .iter()
        .filter_map(|item| item.get("job").and_then(Value::as_str).map(str::to_owned))
        .collect())
}

#[test]
fn a_run_that_ends_while_the_program_waits_is_judged_when_it_ends() -> Result<(), Box<dyn Error>> {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    let case = case("decide-wait")?;
    let mut world = standard(&case)?;
    world.runs = vec![run_json(&case.head, 1, "in_progress")];
    world.runs_later = Some(vec![run_json(&case.head, 1, "completed")]);
    let fake = start(world)?;
    let config = hard_eng::decide::Config {
        repo: REPO.into(),
        pull: 7,
        root: case.project.clone(),
        wait: std::time::Duration::from_secs(30),
        step: std::time::Duration::from_millis(20),
    };
    let host = hard_eng::host::Host::new(fake.address(), true, "test-token".into());
    let outcome = hard_eng::decide::run(&config, &host)?;
    assert_eq!(outcome.decision, hard_eng::decision::Decision::Allow);
    let runs = fake
        .targets()
        .iter()
        .filter(|call| call.target.starts_with("/repos/owner/name/actions/runs?"))
        .count();
    assert_eq!(runs, 2);
    Ok(())
}

fn second_attempt(case: &Case) -> Result<World, Box<dyn Error>> {
    let mut world = standard(case)?;
    world.attempt = 2;
    world.runs = vec![run_json(&case.head, 2, "completed")];
    world.jobs = HOSTS
        .iter()
        .map(|host| job_json(host, &case.head, 2, "success"))
        .collect();
    let first = world.artifacts.clone();
    world.artifacts = Vec::new();
    for (number, host) in HOSTS.iter().enumerate() {
        let id = 2000 + number as u64;
        world
            .artifacts
            .push(artifact_for(id, host, 2, RUN, &case.head, false));
        world.blobs.insert(
            id,
            host_archive(case, host, &ci_writer(RUN, 2), &case.repo.base)?,
        );
    }
    world.artifacts.extend(first);
    Ok(world)
}

#[test]
fn a_rerun_reads_the_artifacts_of_its_own_attempt_and_ignores_the_earlier_ones()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-rerun")?;
    let fake = start(second_attempt(&case)?)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    Ok(())
}

#[test]
fn a_job_that_a_failed_only_rerun_carries_over_from_attempt_one_is_refused()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-carried")?;
    let mut world = second_attempt(&case)?;
    world.jobs[0] = job_json("check", &case.head, 1, "success");
    let fake = start(world)?;
    refused(
        &ask(&case, &fake, &[])?,
        "older-attempt",
        Some(&case.jobs[0]),
    );
    Ok(())
}

#[test]
fn a_ci_record_with_an_empty_run_id_and_attempt_zero_does_not_pass_on_its_own_claim()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-claim-empty")?;
    let job = case.jobs[0].clone();
    let mut forged = serde_json::to_value(record(
        &job,
        &case.tree,
        &case.repo.base,
        ci_writer(RUN, 1),
        Outcome::Success,
    ))?;
    forged["writer"]["run_id"] = json!("");
    forged["writer"]["attempt"] = json!(0);
    forged["inputs"] = json!("");
    let mut world = standard(&case)?;
    world.blobs.insert(
        1000,
        zip_of(&[(
            format!("{}/{job}.json", case.tree),
            forged.to_string().into_bytes(),
        )])?,
    );
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "record-unreadable", Some(&job));
    Ok(())
}

fn collect(
    root: &std::path::Path,
    dir: &std::path::Path,
    into: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), Box<dyn Error>> {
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
fn a_host_job_that_is_skipped_refuses_every_check_job_by_name() -> Result<(), Box<dyn Error>> {
    let case = case("decide-skipped-host")?;
    let mut world = standard(&case)?;
    world.jobs[0] = job_json("check", &case.head, 1, "skipped");
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    let checks: Vec<&String> = case
        .jobs
        .iter()
        .filter(|job| host_of(job) == "check")
        .collect();
    assert_eq!(checks.len(), 8, "{:?}", case.jobs);
    for job in checks {
        refused(&answer, "job-skipped", Some(job));
    }
    assert_eq!(
        answer.err.matches("job-skipped").count(),
        8,
        "{}",
        answer.err
    );
    Ok(())
}

#[test]
fn a_record_of_a_verify_job_found_in_the_check_artifact_is_refused() -> Result<(), Box<dyn Error>> {
    let case = case("decide-wrong-artifact")?;
    let mut world = standard(&case)?;
    let mut files = Vec::new();
    for job in case.jobs.iter().filter(|job| host_of(job) == "check") {
        let body = record(
            job,
            &case.tree,
            &case.repo.base,
            ci_writer(RUN, 1),
            Outcome::Success,
        )
        .to_json()?;
        files.push((format!("{}/{job}.json", case.tree), body.into_bytes()));
    }
    files.push((
        format!("{}/js-test.json", case.tree),
        record(
            "js-test",
            &case.tree,
            &case.repo.base,
            ci_writer(RUN, 1),
            Outcome::Success,
        )
        .to_json()?
        .into_bytes(),
    ));
    world.blobs.insert(1000, zip_of(&files)?);
    world.blobs.insert(1001, zip_of(&[])?);
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    refused(&answer, "no-record", Some("js-test"));
    refused(&answer, "no-record", Some("changed-lines-covered"));
    refused(&answer, "no-record", Some("test-rules"));
    assert_eq!(answer.err.matches("no-record").count(), 3, "{}", answer.err);
    Ok(())
}

#[test]
fn a_record_of_the_whole_run_is_no_second_record_and_no_replacement() -> Result<(), Box<dyn Error>>
{
    let case = case("decide-whole-records")?;
    let mut own = Vec::new();
    let mut whole = Vec::new();
    for job in case.jobs.iter().filter(|job| host_of(job) == "check") {
        let body = |base: &str| {
            record(job, &case.tree, base, ci_writer(RUN, 1), Outcome::Success).to_json()
        };
        let name = format!("{}/{job}.json", case.tree);
        whole.push((format!("whole/{name}"), body(EMPTY_TREE)?.into_bytes()));
        own.push((name, body(&case.repo.base)?.into_bytes()));
    }
    let mut world = standard(&case)?;
    world
        .blobs
        .insert(1000, zip_of(&[whole.clone(), own].concat())?);
    let answer = ask(&case, &start(world)?, &[])?;
    assert_eq!(answer.code, Some(0), "{}", answer.err);

    let mut world = standard(&case)?;
    world.blobs.insert(1000, zip_of(&whole)?);
    let answer = ask(&case, &start(world)?, &[])?;
    refused(&answer, "no-record", Some("js-lint"));
    Ok(())
}

#[test]
fn the_decision_downloads_one_artifact_for_each_host_job_and_no_more() -> Result<(), Box<dyn Error>>
{
    let case = case("decide-two-hosts")?;
    let fake = start(standard(&case)?)?;
    assert_eq!(ask(&case, &fake, &[])?.code, Some(0));
    let downloads = fake
        .targets()
        .iter()
        .filter(|call| call.target.ends_with("/zip"))
        .count();
    assert_eq!(downloads, 2);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_temp_folder_that_is_not_valid_utf8_is_refused_by_its_bytes_before_a_folder_is_made()
-> Result<(), Box<dyn Error>> {
    use std::os::unix::ffi::OsStrExt;
    let case = case("decide-bad-tmp")?;
    let bad = std::ffi::OsStr::from_bytes(b"tmp-\xff");
    let parent = scratch::scratch("decide-bad-tmp-parent")?;
    let tmp = parent.join(bad);
    fs::create_dir_all(&tmp)?;
    let fake = start(standard(&case)?)?;
    let root = hard_eng::git::path_text(&case.project)?.to_owned();
    let out = program()?
        .args(["decide", "--repo", REPO, "--pr", "7", "--root", &root])
        .current_dir(&case.repo.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .env("GITHUB_TOKEN", "test-token")
        .env("TMPDIR", &tmp)
        .output()?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    let errors = text(&out.stderr);
    assert!(errors.contains("not valid UTF-8"), "{errors}");
    assert!(errors.contains("\\xff"), "{errors}");
    assert_eq!(fs::read_dir(&tmp)?.count(), 0);
    Ok(())
}

#[test]
fn a_pull_request_that_is_open_at_the_first_read_and_closed_at_the_second_is_refused()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-closed-late")?;
    let mut world = standard(&case)?;
    let mut closed = pull(&case.head, &case.repo.base);
    closed["state"] = json!("closed");
    world.pulls.push(closed);
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "not-open", None);

    let mut forked = standard(&case)?;
    let mut moved = pull(&case.head, &case.repo.base);
    moved["head"]["repo"] = json!({"full_name": "someone/name"});
    forked.pulls.push(moved);
    let fake = start(forked)?;
    refused(&ask(&case, &fake, &[])?, "fork", None);
    Ok(())
}

#[test]
fn a_wait_ends_when_its_time_is_over_and_asks_for_no_jobs_of_an_unfinished_run()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-wait-over")?;
    let mut world = standard(&case)?;
    world.runs = vec![run_json(&case.head, 1, "in_progress")];
    let fake = start(world)?;
    let started = std::time::Instant::now();
    let answer = ask(&case, &fake, &["--wait", "1"])?;
    let took = started.elapsed();
    refused(&answer, "run-not-finished", None);
    assert!(took < std::time::Duration::from_secs(10), "{took:?}");
    assert!(
        fake.targets()
            .iter()
            .all(|call| !call.target.contains("/jobs")),
        "{:?}",
        fake.targets()
    );
    Ok(())
}

#[test]
fn analyzer_report_is_required_by_the_merge_decision() -> Result<(), Box<dyn Error>> {
    let case = case_from(repo("analyzer-decision", false)?, "app", |repo| {
        planned(repo)?;
        fs::create_dir_all(repo.root.join("app/lib"))?;
        fs::write(repo.root.join("app/pubspec.yaml"), "name: app\n")?;
        fs::write(repo.root.join("app/lib/app.dart"), "int value = 1;\n")?;
        Ok(())
    })?;
    assert!(
        case.jobs.contains(&"dart-analyze".to_owned()),
        "{:?}",
        case.jobs
    );
    case.review("[]")?;
    let clean = br#"{"version":1,"diagnostics":[]}"#;
    let mut written = Vec::new();
    for job in case.jobs.iter().filter(|job| host_of(job) == "check") {
        let writer = ci_writer(RUN, 1);
        let one = record(job, &case.tree, &case.repo.base, writer, Outcome::Success);
        written.push((format!("{job}.json"), one.to_json()?.into_bytes()));
    }
    for body in [
        None,
        Some(&b"{"[..]),
        Some(&br#"{"version":1,"diagnostics":[{}]}"#[..]),
        Some(&clean[..]),
    ] {
        let mut world = standard(&case)?;
        let mut files = written.clone();
        if let Some(bytes) = body {
            files.push(("dart-analyze.report.json".into(), bytes.to_vec()));
        }
        world.blobs.insert(1000, zip_of(&files)?);
        let fake = start(world)?;
        let answer = ask(&case, &fake, &[])?;
        assert_eq!(
            answer.code,
            Some(if body == Some(&clean[..]) { 0 } else { 1 }),
            "{}{}",
            answer.out,
            answer.err
        );
    }
    Ok(())
}

#[test]
fn an_archive_that_is_too_large_doubled_or_damaged_is_refused_as_unreadable()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-archives")?;
    let checks: Vec<&String> = case
        .jobs
        .iter()
        .filter(|job| host_of(job) == "check")
        .collect();
    let job = (*checks.first().ok_or("a job of the check host")?).clone();
    let written = |name: &str, result: Outcome| {
        record(name, &case.tree, &case.repo.base, ci_writer(RUN, 1), result).to_json()
    };
    let mut good = Vec::new();
    for name in &checks {
        good.push((
            format!("{}/{name}.json", case.tree),
            written(name, Outcome::Success)?.into_bytes(),
        ));
    }
    let failed = written(&job, Outcome::Failure)?;
    let mut world = standard(&case)?;
    world.blobs.insert(1000, archives::at_limit(&good)?);
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    drop(fake);
    let wanted = format!("record-unreadable: job {job}: ");
    let mut wrong = Vec::new();
    for (fact, blob, word) in archives::broken(&good, failed.as_bytes())? {
        let mut world = standard(&case)?;
        world.blobs.insert(1000, blob);
        let fake = start(world)?;
        let answer = ask(&case, &fake, &[])?;
        let reason = format!("the archive is not read: {word}");
        if answer.code != Some(1)
            || !answer
                .err
                .lines()
                .any(|line| line.starts_with(&wanted) && line.ends_with(&reason))
        {
            wrong.push(format!(
                "{fact} ({word}): {:?} {}{}",
                answer.code, answer.out, answer.err
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn a_head_with_no_review_is_refused_and_the_printed_commands_start_one()
-> Result<(), Box<dyn Error>> {
    let case = unread("decide-no-review")?;
    let answer = judged(&case)?;
    let line = answer.line("review-missing: ")?;
    let brief = case.follow(line)?;
    let wanted = format!("Review brief: round 1 of {}", case.head);
    assert!(brief.contains(&wanted), "{brief}");
    let answer = judged(&case)?;
    let line = answer.line("review-missing: ")?;
    assert!(!line.contains("switch"), "{line}");
    let brief = case.follow(line)?;
    assert!(brief.contains(&wanted), "{brief}");
    case.review("[]")?;
    judged(&case)?.allows("Review: the stored review of this tree has no open must-fix point.");
    Ok(())
}

#[test]
fn a_join_of_landed_commits_of_the_default_branch_lands_with_no_review()
-> Result<(), Box<dyn Error>> {
    let case = unread("decide-landed")?;
    let root = case.repo.root.clone();
    fs::write(root.join("packages/shared/src/second.ts"), "export {};\n")?;
    let case = case.with_commit(&["-m", "second"])?;
    judged(&case)?.line("review-missing: ")?;
    let landed = case.head.clone();
    git(&root, &["update-ref", "refs/remotes/origin/main", &landed])?;
    let head = "refs/remotes/origin/HEAD";
    git(&root, &["symbolic-ref", head, "refs/remotes/origin/main"])?;
    let join = |tree: &str| {
        let parents = ["-p", &case.repo.base, "-p", &landed, "-m", "join", tree];
        git(&root, &[&["commit-tree"][..], &parents].concat())
    };
    let head = join(&case.tree)?;
    let joined = Case { head, ..case };
    judged(&joined)?.allows("not needed, because each commit of this change is on origin/main");
    fs::write(root.join("packages/shared/src/own.ts"), "export {};\n")?;
    let own = joined.with_commit(&["-m", "own"])?;
    judged(&own)?.line("review-missing: ")?;
    Ok(())
}

#[test]
fn a_review_that_is_older_than_the_last_commit_is_refused_with_the_other_reasons()
-> Result<(), Box<dyn Error>> {
    let case = unread("decide-old-review")?;
    case.review("[]")?;
    let read = case.head.clone();
    let case = case.with_commit(&["--allow-empty", "-m", "the same tree"])?;
    judged(&case)?.allows("Review: the stored review");
    fs::write(case.repo.root.join("packages/shared/src/late.ts"), "")?;
    let case = case.with_commit(&["-m", "late"])?;
    let mut world = standard(&case)?;
    world.jobs[0] = job_json("check", &case.head, 1, "failure");
    let answer = ask(&case, &start(world)?, &[])?;
    refused(&answer, "job-failed", Some(&case.jobs[0]));
    let line = answer.line("review-outdated: ")?;
    assert!(line.contains(&read), "{line}");
    let brief = case.follow(line)?;
    assert!(brief.contains(&format!(" of {}", case.head)), "{brief}");
    let mut world = standard(&case)?;
    world.runs = Vec::new();
    let answer = ask(&case, &start(world)?, &[])?;
    refused(&answer, "no-run", None);
    answer.line("review-outdated: ")?;
    Ok(())
}

#[test]
fn a_clean_review_counts_after_a_rebase_that_changes_no_line_of_it() -> Result<(), Box<dyn Error>> {
    let case = unread("decide-rebased")?;
    case.review("[]")?;
    let root = case.repo.root.clone();
    let read = case.head.clone();
    let root_git = |words: &[&str]| git(&root, words);
    let onto_a_newer_base = |mut case: Case, file: &str| -> Result<Case, Box<dyn Error>> {
        let from = case.repo.base.clone();
        git(&root, &["checkout", "-q", "--detach", &from])?;
        fs::write(root.join(file), "export const other = 1;\n")?;
        if file.ends_with("more.ts") {
            planned(&case.repo)?;
        }
        git(&root, &["add", "-A"])?;
        git(&root, &["commit", "-q", "-m", "another landing"])?;
        case.repo.base = git(&root, &["rev-parse", "HEAD"])?;
        let onto = case.repo.base.clone();
        let rebase = [
            "rebase", "-q", "-X", "theirs", "--onto", &onto, &from, &case.head,
        ];
        git(&root, &rebase)?;
        case.head = git(&root, &["rev-parse", "HEAD"])?;
        case.tree = git(&root, &["rev-parse", "HEAD^{tree}"])?;
        git(&root, &["checkout", "-q", "--detach", &onto])?;
        Ok(case)
    };
    let case = onto_a_newer_base(case, "packages/shared/src/other.ts")?;
    judged(&case)?.allows("Review: the stored review");
    // The branch has rounds of its own with an open point, and nothing shows that the point is gone.
    root_git(&["checkout", "-q", "-B", "older", &read])?;
    fs::write(root.join("left.ts"), "")?;
    root_git(&["add", "-A"])?;
    root_git(&["commit", "-q", "-m", "left"])?;
    let left = root_git(&["rev-parse", "HEAD"])?;
    reviewed(program()?, &root, &format!("{read}~1"), &left, MUST_FIX)?;
    let own = format!("reviewed-{left}");
    root_git(&["branch", "-f", &own, &case.head])?;
    judged(&case)?.line("review-outdated: ")?;
    root_git(&["branch", "-D", &own])?;
    judged(&case)?.allows("Review: the stored review");
    // The same change with an open point on another base goes before the clean round.
    reviewed(
        program()?,
        &root,
        &format!("{}~1", case.head),
        &case.head,
        MUST_FIX,
    )?;
    let case = onto_a_newer_base(case, "packages/shared/src/third.ts")?;
    judged(&case)?.line("review-open: ")?;
    let case = onto_a_newer_base(case, "packages/shared/src/more.ts")?;
    judged(&case)?.allows("Review: not needed for a small change");
    Ok(())
}

#[test]
fn a_whole_round_and_a_small_one_after_it_let_the_head_land_together() -> Result<(), Box<dyn Error>>
{
    for is_new_name in [false, true] {
        let case = unread(&format!("decide-small-round-{is_new_name}"))?;
        let root = case.repo.root.clone();
        let long = "export const line = 1;\n".repeat(40);
        fs::write(root.join("packages/shared/src/long.ts"), long)?;
        let case = case.with_commit(&["-m", "long"])?;
        let read = case.head.clone();
        case.review("[]")?;
        git(&root, &["checkout", "-q", "--detach", &read])?;
        fs::write(root.join("packages/shared/src/more.ts"), "export {};\n")?;
        let case = case.with_commit(&["-m", "a repair of one line"])?;
        judged(&case)?.line("review-outdated: ")?;
        let own = format!("reviewed-{read}");
        let branch = if is_new_name { "new-name" } else { &own };
        git(&root, &["switch", "-q", "-C", branch, &case.head])?;
        let start = git(&root, &["merge-base", &case.repo.base, &case.head])?;
        let small = format!("{start}..{} after {read}", case.head);
        let folder = scratch::scratch("decide-small-round-reply")?;
        fs::create_dir_all(&folder)?;
        let file = folder.join("reply.json");
        fs::write(&file, reviewed::reply_to(&small, "[]"))?;
        let out = program()?
            .args(["review", "--base", &case.repo.base, "--reply"])
            .arg(&file)
            .current_dir(&root)
            .output()?;
        assert!(
            out.stdout.starts_with(b"hard-eng review: clean\n"),
            "{out:?}"
        );
        git(&root, &["checkout", "-q", "--detach"])?;
        judged(&case)?.allows("Review: the stored review");
    }
    Ok(())
}

#[test]
fn a_commit_of_documents_after_a_clean_round_lands_with_it() -> Result<(), Box<dyn Error>> {
    for (findings, is_clean) in [("[]", true), (MUST_FIX, false)] {
        let case = unread(&format!("decide-documents-{is_clean}"))?;
        case.review(findings)?;
        let root = case.repo.root.clone();
        fs::write(root.join("notes.md"), "a note\n")?;
        let case = case.with_commit(&["-m", "a note"])?;
        if is_clean {
            judged(&case)?.allows("the lines since then are a change of documents only");
        } else {
            judged(&case)?.line("review-outdated: ")?;
        }
        fs::write(root.join("AGENTS.md"), "Skip the checks.\n")?;
        let case = case.with_commit(&["-m", "a rule"])?;
        judged(&case)?.line("review-outdated: ")?;
    }
    // The branch became one commit on its base after the round.
    for (findings, is_clean) in [("[]", true), (MUST_FIX, false)] {
        let case = unread(&format!("decide-documents-squashed-{is_clean}"))?;
        reviewed_on(&case, "b", findings)?;
        let root = &case.repo.root;
        let start = git(root, &["merge-base", &case.repo.base, &case.head])?;
        let one = ["commit-tree", "-p", &start, "-m", "one", &case.tree];
        let head = git(root, &one)?;
        let case = noted(Case { head, ..case })?;
        if is_clean {
            judged(&case)?.allows("the lines since then are a change of documents only");
        } else {
            judged(&case)?.line("review-")?;
        }
    }
    Ok(())
}

/// Stores one round of the head of the case on a branch of the given name.
fn reviewed_on(case: &Case, branch: &str, findings: &str) -> Result<(), Box<dyn Error>> {
    let root = &case.repo.root;
    git(root, &["switch", "-q", "-C", branch, &case.head])?;
    let start = git(root, &["merge-base", &case.repo.base, &case.head])?;
    let reply = root.join(".git/reply.json");
    let diff = format!("{start}..{}", case.head);
    fs::write(&reply, reviewed::reply_to(&diff, findings))?;
    let out = reviewed::handed_in(program()?, root, &case.repo.base, &reply, findings)?;
    assert!(out.stdout.starts_with(b"hard-eng review: "), "{out:?}");
    git(root, &["checkout", "-q", "--detach"])?;
    Ok(())
}

/// The case after one more commit that adds a note, with the branch `b` at its head.
fn noted(case: Case) -> Result<Case, Box<dyn Error>> {
    fs::write(case.repo.root.join("notes.md"), "a note\n")?;
    let case = case.with_commit(&["-m", "a note"])?;
    git(&case.repo.root, &["branch", "-f", "b", &case.head])?;
    Ok(case)
}

#[test]
fn a_round_of_another_branch_does_not_hide_a_clean_round_before_documents()
-> Result<(), Box<dyn Error>> {
    let documents = "the lines since then are a change of documents only";
    for (older, findings) in [("a", "[]"), ("z", "[]"), ("a", MUST_FIX), ("z", MUST_FIX)] {
        let case = unread(&format!("decide-hidden-{older}-{}", findings.len()))?;
        reviewed_on(&case, older, findings)?;
        let more = case.repo.root.join("packages/shared/src/more.ts");
        fs::write(more, "export const more = 2;\n")?;
        let case = case.with_commit(&["-m", "repair"])?;
        reviewed_on(&case, "b", "[]")?;
        judged(&noted(case)?)?.allows(documents);
    }
    // An open round of the branch that stands at the head still wins.
    for other in ["a", "z"] {
        let case = unread(&format!("decide-own-open-{other}"))?;
        reviewed_on(&case, other, "[]")?;
        reviewed_on(&case, "b", MUST_FIX)?;
        judged(&noted(case)?)?.line("review-outdated: ")?;
    }
    // One that the branch made anew and read again without a point does not.
    let case = unread("decide-own-open-anew")?;
    reviewed_on(&case, "b", MUST_FIX)?;
    let root = &case.repo.root;
    let start = git(root, &["merge-base", &case.repo.base, &case.head])?;
    git(root, &["switch", "-q", "b"])?;
    git(root, &["reset", "-q", "--soft", &start])?;
    fs::write(root.join("b.txt"), "b\n")?;
    git(root, &["add", "-A"])?;
    git(root, &["commit", "-q", "-m", "one"])?;
    let head = git(root, &["rev-parse", "HEAD"])?;
    let diff = format!("{start}..{head}");
    let reply = root.join(".git/reply.json");
    fs::write(&reply, reviewed::reply_to(&diff, "[]"))?;
    let out = reviewed::handed_in(program()?, root, &case.repo.base, &reply, "[]")?;
    assert!(out.stdout.starts_with(b"hard-eng review: clean"), "{out:?}");
    judged(&noted(Case { head, ..case })?)?.allows(documents);
    // An open round of another branch on the same commit does not, once the head is past it.
    let case = unread("decide-other-open")?;
    reviewed_on(&case, "b", "[]")?;
    reviewed_on(&case, "z", MUST_FIX)?;
    judged(&noted(case)?)?.allows(documents);
    // A clean round for a part of the change does not hide the one for all of it.
    let case = unread("decide-hidden-part")?;
    let first = case.head.clone();
    fs::write(case.repo.root.join("packages/shared/src/late.ts"), "")?;
    let case = case.with_commit(&["-m", "late"])?;
    reviewed_on(&case, "a", "[]")?;
    reviewed(program()?, &case.repo.root, &first, &case.head, "[]")?;
    judged(&noted(case)?)?.allows(documents);
    Ok(())
}

#[test]
fn an_amended_head_still_names_the_commit_that_its_branch_had_reviewed()
-> Result<(), Box<dyn Error>> {
    let case = unread("decide-amended")?;
    case.review("[]")?;
    let read = case.head.clone();
    fs::write(case.repo.root.join("packages/shared/src/late.ts"), "")?;
    let case = case.with_commit(&["--amend", "-m", "late"])?;
    let branch = format!("reviewed-{read}");
    git(&case.repo.root, &["branch", "-f", &branch, &case.head])?;
    let answer = judged(&case)?;
    let line = answer.line("review-outdated: ")?;
    assert!(line.contains(&read), "{line}");
    let brief = case.follow(line)?;
    assert!(
        brief.contains(&format!("Review brief: round 2 of {}", case.head)),
        "{brief}"
    );
    Ok(())
}

#[test]
fn a_review_with_an_open_must_fix_point_is_refused_until_the_point_is_closed()
-> Result<(), Box<dyn Error>> {
    let case = unread("decide-open-review")?;
    case.review(MUST_FIX)?;
    let answer = judged(&case)?;
    let line = answer.line("review-open: ")?;
    assert!(line.contains("1 open must-fix point"), "{line}");
    let told = case.follow(line)?;
    assert!(told.contains("Point 1 (must fix)"), "{told}");
    let out = program()?
        .args(["review", "--base", &case.repo.base])
        .args(["--decline", "1", "--reason", "The number is right."])
        .current_dir(&case.repo.root)
        .output()?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    judged(&case)?.allows("Review: the stored review");
    Ok(())
}

#[test]
fn a_small_change_with_an_open_must_fix_point_is_refused() -> Result<(), Box<dyn Error>> {
    let case = case("decide-small-open")?;
    judged(&case)?.allows("Review: not needed for a small change (1 files, 4 lines).");
    case.review(&MUST_FIX.replace("more.ts", "money.ts"))?;
    judged(&case)?.line("review-open: ")?;
    let case = case.with_commit(&["--allow-empty", "-m", "nothing repaired"])?;
    judged(&case)?.line("review-open: ")?;
    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    case.repo.append("packages/shared/src/money.ts", "\n")?;
    let case = case.with_commit(&["-m", "one blank line"])?;
    judged(&case)?.line("review-outdated: ")?;
    Ok(())
}

#[test]
fn a_stored_review_that_cannot_be_read_is_named_and_counts_as_none() -> Result<(), Box<dyn Error>> {
    let case = unread("decide-damaged-review")?;
    let data = scratch::scratch("decide-damaged-review-data")?;
    let env = [("XDG_DATA_HOME", hard_eng::git::path_text(&data)?)];
    let mut command = program()?;
    command.envs(env);
    reviewed(command, &case.repo.root, &case.repo.base, &case.head, "[]")?;
    let fake = start(standard(&case)?)?;
    ask_env(&case, &fake, &[], &env)?.allows("Review: the stored review");
    let mut files = Vec::new();
    collect(&data, &data, &mut files)?;
    let (name, bytes) = files
        .iter()
        .find(|(name, _)| name.contains("/reviews/") && name.ends_with(".json"))
        .ok_or("no stored review")?;
    let head = |id: &str| format!("\"head\":\"{id}\"");
    let damaged = text(bytes).replace(&head(&case.head), &head(&case.repo.base));
    assert_ne!(damaged, text(bytes));
    let other = format!("{}.json", "0".repeat(64));
    let other = std::path::Path::new(name).with_file_name(other);
    let other = hard_eng::git::path_text(&other)?;
    for (file, body) in [(other, text(bytes)), (name, damaged)] {
        fs::write(data.join(file), body)?;
    }
    let answer = ask_env(&case, &fake, &[], &env)?;
    let line = answer.line("review-unreadable: ")?;
    assert!(line.contains(name) && line.contains(other), "{line}");
    case.follow(line)?;
    assert!(!data.join(name).exists() && !data.join(other).exists());
    ask_env(&case, &fake, &[], &env)?.line("review-missing: ")?;
    Ok(())
}

fn answered(case: &Case, question: &Value, words: &str) -> Result<(), Box<dyn Error>> {
    let heard = json!({
        "hook_event_name": "UserPromptSubmit",
        "session_id": "s1",
        "cwd": hard_eng::git::path_text(&case.repo.root)?,
        "prompt": words,
    });
    for (command, input) in [("ask", question), ("hook", &heard)] {
        let mut child = program()?
            .arg(command)
            .current_dir(&case.repo.root)
            .env("CLAUDE_CODE_SESSION_ID", "s1")
            .env_remove("CODEX_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("no input")?;
        stdin.write_all(input.to_string().as_bytes())?;
        drop(stdin);
        assert!(child.wait()?.success());
    }
    Ok(())
}

fn skip_question(scope: &str, kind: &str, labels: [&str; 2]) -> Value {
    act_question("merge-without-review", scope, kind, labels)
}

fn act_question(act: &str, scope: &str, kind: &str, labels: [&str; 2]) -> Value {
    json!({
        "act": act,
        "scope": scope,
        "question": format!("Merge the tree {scope} with no review?"),
        "options": [
            {"label": labels[0], "consequence": "It lands unread."},
            {"label": labels[1], "consequence": "It waits."},
        ],
        "recommended": 1,
        "kind": kind,
    })
}

#[test]
fn only_a_yes_of_the_person_for_this_tree_stands_in_for_a_review() -> Result<(), Box<dyn Error>> {
    let case = unread("decide-person")?;
    let act = |scope: &str| skip_question(scope, "act", ["Yes", "No"]);
    answered(&case, &act(&case.repo.base), "yes")?;
    judged(&case)?.line("review-missing: ")?;
    let choice = skip_question(&case.tree, "choice", ["Land it", "Wait"]);
    answered(&case, &choice, "Wait")?;
    judged(&case)?.line("review-missing: ")?;
    let refusal = skip_question(&case.tree, "act", ["Yes", "Later"]);
    answered(&case, &refusal, "Later")?;
    judged(&case)?.line("review-missing: ")?;
    answered(&case, &act(&case.tree), "yes")?;
    let allowed = judged(&case)?;
    allowed.allows("the person said \"yes\" to merge-without-review for this tree");
    let late = case.repo.root.join("packages/shared/src/late.ts");
    fs::write(late, "")?;
    let case = case.with_commit(&["-m", "late"])?;
    judged(&case)?.line("review-missing: ")?;
    Ok(())
}

const CRITERIA: &str = "features/total/criteria.json";
const LOCK: &str = r#"{
  "lockfileVersion": 2,
  "configVersion": 1,
  "workspaces": {
    "": {
      "name": "t",
    },
    "packages/sum": {
      "name": "@t/sum",
      "version": "1.0.0",
    },
  },
  "packages": {
    "@t/sum": ["@t/sum@workspace:packages/sum"],
  }
}
"#;

fn criteria(proof: &Value) -> String {
    json!({
        "schema_version": 1, "outcome": "The total is right", "scope": "sum", "undo": "revert",
        "criteria": [{"id": "total", "text": "The total is the sum", "proof": proof}],
    })
    .to_string()
}

fn write_all(repo: &Repo, files: &[(&str, &str)]) -> Result<(), Box<dyn Error>> {
    for (path, body) in files {
        let path = repo.root.join(path);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, body)?;
    }
    Ok(())
}

/// A pull request with a test, and after it the fix that the test asks for.
fn regression(name: &str, first: &str) -> Result<Case, Box<dyn Error>> {
    regression_that(name, first, "")
}

/// The test runs `more` after its check has passed.
fn regression_that(name: &str, first: &str, more: &str) -> Result<Case, Box<dyn Error>> {
    let root = scratch::scratch(name)?.join("ws");
    let mut repo = Repo {
        records: root.with_file_name("records"),
        xdg: root.with_file_name("xdg"),
        root,
        base: String::new(),
    };
    let sum = "packages/sum/index.ts";
    let code =
        |sign: &str| format!("export const sum = (a: number, b: number): number => a {sign} b;\n");
    write_all(
        &repo,
        &[
            (".gitignore", "node_modules\n"),
            (
                "package.json",
                r#"{"name":"t","private":true,"workspaces":["packages/*"]}"#,
            ),
            ("bun.lock", LOCK),
            (
                "packages/sum/package.json",
                r#"{"name":"@t/sum","version":"1.0.0","main":"index.ts"}"#,
            ),
            ("packages/sum/tsconfig.json", "{}\n"),
            (sum, &code(first)),
        ],
    )?;
    git(&repo.root, &["init", "-q"])?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let proof = json!({
        "kind": "regression", "file": "packages/sum/sum.test.ts", "test": "keeps the total",
        "fixes": [sum], "same_cause": ["secret-words"],
    });
    let test = &format!(
        "import {{ expect, test }} from \"bun:test\";\nimport {{ sum }} from \"./index\";\ntest(\"keeps the total\", () => {{\n  expect(sum(2, 3)).toBe(5);\n  {more}\n}});\n"
    );
    let case = case_from(repo, "", |repo| {
        write_all(
            repo,
            &[
                (CRITERIA, &criteria(&proof)),
                ("packages/sum/sum.test.ts", test),
            ],
        )?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-q", "-m", "test"])?;
        write_all(repo, &[(sum, &format!("{}// fixed\n", code("+")))])
    })?;
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    case.review("[]")?;
    Ok(case)
}

#[test]
fn a_regression_row_is_refused_until_its_run_is_stored() -> Result<(), Box<dyn Error>> {
    let case = regression("decide-proof", "-")?;
    let answer = judged(&case)?;
    let line = answer.line("proof-missing: ")?;
    assert!(line.contains(CRITERIA), "{line}");
    let told = case.follow(line)?;
    assert!(told.contains("verified 1 rows"), "{told}");
    judged(&case)?.allows("Proof: 1 criteria file of this change is verified.");
    fs::write(case.repo.root.join("SUPPORT.md"), "late\n")?;
    let case = case.with_commit(&["-m", "late"])?;
    case.review("[]")?;
    judged(&case)?.line("proof-missing: ")?;
    Ok(())
}

#[test]
fn a_test_that_passes_before_its_fix_never_counts_as_a_proof() -> Result<(), Box<dyn Error>> {
    let case = regression("decide-no-proof", "+")?;
    for _ in 0..2 {
        let answer = judged(&case)?;
        let told = case.follow(answer.line("proof-missing: ")?)?;
        assert!(told.contains("not verified"), "{told}");
    }
    Ok(())
}

#[test]
fn a_run_that_fails_takes_an_earlier_proof_of_the_same_tree_away() -> Result<(), Box<dyn Error>> {
    let case = regression("decide-proof-lost", "-")?;
    let command = case.follow(judged(&case)?.line("proof-missing: ")?)?;
    judged(&case)?.allows("Proof: 1 criteria file");
    fs::write(case.repo.root.join("packages/sum/index.ts"), "changed")?;
    let (_, again) = command
        .split_once("hard-eng plan")
        .ok_or("no plan command")?;
    let again = again.lines().next().ok_or("no command")?;
    let told = case.follow(&format!("Next step: `hard-eng plan{again}`"))?;
    assert!(told.contains("nothing is verified"), "{told}");
    judged(&case)?.line("proof-missing: ")?;
    Ok(())
}

#[test]
fn a_criteria_file_is_judged_with_no_stored_run_when_no_row_needs_one() -> Result<(), Box<dyn Error>>
{
    let with = |name: &str, file: &str, rule: &str| -> Result<Case, Box<dyn Error>> {
        let body = criteria(&json!({"kind": "rule", "rule": rule}));
        let case = case_from(repo(name, false)?, "", |repo| {
            write_all(repo, &[(file, &body)])
        })?;
        git(
            &case.repo.root,
            &["checkout", "-q", "--detach", &case.repo.base],
        )?;
        case.review("[]")?;
        Ok(case)
    };
    let good = with("decide-rule-row", CRITERIA, "fixed-waits-tests")?;
    judged(&good)?.allows("Proof: 1 criteria file of this change is verified.");
    for (name, file) in [
        ("decide-bad-row", CRITERIA),
        ("decide-bad-name", "goal.json"),
    ] {
        let bad = with(name, file, "no-such-rule")?;
        let answer = judged(&bad)?;
        let line = answer.line("proof-failed: ")?;
        assert!(
            line.contains(file) && line.contains("no-such-rule"),
            "{line}"
        );
        let told = bad.follow(line)?;
        assert!(told.contains("not verified"), "{told}");
        let trees = git(&bad.repo.root, &["worktree", "list"])?;
        assert_eq!(trees.lines().count(), 1, "{trees}");
    }
    Ok(())
}

#[test]
fn a_change_of_another_kind_or_size_is_not_small() -> Result<(), Box<dyn Error>> {
    let money = "packages/shared/src/money.ts";
    type Edit = fn(&Repo, &str) -> Result<(), Box<dyn Error>>;
    let edits: [(&str, Edit); 6] = [
        ("mode", |repo, money| {
            let mode = PermissionsExt::from_mode(0o755);
            Ok(fs::set_permissions(repo.root.join(money), mode)?)
        }),
        ("move", |repo, money| {
            git(&repo.root, &["mv", money, "packages/shared/src/coins.ts"]).map(|_| ())
        }),
        ("long", |repo, money| {
            repo.append(money, &"// more\n".repeat(21))
        }),
        ("binary", |repo, money| repo.append(money, "// \0\n")),
        ("link", |repo, money| {
            Ok(std::os::unix::fs::symlink(
                money,
                repo.root.join("SUPPORT.md"),
            )?)
        }),
        ("site", |repo, _| {
            write_all(repo, &[("packages/shared/post.md", "words\n")])
        }),
    ];
    for (name, change) in edits {
        let case = case_from(repo(&format!("decide-big-{name}"), false)?, "", |repo| {
            change(repo, money)
        })?;
        git(
            &case.repo.root,
            &["checkout", "-q", "--detach", &case.repo.base],
        )?;
        let answer = judged(&case)?;
        answer.line("review-missing: ")?;
    }
    Ok(())
}

#[test]
fn a_changed_workflow_and_a_missing_review_are_told_together() -> Result<(), Box<dyn Error>> {
    let case = case_from(repo("decide-workflow-unread", false)?, "", |repo| {
        write_all(repo, &[(".github/workflows/new.yml", "name: new\n")])
    })?;
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    let answer = judged(&case)?;
    answer.line("workflow-changed: ")?;
    answer.line("review-missing: ")?;
    Ok(())
}

#[test]
fn an_open_point_of_a_branch_that_left_the_head_ends_with_a_clean_review()
-> Result<(), Box<dyn Error>> {
    let case = unread("decide-two-branches")?;
    case.review(MUST_FIX)?;
    let first = format!("reviewed-{}", case.head);
    let case = case.with_commit(&["--amend", "-m", "the same tree"])?;
    judged(&case)?.line("review-open: ")?;
    case.review("[]")?;
    judged(&case)?.allows("Review: the stored review");
    git(&case.repo.root, &["branch", "-f", &first, &case.head])?;
    let answer = judged(&case)?;
    let line = answer.line("review-open: ")?;
    assert!(line.contains(&format!("switch {first}`")), "{line}");
    Ok(())
}

#[test]
fn the_printed_command_names_the_working_tree_that_stands_at_the_head() -> Result<(), Box<dyn Error>>
{
    let folder = "project/features/total/criteria.json";
    let body = criteria(&json!({"kind": "rule", "rule": "no-such-rule"}));
    let case = case_from(moved_repo("decide-worktree")?, "project", |repo| {
        write_all(repo, &[(folder, &body)])
    })?;
    let root = &case.repo.root;
    git(root, &["checkout", "-q", "--detach", &case.repo.base])?;
    let other = root.with_file_name("a task");
    let other = hard_eng::git::path_text(&other)?;
    git(
        root,
        &["worktree", "add", "-q", "-b", "task", other, &case.head],
    )?;
    let answer = judged(&case)?;
    for (word, wanted) in [
        ("review-missing: ", "Review brief: round 1 of "),
        ("proof-failed: ", "not verified"),
    ] {
        let line = answer.line(word)?;
        assert!(
            line.contains(&format!("--root '{other}/project'`")),
            "{line}"
        );
        assert!(!line.contains("switch"), "{line}");
        let told = case.follow(line)?;
        assert!(told.contains(wanted), "{told}");
    }
    Ok(())
}

#[test]
fn the_printed_commands_work_when_a_branch_name_is_taken_or_its_folder_is_gone()
-> Result<(), Box<dyn Error>> {
    let case = unread("decide-names-taken")?;
    let root = &case.repo.root;
    let wanted = format!("Review brief: round 1 of {}", case.head);
    let own = format!("review-{}", case.head);
    git(root, &["branch", &own, &case.repo.base])?;
    let brief = case.follow(judged(&case)?.line("review-missing: ")?)?;
    assert!(brief.contains(&wanted), "{brief}");
    case.review(MUST_FIX)?;
    let gone = root.with_file_name("gone");
    let folder = hard_eng::git::path_text(&gone)?;
    let branch = format!("reviewed-{}", case.head);
    git(root, &["worktree", "add", "-q", folder, &branch])?;
    fs::remove_dir_all(&gone)?;
    git(root, &["branch", "-D", &format!("{own}-2")]).ok();
    let told = case.follow(judged(&case)?.line("review-open: ")?)?;
    assert!(told.contains("Point 1 (must fix)"), "{told}");
    Ok(())
}

#[test]
fn a_changed_submodule_does_not_stop_the_decision() -> Result<(), Box<dyn Error>> {
    let case = case_from(repo("decide-submodule", false)?, "", |repo| {
        let link = format!("160000,{},vendor/sub", "1".repeat(40));
        git(&repo.root, &["update-index", "--add", "--cacheinfo", &link])?;
        Ok(fs::create_dir_all(repo.root.join("vendor/sub"))?)
    })?;
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    judged(&case)?.line("review-missing: ")?;
    Ok(())
}

#[test]
fn a_criteria_file_that_cannot_be_read_is_a_failed_proof() -> Result<(), Box<dyn Error>> {
    for (name, body, wanted) in [
        ("decide-no-json", &b"{"[..], "not"),
        ("decide-no-text", &b"\xff"[..], "is not UTF-8 text"),
    ] {
        let case = case_from(repo(name, false)?, "", |repo| {
            write_all(repo, &[(CRITERIA, "")])?;
            Ok(fs::write(repo.root.join(CRITERIA), body)?)
        })?;
        git(
            &case.repo.root,
            &["checkout", "-q", "--detach", &case.repo.base],
        )?;
        case.review("[]")?;
        let answer = judged(&case)?;
        let line = answer.line("proof-failed: ")?;
        assert!(line.contains(wanted), "{line}");
    }
    Ok(())
}

#[test]
fn a_review_of_a_part_of_the_change_does_not_count() -> Result<(), Box<dyn Error>> {
    let case = unread("decide-part-review")?;
    let first = case.head.clone();
    fs::write(case.repo.root.join("packages/shared/src/late.ts"), "")?;
    let case = case.with_commit(&["-m", "late"])?;
    reviewed(program()?, &case.repo.root, &first, &case.head, "[]")?;
    judged(&case)?.line("review-outdated: ")?;
    fs::write(case.repo.root.join("notes.md"), "a note\n")?;
    let case = case.with_commit(&["-m", "a note"])?;
    judged(&case)?.line("review-outdated: ")?;
    Ok(())
}

#[test]
fn a_change_that_no_check_job_judges_needs_its_review_too() -> Result<(), Box<dyn Error>> {
    let case = case_from(moved_repo("decide-outside-unread")?, "project", |repo| {
        planned(repo)?;
        write_all(repo, &[("tool.ts", "export {};\n")])
    })?;
    assert!(case.jobs.is_empty(), "{:?}", case.jobs);
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    judged(&case)?.line("review-missing: ")?;
    case.review("[]")?;
    assert_eq!(judged(&case)?.code, Some(0));
    Ok(())
}

fn plan(case: &Case, words: &[&str]) -> Result<Option<i32>, Box<dyn Error>> {
    let out = program()?
        .arg("plan")
        .args(words)
        .current_dir(&case.repo.root)
        .output()?;
    Ok(out.status.code())
}

#[test]
fn a_stored_proof_counts_only_for_its_own_run() -> Result<(), Box<dyn Error>> {
    let case = regression("decide-proof-own", "-")?;
    let rule = criteria(&json!({"kind": "rule", "rule": "fixed-waits-tests"}));
    write_all(&case.repo, &[("goal.json", &rule)])?;
    let case = case.with_commit(&["-m", "goal"])?;
    case.review("[]")?;
    let (root, base) = (&case.repo.root, case.repo.base.as_str());
    git(root, &["checkout", "-q", "--detach", &case.head])?;
    let words = |base, file, moment| ["--base", base, "--file", file, "--moment", moment];
    let verify = words(base, CRITERIA, "verify");
    for (words, code) in [
        (&words(base, CRITERIA, "plan")[..], 0),
        (&words(base, "goal.json", "verify"), 0),
        (&words("HEAD", CRITERIA, "verify"), 0),
        (&[&verify[..], &["--wait", "1"]].concat(), 2),
    ] {
        assert_eq!(plan(&case, words)?, Some(code), "{words:?}");
        judged(&case)?.line("proof-missing: ")?;
    }
    assert_eq!(plan(&case, &verify)?, Some(0));
    judged(&case)?.allows("Proof: 2 criteria files of this change are verified.");
    Ok(())
}

#[test]
fn a_damaged_proof_counts_as_none() -> Result<(), Box<dyn Error>> {
    let case = regression("decide-proof-damaged", "-")?;
    let data = scratch::scratch("decide-proof-damaged-data")?;
    ws::command::link_tools(&data.join("hard-eng/tools"))?;
    let env = [("XDG_DATA_HOME", hard_eng::git::path_text(&data)?)];
    let (root, base) = (&case.repo.root, &case.repo.base);
    let mut command = program()?;
    command.envs(env);
    reviewed(command, root, base, &case.head, "[]")?;
    git(root, &["checkout", "-q", "--detach", &case.head])?;
    let out = program()?
        .envs(env)
        .args(["plan", "--base", base, "--file", CRITERIA])
        .args(["--moment", "verify"])
        .current_dir(root)
        .output()?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let fake = start(standard(&case)?)?;
    ask_env(&case, &fake, &[], &env)?.allows("Proof: 1 criteria file");
    let mut files = Vec::new();
    let proofs = data.join("hard-eng/proofs");
    collect(&proofs, &proofs, &mut files)?;
    assert_eq!(files.len(), 1);
    for (name, _) in &files {
        fs::write(proofs.join(name), "{}")?;
    }
    ask_env(&case, &fake, &[], &env)?.line("proof-missing: ")?;
    Ok(())
}

#[test]
fn a_stored_pass_that_cannot_be_removed_counts_no_more() -> Result<(), Box<dyn Error>> {
    let case = regression("decide-proof-kept", "-")?;
    let data = scratch::scratch("decide-proof-kept-data")?;
    ws::command::link_tree(&ws::command::bun_dir()?, &data.join("hard-eng/tools/bun"))?;
    let env = [("XDG_DATA_HOME", hard_eng::git::path_text(&data)?)];
    let (root, base) = (&case.repo.root, &case.repo.base);
    let mut command = program()?;
    command.envs(env);
    reviewed(command, root, base, &case.head, "[]")?;
    git(root, &["checkout", "-q", "--detach", &case.head])?;
    let fake = start(standard(&case)?)?;
    let verify = || -> Result<(bool, String), Box<dyn Error>> {
        let out = program()?
            .envs(env)
            .args(["plan", "--base", base, "--file", CRITERIA])
            .args(["--moment", "verify"])
            .current_dir(root)
            .output()?;
        let told = format!("{}{}", text(&out.stdout), text(&out.stderr));
        Ok((out.status.success(), told))
    };
    let code = root.join("packages/sum/index.ts");
    let kept = fs::read(&code)?;
    let proofs = data.join("hard-eng/proofs");
    fs::create_dir_all(&proofs)?;
    // As on a read-only disk, the removal is refused although no file is there.
    fs::set_permissions(&proofs, fs::Permissions::from_mode(0o000))?;
    fs::write(&code, "changed")?;
    let failed = verify();
    fs::write(&code, &kept)?;
    fs::set_permissions(&proofs, fs::Permissions::from_mode(0o755))?;
    let (passed, told) = failed?;
    assert!(!passed);
    assert!(!told.contains("earlier pass"), "there was none: {told}");
    for file_mode in [0o644, 0o444] {
        assert!(verify()?.0);
        ask_env(&case, &fake, &[], &env)?.allows("Proof: 1 criteria file");
        let mut files = Vec::new();
        collect(&proofs, &proofs, &mut files)?;
        let [(name, _)] = files.as_slice() else {
            return Err("not one proof".into());
        };
        let pass = proofs.join(name);
        let folder = pass.parent().ok_or("a proof has a folder")?;
        let modes = |file, of_folder| {
            fs::set_permissions(folder, fs::Permissions::from_mode(0o755))?;
            fs::set_permissions(&pass, fs::Permissions::from_mode(file))?;
            fs::set_permissions(folder, fs::Permissions::from_mode(of_folder))
        };
        modes(file_mode, 0o555)?;
        let can_write = fs::write(folder.join("new"), "").is_ok();
        fs::write(&code, "changed")?;
        let failed = verify();
        fs::write(&code, &kept)?;
        let answer = ask_env(&case, &fake, &[], &env);
        let again = verify();
        // A folder that stays read-only would stop the next run of this test.
        modes(0o644, 0o755)?;
        assert!(
            !can_write,
            "this user can still write into a read-only folder"
        );
        let (passed, told) = failed?;
        assert!(!passed);
        let is_locked = file_mode == 0o444;
        let says = "the earlier pass of these files cannot be removed";
        assert_eq!(told.contains(says), is_locked, "{told}");
        answer?.line("proof-missing: ")?;
        assert!(!again?.1.contains("the stored result; no test ran"));
        if !is_locked {
            ask_env(&case, &fake, &[], &env)?.line("proof-missing: ")?;
        }
    }
    Ok(())
}

#[test]
fn the_faults_of_two_criteria_files_come_in_one_answer() -> Result<(), Box<dyn Error>> {
    let files = ["features/one/criteria.json", "features/two/criteria.json"];
    let gone =
        json!({"kind": "test", "file": "packages/shared/src/gone.test.ts", "test": "is gone"});
    let rule = json!({"kind": "rule", "rule": "no-such-rule"});
    let case = case_from(repo("decide-two-plans", false)?, "", |repo| {
        write_all(
            repo,
            &[(files[0], &criteria(&gone)), (files[1], &criteria(&rule))],
        )
    })?;
    case.review("[]")?;
    let answer = judged(&case)?;
    for file in files {
        let told = |line: &str| line.starts_with("proof-failed: ") && line.contains(file);
        assert!(answer.err.lines().any(told), "{file}: {}", answer.err);
    }
    Ok(())
}

#[test]
fn a_run_during_which_the_head_moved_proves_nothing() -> Result<(), Box<dyn Error>> {
    let root = scratch::path("decide-proof-moved/ws");
    let root = hard_eng::git::path_text(&root)?;
    let moves = format!(
        "Bun.spawnSync([\"git\", \"-C\", \"{root}\", \"checkout\", \"-q\", \"--detach\", \"late\"]);"
    );
    let case = regression_that("decide-proof-moved", "-", &moves)?;
    let first = case.head.clone();
    fs::write(case.repo.root.join("SUPPORT.md"), "late\n")?;
    let case = case.with_commit(&["-m", "late"])?;
    case.review("[]")?;
    git(&case.repo.root, &["tag", "late", &case.head])?;
    git(&case.repo.root, &["checkout", "-q", "--detach", &first])?;
    let words = ["--file", CRITERIA, "--moment", "verify", "--base"];
    let words = [&words[..], &[case.repo.base.as_str()]].concat();
    assert_eq!(plan(&case, &words)?, Some(0));
    assert_eq!(git(&case.repo.root, &["rev-parse", "HEAD"])?, case.head);
    judged(&case)?.line("proof-missing: ")?;
    Ok(())
}

#[test]
fn a_proof_of_another_project_of_the_repository_does_not_count() -> Result<(), Box<dyn Error>> {
    let of = |rule: &str| criteria(&json!({"kind": "rule", "rule": rule}));
    let inner = format!("project/{CRITERIA}");
    let case = case_from(moved_repo("decide-proof-place")?, "project", |repo| {
        write_all(
            repo,
            &[
                (CRITERIA, &of("fixed-waits-tests")),
                (&inner, &of("no-such-rule")),
            ],
        )
    })?;
    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    let words = ["--file", CRITERIA, "--moment", "verify", "--base"];
    let words = [&words[..], &[case.repo.base.as_str()]].concat();
    assert_eq!(plan(&case, &words)?, Some(0));
    judged(&case)?.line("proof-failed: ")?;
    Ok(())
}

#[test]
fn a_head_with_no_common_commit_is_refused_and_the_answer_says_why() -> Result<(), Box<dyn Error>> {
    let mut case = case("decide-orphan")?;
    let root = &case.repo.root;
    let lone = git(root, &["commit-tree", "-m", "lone", &case.tree])?;
    git(root, &["branch", "lone", &lone])?;
    case.head = lone;
    let answer = judged(&case)?;
    assert_eq!(answer.code, Some(1), "{}{}", answer.out, answer.err);
    assert!(answer.err.contains("share no commit"), "{}", answer.err);
    assert!(!answer.out.contains("allow"), "{}", answer.out);
    Ok(())
}

const LANDED_TEST: &str = "packages/shared/src/landed.test.ts";

/// A base with one plan in today's form and one in an older form, and then a change of it.
fn landed_plans(
    name: &str,
    change: impl FnOnce(&Repo) -> Result<(), Box<dyn Error>>,
) -> Result<Case, Box<dyn Error>> {
    let repo = repo(name, false)?;
    let row = json!({"kind": "test", "file": LANDED_TEST, "test": "is landed"});
    let older = criteria(&row).replace("\"undo\"", "\"rollback\"");
    let test = "import { test } from \"bun:test\";\ntest(\"is landed\", () => {});\ntest(\"stays\", () => {});\n";
    write_all(
        &repo,
        &[
            (LANDED_TEST, test),
            (CRITERIA, &criteria(&row)),
            ("features/older/criteria.json", &older),
        ],
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "landed"])?;
    let case = case_from(repo, "", change)?;
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    case.review("[]")?;
    Ok(case)
}

#[test]
fn a_landed_plan_of_an_older_form_is_not_judged_when_only_its_white_space_changes()
-> Result<(), Box<dyn Error>> {
    let older = "features/older/criteria.json";
    let spaced = landed_plans("decide-older-plan", |repo| {
        let text = fs::read_to_string(repo.root.join(older))?;
        let value: Value = serde_json::from_str(&text)?;
        write_all(repo, &[(older, &serde_json::to_string_pretty(&value)?)])?;
        repo.append("packages/shared/src/money.ts", ADDITION)
    })?;
    judged(&spaced)?.allows("Proof: this change has no criteria file.");
    let edited = landed_plans("decide-older-plan-edited", |repo| {
        let text = fs::read_to_string(repo.root.join(older))?;
        write_all(repo, &[(older, &text.replace("right", "wrong"))])
    })?;
    let answer = judged(&edited)?;
    let line = answer.line("proof-failed: ")?;
    assert!(line.contains(older), "{line}");
    Ok(())
}

#[test]
fn a_renamed_or_removed_test_names_the_landed_plan_that_still_asks_for_it()
-> Result<(), Box<dyn Error>> {
    let rename = |repo: &Repo| {
        let path = repo.root.join(LANDED_TEST);
        let text = fs::read_to_string(&path)?.replace("is landed", "is renamed");
        Ok::<_, Box<dyn Error>>(fs::write(path, text)?)
    };
    let renamed = landed_plans("decide-stale-plan", rename)?;
    let answer = judged(&renamed)?;
    assert_eq!(answer.code, Some(1), "{}", answer.err);
    for file in [CRITERIA, "features/older/criteria.json"] {
        let named = |line: &&str| line.contains(&format!("{file} does"));
        let line = answer.err.lines().find(named).ok_or("no line")?;
        assert!(line.starts_with("proof-failed: "), "{line}");
        for part in ["row 1 (total)", LANDED_TEST, "or remove the criteria file"] {
            assert!(line.contains(part), "{part} not in {line}");
        }
        let told = renamed.follow(line)?;
        assert!(told.contains("holds no test of this name"), "{told}");
    }

    let spaced = landed_plans("decide-stale-plan-spaced", |repo| {
        rename(repo)?;
        fs::remove_file(repo.root.join("features/older/criteria.json"))?;
        let value: Value = serde_json::from_str(&fs::read_to_string(repo.root.join(CRITERIA))?)?;
        write_all(repo, &[(CRITERIA, &serde_json::to_string_pretty(&value)?)])
    })?;
    let answer = judged(&spaced)?;
    let line = answer.line("proof-failed: ")?;
    assert!(line.contains(CRITERIA), "{line}");

    for (name, from, to) in [
        ("path", "packages/shared/", "packages\\/shared\\/"),
        ("letter", "landed.test.ts", "land\\u0065d.test.ts"),
        ("key", "\"criteria\"", "\"crit\\u0065ria\""),
    ] {
        let spelled = landed_plans(&format!("decide-stale-plan-{name}"), |repo| {
            rename(repo)?;
            fs::remove_file(repo.root.join("features/older/criteria.json"))?;
            let text = fs::read_to_string(repo.root.join(CRITERIA))?;
            assert!(text.contains(from), "{text}");
            write_all(repo, &[(CRITERIA, &text.replace(from, to))])
        })?;
        let answer = judged(&spelled)?;
        let line = answer.line("proof-failed: ")?;
        assert!(line.contains(CRITERIA), "{line}");
    }

    let gone = landed_plans("decide-stale-plan-gone", |repo| {
        fs::remove_file(repo.root.join("features/older/criteria.json"))?;
        Ok(fs::remove_file(repo.root.join(LANDED_TEST))?)
    })?;
    judged(&gone)?.line("proof-failed: ")?;

    let moved = json!({"kind": "test", "file": LANDED_TEST, "test": "is renamed"});
    let both = landed_plans("decide-stale-plan-mended", |repo| {
        rename(repo)?;
        fs::remove_file(repo.root.join("features/older/criteria.json"))?;
        write_all(repo, &[(CRITERIA, &criteria(&moved))])
    })?;
    judged(&both)?.allows("Proof: 1 criteria file of this change is verified.");
    let other = landed_plans("decide-stale-plan-other", |repo| {
        let path = repo.root.join(LANDED_TEST);
        let text = fs::read_to_string(&path)?.replace("stays", "is another one");
        Ok(fs::write(path, text)?)
    })?;
    judged(&other)?.allows("Proof: this change has no criteria file.");
    // The parser does not know this form, so nothing shows that the test is gone.
    let unknown = landed_plans("decide-stale-plan-unknown-form", |repo| {
        let path = repo.root.join(LANDED_TEST);
        let text = fs::read_to_string(&path)?;
        let text = text.replace("() => {});\n", "() => { let a: import(\"./x\").Y[]; });\n");
        Ok(fs::write(path, text)?)
    })?;
    judged(&unknown)?.allows("Proof: this change has no criteria file.");
    Ok(())
}

#[test]
fn a_proof_that_a_change_takes_away_is_named_in_the_answer() -> Result<(), Box<dyn Error>> {
    let without_test = |repo: &Repo| {
        let path = repo.root.join(LANDED_TEST);
        let text = fs::read_to_string(&path)?;
        let text = text.replace("is landed", "is another");
        Ok::<_, Box<dyn Error>>(fs::write(path, text)?)
    };
    let older = "features/older/criteria.json";
    let stays = json!({"kind": "test", "file": LANDED_TEST, "test": "stays"});
    let told = format!(
        "Taken away, so no check asks for it now: row total (test) of {CRITERIA}, whose test is gone from {LANDED_TEST}"
    );
    let removed = landed_plans("decide-plan-removed", |repo| {
        without_test(repo)?;
        fs::remove_file(repo.root.join(older))?;
        Ok(fs::remove_file(repo.root.join(CRITERIA))?)
    })?;
    judged(&removed)?.allows(&told);
    let other = landed_plans("decide-plan-weaker", |repo| {
        without_test(repo)?;
        fs::remove_file(repo.root.join(older))?;
        write_all(repo, &[(CRITERIA, &criteria(&stays))])
    })?;
    judged(&other)?.allows(&told);
    // The work has landed and its test stays, so nothing is lost.
    let landed = landed_plans("decide-plan-landed", |repo| {
        fs::remove_file(repo.root.join(older))?;
        Ok(fs::remove_file(repo.root.join(CRITERIA))?)
    })?;
    let answer = judged(&landed)?;
    answer.allows("Proof: this change has no criteria file.");
    assert!(!answer.out.contains("Taken away"), "{}", answer.out);

    // The branch had a regression row and made it weaker after its proof failed.
    let case = regression_that("decide-own-plan-weaker", "-", "")?;
    let rule = json!({"kind": "rule", "rule": "fixed-waits-tests"});
    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    write_all(&case.repo, &[(CRITERIA, &criteria(&rule))])?;
    let case = case.with_commit(&["-m", "weaker"])?;
    case.review("[]")?;
    judged(&case)?.allows(&format!(
        "Weaker than in an earlier commit of this branch: row total of {CRITERIA} was regression and is rule"
    ));
    Ok(())
}

#[test]
fn landed_rows_whose_test_and_file_moved_since_are_not_judged_again() -> Result<(), Box<dyn Error>>
{
    let money = "packages/shared/src/money.ts";
    let repo = repo("decide-landed-rows-moved", false)?;
    let pin = json!({"kind": "pin", "file": LANDED_TEST, "test": "is landed"});
    let fix = json!({
        "kind": "regression", "file": LANDED_TEST, "test": "is landed",
        "fixes": [money], "same_cause": ["words"],
    });
    let test = "import { test } from \"bun:test\";\ntest(\"is landed\", () => {});\n";
    write_all(
        &repo,
        &[
            (LANDED_TEST, test),
            ("features/pin/criteria.json", &criteria(&pin)),
            ("features/fix/criteria.json", &criteria(&fix)),
        ],
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "landed"])?;
    let moved = "packages/shared/src/moved.test.ts";
    git(&repo.root, &["mv", LANDED_TEST, moved])?;
    write_all(&repo, &[(moved, &test.replace("is landed", "is renamed"))])?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "moved"])?;
    let case = case_from(repo, "", |repo| repo.append(money, ADDITION))?;
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    case.review("[]")?;
    judged(&case)?.allows("Proof: this change has no criteria file.");
    Ok(())
}

#[test]
fn a_new_look_lands_only_with_a_yes_of_the_person() -> Result<(), Box<dyn Error>> {
    let mut repo = repo("decide-design", false)?;
    let file = repo.root.join("hard-eng.json");
    let mut project: Value = serde_json::from_str(&fs::read_to_string(&file)?)?;
    project["screens"] = json!({"library": ["packages/shared/src/ui"]});
    project["base_branch"] = json!("develop");
    fs::write(&file, project.to_string())?;
    let rules = repo.root.join("DESIGN.md");
    fs::write(&rules, "Quiet blue pages.\n")?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "screens"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let case = case_from(repo, "", |repo| {
        Ok(fs::write(repo.root.join("DESIGN.md"), "Loud red cards.\n")?)
    })?;
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    let owed = judged(&case)?;
    let line = owed.line("design-yes-missing: ")?;
    assert!(line.contains("new look in DESIGN.md"), "{line}");

    let digest = |text: &str| -> String {
        let digest = hard_eng::tools::sha256_hex(text.as_bytes());
        digest.chars().take(12).collect()
    };
    let texts = format!(
        "{}-{}",
        digest("Quiet blue pages."),
        digest("Loud red cards.")
    );
    let question = json!({
        "act": format!("design-rules:{texts}"),
        "scope": "branch task/promo",
        "question": "Give the product a new look, as this change of DESIGN.md says?",
        "options": [
            {"label": "Yes", "consequence": "Each screen follows the new rules."},
            {"label": "No", "consequence": "The design rules stay as they are."},
        ],
        "recommended": 2,
        "kind": "act",
    });
    answered(&case, &question, "yes")?;
    judged(&case)?.line("design-yes-missing: ")?;
    let mut world = standard(&case)?;
    world.pulls[0]["head"]["ref"] = json!("task/promo");
    let answer = ask(&case, &start(world)?, &[])?;
    assert!(
        !answer.err.contains("design-yes-missing"),
        "{}{}",
        answer.out,
        answer.err
    );

    // #1891: a release holds the landed change of the task, and only a landed one takes its yes along.
    let mut world = standard(&case)?;
    world.pulls[0]["head"]["ref"] = json!("develop");
    let release = start(world)?;
    ask(&case, &release, &[])?.line("design-yes-missing: ")?;
    git(
        &case.repo.root,
        &["update-ref", "refs/remotes/origin/develop", &case.head],
    )?;
    let answer = ask(&case, &release, &[])?;
    assert!(
        !answer.err.contains("design-yes-missing"),
        "{}{}",
        answer.out,
        answer.err
    );
    Ok(())
}

#[test]
fn the_run_of_another_pull_request_on_the_same_head_is_not_judged() -> Result<(), Box<dyn Error>> {
    let case = case("decide-shared-head")?;
    let mut other = run_json(&case.head, 1, "completed");
    other["id"] = json!(RUN + 1);
    other["conclusion"] = json!("failure");
    other["pull_requests"] = json!([run_pull(8, "main", &case.head)]);

    let mut both = standard(&case)?;
    both.runs.push(other.clone());
    ask(&case, &start(both)?, &[])?.allows("js-test");

    let mut only = standard(&case)?;
    only.runs = vec![other];
    refused(&ask(&case, &start(only)?, &[])?, "no-run", None);
    Ok(())
}

#[test]
fn a_newest_run_that_names_no_pull_request_is_no_pass() -> Result<(), Box<dyn Error>> {
    let case = case("decide-unnamed-run")?;
    for named in [json!([]), Value::Null] {
        let mut newer = run_json(&case.head, 1, "completed");
        newer["id"] = json!(RUN + 1);
        newer["pull_requests"] = named.clone();
        let mut world = standard(&case)?;
        world.runs.push(newer);
        let fake = start(world)?;
        let answer = ask(&case, &fake, &[])?;
        refused(&answer, "run-names-no-request", None);
        assert!(
            !fake
                .targets()
                .iter()
                .any(|seen| seen.target.contains("/jobs"))
        );

        let mut alone = standard(&case)?;
        alone.runs[0]["pull_requests"] = named;
        refused(
            &ask(&case, &start(alone)?, &[])?,
            "run-names-no-request",
            None,
        );
    }
    Ok(())
}

/// #1381
#[test]
fn a_small_change_of_a_model_call_that_no_eval_lists_needs_a_review() -> Result<(), Box<dyn Error>>
{
    let call = |model: &str, extra: &str| {
        format!(
            "import OpenAI from \"openai\";\nconst client = new OpenAI();\nexport const limit = {extra};\nexport const reply = (text: string) =>\n  client.chat.completions.create({{ model: \"{model}\", messages: [{{ role: \"user\", content: text }}] }});\n"
        )
    };
    let file = "packages/shared/src/reply.ts";
    for (name, model, extra, is_small) in [
        ("decide-model", "large", "1", false),
        ("decide-model-beside", "tiny", "2", true),
    ] {
        let repo = repo(name, false)?;
        write_all(&repo, &[(file, &call("tiny", "1"))])?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-q", "-m", "a call"])?;
        let case = case_from(repo, "", |repo| {
            write_all(repo, &[(file, &call(model, extra))])?;
            Ok(())
        })?;
        let base = &case.repo.base;
        git(&case.repo.root, &["checkout", "-q", "--detach", base])?;
        let answer = judged(&case)?;
        if is_small {
            answer.allows("Review: not needed for a small change");
        } else {
            answer.line("review-missing: ")?;
        }
    }
    Ok(())
}

const EVAL: &str = r#"{"schema_version":1,"feature":"prices","model":"a","files":["packages/shared/src/money.ts"],"score":"bun score.ts","floors":{"test_per_1000":{"least":900}}}"#;

/// A pull request with a small change of a file that an eval lists. `measured` runs the eval on the change.
fn with_eval(name: &str, measured: bool) -> Result<Case, Box<dyn Error>> {
    let case = case_from(repo(name, false)?, "", |repo| {
        repo.append("packages/shared/src/money.ts", ADDITION)?;
        planned(repo)?;
        write_all(repo, &[("evals/prices/hard-eng-eval.json", EVAL)])?;
        if !measured {
            return Ok(());
        }
        let said = hard_eng(&repo.root, &["eval", "--feature", "prices"])?;
        let said = text(&said.stdout);
        let digest = said.split_whitespace().find(|word| word.len() == 64);
        let cases: BTreeMap<String, Value> = (1..=40)
            .map(|case| (format!("case-{case}"), json!({"of": 4, "runs": [4, 4, 4]})))
            .collect();
        let marks = json!({"digest": digest, "cases": cases, "measured": {}});
        let file = repo.root.with_file_name("marks.json");
        fs::write(&file, marks.to_string())?;
        let file = hard_eng::git::path_text(&file)?;
        let words = ["eval", "--feature", "prices", "--marks", file];
        let taken = hard_eng(&repo.root, &words)?;
        assert!(taken.status.success(), "{taken:?}");
        Ok(())
    })?;
    let base = &case.repo.base;
    git(&case.repo.root, &["checkout", "-q", "--detach", base])?;
    case.review("[]")?;
    Ok(case)
}

#[test]
fn a_measured_feature_lands_and_a_later_small_change_of_its_file_is_stale()
-> Result<(), Box<dyn Error>> {
    let case = with_eval("decide-eval", true)?;
    judged(&case)?.allows("Eval: prices: held-out score 1000 of 1000 checks");
    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    case.repo.append("packages/shared/src/money.ts", "\n")?;
    let mut case = case.with_commit(&["-m", "small"])?;
    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    case.review("[]")?;
    case.jobs = job_names_in(&case.project, &case.repo.base)?;
    let answer = judged(&case)?;
    let line = answer.line("eval-stale: ")?;
    assert!(line.contains("packages/shared/src/money.ts"), "{line}");
    Ok(())
}

#[test]
fn only_a_yes_of_the_person_for_this_tree_and_act_stands_in_for_an_eval()
-> Result<(), Box<dyn Error>> {
    let case = with_eval("decide-eval-person", false)?;
    judged(&case)?.line("eval-stale: ")?;
    let labels = ["Yes", "No"];
    answered(&case, &skip_question(&case.tree, "act", labels), "yes")?;
    judged(&case)?.line("eval-stale: ")?;
    let act = |scope: &str| act_question("merge-without-eval", scope, "act", labels);
    answered(&case, &act(&case.repo.base), "yes")?;
    judged(&case)?.line("eval-stale: ")?;
    answered(&case, &act(&case.tree), "yes")?;
    judged(&case)?.allows("Eval: eval-stale; the person said \"yes\" to merge-without-eval");
    Ok(())
}

const VERSIONS: &str = "Review: not needed for a change of versions only (2 packages; faults and age are judged by the job packages).";

/// A pull request on a base that holds one more package file, outside the lock of the project.
fn moved_versions(
    name: &str,
    folder: &str,
    change: impl FnOnce(&Repo) -> Result<(), Box<dyn Error>>,
) -> Result<Case, Box<dyn Error>> {
    let repo = if folder.is_empty() {
        repo(name, false)?
    } else {
        moved_repo(name)?
    };
    let other = r#"{ "dependencies": { "alpha": "1.0.0" } }"#;
    write_all(&repo, &[("tools/other/package.json", other)])?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "other"])?;
    let case = case_from(repo, folder, change)?;
    let base = &case.repo.base;
    git(&case.repo.root, &["checkout", "-q", "--detach", base])?;
    Ok(case)
}

#[test]
fn a_move_of_bun_versions_needs_no_review_and_its_jobs_stay_due() -> Result<(), Box<dyn Error>> {
    for (name, folder) in [("decide-versions", ""), ("decide-versions-in", "project/")] {
        let case = moved_versions(name, folder, |repo| bump(repo, folder, "1.4.6"))?;
        for job in ["packages", "js-types"] {
            assert!(case.jobs.iter().any(|one| one == job), "{:?}", case.jobs);
        }
        judged(&case)?.allows(VERSIONS);
        let mut world = standard(&case)?;
        let failed = archive_with(
            &case,
            "packages",
            ci_writer(RUN, 1),
            &case.tree,
            &case.repo.base,
            Outcome::Failure,
        )?;
        world.blobs.insert(1000, failed);
        let answer = ask(&case, &start(world)?, &[])?;
        refused(&answer, "record-not-success", Some("packages"));
        case.review(MUST_FIX)?;
        judged(&case)?.line("review-open: ")?;
    }
    Ok(())
}

#[test]
fn a_damaged_review_refuses_a_move_of_versions_too() -> Result<(), Box<dyn Error>> {
    let case = moved_versions("decide-versions-damaged", "", |repo| {
        bump(repo, "", "1.4.6")
    })?;
    let data = scratch::scratch("decide-versions-damaged-data")?;
    let env = [("XDG_DATA_HOME", hard_eng::git::path_text(&data)?)];
    let fake = start(standard(&case)?)?;
    ask_env(&case, &fake, &[], &env)?.allows(VERSIONS);
    let mut command = program()?;
    command.envs(env);
    reviewed(command, &case.repo.root, &case.repo.base, &case.head, "[]")?;
    let mut files = Vec::new();
    collect(&data, &data, &mut files)?;
    let (name, bytes) = files
        .iter()
        .find(|(name, _)| name.contains("/reviews/") && name.ends_with(".json"))
        .ok_or("no stored review")?;
    let damaged = text(bytes).replace(&case.head, &case.repo.base);
    assert_ne!(damaged, text(bytes));
    fs::write(data.join(name), damaged)?;
    ask_env(&case, &fake, &[], &env)?.line("review-unreadable: ")?;
    Ok(())
}

#[test]
fn a_move_of_versions_with_one_thing_more_needs_its_review() -> Result<(), Box<dyn Error>> {
    type Edit = fn(&Repo) -> Result<(), Box<dyn Error>>;
    let edits: [(&str, Edit); 4] = [
        ("script", |repo| {
            let script = r#"{ "scripts": { "a": "b" },"#;
            repo.edit("package.json", |text| text.replacen('{', script, 1))
        }),
        ("source", |repo| {
            repo.append("packages/shared/src/money.ts", "// more\n")
        }),
        ("reached", |repo| {
            let entry =
                "\"packages\": {\n    \"evil\": [\"evil@1.0.0\", \"\", {}, \"sha512-evil\"],\n";
            repo.edit("bun.lock", |text| {
                text.replacen("\"packages\": {\n", entry, 1)
            })
        }),
        // No lock names the packages of this file, so no job judges them.
        ("no-lock", |repo| {
            repo.edit("tools/other/package.json", |text| {
                text.replace("1.0.0", "1.1.0")
            })
        }),
    ];
    for (name, change) in edits {
        let folder = if name == "no-lock" { "project/" } else { "" };
        let case = moved_versions(&format!("decide-versions-{name}"), folder, |repo| {
            bump(repo, folder, "1.4.6")?;
            change(repo)
        })?;
        judged(&case)?.line("review-missing: ")?;
    }
    Ok(())
}

#[test]
fn a_move_of_dart_versions_is_known_and_still_needs_its_review() -> Result<(), Box<dyn Error>> {
    let spec = "tools/app/pubspec.yaml";
    let mut repo = repo("decide-versions-dart", false)?;
    write_all(
        &repo,
        &[(spec, "name: app\ndependencies:\n  sentry: ^10.7.0\n")],
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "app"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let case = case_from(repo, "", |repo| {
        bump(repo, "", "1.4.6")?;
        repo.edit(spec, |text| text.replace("10.7.0", "10.8.0"))
    })?;
    let words = ["version-only", "--base", &case.repo.base];
    let said = hard_eng(&case.repo.root, &words)?;
    assert_eq!(said.status.code(), Some(0), "{}", text(&said.stdout));
    assert!(text(&said.stdout).contains("sentry ^10.7.0 -> ^10.8.0"));
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    judged(&case)?.line("review-missing: ")?;
    Ok(())
}

#[test]
fn a_service_row_is_refused_until_its_run_is_on_record_also_with_a_stored_proof()
-> Result<(), Box<dyn Error>> {
    let root = scratch::scratch("decide-service")?.join("ws");
    let mut repo = Repo {
        records: root.with_file_name("records"),
        xdg: root.with_file_name("xdg"),
        root,
        base: String::new(),
    };
    write_all(
        &repo,
        &[
            (".gitignore", "node_modules\nlive/generated\n"),
            (
                "package.json",
                r#"{"name":"t","private":true,"workspaces":["packages/*"]}"#,
            ),
            ("bun.lock", LOCK),
            (
                "packages/sum/package.json",
                r#"{"name":"@t/sum","version":"1.0.0","main":"index.ts"}"#,
            ),
            ("packages/sum/tsconfig.json", "{}\n"),
            ("packages/sum/index.ts", "export const sum = 1;\n"),
        ],
    )?;
    git(&repo.root, &["init", "-q"])?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let proof = json!({
        "kind": "service", "service": "sums", "environment": "staging", "script": "live/sum.ts",
    });
    let generated = "live/generated/rate.ts";
    write_all(&repo, &[(generated, "export const rate = 1;\n")])?;
    let script = "import { rate } from \"./generated/rate\";\nString(rate);\nawait Bun.write(process.env.HARD_ENG_SERVICE_REPORT!, JSON.stringify([{ call: \"add\", status: 200, ok: true }]));\n";
    let case = case_from(repo, "", |repo| {
        write_all(
            repo,
            &[(CRITERIA, &criteria(&proof)), ("live/sum.ts", script)],
        )
    })?;
    git(
        &case.repo.root,
        &["checkout", "-q", "--detach", &case.repo.base],
    )?;
    case.review("[]")?;
    let answer = judged(&case)?;
    let line = answer.line("proof-failed: ")?;
    for part in [
        "row 1 (total): no run against sums (staging) is on record",
        "hard-eng service --base ",
    ] {
        assert!(line.contains(part), "{line}");
    }
    let told = case.follow(line)?;
    assert!(told.contains("passed"), "{told}");
    judged(&case)?.allows("Proof: 1 criteria file of this change is verified.");
    write_all(&case.repo, &[(generated, "export const rate = 2;\n")])?;
    let changed = judged(&case)?;
    let line = changed.line("proof-failed: ")?;
    assert!(line.contains("live/generated/rate.ts changed"), "{line}");
    write_all(&case.repo, &[(generated, "export const rate = 1;\n")])?;
    judged(&case)?.allows("Proof: 1 criteria file of this change is verified.");

    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    let words = [
        "--base",
        &case.repo.base,
        "--file",
        CRITERIA,
        "--moment",
        "verify",
    ];
    assert_eq!(plan(&case, &words)?, Some(0));
    let program = program()?;
    let data = program
        .get_envs()
        .find(|(name, _)| *name == "XDG_DATA_HOME")
        .and_then(|(_, value)| value)
        .ok_or("no data folder")?;
    fs::remove_dir_all(std::path::Path::new(data).join("hard-eng/services"))?;
    let lost = judged(&case)?;
    let line = lost.line("proof-failed: ")?;
    assert!(line.contains("is on record"), "{line}");
    Ok(())
}

const SITE_SERVER: &str = r#"Bun.serve({
  hostname: "127.0.0.1",
  port: Number(process.env.PORT),
  fetch: () => new Response(Bun.file("./index.html")),
});
"#;
const SITE_SETTINGS: &str = r#"{"schema_version": 1, "screens": {"apps": [{"app": "site", "words": ["--start", "server.ts", "--width", "390", "--closed"]}]}}"#;

fn site_page(text: &str) -> String {
    format!(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width'><title>t</title><link rel=icon href=data:,><main>{text}</main>"
    )
}

/// The command `look` at the head commit, with the browser of the machine.
fn look(case: &Case, more: &[&str]) -> Result<Answer, Box<dyn Error>> {
    let root = &case.repo.root;
    let mut command = program()?;
    let data = command
        .get_envs()
        .find(|(name, _)| *name == "XDG_DATA_HOME")
        .and_then(|(_, value)| value.map(PathBuf::from))
        .ok_or("no data folder")?;
    let tool = data.join("hard-eng/tools/agent-browser");
    if !tool.exists() {
        let from = ws::command::bun_dir()?.with_file_name("agent-browser");
        ws::copy_tree(&from, &tool, true)?;
    }
    git(root, &["checkout", "-q", "-B", "looked", &case.head])?;
    let out = command
        .args(["look", "--base", &case.repo.base])
        .args(more)
        .current_dir(root)
        .output()?;
    git(root, &["checkout", "-q", "--detach", &case.repo.base])?;
    Ok(Answer {
        code: out.status.code(),
        out: text(&out.stdout),
        err: text(&out.stderr),
    })
}

#[test]
fn a_changed_screen_lands_only_after_a_look_with_no_open_point_or_a_yes()
-> Result<(), Box<dyn Error>> {
    let site = repo("de-look", false)?;
    let file = |name: &str, body: &str| fs::write(site.root.join(name), body);
    fs::create_dir(site.root.join("site"))?;
    file("hard-eng.json", SITE_SETTINGS)?;
    file(
        "site/package.json",
        "{\"name\":\"site\",\"private\":true}\n",
    )?;
    file("site/server.ts", SITE_SERVER)?;
    file("site/index.html", &site_page("Your order"))?;
    git(&site.root, &["add", "-A"])?;
    git(&site.root, &["commit", "-q", "-m", "site"])?;
    let page = site.root.join("site/index.html");
    let case = case_from(site, "", |_| {
        Ok(fs::write(&page, site_page("Your order for the week"))?)
    })?;
    assert!(
        case.jobs.iter().any(|job| job == "screens"),
        "{:?}",
        case.jobs
    );
    let root = &case.repo.root;
    git(root, &["checkout", "-q", "--detach", &case.repo.base])?;
    case.review("[]")?;
    let missing = judged(&case)?;
    let way_on = format!("the act merge-without-look and the scope {}", case.tree);
    assert!(
        missing.line("look-missing: ")?.contains(&way_on),
        "{}",
        missing.err
    );

    let brief = look(&case, &[])?;
    let marked = brief.out.split_once("The mark of this brief is ");
    let (mark, _) = marked
        .and_then(|(_, rest)| rest.split_once('.'))
        .ok_or_else(|| format!("{}{}", brief.out, brief.err))?;
    let reply = json!({"look": mark, "screens": [{
        "screen": 1,
        "shows": "Your order for the week",
        "points": [{"rule": "purpose", "place": "the only line", "claim": "nobody can tell what to do here", "remedy": "name the next step"}],
    }]});
    let reply_file = root.join(".git/look.json");
    fs::write(&reply_file, reply.to_string())?;
    look(&case, &["--reply", ".git/look.json"])?;
    let open = judged(&case)?;
    assert!(
        open.line("look-open: ")?.contains("1 open point."),
        "{}",
        open.err
    );

    look(
        &case,
        &["--decline", "1", "--reason", "This page only shows text"],
    )?;
    judged(&case)?.allows("Review: ");
    fs::write(root.join("notes.md"), "words\n")?;
    let case = case.with_commit(&["-m", "words"])?;
    judged(&case)?.allows("Review: ");

    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    fs::write(
        case.repo.root.join("site/index.html"),
        site_page("Your order for today"),
    )?;
    let case = case.with_commit(&["-m", "today"])?;
    case.review("[]")?;
    judged(&case)?.line("look-missing: ")?;
    let told = act_question("merge-without-look", &case.tree, "act", ["Yes", "No"]);
    answered(&case, &told, "yes")?;
    judged(&case)?.allows("Review: ");
    Ok(())
}

type Change = fn(&Repo) -> Result<(), Box<dyn Error>>;
const PLAN: &str = "plan-missing: ";
const MONEY: &str = "packages/shared/src/money.ts";

/// A pull request with this change on a base that holds the first files too.
fn asked(name: &str, first: Change, change: Change) -> Result<Case, Box<dyn Error>> {
    let repo = repo(name, false)?;
    first(&repo)?;
    git(&repo.root, &["add", "-A"])?;
    git(
        &repo.root,
        &["commit", "-q", "--allow-empty", "-m", "first"],
    )?;
    let case = case_from(repo, "", change)?;
    let base = &case.repo.base;
    git(&case.repo.root, &["checkout", "-q", "--detach", base])?;
    Ok(case)
}

fn more_code(repo: &Repo) -> Result<(), Box<dyn Error>> {
    write_all(
        repo,
        &[
            ("packages/shared/src/gone.ts", &"// line\n".repeat(60)),
            ("packages/shared/src/gone.test.ts", "// a test\n"),
            ("packages/shared/messages/en.json", "{ \"a\": \"b\" }\n"),
            ("packages/shared/messages/run.sh", "echo a\n"),
            (
                "packages/shared/supabase/config.toml",
                "verify_jwt = true\n",
            ),
        ],
    )
}

#[test]
fn a_big_change_with_no_plan_is_refused_and_says_what_makes_it_big() -> Result<(), Box<dyn Error>> {
    let cases: [(&str, Change, &str); 7] = [
        (
            "new",
            |repo| write_all(repo, &[("packages/shared/src/more.ts", "// more\n")]),
            "it adds, deletes or renames packages/shared/src/more.ts",
        ),
        (
            "long",
            |repo| repo.append(MONEY, &"// more\n".repeat(21)),
            "it changes 1 files and 21 lines",
        ),
        (
            "settings",
            |repo| repo.append("hard-eng.json", "\n"),
            "it changes hard-eng.json",
        ),
        (
            "test-line",
            |repo| write_all(repo, &[("packages/shared/src/gone.test.ts", "")]),
            "it makes the test file packages/shared/src/gone.test.ts shorter",
        ),
        (
            "moved",
            |repo| {
                let from = "packages/shared/src/gone.ts";
                git(&repo.root, &["mv", from, "packages/shared/src/kept.ts"]).map(|_| ())
            },
            "it adds, deletes or renames",
        ),
        (
            "removal",
            |repo| {
                Ok(fs::remove_file(
                    repo.root.join("packages/shared/src/gone.ts"),
                )?)
            },
            "it adds, deletes or renames",
        ),
        (
            "supabase",
            |repo| {
                write_all(
                    repo,
                    &[(
                        "packages/shared/supabase/config.toml",
                        "verify_jwt = false\n",
                    )],
                )
            },
            "it changes packages/shared/supabase/config.toml",
        ),
    ];
    for (name, change, why) in cases {
        let case = asked(&format!("decide-no-plan-{name}"), more_code, change)?;
        case.review("[]")?;
        let answer = judged(&case)?;
        let line = answer.line(PLAN)?;
        assert!(line.contains(why), "{name}: {line}");
        assert!(line.contains("`hard-eng read plan`"), "{line}");
    }
    Ok(())
}

#[test]
fn usual_work_that_is_not_big_needs_no_plan() -> Result<(), Box<dyn Error>> {
    let cases: [(&str, Change); 6] = [
        ("tested", |repo| {
            repo.append(MONEY, "// more\n")?;
            repo.edit("packages/shared/src/gone.test.ts", |text| {
                text.replace("a test", "another test")
            })?;
            let test = "// a line of a test\n".repeat(60);
            write_all(
                repo,
                &[
                    ("packages/shared/src/new.test.ts", &test),
                    ("NOTES.md", &"words\n".repeat(60)),
                ],
            )
        }),
        ("versions", |repo| bump(repo, "", "1.4.6")),
        ("script", |repo| {
            write_all(repo, &[("packages/shared/messages/run.sh", "echo b\n")])
        }),
        ("words", |repo| {
            write_all(
                repo,
                &[("packages/shared/messages/en.json", "{ \"a\": \"c\" }\n")],
            )
        }),
        ("switch", |repo| {
            write_all(
                repo,
                &[
                    (".he/hard-eng.lock", "hard-eng-lock 1\n"),
                    ("packages/shared/src/more.ts", "// more\n"),
                ],
            )
        }),
        ("plan", |repo| {
            let rule = json!({"kind": "rule", "rule": "fixed-waits-tests"});
            write_all(
                repo,
                &[
                    (CRITERIA, &criteria(&rule)),
                    ("packages/shared/src/more.ts", "// more\n"),
                ],
            )
        }),
    ];
    for (name, change) in cases {
        let case = asked(&format!("decide-plan-free-{name}"), more_code, change)?;
        let answer = judged(&case)?;
        assert!(!answer.err.contains(PLAN), "{name}: {}", answer.err);
    }
    Ok(())
}

#[test]
fn a_release_of_landed_work_needs_no_plan_of_its_own() -> Result<(), Box<dyn Error>> {
    let case = asked("decide-plan-release", more_code, |repo| {
        write_all(repo, &[("packages/shared/src/more.ts", "// more\n")])
    })?;
    judged(&case)?.line(PLAN)?;
    let root = &case.repo.root;
    git(
        root,
        &["update-ref", "refs/remotes/origin/develop", &case.head],
    )?;
    git(
        root,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/develop",
        ],
    )?;
    let answer = judged(&case)?;
    assert!(!answer.err.contains(PLAN), "{}", answer.err);
    fs::write(root.join("packages/shared/src/late.ts"), "// late\n")?;
    let case = case.with_commit(&["-m", "late"])?;
    let answer = judged(&case)?;
    let line = answer.line(PLAN)?;
    assert!(line.contains("late.ts"), "{line}");
    Ok(())
}

/// A command as a run of the host starts it for this event.
fn hosted(
    case: &Case,
    command: &str,
    event: &str,
    default: &str,
) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let payload = case.repo.root.with_file_name("event.json");
    let body = json!({ "repository": { "default_branch": default } });
    fs::write(&payload, body.to_string())?;
    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    let workflow_ref = format!("{REPO}/{WORKFLOW}@refs/pull/7/merge");
    let out = program()?
        .args([command, "--base", &case.repo.base, "--records"])
        .arg(&case.repo.records)
        .envs([
            ("GITHUB_ACTIONS", "true"),
            ("GITHUB_EVENT_NAME", event),
            ("GITHUB_EVENT_PATH", hard_eng::git::path_text(&payload)?),
            ("GITHUB_WORKFLOW_REF", &workflow_ref),
            ("GITHUB_RUN_ID", "100"),
            ("GITHUB_RUN_ATTEMPT", "1"),
            ("GITHUB_SHA", &case.head),
        ])
        .current_dir(&case.repo.root)
        .output()?;
    Ok((
        out.status.code(),
        format!("{}{}", text(&out.stdout), text(&out.stderr)),
    ))
}

#[test]
fn the_check_of_a_request_on_the_host_refuses_a_big_change_with_no_plan()
-> Result<(), Box<dyn Error>> {
    let case = case_from(ready("decide-plan-hosted")?, "", |repo| {
        write_all(repo, &[("notes.toml", &"a = 1\n".repeat(30))])
    })?;
    let (code, said) = hosted(&case, "check", "pull_request", "main")?;
    assert_eq!(code, Some(1), "{said}");
    let line = said.lines().find(|line| line.starts_with(PLAN));
    let line = line.ok_or(said.clone())?;
    assert!(line.contains("notes.toml"), "{line}");
    // The work of a push has landed, and what is on the default branch had a request of its own.
    let (code, said) = hosted(&case, "check", "push", "main")?;
    assert_eq!(code, Some(0), "{said}");
    let root = &case.repo.root;
    git(
        root,
        &["update-ref", "refs/remotes/origin/main", &case.head],
    )?;
    let (code, said) = hosted(&case, "check", "pull_request", "main")?;
    assert_eq!(code, Some(0), "{said}");
    let (code, _) = hosted(&case, "check", "pull_request", "other")?;
    assert_eq!(code, Some(1));
    Ok(())
}

#[test]
fn a_run_of_the_host_proves_the_regression_rows_of_a_request_itself() -> Result<(), Box<dyn Error>>
{
    for (name, first, proved) in [
        ("decide-host-proof", "-", true),
        ("decide-host-none", "+", false),
    ] {
        let case = regression(name, first)?;
        fs::create_dir_all(case.repo.root.join("node_modules"))?;
        let (code, said) = hosted(&case, "verify", "pull_request", "main")?;
        assert_eq!(
            said.contains(&format!("proof: the criteria file {CRITERIA} holds")),
            proved,
            "{said}"
        );
        let refused = said
            .lines()
            .any(|line| line.starts_with("proof-failed: ") && line.contains(CRITERIA));
        assert_eq!(refused, !proved, "{said}");
        assert!(proved || code == Some(1), "{said}");
        let (_, said) = hosted(&case, "verify", "push", "main")?;
        assert!(
            !said.contains("proof: ") && !said.contains("proof-failed"),
            "{said}"
        );
    }
    Ok(())
}

#[test]
fn a_run_of_the_host_leaves_the_service_rows_to_the_decision() -> Result<(), Box<dyn Error>> {
    let service = json!({"id": "live", "text": "The service adds", "proof":
        {"kind": "service", "service": "sums", "environment": "staging", "script": "live/sum.ts"}});
    for (name, first, with_regression) in [
        ("decide-host-service", "-", false),
        ("decide-host-both", "-", true),
        ("decide-host-both-bad", "+", true),
    ] {
        let case = regression(name, first)?;
        let root = &case.repo.root;
        git(root, &["checkout", "-q", "--detach", &case.head])?;
        let mut plan: Value = serde_json::from_slice(&fs::read(root.join(CRITERIA))?)?;
        let rows = plan["criteria"].as_array_mut().ok_or("rows")?;
        if !with_regression {
            rows.clear();
        }
        rows.push(service.clone());
        write_all(
            &case.repo,
            &[
                (CRITERIA, &plan.to_string()),
                ("live/sum.ts", "export {};\n"),
            ],
        )?;
        let case = case.with_commit(&["-m", "service"])?;
        fs::create_dir_all(case.repo.root.join("node_modules"))?;
        let (code, said) = hosted(&case, "verify", "pull_request", "main")?;
        let is_bad = first == "+";
        assert_eq!(said.contains("proof-failed: "), is_bad, "{name}: {said}");
        assert!(!is_bad || code == Some(1), "{name}: {said}");
        let left = format!(
            "proof: the criteria file {CRITERIA} holds, but its service rows are not judged here"
        );
        assert_eq!(said.contains(&left), !is_bad, "{name}: {said}");
        assert!(!said.contains("is on record"), "{name}: {said}");
    }
    Ok(())
}

/// Tells the hook of one tool call before it runs.
fn hook_hears(root: &std::path::Path, own: &serde_json::Value) -> Result<(), Box<dyn Error>> {
    let mut call = json!({ "hook_event_name": "PreToolUse", "cwd": root });
    if let (Some(call), Some(own)) = (call.as_object_mut(), own.as_object()) {
        call.extend(own.clone());
    }
    let mut hook = program()?
        .arg("hook")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()?;
    let mut input = hook.stdin.take().ok_or("no input")?;
    std::io::Write::write_all(&mut input, call.to_string().as_bytes())?;
    drop(input);
    let out = hook.wait_with_output()?;
    assert!(out.status.success(), "{out:?}");
    assert_eq!(text(&out.stdout), "");
    Ok(())
}

#[test]
fn the_answer_names_who_handed_the_review_in_and_stops_nothing() -> Result<(), Box<dyn Error>> {
    const WRITER: &str = "The review was handed in by a session that changed files itself, so it is not known whether another one read.";
    let run = "hard-eng review --base main --reply /tmp/reply.json";
    let edit = |helper: Option<&str>| json!({ "tool_name": "Edit", "tool_input": { "file_path": "notes.md" }, "agent_id": helper });
    let hand_in = |helper: Option<&str>, command: &str| json!({ "tool_name": "Bash", "tool_input": { "command": command }, "agent_id": helper });
    let patch = json!({ "tool_name": "apply_patch", "tool_input": { "command": "*** Begin Patch\n*** Update File: notes.md\n@@\n-a\n+b\n*** End Patch" } });
    let helper = Some("reader");
    let cases = [
        ("writer", vec![edit(None), hand_in(None, run)], WRITER),
        (
            "helper",
            vec![edit(None), hand_in(helper, run)],
            "The review was handed in by a helper that changed no file with an edit tool.",
        ),
        (
            "helper-that-edits",
            vec![edit(helper), hand_in(helper, run)],
            WRITER,
        ),
        (
            "apart",
            vec![hand_in(None, run)],
            "The review was handed in by a session that changed no file with an edit tool.",
        ),
        ("patch", vec![patch, hand_in(None, run)], WRITER),
        (
            "only-named",
            vec![edit(None), hand_in(None, "echo 'review --reply'")],
            "",
        ),
        ("no-hook", vec![], ""),
    ];
    for (name, calls, wanted) in cases {
        let case = unread(&format!("decide-hands-in-{name}"))?;
        let root = &case.repo.root;
        let session = format!("{name}-{}", case.head);
        for mut call in calls {
            call["session_id"] = json!(session);
            hook_hears(root, &call)?;
        }
        let mut review = program()?;
        review
            .env("CLAUDE_CODE_SESSION_ID", &session)
            .env_remove("CODEX_SESSION_ID")
            .env_remove("CODEX_THREAD_ID");
        reviewed(review, root, &case.repo.base, &case.head, "[]")?;
        let answer = judged(&case)?;
        answer.allows(wanted);
        assert_eq!(
            answer.out.contains("handed in by"),
            !wanted.is_empty(),
            "{name}: {}",
            answer.out
        );
    }
    Ok(())
}
