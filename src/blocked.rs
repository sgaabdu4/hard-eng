use crate::forms::{is_digest, is_job_or_provider_name, is_object_id};
use crate::json_tree::Json;
use serde::de::IntoDeserializer;
use serde::de::value::{Error as WordError, StrDeserializer};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub causes: Vec<Cause>,
    pub tree: String,
    pub base: String,
    pub settings: String,
    pub done: Vec<Done>,
    pub left: Vec<Left>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Cause {
    RunnerStopped {
        job: String,
    },
    Model {
        job: String,
        provider: String,
        kind: Kind,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Quota,
    SignIn,
    Connection,
    TimeOut,
    Silence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Done {
    pub job: String,
    pub inputs: String,
}

/// `needs_blocked`: the job needs the part that the causes of the record block, whichever job they name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Left {
    pub job: String,
    pub needs_blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Next {
    StartRunner { by: Owner },
    SignIn { by: Owner },
    ApproveProvider { by: Owner },
    DoLeftWork,
    WaitOrChoose { by: Owner },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    Person,
    AgentApp,
}

/// Both lists come from the base branch of now, never from the record.
#[derive(Debug, Clone, Copy)]
pub struct Known<'a> {
    pub approved: &'a [String],
    pub jobs: &'a [String],
}

/// Each text is a field of the schema, never a part of the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Problem {
    NotObject,
    UnknownField,
    Missing(&'static str),
    Repeated(&'static str),
    Value(&'static str),
}

impl fmt::Display for Problem {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::NotObject => write!(out, "the blocked record is not one JSON object"),
            Problem::UnknownField => write!(out, "the blocked record has an unknown field"),
            Problem::Missing(field) => write!(out, "the blocked record lacks `{field}`"),
            Problem::Repeated(field) => write!(out, "the blocked record repeats `{field}`"),
            Problem::Value(field) => {
                write!(out, "the blocked record has a refused value in `{field}`")
            }
        }
    }
}

/// Step 1 judges each field by its own form. Step 2 runs a check only when each field that it reads passed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Problems(pub BTreeSet<Problem>);

impl Problems {
    fn holds(&mut self, holds: bool, problem: Problem) -> bool {
        if !holds {
            self.0.insert(problem);
        }
        holds
    }

    fn form(&mut self, given: Option<&str>, is_good: fn(&str) -> bool, name: &'static str) {
        self.holds(given.is_none_or(is_good), Problem::Value(name));
    }

    fn passed(&self, reads: &[&str]) -> bool {
        !self.0.iter().any(|problem| match problem {
            Problem::NotObject | Problem::UnknownField => false,
            Problem::Missing(name) | Problem::Repeated(name) | Problem::Value(name) => {
                reads.contains(name)
            }
        })
    }

    fn object(&mut self, node: &Json, no_object: Problem, names: &[&str]) -> bool {
        let Json::Object(fields) = node else {
            return self.holds(false, no_object);
        };
        let is_known = |(given, _): &(String, Json)| names.iter().any(|name| key(name) == given);
        self.holds(fields.iter().all(is_known), Problem::UnknownField);
        true
    }

    fn field<'a>(&mut self, node: &'a Json, name: &'static str) -> Option<&'a Json> {
        let Json::Object(fields) = node else {
            return None;
        };
        let mut found = fields.iter().filter(|(given, _)| given == key(name));
        let first = found.next();
        self.holds(first.is_some(), Problem::Missing(name));
        let is_single = self.holds(found.next().is_none(), Problem::Repeated(name));
        first.filter(|_| is_single).map(|(_, value)| value)
    }

    fn text<'a>(&mut self, node: &'a Json, name: &'static str) -> Option<&'a str> {
        match self.field(node, name)? {
            Json::Text(text) => Some(text),
            Json::Object(_) | Json::List(_) | Json::Whole(_) | Json::Flag(_) | Json::Other => {
                self.holds(false, Problem::Value(name));
                None
            }
        }
    }

    fn list<'a, T>(
        &mut self,
        node: &'a Json,
        name: &'static str,
        read: fn(&mut Problems, &'a Json) -> T,
    ) -> Option<Vec<T>> {
        match self.field(node, name)? {
            Json::List(items) => Some(items.iter().map(|item| read(self, item)).collect()),
            Json::Object(_) | Json::Text(_) | Json::Whole(_) | Json::Flag(_) | Json::Other => {
                self.holds(false, Problem::Value(name));
                None
            }
        }
    }

    fn cause<'a>(&mut self, node: &'a Json) -> DraftCause<'a> {
        let is_runner = match self.text(node, "causes.type") {
            Some("runner_stopped") => Some(true),
            Some("model") => Some(false),
            Some(_) => {
                self.holds(false, Problem::Value("causes.type"));
                None
            }
            None => None,
        };
        let names: &[&str] = if is_runner == Some(true) {
            &["type", "job"]
        } else {
            &["type", "job", "provider", "kind"]
        };
        self.object(node, Problem::Value("causes"), names);
        let has = |name| is_runner == Some(false) || (is_runner.is_none() && has_field(node, name));
        DraftCause {
            is_runner,
            job: self.text(node, "causes.job"),
            provider: has("provider")
                .then(|| self.text(node, "causes.provider"))
                .flatten(),
            kind: has("kind").then(|| self.kind(node)).flatten(),
        }
    }

    fn kind(&mut self, node: &Json) -> Option<Kind> {
        let word = self.text(node, "causes.kind")?;
        let word: StrDeserializer<'_, WordError> = word.into_deserializer();
        let found = Kind::deserialize(word).ok();
        self.holds(found.is_some(), Problem::Value("causes.kind"));
        found
    }

    fn done<'a>(&mut self, node: &'a Json) -> DraftDone<'a> {
        self.object(node, Problem::Value("done"), &["job", "inputs"]);
        DraftDone {
            job: self.text(node, "done.job"),
            inputs: self.text(node, "done.inputs"),
        }
    }

    fn left<'a>(&mut self, node: &'a Json) -> DraftLeft<'a> {
        self.object(node, Problem::Value("left"), &["job", "needs_blocked"]);
        let job = self.text(node, "left.job");
        let needs_blocked = match self.field(node, "left.needs_blocked") {
            Some(Json::Flag(flag)) => Some(*flag),
            Some(_) => {
                self.holds(false, Problem::Value("left.needs_blocked"));
                None
            }
            None => None,
        };
        DraftLeft { job, needs_blocked }
    }

    fn next(&mut self, node: &Json) -> Option<Vec<Next>> {
        let given = self.field(node, "next")?;
        let next = read_next(given).filter(|next| next.iter().any(is_blocker));
        self.holds(next.is_some(), Problem::Value("next"));
        next
    }
}

