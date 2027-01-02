mod command;
mod fake_host;
mod scratch;

use command::program;
use fake_host::{Fake, Reply, serve};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const REPO: &str = "acme/app";
const ACTIONS: u64 = 15368;
const CI: &str = ".github/workflows/ci.yml";
const SITE: &str = ".github/workflows/site.yml";
const WORKFLOWS: &str = "/contents/.github/workflows";
const JOBS: &str = "on: [pull_request]\njobs:\n  check:\n  verify:\n";
const PLAN: &str = "Upgrade to GitHub Pro or make this repository public to enable this feature.";
const NAME: &str = "site quality";

type Tested = Result<(), Box<dyn Error>>;

/// The head of one merged request.
#[derive(Clone)]
struct Head {
    run: &'static str,
    /// The name, the status and the workflow of each check.
    checks: Vec<(&'static str, &'static str, &'static str)>,
}

fn head(names: &[&'static str]) -> Head {
    let check = |name: &&'static str| {
        let file = if *name == NAME { SITE } else { CI };
        (*name, "completed", file)
    };
    Head {
        run: "success",
        checks: names.iter().map(check).collect(),
    }
}

#[derive(Clone)]
struct World {
    required: Vec<&'static str>,
    ruled: bool,
    enforcement: &'static str,
    /// A second ruleset: the kind of its owner, its enforcement and the branches that it is for.
    spare: Option<(&'static str, &'static str, &'static str)>,
    heads: Vec<Head>,
    /// The host lists the oldest request first, as when each old one got a later remark.
    remarked: bool,
    /// The first page holds only requests that were closed with no merge.
    unmerged_page: bool,
    site: &'static str,
    ci: &'static str,
    /// The names that another service gave each head as a commit status.
    statuses: Vec<&'static str>,
    /// The names that another app gave each head as a check run.
    apps: Vec<&'static str>,
    /// The checks from this position on stand on the second page.
    cut: usize,
    /// A path of the repository that answers with this status and body instead.
    odd: BTreeMap<String, (u16, Value)>,
}

fn standard() -> World {
    World {
        required: vec!["check", "verify"],
        ruled: true,
        enforcement: "active",
        spare: None,
        remarked: false,
        unmerged_page: false,
        heads: vec![head(&["check", "verify", NAME]); 3],
        site: "on: pull_request\n",
        ci: JOBS,
        statuses: Vec::new(),
        apps: Vec::new(),
        cut: 100,
        odd: BTreeMap::new(),
    }
}

/// The same, where no request ran another check.
fn plain() -> World {
    World {
        heads: vec![head(&["check", "verify"]); 3],
        ..standard()
    }
}

fn rules(world: &World) -> Value {
    if !world.ruled {
        return json!([]);
    }
    let checks: Vec<Value> = world
        .required
        .iter()
        .map(|name| json!({"context": name, "integration_id": ACTIONS}))
        .collect();
    json!([
        {"ruleset_id": 1, "type": "pull_request", "parameters": {"required_approving_review_count": 0, "required_review_thread_resolution": true}},
        {"ruleset_id": 1, "type": "non_fast_forward"},
        {"ruleset_id": 1, "type": "deletion"},
        {"ruleset_id": 1, "type": "required_status_checks", "parameters": {"required_status_checks": checks}},
    ])
}

fn sha(at: usize) -> String {
    format!("{at:040}")
}

fn runs(world: &World, at: usize) -> Value {
    let Some(head) = world.heads.get(at) else {
        return json!({"total_count": 0, "workflow_runs": []});
    };
    let runs: Vec<Value> = [CI, SITE]
        .iter()
        .zip(0..)
        .filter(|(file, _)| head.checks.iter().any(|check| check.2 == **file))
        .map(|(file, n)| {
            json!({
                "id": 10 * at + n, "check_suite_id": 10 * at + n, "path": file,
                "head_sha": sha(at), "event": "pull_request", "run_attempt": 1,
                "status": "completed", "conclusion": head.run,
            })
        })
        .collect();
    json!({"total_count": runs.len(), "workflow_runs": runs})
}

fn check_runs(world: &World, at: usize, target: &str) -> Reply {
    let Some(head) = world.heads.get(at) else {
        return Reply::missing();
    };
    let all: Vec<Value> = head
        .checks
        .iter()
        .map(|(name, status, file)| {
            let suite = 10 * at + usize::from(*file == SITE);
            let (status, conclusion) = match *status {
                "completed" => ("completed", Some("success")),
                "skipped" => ("completed", Some("skipped")),
                other => (other, None),
            };
            json!({"name": name, "status": status, "conclusion": conclusion, "check_suite": {"id": suite}})
        })
        .chain(world.apps.iter().map(|name| {
            json!({"name": name, "status": "completed", "conclusion": "success", "check_suite": {"id": 999_999}})
        }))
        .collect();
    let (first, second) = all.split_at(world.cut.min(all.len()));
    let is_second = target.ends_with("&page=2");
    let shown = if is_second { second } else { first };
    Reply {
        links: (!is_second && !second.is_empty())
            .then(|| "<https://example.invalid/2>; rel=\"next\"".to_owned())
            .into_iter()
            .collect(),
        ..Reply::json(&json!({"total_count": all.len(), "check_runs": shown}))
    }
}

fn pulls(world: &World, query: &str) -> Reply {
    let first = query.split('&').any(|pair| pair == "page=1");
    if world.unmerged_page && first {
        let closed = json!([{"merged_at": null, "head": {"sha": sha(999)}}]);
        return Reply {
            links: vec!["<https://example.invalid/2>; rel=\"next\"".to_owned()],
            ..Reply::json(&closed)
        };
    }
    let mut pulls: Vec<Value> = (0..world.heads.len())
        .map(|at| {
            let merged = format!("2027-01-01T00:00:{:02}Z", 59 - at);
            json!({"merged_at": merged, "head": {"sha": sha(at)}})
        })
        .collect();
    if world.remarked {
        pulls.reverse();
    }
    Reply::json(&json!(pulls))
}

fn answer(world: &World, target: &str) -> Reply {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let Some(rest) = path.strip_prefix(&format!("/repos/{REPO}")) else {
        return Reply::missing();
    };
    let told = |status: u16, body: &Value| Reply {
        status,
        ..Reply::json(body)
    };
    if let Some((status, body)) = world.odd.get(rest) {
        return match (status, body.as_str()) {
            (302, Some(to)) => Reply::redirect(to.to_owned()),
            _ => told(*status, body),
        };
    }
    let head_of = |sha: &str| sha.parse().unwrap_or(usize::MAX);
    if let Some(commit) = rest.strip_prefix("/commits/")
        && let Some(commit) = commit.strip_suffix("/check-runs")
    {
        return check_runs(world, head_of(commit), target);
    }
    if rest == WORKFLOWS {
        return Reply::json(&json!([{"path": CI}, {"path": SITE}]));
    }
    if let Some(file) = rest.strip_prefix("/contents/") {
        // Only the tip of the judged branch has the workflows of today.
        let text = if query != "ref=main" {
            "on: pull_request\n"
        } else if file == SITE {
            world.site
        } else {
            world.ci
        };
        return Reply::bytes(text.as_bytes().to_vec());
    }
    if rest.ends_with("/status") {
        let states: Vec<Value> = world
            .statuses
            .iter()
            .map(|name| json!({"context": name, "state": "success"}))
            .collect();
        return Reply::json(&json!({"total_count": states.len(), "statuses": states}));
    }
    match rest {
        "" => Reply::json(&json!({"default_branch": "main"})),
        "/collaborators" => Reply::json(&json!([])),
        "/rules/branches/main" => Reply::json(&rules(world)),
        "/rulesets" => {
            let mut sets = vec![
                json!({"id": 1, "name": "keep main", "target": "branch", "enforcement": world.enforcement, "source_type": "Repository"}),
            ];
            sets.extend(world.spare.map(|(owner, enforcement, _)| {
                json!({"id": 2, "name": "spare", "target": "branch", "enforcement": enforcement, "source_type": owner, "source": "acme"})
            }));
            Reply::json(&json!(sets))
        }
        "/rulesets/1" => Reply::json(&json!({
            "enforcement": world.enforcement, "bypass_actors": [], "current_user_can_bypass": "never",
            "conditions": {"ref_name": {"include": ["~DEFAULT_BRANCH"], "exclude": []}},
        })),
        "/rulesets/2" => {
            let refs = world.spare.map(|(.., refs)| refs);
            Reply::json(&json!({"conditions": {"ref_name": {"include": [refs], "exclude": []}}}))
        }
        "/branches/main/protection" => told(404, &json!({"message": "Branch not protected"})),
        "/pulls" => pulls(world, query),
        "/actions/runs" => {
            let commit = query
                .split('&')
                .find_map(|pair| pair.strip_prefix("head_sha="));
            Reply::json(&runs(world, head_of(commit.unwrap_or_default())))
        }
        _ => told(404, &json!({"message": "Branch not found"})),
    }
}

struct Host {
    fake: Fake,
    world: Arc<Mutex<World>>,
    root: PathBuf,
}

struct Answer {
    code: Option<i32>,
    out: String,
}

impl Answer {
    fn has(&self, start: &str) -> bool {
        self.out.lines().any(|line| line.starts_with(start))
    }

