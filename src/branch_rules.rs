mod contexts;
mod gitlab;

use crate::cli;
use crate::gitlab::{Address, address, is_project_path};
use crate::host::{Host, Next, PAGE, is_repo_name};
use crate::host_write::{Login, only_writer, url_path, writers_path};
use crate::jobs;
use contexts::Seen;
use globset::GlobBuilder;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

const RIGHTS: &str = "read the rules of the branches and the collaborators who can write (metadata: read, and administration: read for classic protection and for bypass lists); to judge the required checks: actions: read, checks: read, commit statuses: read, pull requests: read, contents: read";
const ADMIN: &str = "the token needs the right Administration: read";
const SOURCE: &str = "release source";
/// The checks that Hard Eng itself asks for, so it never asks to take them away.
const OWN_CHECKS: [&str; 3] = [jobs::CHECK_HOST, jobs::VERIFY_HOST, SOURCE];
/// The app id of GitHub Actions on github.com, which gives the checks of a workflow.
const ACTIONS: i64 = 15368;
/// The id of the repository role admin in a bypass list.
const ADMIN_ROLE: u64 = 5;
const PLAN: &str = "upgrade to github pro or make this repository public";

struct Config {
    repo: String,
    base: Option<String>,
    gitlab: Option<Address>,
}

enum Unread {
    Plan(String),
    Why(String),
}

enum Got {
    Found(Vec<u8>, Next),
    /// The host's own message of a 404.
    Missing(String),
}

#[derive(Deserialize)]
struct Told {
    message: String,
}

fn get(host: &Host, path: &str) -> Result<Got, Unread> {
    let (status, body, next) = host
        .reply(path)
        .map_err(|error| Unread::Why(error.0.clone()))?;
    let message =
        serde_json::from_slice::<Told>(&body).map_or_else(|_| String::new(), |t| t.message);
    match status {
        200 => Ok(Got::Found(body, next)),
        404 => Ok(Got::Missing(message)),
        403 if message.to_ascii_lowercase().contains(PLAN) => Err(Unread::Plan(message)),
        _ => Err(Unread::Why(format!(
            "GET {path}: the host answered {status} {message:?}; {ADMIN}"
        ))),
    }
}

fn shaped<T: DeserializeOwned>(path: &str, body: &[u8]) -> Result<T, Unread> {
    serde_json::from_slice(body).map_err(|error| {
        Unread::Why(format!(
            "GET {path}: the answer is not in a shape the program knows: {error}"
        ))
    })
}

fn found<T: DeserializeOwned>(host: &Host, path: &str) -> Result<T, Unread> {
    match get(host, path)? {
        Got::Found(body, _) => shaped(path, &body),
        Got::Missing(message) => Err(Unread::Why(format!(
            "GET {path}: the host answered 404 {message:?}; the name is wrong or {ADMIN}"
        ))),
    }
}

#[derive(Deserialize)]
struct Rule {
    #[serde(rename = "type")]
    kind: String,
    parameters: Option<Value>,
    ruleset_id: u64,
}

#[derive(Deserialize)]
struct Actor {
    actor_type: Option<String>,
    actor_id: Option<u64>,
}

impl Actor {
    fn named(&self) -> String {
        let kind = self.actor_type.as_deref().unwrap_or("an unnamed actor");
        let kind = kind.escape_default().to_string();
        self.actor_id
            .map_or(kind.clone(), |id| format!("{kind} {id}"))
    }

    fn is_below_admin(&self) -> bool {
        self.actor_type.as_deref() == Some("RepositoryRole") && self.actor_id != Some(ADMIN_ROLE)
    }
}

#[derive(Deserialize)]
struct Ruleset {
    enforcement: String,
    source_type: Option<String>,
    bypass_actors: Option<Vec<Actor>>,
    current_user_can_bypass: Option<String>,
}

#[derive(Deserialize)]
struct RequiredChecks {
    required_status_checks: Vec<RuleCheck>,
}

#[derive(Deserialize)]
struct RuleCheck {
    context: String,
    integration_id: Option<i64>,
}

#[derive(Deserialize)]
struct Protection {
    required_pull_request_reviews: Option<Reviews>,
    required_status_checks: Option<Statuses>,
    enforce_admins: Enabled,
    allow_force_pushes: Enabled,
    allow_deletions: Enabled,
    required_conversation_resolution: Option<Enabled>,
}

#[derive(Deserialize)]
struct Enabled {
    enabled: bool,
}

#[derive(Deserialize)]
struct Reviews {
    #[serde(default)]
    required_approving_review_count: u64,
    bypass_pull_request_allowances: Option<BTreeMap<String, Vec<Value>>>,
}

#[derive(Deserialize)]
struct Statuses {
    strict: bool,
    checks: Vec<ClassicCheck>,
    #[serde(default)]
    contexts: Vec<String>,
}

