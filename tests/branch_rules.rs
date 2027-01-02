mod command;
mod fake_host;
#[path = "branch_rules/gitlab.rs"]
mod gitlab;
mod scratch;

use command::program;
use fake_host::{Fake, Reply, serve};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const REPO: &str = "owner/name";
const ACTIONS: u64 = 15368;

type Tested = Result<(), Box<dyn Error>>;

#[derive(Clone, Default)]
struct World {
    branches: Vec<&'static str>,
    rules: BTreeMap<String, Vec<Value>>,
    rulesets: BTreeMap<u64, Value>,
    protection: BTreeMap<String, Value>,
    /// A path of the repository that answers with this status and body instead.
    odd: BTreeMap<String, (u16, Value)>,
    cut: bool,
    /// The accounts that can write.
    writers: Vec<&'static str>,
}

fn checks(names: &[&str], app: Option<u64>) -> Vec<Value> {
    names
        .iter()
        .map(|name| json!({"context": name, "integration_id": app}))
        .collect()
}

fn rules_of(id: u64, names: &[&str]) -> Vec<Value> {
    let mut rules = vec![
        json!({"type": "pull_request", "parameters": {"required_approving_review_count": 0, "required_review_thread_resolution": true}}),
        json!({"type": "non_fast_forward"}),
        json!({"type": "deletion"}),
        json!({"type": "required_status_checks", "parameters": {
            "required_status_checks": checks(names, Some(ACTIONS)),
        }}),
    ];
    for rule in &mut rules {
        rule["ruleset_id"] = json!(id);
    }
    rules
}

fn classic(names: &[&str]) -> Value {
    let checks: Vec<Value> = names
        .iter()
        .map(|name| json!({"context": name, "app_id": ACTIONS}))
        .collect();
    json!({
        "required_status_checks": {"strict": false, "contexts": names, "checks": checks},
        "required_pull_request_reviews": {"required_approving_review_count": 0},
        "enforce_admins": {"enabled": true},
        "allow_force_pushes": {"enabled": false},
        "allow_deletions": {"enabled": false},
        "required_conversation_resolution": {"enabled": true},
    })
}

fn ruleset() -> Value {
    json!({"enforcement": "active", "bypass_actors": [], "current_user_can_bypass": "never"})
}

/// Both branches are held by one ruleset each, and there is no classic protection.
fn standard() -> World {
    World {
        branches: vec!["main", "develop"],
        rules: BTreeMap::from([
            (
                "main".to_owned(),
                rules_of(1, &["check", "verify", "release source"]),
            ),
            ("develop".to_owned(), rules_of(2, &["check", "verify"])),
        ]),
        rulesets: BTreeMap::from([(1, ruleset()), (2, ruleset())]),
        ..World::default()
    }
}

fn answer(world: &World, target: &str) -> Reply {
    let path = target.split('?').next().unwrap_or_default();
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
            (200, Some(text)) => Reply::bytes(text.as_bytes().to_vec()),
            _ => told(*status, body),
        };
    }
    if rest.is_empty() {
        return Reply::json(&json!({"default_branch": "main"}));
    }
    if rest == "/collaborators" {
        let writers: Vec<Value> = world
            .writers
            .iter()
            .map(|login| json!({"login": login}))
            .collect();
        return Reply::json(&json!(writers));
    }
    if let Some(branch) = rest.strip_prefix("/rules/branches/") {
        let rules = world.rules.get(branch).cloned().unwrap_or_default();
        return Reply {
            links: world
                .cut
                .then(|| "<https://example.invalid/2>; rel=\"next\"".to_owned())
                .into_iter()
                .collect(),
            ..Reply::json(&json!(rules))
        };
    }
    if rest == "/rulesets" {
        let listed: Vec<Value> = world
            .rulesets
            .iter()
            .map(|(id, set)| {
                json!({"id": id, "name": "kept", "target": "branch", "enforcement": set["enforcement"]})
            })
            .collect();
        return Reply::json(&json!(listed));
    }
    if let Some(id) = rest.strip_prefix("/rulesets/") {
        let found = id.parse().ok().and_then(|id| world.rulesets.get(&id));
        return found.map_or_else(Reply::missing, Reply::json);
    }
    let Some(branch) = rest.strip_prefix("/branches/") else {
        return Reply::missing();
    };
    if let Some(branch) = branch.strip_suffix("/protection") {
        if !world.branches.contains(&branch) {
            return told(404, &json!({"message": "Branch not found"}));
        }
        return world.protection.get(branch).map_or_else(
            || told(404, &json!({"message": "Branch not protected"})),
            Reply::json,
        );
    }
    if world.branches.contains(&branch) {
        Reply::json(&json!({"name": branch}))
    } else {
        told(404, &json!({"message": "Branch not found"}))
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
    err: String,
}

