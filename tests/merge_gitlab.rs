mod command;
mod fake_gitlab;
mod fake_host;
mod scratch;

use command::program;
use fake_gitlab::{
    CHECK_JOB, PIPELINE, PREFIX, PROJECT, VERIFY_JOB, World, include, job, lint, pipeline, project,
    request, route,
};
use fake_host::{Fake, Reply, Seen, serve};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

type Tested = Result<(), Box<dyn Error>>;

const HEAD_REF: &str = "refs/merge-requests/7/head";
const SOURCE: &str = "packages/money/src/money.ts";
const CODE_JOBS: [&str; 3] = ["js-test", "changed-lines-covered", "test-rules"];
const FILES: [(&str, &str); 7] = [
    (".gitlab-ci.yml", "include:\n  - local: ci/child.yml\n"),
    ("ci/child.yml", "job:\n  script:\n    - run\n"),
    (
        "package.json",
        r#"{"name": "root", "private": true, "workspaces": ["packages/*"]}"#,
    ),
    (
        "packages/money/package.json",
        r#"{"name": "money", "version": "1.0.0"}"#,
    ),
    ("packages/money/tsconfig.json", "{}\n"),
    (SOURCE, "export const cents = 1;\n"),
    (
        "packages/money/src/money.test.ts",
        "import { cents } from \"./money\";\n",
    ),
];

struct Case {
    root: PathBuf,
    base: String,
    head: String,
    tree: String,
    jobs: Vec<String>,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.escape_ascii().to_string())
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", text(&out.stderr)).into());
    }
    Ok(text(&out.stdout).trim().to_owned())
}

/// A judged merge request whose change is small, so that it needs no review.
fn case(name: &str) -> Result<Case, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    for (path, body) in FILES {
        let path = root.join(path);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, body)?;
    }
    git(&root, &["init", "-q"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    let base = git(&root, &["rev-parse", "HEAD"])?;
    fs::write(root.join(SOURCE), "export const cents = 2;\n")?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "change"])?;
    let head = git(&root, &["rev-parse", "HEAD"])?;
    let tree = git(&root, &["rev-parse", "HEAD^{tree}"])?;
    let listed = program()?
        .args(["jobs", "--base", &base])
        .current_dir(&root)
        .output()?;
    let listed: Value = serde_json::from_slice(&listed.stdout)?;
    let jobs: Vec<String> = listed["jobs"]
        .as_array()
        .ok_or("no jobs list")?
        .iter()
        .filter_map(|item| item["job"].as_str().map(str::to_owned))
        .collect();
    assert!(jobs.len() >= 4, "{jobs:?}");
    git(&root, &["checkout", "-q", "--detach", &base])?;
    Ok(Case {
        root,
        base,
        head,
        tree,
        jobs,
    })
}

fn archive(case: &Case, host: &str, id: u64) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for name in &case.jobs {
        if CODE_JOBS.contains(&name.as_str()) != (host == "verify") {
            continue;
        }
        let record = json!({
            "kind": {"type": "check_job", "job": name},
            "writer": {
                "type": "gitlab_job",
                "project": PROJECT,
                "pipeline": PIPELINE.to_string(),
                "job": id.to_string(),
            },
            "subject": {"tree": case.tree, "base": case.base, "paths": []},
            "inputs": "key",
            "result": "success",
            "evidence": {"type": "tool_report", "path": "report"},
        });
        writer.start_file(
            format!("{}/{name}.json", case.tree),
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )?;
        writer.write_all(record.to_string().as_bytes())?;
    }
    Ok(writer.finish()?.into_inner())
}

fn standard(case: &Case) -> Result<World, Box<dyn Error>> {
    let head = &case.head;
    let includes = vec![include("local", "ci/child.yml")];
    Ok(World {
        project: project(),
        requests: vec![request(head, &case.base)],
        lint: BTreeMap::from([
            (head.clone(), lint(includes.clone())),
            (case.base.clone(), lint(includes)),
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
            (CHECK_JOB, archive(case, "check", CHECK_JOB)?),
            (VERIFY_JOB, archive(case, "verify", VERIFY_JOB)?),
        ]),
        redirect_host: None,
        status: None,
    })
}

const TOKEN: &str = "not-a-real-token";
const BRANCH: &str = "release/next";
const READ: &str = "GET /projects/group%2Fsub%2Fname/merge_requests/7";

fn commit_id(digit: char) -> String {
    digit.to_string().repeat(40)
}