impl fmt::Display for Problems {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines: Vec<String> = self.0.iter().map(Problem::to_string).collect();
        out.write_str(&lines.join("; "))
    }
}

impl std::error::Error for Problems {}

fn key(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(_, key)| key)
}

fn node_of(actions: &[Next]) -> Option<Json> {
    let text = serde_json::to_string(actions).ok()?;
    serde_json::from_str(&text).ok()
}

fn has_field(node: &Json, name: &str) -> bool {
    matches!(node, Json::Object(fields) if fields.iter().any(|(given, _)| given == name))
}

fn is_same_action(form: &Json, given: &Json) -> bool {
    let (Json::Object(form), Json::Object(given)) = (form, given) else {
        return false;
    };
    let has = |name: &str, word: &str| {
        given.iter().any(|(given_name, given_word)| {
            given_name == name && matches!(given_word, Json::Text(text) if text == word)
        })
    };
    form.len() == given.len()
        && form
            .iter()
            .all(|(name, word)| matches!(word, Json::Text(word) if has(name, word)))
}

/// The actions that a record can hold: it never approves a provider.
fn read_next(given: &Json) -> Option<Vec<Next>> {
    let [start_runner, sign_in, _, do_left_work, wait_or_choose] = ACTIONS;
    let own = [start_runner, sign_in, do_left_work, wait_or_choose];
    let (Json::List(items), Some(Json::List(forms))) = (given, node_of(&own)) else {
        return None;
    };
    let read = |item| {
        let mut known = forms.iter().zip(own);
        known.find(|(form, _)| is_same_action(form, item))
    };
    items
        .iter()
        .map(|item| read(item).map(|(_, action)| action))
        .collect()
}

fn is_blocker(action: &Next) -> bool {
    match action {
        Next::StartRunner { .. } | Next::SignIn { .. } | Next::WaitOrChoose { .. } => true,
        Next::ApproveProvider { .. } | Next::DoLeftWork => false,
    }
}

/// The facts before their check. A part with no value has its problem named already.
struct Draft<'a> {
    causes: Option<Vec<DraftCause<'a>>>,
    tree: Option<&'a str>,
    base: Option<&'a str>,
    settings: Option<&'a str>,
    done: Option<Vec<DraftDone<'a>>>,
    left: Option<Vec<DraftLeft<'a>>>,
    next: Option<Vec<Next>>,
}