impl Answer {
    fn has(&self, start: &str) -> bool {
        self.out.lines().any(|line| line.starts_with(start))
    }

    fn passes(&self) {
        assert_eq!(self.code, Some(0), "{}{}", self.out, self.err);
        for word in FAULTS.iter().chain(&["not-checked", "repair"]) {
            assert!(!self.has(&format!("{word}: ")), "{}", self.out);
        }
    }

    fn fails(&self, starts: &[&str]) {
        assert_eq!(self.code, Some(1), "{}{}", self.out, self.err);
        for start in starts {
            assert!(
                self.has(start),
                "no {start:?} in:\n{}{}",
                self.out,
                self.err
            );
        }
    }

    /// The guard refuses each change of branch rules by an agent, so the text gives them to a person.
    fn commands(&self) -> Vec<&str> {
        let mut lines = self.out.lines().skip_while(|line| {
            !line.starts_with(
                "repair: a person runs these commands, because the guard of hard-eng refuses",
            )
        });
        lines.next();
        let all = self.out.lines();
        let count = all.filter(|line| line.starts_with("  gh api ")).count();
        let found: Vec<&str> = lines
            .take_while(|line| line.starts_with("  gh api "))
            .collect();
        assert_eq!(found.len(), count, "{}", self.out);
        found
    }
}

const FAULTS: [&str; 9] = [
    "admins-go-around",
    "review-nobody-can-give",
    "pull-request-not-required",
    "force-push-allowed",
    "deletion-allowed",
    "check-not-required",
    "check-any-source",
    "rules-unavailable",
    "open-remarks-merge",
];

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
    fn ask(&self, extra: &[&str]) -> Result<Answer, Box<dyn Error>> {
        let out = program()?
            .args(["branch-rules", "--repo", REPO])
            .args(extra)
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
            err: String::from_utf8(out.stderr)?,
        })
    }

    fn set(&self, change: impl FnOnce(&mut World)) -> Tested {
        change(&mut *self.world.lock().map_err(|_| "poisoned")?);
        Ok(())
    }

    /// Runs the printed line in a shell, where `gh` only writes down its words.
    fn words(&self, line: &str) -> Result<Vec<String>, Box<dyn Error>> {
        let script = format!("gh() {{ printf '%s\\0' \"$@\"; }}\n{line}");
        let out = std::process::Command::new("sh")
            .args(["-c", &script])
            .current_dir(&self.root)
            .output()?;
        assert!(out.status.success(), "{line}");
        let text = String::from_utf8(out.stdout)?;
        Ok(text.split_terminator('\0').map(str::to_owned).collect())
    }

    /// Does what the host would do with the printed command.
    fn follow(&self, line: &str) -> Tested {
        let words = self.words(line)?;
        let [api, flag, method, path, fields @ ..] = &words[..] else {
            return Err(format!("short command: {line}").into());
        };
        assert_eq!((api.as_str(), flag.as_str()), ("api", "--method"), "{line}");
        let body = body(fields)?;
        let path = path.strip_prefix(&format!("repos/{REPO}/")).ok_or("path")?;
        self.set(|world| apply(world, method, path, &body))
    }
}

/// The body that `gh api` makes of its `-f` and `-F` words: it reads each `-f` before each `-F`,
/// and an object of a list takes each first key one time.
fn body(words: &[String]) -> Result<Value, Box<dyn Error>> {
    let mut all = Value::Object(Map::new());
    for wanted in ["-f", "-F"] {
        for pair in words.chunks(2) {
            let [flag, field] = pair else {
                return Err(format!("a flag with no field: {pair:?}").into());
            };
            if flag != "-f" && flag != "-F" {
                return Err(format!("not a field flag: {flag}").into());
            }
            if flag != wanted {
                continue;
            }
            let (key, value) = match field.split_once('=') {
                Some((key, value)) => (key, Some(value)),
                None => (field.as_str(), None),
            };
            let value = value.map(|text| match text {
                _ if wanted == "-f" => json!(text),
                "true" => json!(true),
                "false" => json!(false),
                "null" => Value::Null,
                _ => text
                    .parse::<i64>()
                    .map_or_else(|_| json!(text), |n| json!(n)),
            });
            let parts: Vec<&str> = key.split('[').map(|p| p.trim_end_matches(']')).collect();
            put(&mut all, &parts, value);
        }
    }
    Ok(all)
}