    fn passes(&self) {
        assert_eq!(self.code, Some(0), "{}", self.out);
        assert!(!self.has("repair: "), "{}", self.out);
    }

    fn fails(&self, start: &str) {
        assert_eq!(self.code, Some(1), "{}", self.out);
        assert!(self.has(start), "no {start:?} in:\n{}", self.out);
    }
}

fn host(name: &str, world: World) -> Result<Host, Box<dyn Error>> {
    let world = Arc::new(Mutex::new(world));
    let served = Arc::clone(&world);
    let fake = serve(move |seen, _| match served.lock() {
        Ok(world) => answer(&world, &seen.target),
        Err(_) => Reply::missing(),
    })?;
    let root = scratch::scratch(name)?;
    Ok(Host { fake, world, root })
}

impl Host {
    fn ask(&self) -> Result<Answer, Box<dyn Error>> {
        let out = program()?
            .args(["branch-rules", "--repo", REPO])
            .current_dir(&self.root)
            .env("GITHUB_ACTIONS", "true")
            .env("GITHUB_API_URL", self.fake.address())
            .env("GITHUB_TOKEN", "test-token")
            .output()?;
        for seen in self.fake.targets() {
            assert!(seen.request.starts_with("GET "), "{}", seen.request);
        }
        Ok(Answer {
            code: out.status.code(),
            out: String::from_utf8(out.stdout)?,
        })
    }

