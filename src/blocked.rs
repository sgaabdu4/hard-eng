use crate::forms::{is_digest, is_job_or_provider_name, is_object_id};
use serde::de::value::{Error as WordError, StrDeserializer};
use serde::de::{IntoDeserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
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

/// Each text is a field of the schema or of `Known`, never a part of the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Problem {
    NotObject,
    UnknownField,
    Missing(&'static str),
    Repeated(&'static str),
    Value(&'static str),
    List(&'static str),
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
            Problem::List(field) => write!(out, "the list `{field}` of now has a refused name"),
        }
    }
}

enum Node {
    Object(Vec<(String, Node)>),
    List(Vec<Node>),
    Text(String),
    Flag(bool),
    Other,
}

struct NodeVisitor;

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = Node;

    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("a JSON value")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Node, E> {
        Ok(Node::Flag(value))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Node, E> {
        Ok(Node::Other)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Node, E> {
        Ok(Node::Other)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Node, E> {
        Ok(Node::Other)
    }

    fn visit_unit<E>(self) -> Result<Node, E> {
        Ok(Node::Other)
    }

    fn visit_str<E>(self, value: &str) -> Result<Node, E> {
        Ok(Node::Text(value.into()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Node, A::Error> {
        let mut list = Vec::new();
        while let Some(item) = items.next_element()? {
            list.push(item);
        }
        Ok(Node::List(list))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Node, A::Error> {
        let mut fields = Vec::new();
        while let Some(field) = entries.next_entry()? {
            fields.push(field);
        }
        Ok(Node::Object(fields))
    }
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Node, D::Error> {
        from.deserialize_any(NodeVisitor)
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
            Problem::Missing(name)
            | Problem::Repeated(name)
            | Problem::Value(name)
            | Problem::List(name) => reads.contains(name),
        })
    }

    fn object(&mut self, node: &Node, no_object: Problem, names: &[&str]) -> bool {
        let Node::Object(fields) = node else {
            return self.holds(false, no_object);
        };
        let is_known = |(given, _): &(String, Node)| names.iter().any(|name| key(name) == given);
        self.holds(fields.iter().all(is_known), Problem::UnknownField);
        true
    }

    fn field<'a>(&mut self, node: &'a Node, name: &'static str) -> Option<&'a Node> {
        let Node::Object(fields) = node else {
            return None;
        };
        let mut found = fields.iter().filter(|(given, _)| given == key(name));
        let first = found.next();
        self.holds(first.is_some(), Problem::Missing(name));
        let is_single = self.holds(found.next().is_none(), Problem::Repeated(name));
        first.filter(|_| is_single).map(|(_, value)| value)
    }

    fn text<'a>(&mut self, node: &'a Node, name: &'static str) -> Option<&'a str> {
        match self.field(node, name)? {
            Node::Text(text) => Some(text),
            Node::Object(_) | Node::List(_) | Node::Flag(_) | Node::Other => {
                self.holds(false, Problem::Value(name));
                None
            }
        }
    }

    fn list<'a, T>(
        &mut self,
        node: &'a Node,
        name: &'static str,
        read: fn(&mut Problems, &'a Node) -> T,
    ) -> Option<Vec<T>> {
        match self.field(node, name)? {
            Node::List(items) => Some(items.iter().map(|item| read(self, item)).collect()),
            Node::Object(_) | Node::Text(_) | Node::Flag(_) | Node::Other => {
                self.holds(false, Problem::Value(name));
                None
            }
        }
    }

    fn cause<'a>(&mut self, node: &'a Node) -> DraftCause<'a> {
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

    fn kind(&mut self, node: &Node) -> Option<Kind> {
        let word = self.text(node, "causes.kind")?;
        let word: StrDeserializer<'_, WordError> = word.into_deserializer();
        let found = Kind::deserialize(word).ok();
        self.holds(found.is_some(), Problem::Value("causes.kind"));
        found
    }

    fn done<'a>(&mut self, node: &'a Node) -> DraftDone<'a> {
        self.object(node, Problem::Value("done"), &["job", "inputs"]);
        DraftDone {
            job: self.text(node, "done.job"),
            inputs: self.text(node, "done.inputs"),
        }
    }

    fn left<'a>(&mut self, node: &'a Node) -> DraftLeft<'a> {
        self.object(node, Problem::Value("left"), &["job", "needs_blocked"]);
        let job = self.text(node, "left.job");
        let needs_blocked = match self.field(node, "left.needs_blocked") {
            Some(Node::Flag(flag)) => Some(*flag),
            Some(_) => {
                self.holds(false, Problem::Value("left.needs_blocked"));
                None
            }
            None => None,
        };
        DraftLeft { job, needs_blocked }
    }

    fn next(&mut self, node: &Node) -> Option<Vec<Next>> {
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

fn node_of(actions: &[Next]) -> Option<Node> {
    let text = serde_json::to_string(actions).ok()?;
    serde_json::from_str(&text).ok()
}

fn has_field(node: &Node, name: &str) -> bool {
    matches!(node, Node::Object(fields) if fields.iter().any(|(given, _)| given == name))
}

fn is_same_action(form: &Node, given: &Node) -> bool {
    let (Node::Object(form), Node::Object(given)) = (form, given) else {
        return false;
    };
    let has = |name: &str, word: &str| {
        given.iter().any(|(given_name, given_word)| {
            given_name == name && matches!(given_word, Node::Text(text) if text == word)
        })
    };
    form.len() == given.len()
        && form
            .iter()
            .all(|(name, word)| matches!(word, Node::Text(word) if has(name, word)))
}

/// The actions that a record can hold: it never approves a provider.
fn read_next(given: &Node) -> Option<Vec<Next>> {
    let [start_runner, sign_in, _, do_left_work, wait_or_choose] = ACTIONS;
    let own = [start_runner, sign_in, do_left_work, wait_or_choose];
    let (Node::List(items), Some(Node::List(forms))) = (given, node_of(&own)) else {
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

    fn check(&self, lists: Option<&Known<'_>>, found: &mut Problems) {
        self.forms(found);
        let of_fields = CHECKS
            .iter()
            .filter(|(reads, _, holds)| found.passed(reads) && !holds(self))
            .map(|(_, problem, _)| *problem);
        let of_lists = lists.into_iter().flat_map(|known| {
            LIST_CHECKS
                .iter()
                .filter(|(reads, _, holds)| found.passed(reads) && !holds(self, known))
                .map(|(_, problem, _)| *problem)
        });
        let behind: Vec<Problem> = of_fields.chain(of_lists).collect();
        found.0.extend(behind);
    }
}

type Reads = &'static [&'static str];
type FieldCheck = fn(&Draft<'_>) -> bool;
type ListCheck = fn(&Draft<'_>, &Known<'_>) -> bool;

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

/// The lists bind a record that is built. A record that is read may be older than the lists.
const LIST_CHECKS: [(Reads, Problem, ListCheck); 4] = [
    (
        &["causes", "causes.job", "jobs"],
        Problem::Value("causes.job"),
        |draft, known| stopped_jobs(draft).all(|job| holds(known.jobs, job)),
    ),
    (
        &["causes", "causes.provider", "approved"],
        Problem::Value("causes.provider"),
        |draft, known| {
            let mut causes = draft.causes.iter().flatten();
            causes.all(|cause| {
                cause
                    .provider
                    .is_none_or(|name| holds(known.approved, name))
            })
        },
    ),
    (
        &["done", "done.job", "jobs"],
        Problem::Value("done.job"),
        |draft, known| done_jobs(draft).all(|job| holds(known.jobs, job)),
    ),
    (
        &["left", "left.job", "jobs"],
        Problem::Value("left.job"),
        |draft, known| left_jobs(draft).all(|job| holds(known.jobs, job)),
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

fn are_names(names: &[String]) -> bool {
    names.iter().all(|name| is_job_or_provider_name(name))
}

/// The one door of the lists of now.
fn list_faults(known: &Known<'_>) -> impl Iterator<Item = (Refusal, Problem)> {
    let approved = Refusal::ProviderName("approved");
    let jobs = Refusal::Job("jobs");
    [
        (known.approved, approved, Problem::List("approved")),
        (known.jobs, jobs, Problem::List("jobs")),
    ]
    .into_iter()
    .filter(|(names, _, _)| !are_names(names))
    .map(|(_, refusal, problem)| (refusal, problem))
}

fn faults_now(known: &Known<'_>, inputs: &BTreeMap<String, String>) -> BTreeSet<Refusal> {
    let mut why: BTreeSet<Refusal> = list_faults(known).map(|(refusal, _)| refusal).collect();
    if !inputs.keys().all(|name| is_job_or_provider_name(name)) {
        why.insert(Refusal::Job("inputs"));
    }
    if !inputs.values().all(|inputs| is_digest(inputs)) {
        why.insert(Refusal::Inputs);
    }
    why
}

fn holds(names: &[String], name: &str) -> bool {
    names.iter().any(|listed| listed == name)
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

    /// What to do while no provider is chosen. It is empty only when each listed job is kept.
    pub fn next(
        &self,
        now: &Known<'_>,
        inputs: &BTreeMap<String, String>,
    ) -> Result<Vec<Next>, Refused> {
        let why = faults_now(now, inputs);
        if !why.is_empty() {
            return Err(refuse(why, now));
        }
        let is_model = |cause: &Cause| matches!(cause, Cause::Model { .. });
        let mut found = self.steps(now);
        if self.asks(now) && !self.active_causes(now).any(is_model) {
            found.push(provider_step(now));
        }
        Ok(actions(found, can_run(self.can_start(now, inputs))))
    }

    fn can_start(&self, now: &Known<'_>, inputs: &BTreeMap<String, String>) -> bool {
        let work = self.work(now, inputs);
        let is_held = |job: &String| self.asks(now) && self.waits(job);
        !work.left_free.is_empty() || !work.again.iter().all(is_held)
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

    fn asks(&self, now: &Known<'_>) -> bool {
        let is_model = |cause: &Cause| matches!(cause, Cause::Model { .. });
        self.has_waiting(now) && self.facts.causes.iter().any(is_model)
    }

    fn work(&self, now: &Known<'_>, inputs: &BTreeMap<String, String>) -> Work {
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
    pub fn new(facts: Facts, known: &Known<'_>) -> Result<Blocked, Problems> {
        let mut found = Problems(list_faults(known).map(|(_, problem)| problem).collect());
        let mut draft = Draft::of(&facts);
        draft.check(Some(known), &mut found);
        match draft.next.take() {
            Some(next) if found.0.is_empty() => Ok(Blocked { facts, next }),
            _ => Err(found),
        }
    }

    pub fn from_json(text: &str) -> Result<Saved, Problems> {
        let mut found = Problems(BTreeSet::new());
        let node = serde_json::from_str(text).unwrap_or(Node::Other);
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
        draft.check(None, &mut found);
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

    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    pub fn next(&self) -> &[Next] {
        &self.next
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

pub enum Uses<'a> {
    Runner,
    Model { approved: &'a [String] },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attempt {
    Finished,
    Running,
    Stopped(Cause),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Done,
    Running,
    TryNext(String),
    Blocked(Vec<Cause>),
}

/// A text names the list that holds the bad name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    NoApprovedProvider,
    ProviderName(&'static str),
    JobName,
    OtherJob,
    NoAttempt,
    ModelStopWithNoModel,
}

impl Fault {
    pub fn word(self) -> &'static str {
        match self {
            Fault::NoApprovedProvider => "no-approved-provider",
            Fault::ProviderName(_) => "bad-provider-name",
            Fault::JobName => "bad-job-name",
            Fault::OtherJob => "attempts-of-two-jobs",
            Fault::NoAttempt => "no-attempt",
            Fault::ModelStopWithNoModel => "model-stop-with-no-model",
        }
    }
}

pub fn answer(uses: &Uses<'_>, attempts: &[Attempt]) -> Result<Answer, BTreeSet<Fault>> {
    let (approved, is_runner) = match uses {
        Uses::Runner => (&[][..], true),
        Uses::Model { approved } => (*approved, false),
    };
    let mut jobs = Vec::new();
    let mut providers = Vec::new();
    for attempt in attempts {
        match attempt {
            Attempt::Stopped(Cause::RunnerStopped { job }) => jobs.push(job),
            Attempt::Stopped(Cause::Model { job, provider, .. }) => {
                jobs.push(job);
                providers.push(provider);
            }
            Attempt::Finished | Attempt::Running => {}
        }
    }
    let are_jobs = jobs.iter().all(|name| is_job_or_provider_name(name));
    let faults: BTreeSet<Fault> = [
        (!is_runner && approved.is_empty(), Fault::NoApprovedProvider),
        (!are_names(approved), Fault::ProviderName("approved")),
        (
            !providers.iter().all(|name| is_job_or_provider_name(name)),
            Fault::ProviderName("attempts"),
        ),
        (!are_jobs, Fault::JobName),
        (
            are_jobs && jobs.windows(2).any(|two| two[0] != two[1]),
            Fault::OtherJob,
        ),
        (is_runner && attempts.is_empty(), Fault::NoAttempt),
        (
            is_runner && !providers.is_empty(),
            Fault::ModelStopWithNoModel,
        ),
    ]
    .into_iter()
    .filter_map(|(is_there, fault)| is_there.then_some(fault))
    .collect();
    if !faults.is_empty() {
        return Err(faults);
    }
    Ok(match attempts.last() {
        Some(Attempt::Finished) => Answer::Done,
        Some(Attempt::Running) => Answer::Running,
        Some(Attempt::Stopped(cause @ Cause::RunnerStopped { .. })) => {
            let mut causes = vec![cause.clone()];
            causes.extend(last_stops(approved, attempts));
            Answer::Blocked(causes)
        }
        Some(Attempt::Stopped(Cause::Model { .. })) | None => {
            let untried = |name: &&String| last_stop(name, attempts).is_none();
            match approved.iter().find(untried) {
                Some(name) => Answer::TryNext(name.clone()),
                None => Answer::Blocked(last_stops(approved, attempts)),
            }
        }
    })
}

fn last_stop<'a>(name: &str, attempts: &'a [Attempt]) -> Option<&'a Cause> {
    attempts.iter().rev().find_map(|attempt| match attempt {
        Attempt::Stopped(cause @ Cause::Model { provider, .. }) if provider == name => Some(cause),
        _ => None,
    })
}

fn last_stops(approved: &[String], attempts: &[Attempt]) -> Vec<Cause> {
    let names: BTreeSet<&String> = approved.iter().collect();
    names
        .into_iter()
        .filter_map(|name| last_stop(name, attempts))
        .cloned()
        .collect()
}

pub struct Now<'a> {
    pub tree: &'a str,
    pub base: &'a str,
    pub settings: &'a str,
    pub base_settings: &'a str,
    pub inputs: &'a BTreeMap<String, String>,
    pub known: Known<'a>,
    pub provider: Option<&'a str>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handoff {
    Resume(Work),
    Refused(Refused),
}

/// Only a provider that is not approved has a step in `next`. Each other word of `why` names its own repair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub why: BTreeSet<Refusal>,
    pub next: Vec<Next>,
}

/// Each text is a field of `Now` or of `Known`, never a part of the input.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Refusal {
    Unreadable(Problems),
    Object(&'static str),
    Settings,
    Job(&'static str),
    Inputs,
    ProviderName(&'static str),
    Provider,
}

impl Refusal {
    pub fn word(&self) -> &'static str {
        match self {
            Refusal::Unreadable(_) => "unreadable-record",
            Refusal::Object(_) => "bad-object-id",
            Refusal::Settings => "settings-not-approved",
            Refusal::Job(_) => "bad-job-name",
            Refusal::Inputs => "bad-input-digest",
            Refusal::ProviderName(_) => "bad-provider-name",
            Refusal::Provider => "provider-not-approved",
        }
    }
}

fn provider_step(known: &Known<'_>) -> Next {
    let [_, _, approve, _, wait_or_choose] = ACTIONS;
    if known.approved.is_empty() {
        approve
    } else {
        wait_or_choose
    }
}

fn refuse(why: BTreeSet<Refusal>, known: &Known<'_>) -> Refused {
    let step = why.contains(&Refusal::Provider);
    let next = step.then(|| provider_step(known)).into_iter().collect();
    Refused { why, next }
}

/// Step 1 judges each value of `now` by its own form. Step 2 compares only values that passed.
pub fn resume(record: &str, now: &Now<'_>) -> Handoff {
    let Now {
        tree,
        base,
        settings,
        base_settings,
        inputs,
        known,
        provider,
    } = now;
    let mut why = faults_now(known, inputs);
    let saved = Blocked::from_json(record)
        .map_err(|problems| why.insert(Refusal::Unreadable(problems)))
        .ok();
    for (id, field) in [(tree, "tree"), (base, "base")] {
        if !is_object_id(id) {
            why.insert(Refusal::Object(field));
        }
    }
    let are_digests = is_digest(settings) && is_digest(base_settings);
    if !are_digests {
        why.insert(Refusal::Settings);
    }
    let is_form = provider.is_none_or(is_job_or_provider_name);
    if !is_form {
        why.insert(Refusal::ProviderName("provider"));
    }

    if is_object_id(tree) && is_object_id(base) && tree.len() != base.len() {
        why.insert(Refusal::Object("base"));
    }
    if are_digests && settings != base_settings {
        why.insert(Refusal::Settings);
    }
    let are_forms = is_form && list_faults(known).next().is_none();
    if let Some(saved) = saved.as_ref().filter(|_| are_forms) {
        let is_approved = provider.is_some_and(|name| holds(known.approved, name));
        if saved.asks(known) && !is_approved {
            why.insert(Refusal::Provider);
        }
    }
    match saved {
        Some(saved) if why.is_empty() => Handoff::Resume(saved.work(known, inputs)),
        Some(_) | None => Handoff::Refused(refuse(why, known)),
    }
}