fn put(at: &mut Value, parts: &[&str], value: Option<Value>) {
    let Some((first, rest)) = parts.split_first() else {
        return;
    };
    let Some(object) = at.as_object_mut() else {
        return;
    };
    if rest.is_empty() {
        object.insert((*first).to_owned(), value.unwrap_or(Value::Null));
    } else if rest[0].is_empty() {
        let list = object.entry((*first).to_owned()).or_insert(json!([]));
        let Some(list) = list.as_array_mut() else {
            return;
        };
        if rest.len() == 1 {
            list.extend(value);
        } else {
            let fits = list
                .last()
                .and_then(Value::as_object)
                .is_some_and(|last| !last.contains_key(rest[1]));
            if !fits {
                list.push(json!({}));
            }
            if let Some(last) = list.last_mut() {
                put(last, &rest[1..], value);
            }
        }
    } else {
        let next = object.entry((*first).to_owned()).or_insert(json!({}));
        put(next, rest, value);
    }
}

fn apply(world: &mut World, method: &str, path: &str, body: &Value) {
    if (method, path) == ("POST", "rulesets") {
        assert_eq!(body["target"], "branch");
        assert_eq!(body["enforcement"], "active");
        assert_eq!(body["conditions"]["ref_name"]["exclude"], json!([]));
        let id = 100 + world.rulesets.len() as u64;
        world.rulesets.insert(id, ruleset());
        for name in body["conditions"]["ref_name"]["include"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let branch = name.as_str().and_then(|n| n.strip_prefix("refs/heads/"));
            let held = world
                .rules
                .entry(branch.unwrap_or_default().to_owned())
                .or_default();
            for rule in body["rules"].as_array().into_iter().flatten() {
                let mut rule = rule.clone();
                rule["ruleset_id"] = json!(id);
                held.push(rule);
            }
        }
        return;
    }
    let Some(rest) = path.strip_prefix("branches/") else {
        return;
    };
    let Some((branch, part)) = rest.split_once("/protection") else {
        return;
    };
    if (method, part) == ("PUT", "") {
        assert_eq!(body["restrictions"], Value::Null);
        let flag = |name: &str| json!({"enabled": body[name]});
        let mut held = json!({
            "required_pull_request_reviews": body["required_pull_request_reviews"],
            "enforce_admins": flag("enforce_admins"),
            "allow_force_pushes": flag("allow_force_pushes"),
            "allow_deletions": flag("allow_deletions"),
            "required_conversation_resolution": flag("required_conversation_resolution"),
        });
        held["required_status_checks"] = body["required_status_checks"].clone();
        world.protection.insert(branch.to_owned(), held);
        return;
    }
    let Some(held) = world.protection.get_mut(branch) else {
        return;
    };
    match (method, part) {
        ("PATCH", "/required_status_checks") => held["required_status_checks"] = body.clone(),
        ("POST", "/enforce_admins") => held["enforce_admins"] = json!({"enabled": true}),
        ("PATCH", "/required_pull_request_reviews") => {
            held["required_pull_request_reviews"] = body.clone();
        }
        _ => {}
    }
}

#[test]
fn two_branches_that_rulesets_or_classic_protection_hold_pass() -> Tested {
    let by_rulesets = host("rules-sets", standard())?;
    let answer = by_rulesets.ask(&[])?;
    answer.passes();
    assert!(
        answer.has("judged: main (default branch), develop (work base)"),
        "{}",
        answer.out
    );
    assert!(answer.has("ok: main: ") && answer.has("ok: develop: "));
    assert_eq!(answer.commands(), Vec::<&str>::new());

    let by_classic = World {
        branches: vec!["main", "develop"],
        protection: BTreeMap::from([
            (
                "main".to_owned(),
                classic(&["check", "verify", "release source"]),
            ),
            ("develop".to_owned(), classic(&["check", "verify"])),
        ]),
        ..World::default()
    };
    host("rules-classic", by_classic)?.ask(&[])?.passes();
    Ok(())
}