struct Merging {
    world: World,
    branch: (u16, Value),
    put: (u16, Value),
    silent: bool,
    cut: bool,
    after: (u16, Value),
    held: (u16, Value),
    same: (u16, Value),
    /// The branch of the merge request, when GitLab still has it.
    source: Option<Value>,
}

fn with(mut value: Value, more: Value) -> Value {
    if let (Some(all), Value::Object(new)) = (value.as_object_mut(), more) {
        all.extend(new);
    }
    value
}

fn merged(case: &Case, merge: Value, squash: Value) -> Value {
    json!({
        "state": "merged",
        "sha": case.head,
        "merge_commit_sha": merge,
        "squash_commit_sha": squash,
    })
}

fn merging(case: &Case) -> Result<Merging, Box<dyn Error>> {
    let mut world = standard(case)?;
    world.project = with(
        world.project,
        json!({"merge_method": "merge", "squash_option": "default_off"}),
    );
    world.requests[0] = with(
        world.requests[0].clone(),
        json!({"draft": false, "detailed_merge_status": "mergeable", "target_branch": BRANCH}),
    );
    let landed = merged(case, json!(commit_id('a')), json!(null));
    Ok(Merging {
        world,
        branch: (200, json!({"name": BRANCH, "commit": {"id": case.base}})),
        put: (200, landed.clone()),
        silent: false,
        cut: false,
        after: (200, landed),
        held: (
            200,
            json!({"commits": [], "diffs": [], "compare_timeout": false}),
        ),
        source: None,
        same: (
            200,
            json!({"commits": [], "diffs": [], "compare_timeout": false}),
        ),
    })
}

fn reply(answer: &(u16, Value)) -> Reply {
    Reply {
        status: answer.0,
        ..Reply::json(&answer.1)
    }
}

fn is_put(call: &Seen) -> bool {
    call.request.starts_with("PUT ")
}

fn start(merging: Merging) -> std::io::Result<Fake> {
    let asked = AtomicBool::new(false);
    let reads = AtomicUsize::new(0);
    serve(move |seen, port| {
        let (path, query) = seen
            .target
            .split_once('?')
            .unwrap_or((seen.target.as_str(), ""));
        let rest = path.strip_prefix(PREFIX).unwrap_or_default();
        if is_put(seen) {
            if rest != "/merge_requests/7/merge" {
                return Reply::missing();
            }
            asked.store(true, Ordering::SeqCst);
            return Reply {
                silent: merging.silent,
                short: merging.cut,
                location: (merging.put.0 == 307).then(|| seen.target.clone()),
                ..reply(&merging.put)
            };
        }
        match rest {
            "/merge_requests/7" if asked.load(Ordering::SeqCst) => {
                let first = merging.world.requests[0].clone();
                reply(&(merging.after.0, with(first, merging.after.1.clone())))
            }
            "/repository/branches/release%2Fnext" => reply(&merging.branch),
            "/repository/branches/task%2Fchange" => {
                (merging.source.as_ref()).map_or_else(Reply::missing, Reply::json)
            }
            "/merge_requests" => Reply::json(&json!([])),
            "/repository/compare" if query.starts_with("from=release/next&") => {
                reply(&merging.held)
            }
            "/repository/compare" => reply(&merging.same),
            _ => route(&merging.world, &reads, seen, port),
        }
    })
}

struct Answer {
    code: Option<i32>,
    out: String,
    err: String,
    calls: Vec<Seen>,
}

impl Answer {
    fn puts(&self) -> Vec<&Seen> {
        self.calls.iter().filter(|call| is_put(call)).collect()
    }

    fn stopped(&self, words: &str, puts: usize) {
        assert_eq!(self.code, Some(1), "{}{}", self.out, self.err);
        assert_eq!(self.out, "");
        assert!(self.err.contains(words), "{words:?} not in {}", self.err);
        assert_eq!(self.puts().len(), puts, "{:?}", self.calls);
    }

    fn done(&self, commit: &str) {
        assert_eq!(self.code, Some(0), "{}{}", self.out, self.err);
        let words = format!("is merged into {BRANCH} as {commit}");
        assert!(self.out.contains(&words), "{words:?} not in {}", self.out);
        assert_eq!(self.puts().len(), 1, "{:?}", self.calls);
    }
}