    fn set(&self, change: impl FnOnce(&mut World)) -> Tested {
        change(&mut *self.world.lock().map_err(|_| "poisoned")?);
        Ok(())
    }
}

const ASKED: &str = "check-not-required: main: the check \"site quality\"";

#[test]
fn a_check_that_every_request_runs_must_be_required() -> Tested {
    let host = host("contexts-asked", standard())?;
    let answer = host.ask()?;
    answer.fails(ASKED);
    let repair = format!(
        "-F 'required_status_checks[checks][][context]={NAME}' -F 'required_status_checks[checks][][app_id]={ACTIONS}'"
    );
    assert!(answer.out.contains(&repair), "{}", answer.out);

    host.set(|world| world.required.push(NAME))?;
    host.ask()?.passes();
    Ok(())
}

#[test]
fn a_required_check_that_no_request_makes_is_a_fault() -> Tested {
    let world = World {
        required: vec!["check", "verify", "canary"],
        ..plain()
    };
    let host = host("contexts-never", world)?;
    host.ask()?
        .fails("check-never-made: main: the check \"canary\" is required");

    host.set(|world| world.required.retain(|name| *name != "canary"))?;
    host.ask()?.passes();
    Ok(())
}

#[test]
fn a_ruleset_that_is_off_is_a_fault() -> Tested {
    let world = World {
        enforcement: "disabled",
        ..plain()
    };
    let host = host("contexts-off", world)?;
    host.ask()?
        .fails("ruleset-off: main: ruleset 1 \"keep main\" is disabled");

    host.set(|world| world.enforcement = "active")?;
    host.ask()?.passes();

    host.set(|world| {
        for path in [
            "/rulesets",
            "/rules/branches/main",
            "/branches/main/protection",
        ] {
            let told = (403, json!({"message": PLAN}));
            world.odd.insert(path.to_owned(), told);
        }
    })?;
    let answer = host.ask()?;
    answer.fails("rules-unavailable: main: ");
    assert!(!answer.has("ruleset-off: ") && !answer.has("not-checked: "));
    Ok(())
}

#[test]
fn a_workflow_filtered_by_paths_is_a_note() -> Tested {
    let world = World {
        heads: vec![head(&["check", "verify", NAME]); 10],
        site: "on:\n  pull_request:\n    paths-ignore: ['docs/**']\n",
        ..standard()
    };
    let host = host("contexts-paths", world)?;
    let answer = host.ask()?;
    answer.passes();
    let note = "note: main: the check \"site quality\" is not required, because it runs only for some requests (paths).";
    assert!(answer.has(note), "{}", answer.out);

    host.set(|world| world.site = "on:\n  pull_request:\n")?;
    host.ask()?.fails(ASKED);
    Ok(())
}

#[test]
fn heads_without_request_runs_are_left_out() -> Tested {
    let mut heads = vec![head(&[NAME]); 3];
    heads.extend(vec![head(&[]); 4]);
    let host = host(
        "contexts-empty",
        World {
            heads,
            ..standard()
        },
    )?;
    let answer = host.ask()?;
    answer.fails(ASKED);
    assert!(
        answer.has("note: main: 4 of the last merged requests ran no request check"),
        "{}",
        answer.out
    );

    host.set(|world| {
        world.heads.remove(0);
    })?;
    let answer = host.ask()?;
    answer.passes();
    assert!(!answer.has("check-never-made: "), "{}", answer.out);
    Ok(())
}

#[test]
fn a_fork_head_waiting_for_approval_keeps_the_name() -> Tested {
    let mut world = World {
        heads: vec![head(&["check", "verify", NAME]); 4],
        ..standard()
    };
    world.heads[1] = Head {
        run: "action_required",
        ..head(&[NAME])
    };
    let host = host("contexts-fork", world)?;
    host.ask()?.fails(ASKED);

    host.set(|world| world.heads[1] = head(&["check", "verify"]))?;
    host.ask()?.passes();
    Ok(())
}

#[test]
fn a_waiting_check_is_not_asked() -> Tested {
    let mut world = standard();
    world.heads[0].checks[2].1 = "waiting";
    let host = host("contexts-waiting", world)?;
    let answer = host.ask()?;
    answer.passes();
    assert!(
        answer.has("note: main: the check \"site quality\" is not required, because a run of it waits for a person"),
        "{}",
        answer.out
    );

    host.set(|world| world.heads[0].checks[2].1 = "completed")?;
    host.ask()?.fails(ASKED);
    Ok(())
}

#[test]
fn a_second_page_of_check_runs_is_read() -> Tested {
    let world = World {
        cut: 2,
        ..standard()
    };
    let host = host("contexts-pages", world)?;
    host.ask()?.fails(ASKED);

    host.set(|world| world.required.push(NAME))?;
    host.ask()?.passes();
    Ok(())
}

#[test]
fn a_token_without_the_new_rights_gets_a_note_and_still_passes() -> Tested {
    let mut world = standard();
    for at in 0..3 {
        let path = format!("/commits/{}/check-runs", sha(at));
        world.odd.insert(path, (403, json!({})));
    }
    let host = host("contexts-rights", world)?;
    let answer = host.ask()?;
    answer.passes();
    assert!(
        answer.has("note: main: the required checks were judged from the names of Hard Eng only, because the runs could not be read: GET "),
        "{}",
        answer.out
    );

    host.set(|world| {
        for (status, body) in world.odd.values_mut() {
            (*status, *body) = (302, json!("/elsewhere"));
        }
    })?;
    host.ask()?.passes();

    host.set(|world| world.odd.clear())?;
    host.ask()?.fails(ASKED);
    Ok(())
}

#[test]
fn a_branch_with_no_rule_gets_a_note_beside_its_faults() -> Tested {
    let world = World {
        ruled: false,
        ..plain()
    };
    let host = host("contexts-bare", world)?;
    let note = "note: main: the branch has no ruleset and no classic protection";
    let answer = host.ask()?;
    answer.fails("pull-request-not-required: main: ");
    assert!(answer.has(note), "{}", answer.out);

    host.set(|world| world.ruled = true)?;
    let answer = host.ask()?;
    answer.passes();
    assert!(!answer.has(note), "{}", answer.out);
    Ok(())
}

#[test]
fn a_required_check_of_another_app_or_a_commit_status_is_made() -> Tested {
    let world = World {
        required: vec!["check", "verify", "deploy/preview", "license"],
        statuses: vec!["deploy/preview"],
        apps: vec!["license"],
        ..plain()
    };
    let host = host("contexts-others", world)?;
    let answer = host.ask()?;
    assert!(!answer.has("check-never-made: "), "{}", answer.out);

    host.set(|world| {
        world.statuses.clear();
        world.apps.clear();
    })?;
    let answer = host.ask()?;
    answer.fails("check-never-made: main: the check \"deploy/preview\"");
    assert!(
        answer.has("check-never-made: main: the check \"license\""),
        "{}",
        answer.out
    );
    Ok(())
}

#[test]
fn a_name_that_only_ever_skipped_gets_a_note() -> Tested {
    let mut world = standard();
    for head in &mut world.heads {
        head.checks[2].1 = "skipped";
    }
    let host = host("contexts-skipped", world)?;
    let note = "note: main: the check \"site quality\" is not required, because each run of it ended skipped or neutral";
    let answer = host.ask()?;
    answer.passes();
    assert!(answer.has(note), "{}", answer.out);

    host.set(|world| world.heads[0].checks[2].1 = "completed")?;
    let answer = host.ask()?;
    answer.fails(ASKED);
    assert!(!answer.has(note), "{}", answer.out);
    Ok(())
}

#[test]
fn a_required_check_that_runs_for_some_requests_gets_a_note() -> Tested {
    let world = World {
        required: vec!["check", "verify", NAME],
        site: "on:\n  pull_request:\n    paths: ['site/**']\n",
        ..standard()
    };
    let host = host("contexts-required-some", world)?;
    let note = "note: main: the check \"site quality\" is required, and it runs only for some requests (paths)";
    let answer = host.ask()?;
    answer.passes();
    assert!(answer.has(note), "{}", answer.out);

    host.set(|world| world.site = "on: pull_request\n")?;
    let answer = host.ask()?;
    answer.passes();
    assert!(!answer.has(note), "{}", answer.out);
    Ok(())
}

#[test]
fn a_name_of_two_workflows_is_asked_when_one_starts_on_every_request() -> Tested {
    let mut world = World {
        site: "on:\n  pull_request:\n    paths: ['site/**']\n",
        ..plain()
    };
    for head in &mut world.heads {
        head.checks.push((NAME, "completed", SITE));
        head.checks.push((NAME, "completed", CI));
    }
    let host = host("contexts-two", world)?;
    host.ask()?.fails(ASKED);

    // Only an older head got the name from the workflow that starts on every request.
    host.set(|world| {
        for head in &mut world.heads[..2] {
            head.checks
                .retain(|check| check.0 != NAME || check.2 == SITE);
        }
    })?;
    let answer = host.ask()?;
    answer.passes();
    let note = "note: main: the check \"site quality\" is not required, because it runs only for some requests (paths).";
    assert!(answer.has(note), "{}", answer.out);
    Ok(())
}

#[test]
fn a_cut_list_of_rulesets_is_not_checked() -> Tested {
    let host = host("contexts-cut", plain())?;
    host.ask()?.passes();

    host.set(|world| {
        let many: Vec<Value> = (0..100)
            .map(|id| json!({"id": id, "name": "x", "target": "branch", "enforcement": "active"}))
            .collect();
        world.odd.insert("/rulesets".to_owned(), (200, json!(many)));
    })?;
    let answer = host.ask()?;
    answer.fails("not-checked: main: GET ");
    assert!(answer.out.contains("the list is cut"), "{}", answer.out);
    Ok(())
}

#[test]
fn a_workflow_that_cannot_be_read_is_a_note_for_its_names_only() -> Tested {
    let mut world = standard();
    world.heads = vec![head(&["check", "verify", "lint", NAME]); 3];
    let path = format!("/contents/{SITE}");
    world.odd.insert(path, (500, json!({})));
    let host = host("contexts-unread", world)?;
    let answer = host.ask()?;
    answer.fails("check-not-required: main: the check \"lint\"");
    assert!(
        answer.has("note: main: the check \"site quality\" is not required, because it runs only for some requests (unread workflow .github/workflows/site.yml: GET "),
        "{}",
        answer.out
    );
    Ok(())
}

#[test]
fn a_required_check_of_hard_eng_is_never_told_to_go() -> Tested {
    let world = World {
        heads: vec![head(&["check"]); 3],
        ci: "on: [pull_request]\n",
        ..standard()
    };
    let host = host("contexts-own", world)?;
    // Taking verify away would only bring check-not-required back.
    host.ask()?.passes();
    Ok(())
}

#[test]
fn a_new_required_check_whose_job_is_on_the_tip_is_no_fault() -> Tested {
    let world = World {
        required: vec![
            "check",
            "verify",
            "unit (linux)",
            "build one",
            "deploy / site",
        ],
        ci: "on: [pull_request]\njobs:\n  unit:\n  b:\n    name: build ${{ matrix.n }}\n  deploy:\n    uses: ./x.yml\n",
        ..plain()
    };
    let host = host("contexts-new", world)?;
    host.ask()?.passes();

    host.set(|world| world.ci = "on:\n  schedule: [{cron: '0 1 * * *'}]\njobs:\n  unit:\n")?;
    host.ask()?
        .fails("check-never-made: main: the check \"unit (linux)\"");
    Ok(())
}

#[test]
fn a_required_check_that_left_the_newest_requests_and_the_tip_is_a_fault() -> Tested {
    let mut world = World {
        required: vec!["check", "verify", "old name"],
        heads: vec![head(&["check", "verify"]); 6],
        ..standard()
    };
    for head in &mut world.heads[3..] {
        head.checks.push(("old name", "completed", CI));
    }
    let host = host("contexts-vanished", world)?;
    host.ask()?
        .fails("check-never-made: main: the check \"old name\"");

    host.set(|world| world.heads[2].checks.push(("old name", "completed", CI)))?;
    let answer = host.ask()?;
    assert!(!answer.has("check-never-made: "), "{}", answer.out);
    Ok(())
}

#[test]
fn an_off_ruleset_that_is_not_for_the_branch_to_repair_is_a_note() -> Tested {
    let world = World {
        spare: Some(("Repository", "disabled", "refs/heads/release/*")),
        ..plain()
    };
    let host = host("contexts-elsewhere", world)?;
    let told = "note: main: ruleset 2 \"spare\" is disabled, so it holds nothing; it is for no judged branch";
    let answer = host.ask()?;
    answer.passes();
    assert!(answer.has(told), "{}", answer.out);

    for (owner, enforcement, why) in [
        (
            "Organization",
            "disabled",
            "it belongs to the Organization acme",
        ),
        ("Repository", "evaluate", "it is in trial"),
    ] {
        host.set(|world| world.spare = Some((owner, enforcement, "~ALL")))?;
        let answer = host.ask()?;
        answer.passes();
        assert!(answer.out.contains(why), "{}", answer.out);
    }

    host.set(|world| world.spare = Some(("Repository", "disabled", "refs/heads/ma*")))?;
    host.ask()?
        .fails("ruleset-off: main: ruleset 2 \"spare\" is disabled");
    Ok(())
}

#[test]
fn the_last_merged_request_is_the_newest_one_in_any_order_of_the_list() -> Tested {
    let mut heads = vec![head(&["check", "verify", NAME]); 3];
    heads.extend(vec![head(&["check", "verify"]); 2]);
    let world = World {
        heads,
        remarked: true,
        ..standard()
    };
    let host = host("contexts-order", world)?;
    host.ask()?.fails(ASKED);

    host.set(|world| world.unmerged_page = true)?;
    host.ask()?.fails(ASKED);
    Ok(())
}