#[test]
fn each_missing_rule_has_its_own_word() -> Tested {
    let at = host("rules-faults", standard())?;
    for (place, word) in [
        (0, "pull-request-not-required"),
        (1, "force-push-allowed"),
        (2, "deletion-allowed"),
        (3, "check-not-required"),
    ] {
        at.set(|world| {
            *world = standard();
            if let Some(rules) = world.rules.get_mut("develop") {
                rules.remove(place);
            }
        })?;
        let answer = at.ask(&[])?;
        answer.fails(&[&format!("{word}: develop: "), "ok: main: "]);
        for other in FAULTS.iter().filter(|other| **other != word) {
            assert!(!answer.has(&format!("{other}: ")), "{}", answer.out);
        }
    }

    at.set(|world| {
        *world = standard();
        world
            .rules
            .insert("main".into(), rules_of(1, &["check", "verify"]));
    })?;
    let answer = at.ask(&[])?;
    answer.fails(&["check-not-required: main: the check \"release source\""]);

    at.set(|world| {
        *world = standard();
        world
            .rulesets
            .insert(2, json!({"enforcement": "evaluate", "bypass_actors": []}));
    })?;
    at.ask(&[])?
        .fails(&["pull-request-not-required: develop: "]);
    Ok(())
}

#[test]
fn a_branch_that_takes_open_remarks_is_named_with_the_setting() -> Tested {
    let mut sets = standard();
    let rules = sets.rules.get_mut("develop").ok_or("develop")?;
    rules[0]["parameters"]["required_review_thread_resolution"] = json!(false);
    let mut old = standard();
    old.rules.clear();
    let mut held = classic(&["check", "verify", "release source"]);
    held["required_conversation_resolution"] = json!({"enabled": false});
    old.protection.insert("develop".into(), held);
    let all = classic(&["check", "verify", "release source"]);
    old.protection.insert("main".into(), all);
    for (name, world) in [("sets", sets), ("classic", old)] {
        let answer = host(&format!("rules-remarks-{name}"), world)?.ask(&[])?;
        answer.fails(&["open-remarks-merge: develop: "]);
        assert!(!answer.has("open-remarks-merge: main"), "{}", answer.out);
        assert!(
            answer.out.contains("Require conversation resolution"),
            "{}",
            answer.out
        );
    }
    Ok(())
}

#[test]
fn a_check_that_any_source_may_set_is_a_fault_until_one_way_names_the_source() -> Tested {
    let mut world = standard();
    if let Some(rules) = world.rules.get_mut("develop") {
        rules[3]["parameters"]["required_status_checks"] =
            json!(checks(&["check", "verify"], None));
    }
    let at = host("rules-any-source", world)?;
    at.ask(&[])?.fails(&[
        "check-any-source: develop: the check \"check\"",
        "check-any-source: develop: the check \"verify\"",
    ]);
    at.set(|world| {
        world
            .protection
            .insert("develop".into(), classic(&["check", "verify"]));
    })?;
    at.ask(&[])?.passes();
    at.set(|world| {
        let held = world.rules.get_mut("main");
        if let Some(rules) = held {
            rules[3]["parameters"]["required_status_checks"] = json!(checks(
                &["check", "verify", "release source"],
                Some(424_242)
            ));
        }
    })?;
    at.ask(&[])?
        .fails(&["check-other-source: main: the check \"check\""]);
    for (field, value, word) in [
        (
            "allow_force_pushes",
            json!({"enabled": true}),
            "force-push-allowed",
        ),
        (
            "required_status_checks",
            json!({"strict": false, "checks": [
                {"context": "check", "app_id": -1},
                {"context": "verify", "app_id": ACTIONS},
            ]}),
            "check-any-source",
        ),
        (
            "required_status_checks",
            json!({"strict": false, "checks": [], "contexts": ["check", "verify"]}),
            "check-any-source",
        ),
    ] {
        at.set(|world| {
            *world = standard();
            world.rules.remove("develop");
            let mut held = classic(&["check", "verify"]);
            held[field] = value;
            world.protection.insert("develop".into(), held);
        })?;
        at.ask(&[])?.fails(&[&format!("{word}: develop: ")]);
    }
    Ok(())
}