#[derive(Deserialize)]
struct ClassicCheck {
    context: String,
    app_id: Option<i64>,
}

#[derive(Default)]
struct Held {
    pull_request: bool,
    no_force: bool,
    no_delete: bool,
    /// A remark that nobody resolved holds the merge.
    remarks: bool,
    /// The rulesets that ask for an approving review.
    review_sets: Vec<(u64, &'static str)>,
    /// Each required check with the one source that may set it, when one is named.
    checks: Vec<(String, Option<i64>)>,
}

#[derive(Default)]
struct Branch {
    held: Held,
    classic: Option<Protection>,
    unread: Vec<String>,
    plan: Option<String>,
    notes: Vec<String>,
    bypassed: Vec<String>,
    /// A review is asked, and one account alone can write.
    no_reviewer: bool,
    writers_unread: Option<String>,
}

impl Branch {
    fn lacks(&mut self, unread: Unread) {
        match unread {
            Unread::Plan(message) => self.plan = Some(message),
            Unread::Why(why) => self.unread.push(why),
        }
    }

    fn rulesets(&mut self, host: &Host, repo: &str, name: &str) -> Result<(), Unread> {
        let path = format!(
            "/repos/{repo}/rules/branches/{}?per_page={PAGE}",
            url_path(name)
        );
        let Got::Found(body, next) = get(host, &path)? else {
            return Err(Unread::Why(format!(
                "GET {path}: the host answered 404; {ADMIN}"
            )));
        };
        let rules: Vec<Rule> = shaped(&path, &body)?;
        if next != Next::No || rules.len() as u64 >= PAGE {
            return Err(cut(&path));
        }
        let mut sets: BTreeMap<u64, Vec<Rule>> = BTreeMap::new();
        for rule in rules {
            sets.entry(rule.ruleset_id).or_default().push(rule);
        }
        for (id, rules) in sets {
            if let Err(unread) = self.ruleset(host, repo, id, rules) {
                self.lacks(unread);
            }
        }
        Ok(())
    }

    fn ruleset(
        &mut self,
        host: &Host,
        repo: &str,
        id: u64,
        rules: Vec<Rule>,
    ) -> Result<(), Unread> {
        let path = format!("/repos/{repo}/rulesets/{id}");
        let set: Ruleset = found(host, &path)?;
        match set.enforcement.as_str() {
            "active" => {}
            "evaluate" | "disabled" => return Ok(()),
            other => {
                return Err(Unread::Why(format!(
                    "GET {path}: the enforcement {other:?} is not known"
                )));
            }
        }
        for rule in rules {
            match rule.kind.as_str() {
                "pull_request" => {
                    let asked = rule.parameters.unwrap_or_default();
                    self.held.remarks |= asked["required_review_thread_resolution"] == true;
                    self.held.pull_request = true;
                    if asked["required_approving_review_count"].as_u64() > Some(0) {
                        // An organisation holds its rulesets in its own settings.
                        let holder = match set.source_type.as_deref() {
                            Some("Organization") => "organisation",
                            _ => "repository",
                        };
                        self.held.review_sets.push((id, holder));
                    }
                }
                "non_fast_forward" => self.held.no_force = true,
                "deletion" => self.held.no_delete = true,
                "required_status_checks" => {
                    let body = rule.parameters.unwrap_or_default().to_string();
                    let required: RequiredChecks = shaped(&path, body.as_bytes())?;
                    let checks = required.required_status_checks.into_iter();
                    self.held
                        .checks
                        .extend(checks.map(|c| (c.context, c.integration_id.filter(|id| *id > 0))));
                }
                _ => {}
            }
        }
        match set.bypass_actors {
            Some(actors) if !actors.is_empty() => {
                let named: Vec<String> = actors.iter().map(Actor::named).collect();
                self.notes.push(format!(
                    "ruleset {id} has a bypass list, which goes around its rules: {}",
                    named.join(", ")
                ));
                for actor in actors.iter().filter(|actor| actor.is_below_admin()) {
                    self.bypassed.push(format!(
                        "ruleset {id} lets the role {} go around its rules, and that role is below admin. Next step: take it out of the bypass list",
                        actor.named()
                    ));
                }
            }
            Some(_) => {}
            None => self.unread.push(format!(
                "GET {path}: the bypass list is not given; {ADMIN}, and write access to the ruleset"
            )),
        }
        if let Some(how) = set.current_user_can_bypass.filter(|how| how != "never") {
            self.notes.push(format!(
                "the owner of this token can go around ruleset {id} ({how:?})"
            ));
        }
        Ok(())
    }