struct DraftCause<'a> {
    is_runner: Option<bool>,
    job: Option<&'a str>,
    provider: Option<&'a str>,
    kind: Option<Kind>,
}

struct DraftDone<'a> {
    job: Option<&'a str>,
    inputs: Option<&'a str>,
}

struct DraftLeft<'a> {
    job: Option<&'a str>,
    needs_blocked: Option<bool>,
}

impl<'a> Draft<'a> {
    fn of(facts: &'a Facts) -> Draft<'a> {
        let causes = facts.causes.iter().map(|cause| match cause {
            Cause::RunnerStopped { job } => DraftCause {
                is_runner: Some(true),
                job: Some(job),
                provider: None,
                kind: None,
            },
            Cause::Model {
                job,
                provider,
                kind,
            } => DraftCause {
                is_runner: Some(false),
                job: Some(job),
                provider: Some(provider),
                kind: Some(*kind),
            },
        });
        let done = facts.done.iter().map(|done| DraftDone {
            job: Some(&done.job),
            inputs: Some(&done.inputs),
        });
        let left = facts.left.iter().map(|left| DraftLeft {
            job: Some(&left.job),
            needs_blocked: Some(left.needs_blocked),
        });
        let mut draft = Draft {
            causes: Some(causes.collect()),
            tree: Some(&facts.tree),
            base: Some(&facts.base),
            settings: Some(&facts.settings),
            done: Some(done.collect()),
            left: Some(left.collect()),
            next: None,
        };
        draft.next = own_next(&draft);
        draft
    }

    fn facts(&self) -> Option<Facts> {
        let causes = self.causes.as_ref()?.iter().map(|cause| {
            let job = cause.job?.into();
            if cause.is_runner? {
                return Some(Cause::RunnerStopped { job });
            }
            Some(Cause::Model {
                job,
                provider: cause.provider?.into(),
                kind: cause.kind?,
            })
        });
        let done = self.done.as_ref()?.iter().map(|done| {
            Some(Done {
                job: done.job?.into(),
                inputs: done.inputs?.into(),
            })
        });
        let left = self.left.as_ref()?.iter().map(|left| {
            Some(Left {
                job: left.job?.into(),
                needs_blocked: left.needs_blocked?,
            })
        });
        Some(Facts {
            causes: causes.collect::<Option<_>>()?,
            tree: self.tree?.into(),
            base: self.base?.into(),
            settings: self.settings?.into(),
            done: done.collect::<Option<_>>()?,
            left: left.collect::<Option<_>>()?,
        })
    }

    fn forms(&self, found: &mut Problems) {
        let is_empty = self.causes.as_ref().is_some_and(Vec::is_empty);
        found.holds(!is_empty, Problem::Value("causes"));
        for cause in self.causes.iter().flatten() {
            found.form(cause.job, is_job_or_provider_name, "causes.job");
            found.form(cause.provider, is_job_or_provider_name, "causes.provider");
        }
        found.form(self.tree, is_object_id, "tree");
        found.form(self.base, is_object_id, "base");
        found.form(self.settings, is_digest, "settings");
        for done in self.done.iter().flatten() {
            found.form(done.job, is_job_or_provider_name, "done.job");
            found.form(done.inputs, is_digest, "done.inputs");
        }
        for left in self.left.iter().flatten() {
            found.form(left.job, is_job_or_provider_name, "left.job");
        }
        if found.passed(&["left", "left.needs_blocked"]) {
            found.holds(has_waiting_job(self), Problem::Value("left"));
        }
    }

    fn check(&self, found: &mut Problems) {
        self.forms(found);
        let behind: Vec<Problem> = CHECKS
            .iter()
            .filter(|(reads, _, holds)| found.passed(reads) && !holds(self))
            .map(|(_, problem, _)| *problem)
            .collect();
        found.0.extend(behind);
    }
}

type Reads = &'static [&'static str];
type FieldCheck = fn(&Draft<'_>) -> bool;

/// Every check that reads more than one value, with the fields that it reads.
const CHECKS: [(Reads, Problem, FieldCheck); 6] = [
    (
        &["causes", "causes.type", "causes.provider"],
        Problem::Value("causes"),
        has_causes_in_order,
    ),
    (&["tree", "base"], Problem::Value("base"), has_one_length),
    (
        &["done", "done.job"],
        Problem::Repeated("done.job"),
        has_done_jobs_once,
    ),
    (
        &["done", "done.job", "left", "left.job"],
        Problem::Repeated("left.job"),
        has_left_jobs_once,
    ),
    (
        &[
            "causes",
            "causes.job",
            "left",
            "left.job",
            "left.needs_blocked",
        ],
        Problem::Value("left"),
        has_each_stopped_job_waiting,
    ),
    (
        &[
            "causes",
            "causes.type",
            "causes.kind",
            "left",
            "left.needs_blocked",
            "next",
        ],
        Problem::Value("next"),
        has_its_own_next,
    ),
];

fn stopped_jobs<'a>(draft: &Draft<'a>) -> impl Iterator<Item = &'a str> {
    draft.causes.iter().flatten().filter_map(|cause| cause.job)
}