#[test]
fn a_bypass_for_a_role_below_admin_is_a_fault() -> Tested {
    for (actor, id) in [("RepositoryRole", 4), ("RepositoryRole", 2)] {
        let mut world = standard();
        world.rulesets.insert(
            1,
            json!({"enforcement": "active", "bypass_actors": [
                {"actor_type": actor, "actor_id": id, "bypass_mode": "always"},
            ]}),
        );
        let answer = host("rules-bypass-role", world)?.ask(&[])?;
        answer.fails(&["rules-bypassed: main: "]);
        assert!(
            answer.out.contains(&format!("{actor} {id}")),
            "{}",
            answer.out
        );
    }
    Ok(())
}

#[test]
fn a_proxy_of_the_environment_gets_no_read_of_this_machine() -> Tested {
    let at = host("rules-proxy", standard())?;
    let proxy = serve(|_, _| Reply::missing())?;
    let mut command = program()?;
    command
        .args(["branch-rules", "--repo", REPO])
        .current_dir(&at.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", at.fake.address())
        .env("GITHUB_TOKEN", "test-token");
    for name in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY"] {
        command
            .env(name, proxy.address())
            .env(name.to_lowercase(), proxy.address());
    }
    command.env("NO_PROXY", "").env("no_proxy", "");
    let out = command.output()?;
    assert_eq!(proxy.targets().len(), 0, "{:?}", proxy.targets());
    assert_eq!(out.status.code(), Some(0), "{}", out.stderr.escape_ascii());
    Ok(())
}

#[test]
fn what_goes_around_the_rules_is_a_note() -> Tested {
    let mut world = standard();
    world.rulesets.insert(
        1,
        json!({"enforcement": "active", "bypass_actors": [{"actor_type": "RepositoryRole", "actor_id": 5}], "current_user_can_bypass": "always"}),
    );
    let mut held = classic(&["check", "verify"]);
    held["required_pull_request_reviews"]["bypass_pull_request_allowances"] =
        json!({"users": [{"login": "someone"}]});
    world.protection.insert("develop".into(), held);
    let answer = host("rules-around", world)?.ask(&[])?;
    answer.passes();
    assert!(answer.has("note: main: "), "{}", answer.out);
    assert!(answer.has("note: develop: "), "{}", answer.out);
    assert!(answer.out.contains("RepositoryRole 5"), "{}", answer.out);
    assert!(
        answer.out.contains("without a pull request"),
        "{}",
        answer.out
    );
    Ok(())
}

#[test]
fn an_administrator_who_goes_around_the_protection_is_a_fault_until_it_holds_them() -> Tested {
    let mut world = standard();
    let mut held = classic(&["check", "verify"]);
    held["enforce_admins"]["enabled"] = json!(false);
    world.protection.insert("develop".into(), held);
    let at = host("rules-admins", world)?;
    let answer = at.ask(&[])?;
    answer.fails(&["admins-go-around: develop: enforce_admins is off"]);
    for line in answer.commands() {
        at.follow(line)?;
    }
    at.ask(&[])?.passes();
    Ok(())
}

#[test]
fn a_review_that_only_the_author_could_give_is_a_fault_and_the_repair_keeps_the_checks() -> Tested {
    let mut held = classic(&["check", "verify"]);
    held["required_pull_request_reviews"]["required_approving_review_count"] = json!(1);
    let mut world = standard();
    world.protection.insert("develop".into(), held);
    world.writers = vec!["owner", "second"];
    let at = host("rules-reviewers", world)?;
    at.ask(&[])?.passes();

    // A member of an organisation who writes alone does not bear the name of the owner.
    at.set(|world| world.writers = vec!["member"])?;
    let answer = at.ask(&[])?;
    answer.fails(&["review-nobody-can-give: develop: "]);
    assert!(
        !answer.has("review-nobody-can-give: main: "),
        "{}",
        answer.out
    );
    for line in answer.commands() {
        at.follow(line)?;
    }
    at.ask(&[])?.passes();
    let kept = at.world.lock().map_err(|_| "poisoned")?.protection["develop"].clone();
    let checks = &kept["required_status_checks"]["checks"];
    assert_eq!(
        checks,
        &classic(&["check", "verify"])["required_status_checks"]["checks"]
    );

    at.set(|world| {
        let rule = &mut world.rules.entry("main".into()).or_default()[0];
        rule["parameters"]["required_approving_review_count"] = json!(1);
    })?;
    let answer = at.ask(&[])?;
    answer.fails(&[
        "review-nobody-can-give: main: ",
        "repair: in the settings of the repository, open ruleset 1 and set its required approvals to 0",
    ]);
    at.set(|world| {
        let mut held = ruleset();
        held["source_type"] = json!("Organization");
        world.rulesets.insert(1, held);
    })?;
    at.ask(&[])?.fails(&[
        "repair: in the settings of the organisation, open ruleset 1 and set its required approvals to 0",
    ]);
    Ok(())
}