fn command(
    case: &Case,
    address: &str,
    method: &str,
) -> Result<std::process::Command, Box<dyn Error>> {
    let mut command = program()?;
    command
        .args(["merge", "--repo", PROJECT, "--pr", "7", "--method", method])
        .args(["--gitlab", address])
        .current_dir(&case.root)
        .env_remove("GITLAB_CI")
        .env("GITLAB_TOKEN", TOKEN);
    Ok(command)
}

fn ask_as(case: &Case, merging: Merging, method: &str) -> Result<Answer, Box<dyn Error>> {
    let fake = start(merging)?;
    let out = command(case, &format!("{}/gl/", fake.address()), method)?.output()?;
    let answer = Answer {
        code: out.status.code(),
        out: text(&out.stdout),
        err: text(&out.stderr),
        calls: fake.targets(),
    };
    assert!(!answer.out.contains(TOKEN) && !answer.err.contains(TOKEN));
    Ok(answer)
}

fn ask(case: &Case, merging: Merging) -> Result<Answer, Box<dyn Error>> {
    ask_as(case, merging, "merge")
}

fn project_set(case: &Case, method: &str, squash: &str) -> Result<Merging, Box<dyn Error>> {
    let mut merging = merging(case)?;
    merging.world.project["merge_method"] = json!(method);
    merging.world.project["squash_option"] = json!(squash);
    Ok(merging)
}

#[test]
fn each_method_is_sent_one_time_with_the_judged_head_and_read_back() -> Tested {
    let case = case("gitlab-merge-done")?;
    let (a, b) = (commit_id('a'), commit_id('b'));
    for (method, project, option, squash, merge_sha, squash_sha, landed) in [
        ("merge", "merge", "default_off", false, Some(&a), None, &a),
        ("merge", "rebase_merge", "never", false, Some(&a), None, &a),
        (
            "squash",
            "merge",
            "default_on",
            true,
            Some(&a),
            Some(&b),
            &a,
        ),
        ("squash", "ff", "always", true, None, Some(&b), &b),
        ("rebase", "ff", "default_on", false, None, None, &case.head),
    ] {
        let mut merging = project_set(&case, project, option)?;
        merging.put.1 = merged(&case, json!(merge_sha), json!(squash_sha));
        let answer = ask_as(&case, merging, method)?;
        answer.done(landed);
        let [put] = answer.puts()[..] else {
            return Err(format!("not one PUT: {:?}", answer.calls).into());
        };
        assert_eq!(put.target, format!("{PREFIX}/merge_requests/7/merge"));
        assert_eq!(put.header("private-token").as_deref(), Some(TOKEN));
        let (_, body) = put.request.split_once("\r\n\r\n").ok_or("no body")?;
        assert_eq!(
            serde_json::from_str::<Value>(body)?,
            json!({"sha": case.head, "squash": squash})
        );
        let compared = answer
            .calls
            .iter()
            .filter(|call| call.target.contains("/repository/compare?"))
            .count();
        assert_eq!(compared, if landed == &case.head { 1 } else { 2 });
    }
    Ok(())
}

#[test]
fn a_method_that_the_project_does_not_allow_is_refused_by_name() -> Tested {
    let case = case("gitlab-merge-method")?;
    for (method, project, option, words) in [
        ("merge", "ff", "default_off", "merge_method \"ff\""),
        ("rebase", "merge", "default_off", "merge_method \"merge\""),
        (
            "rebase",
            "rebase_merge",
            "default_off",
            "merge_method \"rebase_merge\"",
        ),
        ("squash", "merge", "never", "squash_option \"never\""),
        ("merge", "merge", "always", "squash_option \"always\""),
        ("rebase", "ff", "always", "squash_option \"always\""),
        (
            "merge",
            "new-word",
            "default_off",
            "merge_method \"new-word\"",
        ),
        ("merge", "merge", "new-word", "squash_option \"new-word\""),
    ] {
        let answer = ask_as(&case, project_set(&case, project, option)?, method)?;
        answer.stopped("method-not-allowed: ", 0);
        assert!(
            answer.err.contains(words),
            "{words:?} not in {}",
            answer.err
        );
        assert!(
            answer.err.contains(&format!("--method {method}")),
            "{}",
            answer.err
        );
    }
    Ok(())
}