    fn classic(&mut self, host: &Host, repo: &str, name: &str) -> Result<(), Unread> {
        let path = format!("/repos/{repo}/branches/{}/protection", url_path(name));
        let body = match get(host, &path)? {
            Got::Found(body, _) => body,
            Got::Missing(message) if message == "Branch not protected" => return Ok(()),
            Got::Missing(message) => {
                return Err(Unread::Why(format!(
                    "GET {path}: the host answered 404 {message:?}; the branch does not exist or {ADMIN}"
                )));
            }
        };
        let set: Protection = shaped(&path, &body)?;
        self.held.pull_request |= set.required_pull_request_reviews.is_some();
        self.held.no_force |= !set.allow_force_pushes.enabled;
        self.held.no_delete |= !set.allow_deletions.enabled;
        let remarks = set.required_conversation_resolution.as_ref();
        self.held.remarks |= remarks.is_some_and(|remarks| remarks.enabled);
        if let Some(required) = &set.required_status_checks {
            for check in &required.checks {
                let app = check.app_id.filter(|id| *id > 0);
                self.held.checks.push((check.context.clone(), app));
            }
            for context in &required.contexts {
                if !required.checks.iter().any(|c| c.context == *context) {
                    self.held.checks.push((context.clone(), None));
                }
            }
        }
        let allowed = set
            .required_pull_request_reviews
            .as_ref()
            .and_then(|reviews| reviews.bypass_pull_request_allowances.as_ref());
        if allowed.is_some_and(|lists| lists.values().any(|list| !list.is_empty())) {
            self.notes.push(
                "the classic protection lets named users, teams or apps pass without a pull request"
                    .into(),
            );
        }
        self.classic = Some(set);
        Ok(())
    }

    fn has_no_rule(&self) -> bool {
        let held = &self.held;
        let any = held.pull_request || held.no_force || held.no_delete || held.remarks;
        !any && held.checks.is_empty() && self.classic.is_none() && self.unread.is_empty()
    }

    fn classic_asks_review(&self) -> bool {
        let reviews = self
            .classic
            .as_ref()
            .and_then(|set| set.required_pull_request_reviews.as_ref());
        reviews.is_some_and(|reviews| reviews.required_approving_review_count > 0)
    }