#[test]
fn a_read_that_fails_is_not_checked_and_a_known_fault_is_still_told() -> Tested {
    let at = host("rules-unread", standard())?;
    let forbidden = json!({"message": "Resource not accessible by integration"});
    for (path, status, body) in [
        ("/branches/develop/protection", 403, forbidden.clone()),
        (
            "/branches/develop/protection",
            404,
            json!({"message": "Not Found"}),
        ),
        (
            "/branches/develop/protection",
            200,
            json!({"enforce_admins": 1}),
        ),
        ("/rules/branches/develop", 403, forbidden.clone()),
        (
            "/rules/branches/develop",
            302,
            json!("https://example.invalid/moved"),
        ),
        ("/branches/develop/protection", 200, json!("<html>")),
        ("/rules/branches/develop", 200, json!({"rules": []})),
        ("/rulesets/2", 404, json!({"message": "Not Found"})),
        ("/rulesets/2", 200, json!({"enforcement": "active"})),
        (
            "/rulesets/2",
            200,
            json!({"enforcement": "someday", "bypass_actors": []}),
        ),
    ] {
        at.set(|world| {
            *world = standard();
            if let Some(rules) = world.rules.get_mut("main") {
                rules.remove(2);
            }
            world.odd.insert(path.to_owned(), (status, body.clone()));
        })?;
        let answer = at.ask(&[])?;
        answer.fails(&["not-checked: develop: ", "deletion-allowed: main: "]);
        assert!(!answer.has("ok: develop: "), "{path}: {}", answer.out);
    }
    at.set(|world| {
        *world = standard();
        world
            .odd
            .insert("/branches/develop/protection".into(), (403, forbidden));
        world.rules.remove("develop");
    })?;
    let answer = at.ask(&[])?;
    answer.fails(&["not-checked: develop: "]);
    assert!(
        answer.out.contains("Administration: read"),
        "{}",
        answer.out
    );
    assert!(
        !answer.has("pull-request-not-required: develop"),
        "{}",
        answer.out
    );
    assert_eq!(answer.commands(), Vec::<&str>::new());

    at.set(|world| {
        *world = standard();
        world.cut = true;
    })?;
    at.ask(&[])?
        .fails(&["not-checked: main: ", "not-checked: develop: "]);

    at.set(|world| {
        *world = standard();
        world
            .odd
            .insert("/branches/develop".into(), (403, json!({})));
    })?;
    at.ask(&[])?.fails(&["not-checked: develop: "]);

    at.set(|world| *world = standard())?;
    at.ask(&["--base", "nosuch"])?
        .fails(&["not-checked: nosuch: "]);
    Ok(())
}

#[test]
fn a_plan_without_rules_is_named() -> Tested {
    let mut world = standard();
    let body = json!({"message": "Upgrade to GitHub Pro or make this repository public to enable this feature."});
    for path in [
        "/rules/branches/main",
        "/rules/branches/develop",
        "/branches/main/protection",
        "/branches/develop/protection",
    ] {
        world.odd.insert(path.into(), (403, body.clone()));
    }
    let answer = host("rules-plan", world)?.ask(&[])?;
    answer.fails(&["rules-unavailable: main: ", "rules-unavailable: develop: "]);
    assert_eq!(answer.commands(), Vec::<&str>::new());
    Ok(())
}

#[test]
fn the_work_base_is_develop_when_the_host_has_it_or_the_named_branch() -> Tested {
    let mut world = standard();
    world.branches = vec!["main", "trunk"];
    world
        .rules
        .insert("main".into(), rules_of(1, &["check", "verify"]));
    world
        .rules
        .insert("trunk".into(), rules_of(2, &["check", "verify"]));
    let at = host("rules-base", world)?;
    let alone = at.ask(&[])?;
    alone.passes();
    assert!(alone.has("judged: main (default branch)"), "{}", alone.out);
    // #1204
    let note = "note: main: there is no branch develop, so work goes straight to main.";
    assert!(alone.has(note), "{}", alone.out);
    let named = at.ask(&["--base", "main"])?;
    named.passes();
    assert!(!named.out.contains("develop"), "{}", named.out);
    at.ask(&["--base", "trunk"])?
        .fails(&["check-not-required: main: the check \"release source\""]);
    for words in [
        &["--base"][..],
        &["--base", "a", "--base", "b"],
        &["--pr", "7"],
        &["--base", "a b"],
    ] {
        assert_eq!(at.ask(words)?.code, Some(2), "{words:?}");
    }
    Ok(())
}