#[test]
fn a_merge_request_that_the_decision_refuses_is_not_merged() -> Tested {
    let case = case("gitlab-merge-refused")?;
    let mut failed = merging(&case)?;
    failed.world.jobs[0] = job(CHECK_JOB, "check", &case.head, PIPELINE, "failed");
    let answer = ask(&case, failed)?;
    answer.stopped("job-failed: ", 0);
    assert!(answer.err.contains("Nothing was merged."), "{}", answer.err);
    let mut prototype = merging(&case)?;
    prototype.world.requests[0]["source_branch"] = json!("proto/x");
    ask(&case, prototype)?.stopped("prototype: ", 0);
    let mut branch = merging(&case)?;
    branch.world.pipelines.insert(
        PIPELINE,
        fake_gitlab::pipeline(PIPELINE, &case.head, "push", HEAD_REF),
    );
    ask(&case, branch)?.stopped("no-run: ", 0);
    let fake = fake_gitlab::start(standard(&case)?)?;
    let mut unsigned = command(&case, &fake.address(), "merge")?;
    let out = unsigned.env_remove("GITLAB_TOKEN").output()?;
    assert!(
        text(&out.stderr).contains("the scope api"),
        "{}",
        text(&out.stderr)
    );
    assert!(fake.targets().is_empty());
    Ok(())
}

#[test]
fn a_state_that_stops_a_merge_is_named_before_the_request() -> Tested {
    let case = case("gitlab-merge-state")?;
    let mut draft = merging(&case)?;
    draft.world.requests[0]["draft"] = json!(true);
    ask(&case, draft)?.stopped("draft: ", 0);
    for (status, word) in [
        (json!("draft_status"), "draft: "),
        (json!("discussions_not_resolved"), "open-discussions: "),
        (json!("need_rebase"), "behind: "),
        (json!("conflict"), "conflict: "),
        (json!("not_approved"), "blocked: "),
        (json!("ci_still_running"), "blocked: "),
        (json!("unchecked"), "not-computed: "),
        (json!("checking"), "not-computed: "),
        (json!(null), "not-computed: "),
        (json!("new-word"), "state-unknown: "),
    ] {
        let mut merging = merging(&case)?;
        merging.world.requests[0]["detailed_merge_status"] = status;
        ask(&case, merging)?.stopped(word, 0);
    }
    let mut moved = merging(&case)?;
    moved.branch.1["commit"]["id"] = json!(commit_id('c'));
    let answer = ask(&case, moved)?;
    answer.stopped("base-moved: ", 0);
    assert!(answer.err.contains(&commit_id('c')), "{}", answer.err);
    let mut other = merging(&case)?;
    other.branch.1["name"] = json!("release/next-2");
    ask(&case, other)?.stopped("another branch", 0);
    Ok(())
}

fn not_merged_yet(merging: &mut Merging) {
    merging.after = (200, json!({"state": "opened"}));
}

#[test]
fn each_refusal_of_the_host_names_its_cause_after_one_request() -> Tested {
    let case = case("gitlab-merge-host-no")?;
    for (status, words) in [
        (400, "asks for the head commit"),
        (401, "may not merge this merge request"),
        (403, "may not merge this merge request"),
        (404, "no such merge request"),
        (405, "cannot be merged"),
        (409, "is not the head of the source branch"),
        (422, "the merge failed"),
    ] {
        let mut merging = merging(&case)?;
        merging.put = (status, json!({"message": "No\nway"}));
        not_merged_yet(&mut merging);
        let answer = ask(&case, merging)?;
        answer.stopped("merge-refused: ", 1);
        for part in [words, "\"No\\nway\"", &status.to_string()] {
            assert!(answer.err.contains(part), "{part:?} not in {}", answer.err);
        }
    }
    let mut discussed = merging(&case)?;
    discussed.put = (405, json!({"message": "405 Method Not Allowed"}));
    discussed.after = (
        200,
        json!({"state": "opened", "detailed_merge_status": "discussions_not_resolved"}),
    );
    ask(&case, discussed)?.stopped("open-discussions: ", 1);
    let mut drafted = merging(&case)?;
    drafted.put = (405, json!({}));
    drafted.after = (200, json!({"state": "opened", "draft": true}));
    ask(&case, drafted)?.stopped("draft: ", 1);
    let mut other = merging(&case)?;
    other.put = (405, json!({"message": "already merged"}));
    ask(&case, other)?.done(&commit_id('a'));
    Ok(())
}

fn unclear(case: &Case) -> Result<Vec<Merging>, Box<dyn Error>> {
    let mut all = vec![
        Merging {
            silent: true,
            ..merging(case)?
        },
        Merging {
            cut: true,
            ..merging(case)?
        },
    ];
    for put in [
        (502, json!({"message": "Bad gateway"})),
        (408, json!({})),
        (307, json!({})),
        (200, json!({"state": "opened"})),
        (200, json!({"state": "locked"})),
        (200, json!([])),
    ] {
        all.push(Merging {
            put,
            ..merging(case)?
        });
    }
    Ok(all)
}