    /// Nobody can approve their own request, so an account that writes alone can get no review.
    fn reviewers(&mut self, host: &Host, repo: &str, alone: &Alone) {
        if self.held.review_sets.is_empty() && !self.classic_asks_review() {
            return;
        }
        let read = alone.get_or_init(|| match found::<Vec<Login>>(host, &writers_path(repo)) {
            Ok(writers) => Ok(only_writer(writers).is_some()),
            Err(Unread::Plan(why) | Unread::Why(why)) => Err(why),
        });
        match read {
            Ok(alone) => self.no_reviewer = *alone,
            Err(why) => self.writers_unread = Some(why.clone()),
        }
    }
}

/// If one account alone can write, read one time for all branches.
type Alone = OnceCell<Result<bool, String>>;

fn read(host: &Host, repo: &str, name: &str, alone: &Alone) -> Branch {
    let mut branch = Branch::default();
    if let Err(unread) = branch.rulesets(host, repo, name) {
        branch.lacks(unread);
    }
    if let Err(unread) = branch.classic(host, repo, name) {
        branch.lacks(unread);
    }
    branch.reviewers(host, repo, alone);
    branch
}

#[derive(Default)]
struct Missing {
    pull_request: bool,
    force: bool,
    delete: bool,
    remarks: bool,
    checks: Vec<String>,
    /// The required approvals go down to 0.
    review: bool,
    admins: bool,
}

struct Report {
    lines: Vec<String>,
    passed: bool,
}

impl Report {
    fn fault(&mut self, word: &str, branch: &str, what: &str) {
        self.passed = false;
        self.lines.push(format!("{word}: {branch}: {what}"));
    }
}

/// Tells the faults of one branch and gives what a repair has to add.
fn judge(
    report: &mut Report,
    name: &str,
    branch: &Branch,
    wanted: &[&str],
    seen: Option<&Seen>,
) -> Missing {
    let shown = name.escape_default().to_string();
    let mut missing = Missing::default();
    for note in &branch.notes {
        report.lines.push(format!("note: {shown}: {note}"));
    }
    if let Some(message) = &branch.plan {
        report.fault(
            "rules-unavailable",
            &shown,
            &format!("the rules cannot hold on this private repository with its plan: the host says {message:?}. Next step: make the repository public or change the plan"),
        );
        return missing;
    }
    if branch.has_no_rule() {
        report.lines.push(format!(
            "note: {shown}: the branch has no ruleset and no classic protection"
        ));
    }
    if let Some(seen) = seen {
        judge_seen(report, &shown, branch, wanted, seen);
    }
    for bypass in &branch.bypassed {
        report.fault("rules-bypassed", &shown, bypass);
    }
    if branch.no_reviewer {
        report.fault(
            "review-nobody-can-give",
            &shown,
            "an approving review is asked, and only one account can write, which cannot approve its own request. Next step: set required approvals to 0, and keep the required checks",
        );
        missing.review = true;
    }
    if let Some(why) = &branch.writers_unread {
        report.fault("not-checked", &shown, why);
    }
    let classic = branch.classic.as_ref();
    if classic.is_some_and(|set| !set.enforce_admins.enabled) {
        report.fault(
            "admins-go-around",
            &shown,
            "enforce_admins is off, so an administrator goes around the classic protection. Next step: turn it on",
        );
        missing.admins = true;
    }
    let unread = !branch.unread.is_empty();
    let mut unknown = Vec::new();
    let held = &branch.held;
    for (holds, word, what, short, slot) in [
        (
            held.pull_request,
            "pull-request-not-required",
            "a commit can be pushed to the branch with no pull request",
            "the pull request rule",
            &mut missing.pull_request,
        ),
        (
            held.no_force,
            "force-push-allowed",
            "the branch takes a force push",
            "the force push rule",
            &mut missing.force,
        ),
        (
            held.no_delete,
            "deletion-allowed",
            "the branch can be deleted",
            "the deletion rule",
            &mut missing.delete,
        ),
        (
            // Without a pull request there is no remark to hold.
            held.remarks || !held.pull_request,
            "open-remarks-merge",
            "a pull request can be merged while a remark of a review is open",
            "the rule for open remarks",
            &mut missing.remarks,
        ),
    ] {
        match (holds, unread) {
            (true, _) => {}
            (false, true) => unknown.push(short.to_owned()),
            (false, false) => {
                report.fault(word, &shown, what);
                *slot = true;
            }
        }
    }
    for check in wanted {
        let sources: Vec<Option<i64>> = held
            .checks
            .iter()
            .filter(|(context, _)| context == check)
            .map(|(_, app)| *app)
            .collect();
        for app in sources.iter().flatten().filter(|app| **app != ACTIONS) {
            report.fault(
                "check-other-source",
                &shown,
                &format!("the check {check:?} is required from the app {app}, and the workflow runs as GitHub Actions ({ACTIONS}), so it cannot meet this. Next step: take that requirement away and require the check from GitHub Actions"),
            );
        }
        if sources.contains(&Some(ACTIONS)) {
            continue;
        }
        if unread {
            unknown.push(format!("the check {check:?}"));
            continue;
        }
        if sources.is_empty() {
            report.fault(
                "check-not-required",
                &shown,
                &format!(
                    "the check {check:?} is not required, so a red or missing run stops no merge"
                ),
            );
        } else if sources.iter().all(Option::is_none) {
            report.fault(
                "check-any-source",
                &shown,
                &format!("the check {check:?} is required from any source, so each person with write access can set it"),
            );
        }
        missing.checks.push((*check).to_owned());
    }
    if unread {
        let open = if unknown.is_empty() {
            String::new()
        } else {
            format!("; not known: {}", unknown.join(", "))
        };
        for why in &branch.unread {
            report.fault("not-checked", &shown, &format!("{why}{open}"));
        }
    }
    missing
}

/// What the check runs of the last merged requests say beside the rules.
fn judge_seen(report: &mut Report, shown: &str, branch: &Branch, wanted: &[&str], seen: &Seen) {
    if seen.empty > 0 {
        report.lines.push(format!(
            "note: {shown}: {} of the last merged requests ran no request check ([skip ci], an admin merge, or runs past retention) and were left out",
            seen.empty
        ));
    }
    let required: BTreeSet<&str> = branch
        .held
        .checks
        .iter()
        .map(|(context, _)| context.as_str())
        .collect();
    for (check, why) in &seen.filtered {
        if required.contains(check.as_str()) {
            report.lines.push(format!(
                "note: {shown}: the check {check:?} is required, and it runs only for some requests ({why}), so a request that does not start it waits for it. Next step: start its workflow on every request and skip its jobs inside by paths"
            ));
        } else if !wanted.contains(&check.as_str()) {
            report.lines.push(format!(
                "note: {shown}: the check {check:?} is not required, because it runs only for some requests ({why}). Next step: start its workflow on every request and skip its jobs inside by paths, then run branch-rules again"
            ));
        }
    }
    for (checks, why) in [
        (
            &seen.silent,
            "each run of it ended skipped or neutral, so it has judged nothing. Next step: when a request makes its job run, run branch-rules again",
        ),
        (
            &seen.waiting,
            "a run of it waits for a person, and so would each merge. Next step: when none waits, run branch-rules again",
        ),
    ] {
        for check in checks {
            if !required.contains(check.as_str()) && !wanted.contains(&check.as_str()) {
                report.lines.push(format!(
                    "note: {shown}: the check {check:?} is not required, because {why}"
                ));
            }
        }
    }
    if !branch.unread.is_empty() {
        return;
    }
    for check in &seen.lost {
        report.fault(
            "check-never-made",
            shown,
            &format!("the check {check:?} is required, none of the newest {} requests into {shown} that ran checks got it, and no job of a workflow on {shown} makes it, so each merge waits for it. A job was renamed or removed, or the check was never set up, and only a person can change the rules. Next step: if no request will get it, take it out of the required checks, or give the job its old name", contexts::LEAST_HEADS),
        );
    }
}

#[derive(Deserialize)]
struct Listed {
    id: u64,
    name: String,
    target: String,
    enforcement: String,
    source_type: Option<String>,
    source: Option<String>,
}

#[derive(Deserialize)]
struct Covers {
    conditions: Option<Conditions>,
}

#[derive(Deserialize)]
struct Conditions {
    ref_name: Option<RefNames>,
}

#[derive(Deserialize)]
struct RefNames {
    include: Vec<String>,
    exclude: Vec<String>,
}

/// The first of the judged branches that the ruleset is for. `judged` starts with the default branch.
fn covered<'a>(
    host: &Host,
    repo: &str,
    id: u64,
    judged: &[&'a str],
) -> Result<Option<&'a str>, Unread> {
    let path = format!("/repos/{repo}/rulesets/{id}");
    let set: Covers = found(host, &path)?;
    let Some(names) = set.conditions.and_then(|conditions| conditions.ref_name) else {
        return Ok(None);
    };
    let mut hit = None;
    for (at, branch) in judged.iter().enumerate() {
        let full = format!("refs/heads/{branch}");
        let holds = |patterns: &[String]| -> Result<bool, Unread> {
            for pattern in patterns {
                let matched = match pattern.as_str() {
                    "~ALL" => true,
                    "~DEFAULT_BRANCH" => at == 0,
                    other => GlobBuilder::new(other)
                        .literal_separator(true)
                        .build()
                        .map_err(|error| Unread::Why(format!("GET {path}: {error}")))?
                        .compile_matcher()
                        .is_match(&full),
                };
                if matched {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        if holds(&names.include)? && !holds(&names.exclude)? {
            hit = Some(*branch);
            break;
        }
    }
    Ok(hit)
}

/// Tells each ruleset that is not active, and gives the step of each that the repository can repair
/// and that is for a judged branch.
fn off_rulesets(report: &mut Report, host: &Host, repo: &str, judged: &[&str]) -> Vec<String> {
    let default = judged.first().copied().unwrap_or_default();
    let shown = default.escape_default().to_string();
    let path = format!("/repos/{repo}/rulesets?includes_parents=true&per_page={PAGE}");
    let listed = get(host, &path).and_then(|got| match got {
        Got::Found(body, Next::No) => {
            let sets = shaped::<Vec<Listed>>(&path, &body)?;
            if sets.len() as u64 >= PAGE {
                return Err(cut(&path));
            }
            Ok(sets)
        }
        Got::Found(..) => Err(cut(&path)),
        Got::Missing(message) => Err(Unread::Why(format!(
            "GET {path}: the host answered 404 {message:?}"
        ))),
    });
    let sets = match listed {
        Ok(sets) => sets,
        Err(Unread::Plan(_)) => return Vec::new(),
        Err(Unread::Why(why)) => {
            let why = why.replace(ADMIN, "the list needs the right Metadata: read");
            report.fault("not-checked", &shown, &why);
            return Vec::new();
        }
    };
    let off = sets
        .into_iter()
        .filter(|set| set.target == "branch" && set.enforcement != "active");
    let mut steps = Vec::new();
    for set in off {
        let told = format!(
            "ruleset {} {:?} is {}, so it holds nothing",
            set.id,
            set.name,
            set.enforcement.escape_default()
        );
        let mut note = |why: &str| {
            report.lines.push(format!("note: {shown}: {told}; {why}"));
        };
        if let Some(owner) = set
            .source_type
            .as_deref()
            .filter(|kind| *kind != "Repository")
        {
            let name = set.source.as_deref().unwrap_or_default();
            note(&format!(
                "it belongs to the {} {}, and only that owner can change it",
                owner.escape_default(),
                name.escape_default()
            ));
        } else if set.enforcement == "evaluate" {
            note("it is in trial, and records what it would stop");
        } else {
            match covered(host, repo, set.id, judged) {
                Ok(Some(branch)) => {
                    let step = "read its rules; turn it on if they still hold, or delete it";
                    let branch = branch.escape_default().to_string();
                    report.fault(
                        "ruleset-off",
                        &branch,
                        &format!("{told}. Next step: {step}"),
                    );
                    steps.push(format!("ruleset {} {:?}: {step}", set.id, set.name));
                }
                Ok(None) => note("it is for no judged branch"),
                Err(Unread::Plan(why) | Unread::Why(why)) => {
                    report.fault("not-checked", &shown, &why);
                }
            }
        }
    }
    steps
}

fn cut(path: &str) -> Unread {
    Unread::Why(format!(
        "GET {path}: the list is cut, and the program does not read more than one page"
    ))
}

fn quoted(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-=".contains(c);
    if word.chars().all(plain) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

struct Command(Vec<String>);

impl Command {
    fn new(method: &str, path: String) -> Command {
        Command(
            ["gh", "api", "--method", method, &path]
                .map(str::to_owned)
                .to_vec(),
        )
    }

    /// `gh api` keeps a `-f` value as text, and types a `-F` value.
    fn text(mut self, key: &str, value: &str) -> Command {
        self.0.extend(["-f".into(), format!("{key}={value}")]);
        self
    }

    fn typed(mut self, field: String) -> Command {
        self.0.extend(["-F".into(), field]);
        self
    }

    fn line(&self) -> String {
        let words: Vec<String> = self.0.iter().map(|word| quoted(word)).collect();
        format!("  {}", words.join(" "))
    }
}

/// Whether `-F` keeps the value as this text.
fn stays_text(value: &str) -> bool {
    !matches!(value, "true" | "false" | "null")
        && value.parse::<i64>().is_err()
        && !value.starts_with('@')
        && !value.contains('{')
}

/// The list of objects goes with `-F` only, because `gh api` reads all `-f` words first.
fn with_checks(mut command: Command, list: &str, checks: &[(String, Option<i64>)]) -> Command {
    for (context, app) in checks {
        command = command
            .typed(format!("{list}[][context]={context}"))
            .typed(format!("{list}[][app_id]={}", app.unwrap_or(-1)));
    }
    command
}

/// All rules of a branch that has none.
fn first_rules(path: String, checks: &[(String, Option<i64>)]) -> Command {
    let command = Command::new("PUT", path).typed("required_status_checks[strict]=false".into());
    with_checks(command, "required_status_checks[checks]", checks)
        .typed("enforce_admins=true".into())
        .typed("required_pull_request_reviews[required_approving_review_count]=0".into())
        .typed("restrictions=null".into())
        .typed("allow_force_pushes=false".into())
        .typed("allow_deletions=false".into())
        .typed("required_conversation_resolution=true".into())
}

/// The words of the call that gives a new branch its rules.
pub(crate) fn for_new_branch(repo: &str, name: &str) -> Vec<String> {
    let checks = [jobs::CHECK_HOST, jobs::VERIFY_HOST].map(|job| (job.to_owned(), Some(ACTIONS)));
    let path = format!("repos/{repo}/branches/{}/protection", url_path(name));
    first_rules(path, &checks).0
}

struct Repair {
    commands: Vec<String>,
    by_hand: Vec<String>,
}

/// `gh api` cannot type a ruleset rule that has two settings, so checks and the pull request rule
/// go into the classic protection.
fn repair(repo: &str, name: &str, branch: &Branch, wanted: &[&str], missing: &Missing) -> Repair {
    let mut commands = Vec::new();
    let mut by_hand = Vec::new();
    let path = format!("repos/{repo}/branches/{}/protection", url_path(name));
    let pinned = |names: &[&str]| -> Vec<(String, Option<i64>)> {
        names
            .iter()
            .map(|check| ((*check).to_owned(), Some(ACTIONS)))
            .collect()
    };
    if missing.review {
        for (id, holder) in &branch.held.review_sets {
            by_hand.push(format!(
                "in the settings of the {holder}, open ruleset {id} and set its required approvals to 0; keep its required checks"
            ));
        }
        if branch.classic_asks_review() {
            let command = Command::new("PATCH", format!("{path}/required_pull_request_reviews"))
                .typed("required_approving_review_count=0".into());
            commands.push(command.line());
        }
    }
    if missing.admins {
        commands.push(Command::new("POST", format!("{path}/enforce_admins")).line());
    }
    let asks_classic = missing.pull_request || !missing.checks.is_empty();
    let mut kept_apart = missing.force || missing.delete;
    // `gh api` changes this setting only with the whole protection of the branch.
    if missing.remarks && (branch.classic.is_some() || !asks_classic) {
        by_hand.push(format!(
            "in the settings of the repository, open the rule of the branch {name:?} that asks for a pull request, and turn on \"Require conversation resolution before merging\""
        ));
    }
    match &branch.classic {
        None if asks_classic => {
            kept_apart = false;
            commands.push(first_rules(path, &pinned(wanted)).line());
        }
        None => {}
        Some(set) => {
            if missing.pull_request {
                let command =
                    Command::new("PATCH", format!("{path}/required_pull_request_reviews"))
                        .typed("required_approving_review_count=0".into());
                commands.push(command.line());
            }
            let kept = set
                .required_status_checks
                .as_ref()
                .filter(|required| required.checks.iter().all(|c| stays_text(&c.context)));
            match kept {
                _ if missing.checks.is_empty() => {}
                Some(required) => {
                    let mut checks: Vec<(String, Option<i64>)> = required
                        .checks
                        .iter()
                        .filter(|c| !missing.checks.contains(&c.context))
                        .map(|c| (c.context.clone(), c.app_id))
                        .collect();
                    let added: Vec<&str> = missing.checks.iter().map(String::as_str).collect();
                    checks.extend(pinned(&added));
                    let command =
                        Command::new("PATCH", format!("{path}/required_status_checks")).typed(
                            format!("strict={}", required.strict),
                        );
                    commands.push(with_checks(command, "checks", &checks).line());
                }
                None => by_hand.push(format!(
                    "in the settings of the repository, open the protection of the branch {name:?} and require these checks from GitHub Actions: {}",
                    missing.checks.join(", ")
                )),
            }
        }
    }
    if kept_apart {
        let mut command = Command::new("POST", format!("repos/{repo}/rulesets"))
            .text("name", &format!("hard-eng: keep {name}"))
            .text("target", "branch")
            .text("enforcement", "active")
            .text(
                "conditions[ref_name][include][]",
                &format!("refs/heads/{name}"),
            )
            .typed("conditions[ref_name][exclude][]".into());
        if missing.delete {
            command = command.typed("rules[][type]=deletion".into());
        }
        if missing.force {
            command = command.typed("rules[][type]=non_fast_forward".into());
        }
        commands.push(command.line());
    }
    Repair { commands, by_hand }
}

fn yaml(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// No `if:` on the job: GitHub takes a skipped required check as passed.
fn source_job(default: &str, base: &str) -> String {
    format!(
        r#"name: release source
on:
  pull_request:
    branches: [{}]
    types: [opened, synchronize, reopened, edited]
permissions: {{}}
jobs:
  release-source:
    name: release source
    runs-on: ${{{{ github.event.repository.private && vars.CI_RUNS_ON && fromJSON(vars.CI_RUNS_ON) || 'ubuntu-24.04' }}}}
    timeout-minutes: 5
    steps:
      - name: Only the work base and hotfix branches of this repository enter the default branch
        env:
          HEAD_REF: ${{{{ github.head_ref }}}}
          HEAD_REPO: ${{{{ github.event.pull_request.head.repo.full_name }}}}
          REPO: ${{{{ github.repository }}}}
          BASE: {}
        run: |
          if [ "$HEAD_REPO" != "$REPO" ]; then echo "the head branch is in another repository"; exit 1; fi
          case "$HEAD_REF" in
            "$BASE"|hotfix/*) ;;
            *) printf '%s does not release; only %s and hotfix/* do\n' "$HEAD_REF" "$BASE"; exit 1 ;;
          esac"#,
        yaml(default),
        yaml(base)
    )
}

#[derive(Deserialize)]
struct Repository {
    default_branch: String,
}

fn run(config: &Config, host: &Host) -> Result<Report, String> {
    let repo = &config.repo;
    let told = |unread| match unread {
        Unread::Plan(why) | Unread::Why(why) => format!("not-checked: {why}"),
    };
    let Repository { default_branch } = found(host, &format!("/repos/{repo}")).map_err(told)?;
    let mut report = Report {
        lines: Vec::new(),
        passed: true,
    };
    let base = match &config.base {
        Some(base) => Some(base.clone()),
        None => {
            let path = format!("/repos/{repo}/branches/develop");
            match get(host, &path) {
                Ok(Got::Found(..)) => Some("develop".to_owned()),
                Ok(Got::Missing(_)) => None,
                Err(unread) => {
                    let why = told(unread);
                    report.fault(
                        "not-checked",
                        "develop",
                        &format!("it is not known if the branch exists: {why}"),
                    );
                    None
                }
            }
        }
    }
    .filter(|base| *base != default_branch);
    let shown = |name: &str| name.escape_default().to_string();
    let work = base
        .as_ref()
        .map_or_else(String::new, |base| format!(", {} (work base)", shown(base)));
    report.lines.insert(
        0,
        format!("judged: {} (default branch){work}", shown(&default_branch)),
    );
    if base.is_none() && config.base.is_none() && report.passed {
        report.lines.push(format!(
            "note: {0}: there is no branch develop, so work goes straight to {0}. If a push to it deploys to production or to a store, each merge is a release. Next step: make develop from {0}, let work go there, and release with a request from develop into {0}",
            shown(&default_branch)
        ));
    }
    let jobs = [jobs::CHECK_HOST, jobs::VERIFY_HOST];
    let mut wanted = vec![(default_branch.as_str(), jobs.to_vec())];
    if let Some(base) = &base {
        wanted[0].1.push(SOURCE);
        wanted.push((base, jobs.to_vec()));
    }
    let mut repairs = Repair {
        commands: Vec::new(),
        by_hand: Vec::new(),
    };
    let judged: Vec<&str> = wanted.iter().map(|(name, _)| *name).collect();
    let off = off_rulesets(&mut report, host, repo, &judged);
    repairs.by_hand.extend(off);
    let mut source = None;
    let alone = Alone::new();
    for (name, mut checks) in wanted {
        let branch = read(host, repo, name, &alone);
        let before = report.passed;
        report.passed = true;
        let seen = match &branch.plan {
            Some(_) => None,
            None => contexts::seen(host, repo, name)
                .map_err(|why| {
                    report.lines.push(format!(
                        "note: {}: the required checks were judged from the names of Hard Eng only, because the runs could not be read: {}. Next step: if the token lacks a right, give it actions, checks, commit statuses, pull requests and contents, each to read",
                        shown(name),
                        why.trim_end_matches('.')
                    ));
                })
                .ok(),
        };
        let mut seen = seen;
        if let Some(seen) = &mut seen
            && seen.usable >= contexts::LEAST_HEADS
        {
            let required = branch
                .held
                .checks
                .iter()
                .map(|(context, _)| context.as_str());
            let gone = required
                .filter(|check| !OWN_CHECKS.contains(check) && !seen.recent.contains(*check));
            match contexts::jobless(host, repo, name, gone) {
                Ok(lost) => seen.lost = lost,
                Err(why) => report.lines.push(format!(
                    "note: {}: it is not known if a job still makes each required check, because {}",
                    shown(name),
                    why.trim_end_matches('.')
                )),
            }
        }
        if let Some(seen) = &seen {
            checks.extend(seen.asked.iter().map(String::as_str));
            checks.sort_unstable();
            checks.dedup();
        }
        let missing = judge(&mut report, name, &branch, &checks, seen.as_ref());
        if report.passed {
            report.lines.push(format!(
                "ok: {}: a pull request is required, no force push, no deletion, and the required checks are {}",
                shown(name),
                checks.join(", ")
            ));
        }
        report.passed &= before;
        if let Some(base) = &base
            && missing.checks.iter().any(|check| check == SOURCE)
        {
            source = Some(source_job(&default_branch, base));
        }
        let found = repair(repo, name, &branch, &checks, &missing);
        repairs.commands.extend(found.commands);
        repairs.by_hand.extend(found.by_hand);
    }
    if let Some(job) = source {
        report.lines.push(format!("repair: first add this workflow, for example as .github/workflows/release-source.yml, on the default branch and the work base. A check that is required and never runs stops each merge. GitHub takes a skipped or neutral required check as passed, so this job always runs and fails:\n{job}"));
    }
    if !repairs.commands.is_empty() {
        report.lines.push("repair: a person runs these commands, because the guard of hard-eng refuses a change of branch rules by an agent. This command changed nothing:".into());
        report.lines.extend(repairs.commands);
    }
    report.lines.extend(
        repairs
            .by_hand
            .into_iter()
            .map(|step| format!("repair: {step}")),
    );
    Ok(report)
}

/// A name that is safe in an address, in a printed command and in the YAML.
fn is_branch(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.contains("..")
        && !name.contains("${{")
        && !name
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || "~^:?*[\\".contains(c))
}

fn parse(words: &[&str]) -> Option<Config> {
    let (mut repo, mut base, mut on) = (None, None, None);
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let value = *rest.next()?;
        let slot = match *flag {
            "--repo" => &mut repo,
            "--base" => &mut base,
            "--gitlab" => &mut on,
            _ => return None,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    if base.is_some_and(|base| !is_branch(base)) {
        return None;
    }
    let gitlab = match on {
        Some(url) => Some(address(url).ok()?),
        None => None,
    };
    let is_repo = if gitlab.is_some() {
        is_project_path
    } else {
        is_repo_name
    };
    Some(Config {
        repo: repo.filter(|name| is_repo(name))?.to_owned(),
        base: base.map(str::to_owned),
        gitlab,
    })
}

pub fn command(words: &[&str]) -> ExitCode {
    let Some(config) = parse(words) else {
        eprintln!("usage: hard-eng {}", cli::usage_of("branch-rules"));
        return ExitCode::from(2);
    };
    let told = match config.gitlab {
        Some(address) => cli::gitlab_host(address, "read_api")
            .and_then(|host| gitlab::run(&config.repo, config.base.as_deref(), &host)),
        None => cli::access(RIGHTS).and_then(|access| {
            let host = Host::new(access.api, access.loopback, access.token);
            run(&config, &host)
        }),
    };
    match told {
        Ok(report) => {
            for line in report.lines {
                println!("{line}");
            }
            if report.passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            eprintln!("hard-eng branch-rules: {error}");
            ExitCode::FAILURE
        }
    }
}