fn done_jobs<'a>(draft: &Draft<'a>) -> impl Iterator<Item = &'a str> {
    draft.done.iter().flatten().filter_map(|done| done.job)
}

fn left_jobs<'a>(draft: &Draft<'a>) -> impl Iterator<Item = &'a str> {
    draft.left.iter().flatten().filter_map(|left| left.job)
}

fn has_waiting_job(draft: &Draft<'_>) -> bool {
    let is_waiting = |left: &DraftLeft<'_>| left.needs_blocked == Some(true);
    draft.left.iter().flatten().any(is_waiting)
}

/// The stopped runners stand first, one for each job by its name, then each provider one time by its name.
fn has_causes_in_order(draft: &Draft<'_>) -> bool {
    let order = draft.causes.iter().flatten().map(|cause| {
        let job = cause.job.filter(|_| cause.provider.is_none());
        (cause.provider, job)
    });
    order.is_sorted_by(|one, two| one < two)
}

fn has_one_length(draft: &Draft<'_>) -> bool {
    draft.tree.map(str::len) == draft.base.map(str::len)
}

fn has_done_jobs_once(draft: &Draft<'_>) -> bool {
    let mut seen = BTreeSet::new();
    done_jobs(draft).all(|job| seen.insert(job))
}

fn has_left_jobs_once(draft: &Draft<'_>) -> bool {
    let mut seen: BTreeSet<&str> = done_jobs(draft).collect();
    left_jobs(draft).all(|job| seen.insert(job))
}

fn has_each_stopped_job_waiting(draft: &Draft<'_>) -> bool {
    let left = draft.left.iter().flatten();
    stopped_jobs(draft).all(|job| {
        left.clone()
            .any(|left| left.job == Some(job) && left.needs_blocked == Some(true))
    })
}

fn has_its_own_next(draft: &Draft<'_>) -> bool {
    draft.next == own_next(draft)
}