#[test]
fn the_printed_commands_repair_the_host_and_the_next_run_passes() -> Tested {
    let none = World {
        branches: vec!["main", "develop"],
        ..World::default()
    };
    let mut only_kept = standard();
    if let Some(rules) = only_kept.rules.get_mut("develop") {
        rules.retain(|rule| rule["type"] != "deletion" && rule["type"] != "non_fast_forward");
    }
    let mut partly = standard();
    partly.rules.clear();
    let mut held = classic(&["other"]);
    held["required_status_checks"]["checks"][0]["app_id"] = Value::Null;
    held["required_pull_request_reviews"] = Value::Null;
    held["allow_force_pushes"]["enabled"] = json!(true);
    partly.protection.insert("main".into(), held);
    partly
        .protection
        .insert("develop".into(), classic(&["check", "verify"]));
    for (name, world) in [("none", none), ("kept", only_kept), ("classic", partly)] {
        let at = host(&format!("rules-repair-{name}"), world)?;
        let first = at.ask(&[])?;
        assert_eq!(first.code, Some(1), "{}{}", first.out, first.err);
        assert!(!first.commands().is_empty(), "{}", first.out);
        assert!(!first.out.contains("--input"), "{}", first.out);
        for line in first.commands() {
            at.follow(line)?;
        }
        at.ask(&[])?.passes();
    }
    let kept = host("rules-repair-other", {
        let mut world = standard();
        world.rules.clear();
        world.protection.insert("main".into(), classic(&["other"]));
        world
    })?;
    for line in kept.ask(&[])?.commands() {
        kept.follow(line)?;
    }
    let world = kept.world.lock().map_err(|_| "poisoned")?;
    let names = world.protection["main"]["required_status_checks"]["checks"].to_string();
    assert!(names.contains("\"other\""), "{names}");
    Ok(())
}

#[test]
fn the_release_source_job_is_printed_and_lets_only_the_base_and_hotfix_branches_in() -> Tested {
    let mut world = standard();
    world
        .rules
        .insert("main".into(), rules_of(1, &["check", "verify"]));
    let at = host("rules-source", world)?;
    let answer = at.ask(&[])?;
    let (_, rest) = answer
        .out
        .split_once("name: release source\n")
        .ok_or("no job")?;
    let job: Vec<&str> = rest
        .lines()
        .take_while(|line| {
            line.is_empty() || line.starts_with(' ') || line.ends_with(':') || line.contains(": ")
        })
        .collect();
    let job = job.join("\n");
    for wanted in [
        "pull_request:",
        "branches: ['main']",
        "permissions: {}",
        "HEAD_REF: ${{ github.head_ref }}",
        "BASE: 'develop'",
        "runs-on: ${{ github.event.repository.private && vars.CI_RUNS_ON &&",
    ] {
        assert!(job.contains(wanted), "{wanted:?} not in:\n{job}");
    }
    let (_, script) = job.split_once("run: |\n").ok_or("no script")?;
    let script: Vec<&str> = script
        .lines()
        .take_while(|line| line.starts_with("          "))
        .collect();
    let script = script.join("\n");
    assert!(!script.contains("${{"), "{script}");
    for (branch, repo, wanted) in [
        ("develop", REPO, true),
        ("hotfix/one", REPO, true),
        ("develop2", REPO, false),
        ("work", REPO, false),
        ("$(touch planted)", REPO, false),
        ("develop", "someone/name", false),
    ] {
        let out = std::process::Command::new("bash")
            .args(["-e", "-c", &script])
            .current_dir(&at.root)
            .env("HEAD_REF", branch)
            .env("HEAD_REPO", repo)
            .env("REPO", REPO)
            .env("BASE", "develop")
            .output()?;
        assert_eq!(out.status.success(), wanted, "{branch} of {repo}");
    }
    assert!(!fs::exists(at.root.join("planted"))?);
    Ok(())
}