#[test]
fn an_unknown_end_is_settled_by_a_read_and_never_by_a_second_request() -> Tested {
    let case = case("gitlab-merge-unclear")?;
    for merging in unclear(&case)? {
        ask(&case, merging)?.done(&commit_id('a'));
    }
    for mut merging in unclear(&case)? {
        not_merged_yet(&mut merging);
        let answer = ask(&case, merging)?;
        answer.stopped("merge-not-seen: ", 1);
        assert!(answer.err.contains(READ), "{}", answer.err);
    }
    for mut merging in unclear(&case)? {
        merging.after = (500, json!({}));
        let answer = ask(&case, merging)?;
        answer.stopped("merge-unknown: ", 1);
        assert!(answer.err.contains(READ), "{}", answer.err);
    }
    Ok(())
}

#[test]
fn a_merge_that_the_read_back_does_not_prove_is_no_success() -> Tested {
    let case = case("gitlab-merge-read-back")?;
    let compared = |commits: Value, diffs: Value, timeout: bool| {
        (
            200,
            json!({"commits": commits, "diffs": diffs, "compare_timeout": timeout}),
        )
    };
    let mut outside = merging(&case)?;
    outside.held = compared(json!([{"id": commit_id('a')}]), json!([]), false);
    ask(&case, outside)?.stopped("merged-not-held: ", 1);
    let mut other = merging(&case)?;
    other.same = compared(json!([]), json!([{"new_path": "a"}]), false);
    ask(&case, other)?.stopped("merged-other-tree: ", 1);
    for answer in [(500, json!({})), compared(json!([]), json!([]), true)] {
        let mut held = merging(&case)?;
        held.held = answer.clone();
        ask(&case, held)?.stopped("merged-not-read: ", 1);
        let mut same = merging(&case)?;
        same.same = answer;
        ask(&case, same)?.stopped("merged-not-read: ", 1);
    }
    for sha in [json!(null), json!("../x")] {
        let mut unnamed = merging(&case)?;
        unnamed.put.1 = merged(&case, sha, json!(null));
        ask(&case, unnamed)?.stopped("merged-not-read: ", 1);
    }
    Ok(())
}

#[test]
fn a_proxy_of_the_environment_gets_no_merge_of_this_machine() -> Tested {
    let case = case("gitlab-merge-proxy")?;
    let fake = start(merging(&case)?)?;
    let proxy = serve(|_, _| Reply::missing())?;
    let mut command = command(&case, &format!("{}/gl/", fake.address()), "merge")?;
    for name in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY"] {
        command
            .env(name, proxy.address())
            .env(name.to_lowercase(), proxy.address());
    }
    command.env("NO_PROXY", "").env("no_proxy", "");
    let out = command.output()?;
    assert_eq!(proxy.targets().len(), 0, "{:?}", proxy.targets());
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(fake.targets().iter().filter(|call| is_put(call)).count(), 1);
    Ok(())
}

#[test]
fn a_branch_that_gitlab_deleted_leaves_a_note_and_one_that_stays_is_named() -> Tested {
    let own = |is_protected: bool| json!({"default": false, "protected": is_protected});
    for (name, source, words, is_noted) in [
        ("gone", None, "goes by itself", true),
        (
            "stays",
            Some(own(false)),
            "GitLab deletes it by itself only",
            true,
        ),
        ("kept", Some(own(true)), "is merged into", false),
    ] {
        // The run that a merge starts can still write into the folder of the row before.
        let name = format!("merge-gitlab-branch-{name}");
        let case = case(&name)?;
        let tree = case.root.with_file_name(format!("{name}-linked"));
        if tree.exists() {
            fs::remove_dir_all(&tree)?;
        }
        let path = tree.to_str().ok_or("no path")?;
        git(
            &case.root,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "task/change",
                path,
                &case.head,
            ],
        )?;
        let mut merging = merging(&case)?;
        merging.source = source;
        let answer = ask_as(&case, merging, "merge")?;
        assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
        assert!(
            answer.out.contains(words),
            "{words:?} not in {}",
            answer.out
        );
        let notes = case.root.join(".git/hard-eng-merged.json");
        assert_eq!(notes.exists(), is_noted, "{words}");
    }
    Ok(())
}