fn own_next(draft: &Draft<'_>) -> Option<Vec<Next>> {
    let causes = draft.causes.as_ref()?.iter().map(|cause| {
        let kind = if cause.is_runner? {
            None
        } else {
            Some(cause.kind?)
        };
        Some(step(kind))
    });
    let steps = causes.collect::<Option<_>>()?;
    let is_free = |left: &DraftLeft<'_>| left.needs_blocked == Some(false);
    let has_free = draft.left.as_ref()?.iter().any(is_free);
    Some(actions(steps, can_run(has_free)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocked {
    facts: Facts,
    next: Vec<Next>,
}

#[derive(Serialize)]
struct Written<'a> {
    causes: &'a [Cause],
    tree: &'a str,
    base: &'a str,
    settings: &'a str,
    done: &'a [Done],
    left: &'a [Left],
    next: &'a [Next],
}

/// A record that was read. Its names may be older than the lists, so it cannot be written again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    facts: Facts,
}

impl Saved {
    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    /// The actions of the record itself: a record with others is not read.
    pub fn own_next(&self) -> Vec<Next> {
        own_next(&Draft::of(&self.facts)).unwrap_or_default()
    }

    fn active_causes(&self, now: &Known<'_>) -> impl Iterator<Item = &Cause> {
        let has_waiting = self.has_waiting(now);
        self.facts.causes.iter().filter(move |cause| match cause {
            Cause::RunnerStopped { .. } => has_waiting,
            Cause::Model { provider, .. } => has_waiting && now.approved.contains(provider),
        })
    }

    fn steps(&self, now: &Known<'_>) -> Vec<Next> {
        let steps = self.active_causes(now).map(|cause| match cause {
            Cause::RunnerStopped { .. } => step(None),
            Cause::Model { kind, .. } => step(Some(*kind)),
        });
        steps.collect()
    }

    fn waits(&self, name: &str) -> bool {
        let mut left = self.facts.left.iter();
        left.any(|left| left.job == name && left.needs_blocked)
    }

    fn has_waiting(&self, now: &Known<'_>) -> bool {
        now.jobs.iter().any(|job| self.waits(job))
    }

    pub fn work(&self, now: &Known<'_>, inputs: &BTreeMap<String, String>) -> Work {
        let is_blocked = self.active_causes(now).next().is_some();
        let mut work = Work {
            kept: Vec::new(),
            again: Vec::new(),
            left_blocked: Vec::new(),
            left_free: Vec::new(),
            next: Vec::new(),
        };
        let mut seen = BTreeSet::new();
        for job in now.jobs.iter().filter(|job| seen.insert(*job)) {
            let is_equal = |done: &&Done| done.job == *job && inputs.get(job) == Some(&done.inputs);
            let is_free = |left: &Left| left.job == *job && !left.needs_blocked;
            if let Some(done) = self.facts.done.iter().find(is_equal) {
                work.kept.push(done.clone());
            } else if is_blocked && self.waits(job) {
                work.left_blocked.push(job.clone());
            } else if self.facts.left.iter().any(is_free) {
                work.left_free.push(job.clone());
            } else {
                work.again.push(job.clone());
            }
        }
        let free = !work.left_free.is_empty() || !work.again.is_empty();
        work.next = actions(self.steps(now), can_run(free));
        work
    }
}

impl Blocked {
    pub fn new(facts: Facts) -> Result<Blocked, Problems> {
        let mut found = Problems(BTreeSet::new());
        let mut draft = Draft::of(&facts);
        draft.check(&mut found);
        match draft.next.take() {
            Some(next) if found.0.is_empty() => Ok(Blocked { facts, next }),
            _ => Err(found),
        }
    }

    pub fn from_json(text: &str) -> Result<Saved, Problems> {
        let mut found = Problems(BTreeSet::new());
        let node = serde_json::from_str(text).unwrap_or(Json::Other);
        let names = ["causes", "tree", "base", "settings", "done", "left", "next"];
        if !found.object(&node, Problem::NotObject, &names) {
            return Err(found);
        }
        let draft = Draft {
            causes: found.list(&node, "causes", Problems::cause),
            tree: found.text(&node, "tree"),
            base: found.text(&node, "base"),
            settings: found.text(&node, "settings"),
            done: found.list(&node, "done", Problems::done),
            left: found.list(&node, "left", Problems::left),
            next: found.next(&node),
        };
        draft.check(&mut found);
        match draft.facts() {
            Some(facts) if found.0.is_empty() => Ok(Saved { facts }),
            _ => Err(found),
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        let Facts {
            causes,
            tree,
            base,
            settings,
            done,
            left,
        } = &self.facts;
        serde_json::to_string(&Written {
            causes,
            tree,
            base,
            settings,
            done,
            left,
            next: &self.next,
        })
    }
}

/// A person's steps stand first.
const ACTIONS: [Next; 5] = [
    Next::StartRunner { by: Owner::Person },
    Next::SignIn { by: Owner::Person },
    Next::ApproveProvider { by: Owner::Person },
    Next::DoLeftWork,
    Next::WaitOrChoose {
        by: Owner::AgentApp,
    },
];

fn step(model_stop: Option<Kind>) -> Next {
    let [start_runner, sign_in, _, _, wait_or_choose] = ACTIONS;
    match model_stop {
        None => start_runner,
        Some(Kind::SignIn) => sign_in,
        Some(Kind::Quota | Kind::Connection | Kind::TimeOut | Kind::Silence) => wait_or_choose,
    }
}

fn actions(mut found: Vec<Next>, more: &[Next]) -> Vec<Next> {
    found.extend(more);
    ACTIONS
        .into_iter()
        .filter(|action| found.contains(action))
        .collect()
}

fn can_run(holds: bool) -> &'static [Next] {
    if holds { &[Next::DoLeftWork] } else { &[] }
}

/// Each job of the list now stands in one part. `kept` points at records that the caller still has to read.
/// A job of `left_blocked` waits for an action of `next`; a job of `again` or `left_free` can run now.
/// `next` is empty only when each listed job is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    pub kept: Vec<Done>,
    pub again: Vec<String>,
    pub left_blocked: Vec<String>,
    pub left_free: Vec<String>,
    pub next: Vec<Next>,
}

impl Work {
    /// The jobs that can run now, `again` before `left_free`.
    pub(crate) fn free(&self) -> Vec<&str> {
        let free = self.again.iter().chain(&self.left_free);
        free.map(String::as_str).collect()
    }
}
