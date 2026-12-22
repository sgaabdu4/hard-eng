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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

impl std::error::Error for Problem {}

#[derive(PartialEq)]
enum Node {
    Object {
        fields: BTreeMap<String, Node>,
        repeated: BTreeSet<String>,
    },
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
        let mut fields = BTreeMap::new();
        let mut repeated = BTreeSet::new();
        while let Some((name, value)) = entries.next_entry::<String, Node>()? {
            if fields.insert(name.clone(), value).is_some() {
                repeated.insert(name);
            }
        }
        Ok(Node::Object { fields, repeated })
    }
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Node, D::Error> {
        from.deserialize_any(NodeVisitor)
    }
}

fn fields<'a, const N: usize>(
    node: &'a Node,
    no_object: Problem,
    names: [&'static str; N],
) -> Result<[&'a Node; N], Problem> {
    let Node::Object { fields, repeated } = node else {
        return Err(no_object);
    };
    let keys = names.map(|name| name.rsplit_once('.').map_or(name, |(_, key)| key));
    require(
        fields.keys().all(|given| keys.contains(&given.as_str())),
        Problem::UnknownField,
    )?;
    let mut found = [node; N];
    for ((slot, name), key) in found.iter_mut().zip(names).zip(keys) {
        *slot = fields.get(key).ok_or(Problem::Missing(name))?;
        require(!repeated.contains(key), Problem::Repeated(name))?;
    }
    Ok(found)
}

fn text(node: &Node, name: &'static str) -> Result<String, Problem> {
    match node {
        Node::Text(text) => Ok(text.clone()),
        Node::Object { .. } | Node::List(_) | Node::Flag(_) | Node::Other => {
            Err(Problem::Value(name))
        }
    }
}

fn list<T>(
    node: &Node,
    name: &'static str,
    read: fn(&Node) -> Result<T, Problem>,
) -> Result<Vec<T>, Problem> {
    match node {
        Node::List(items) => items.iter().map(read).collect(),
        Node::Object { .. } | Node::Text(_) | Node::Flag(_) | Node::Other => {
            Err(Problem::Value(name))
        }
    }
}

fn read_cause(node: &Node) -> Result<Cause, Problem> {
    let no_object = Problem::Value("causes");
    let Node::Object { fields: given, .. } = node else {
        return Err(no_object);
    };
    let word = given.get("type").ok_or(Problem::Missing("causes.type"))?;
    match text(word, "causes.type")?.as_str() {
        "runner_stopped" => {
            let [_, job] = fields(node, no_object, ["causes.type", "causes.job"])?;
            Ok(Cause::RunnerStopped {
                job: text(job, "causes.job")?,
            })
        }
        "model" => {
            let names = [
                "causes.type",
                "causes.job",
                "causes.provider",
                "causes.kind",
            ];
            let [_, job, provider, kind] = fields(node, no_object, names)?;
            Ok(Cause::Model {
                job: text(job, "causes.job")?,
                provider: text(provider, "causes.provider")?,
                kind: read_kind(kind)?,
            })
        }
        _ => Err(Problem::Value("causes.type")),
    }
}

fn read_kind(node: &Node) -> Result<Kind, Problem> {
    let name = "causes.kind";
    let word = text(node, name)?;
    let word: StrDeserializer<'_, WordError> = word.as_str().into_deserializer();
    Kind::deserialize(word).map_err(|_| Problem::Value(name))
}

fn read_done(node: &Node) -> Result<Done, Problem> {
    let names = ["done.job", "done.inputs"];
    let [job, inputs] = fields(node, Problem::Value("done"), names)?;
    Ok(Done {
        job: text(job, "done.job")?,
        inputs: text(inputs, "done.inputs")?,
    })
}

fn read_left(node: &Node) -> Result<Left, Problem> {
    let names = ["left.job", "left.needs_blocked"];
    let [job, needs_blocked] = fields(node, Problem::Value("left"), names)?;
    let Node::Flag(needs_blocked) = needs_blocked else {
        return Err(Problem::Value("left.needs_blocked"));
    };
    Ok(Left {
        job: text(job, "left.job")?,
        needs_blocked: *needs_blocked,
    })
}

fn is_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_object(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && is_hex(text)
}

fn are_objects(tree: &str, base: &str) -> bool {
    is_object(tree) && is_object(base) && tree.len() == base.len()
}

fn is_digest(text: &str) -> bool {
    text.len() == 64 && is_hex(text)
}

fn is_name(text: &str) -> bool {
    text.len() <= 64
        && text.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

fn require(holds: bool, problem: Problem) -> Result<(), Problem> {
    if holds { Ok(()) } else { Err(problem) }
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

    /// What to do while no provider is chosen. It is empty only when each listed job is kept.
    pub fn next(&self, now: &Known<'_>, inputs: &BTreeMap<String, String>) -> Vec<Next> {
        let work = self.work(now, inputs);
        let no_provider = |job: &&String| {
            self.has_model_cause(job, None) && !self.has_model_cause(job, Some(now.approved))
        };
        if !now.jobs.iter().any(|job| no_provider(&job)) {
            return work.next;
        }
        let [_, _, approve, _, wait_or_choose] = ACTIONS;
        let choose = if now.approved.is_empty() {
            approve
        } else {
            wait_or_choose
        };
        let free = !work.left_free.is_empty() || !work.again.iter().all(|job| no_provider(&job));
        let more = [can_run(free), &[choose]].concat();
        actions(self.active_causes(now), &more)
    }

    fn active_causes(&self, now: &Known<'_>) -> impl Iterator<Item = &Cause> {
        self.facts.causes.iter().filter(|cause| match cause {
            Cause::RunnerStopped { job } => now.jobs.contains(job),
            Cause::Model { job, provider, .. } => {
                now.jobs.contains(job) && now.approved.contains(provider)
            }
        })
    }

    fn has_model_cause(&self, name: &str, approved: Option<&[String]>) -> bool {
        self.facts.causes.iter().any(|cause| match cause {
            Cause::RunnerStopped { .. } => false,
            Cause::Model { job, provider, .. } => {
                job == name && approved.is_none_or(|listed| listed.contains(provider))
            }
        })
    }

    fn work(&self, now: &Known<'_>, inputs: &BTreeMap<String, String>) -> Work {
        let blocked: BTreeSet<&String> = self
            .active_causes(now)
            .map(|cause| match cause {
                Cause::RunnerStopped { job } | Cause::Model { job, .. } => job,
            })
            .collect();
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
            } else if blocked.contains(job) {
                work.left_blocked.push(job.clone());
            } else if self.facts.left.iter().any(is_free) {
                work.left_free.push(job.clone());
            } else {
                work.again.push(job.clone());
            }
        }
        let free = !work.left_free.is_empty() || !work.again.is_empty();
        work.next = actions(self.active_causes(now), can_run(free));
        work
    }
}

impl Blocked {
    pub fn new(facts: Facts, known: &Known<'_>) -> Result<Blocked, Problem> {
        check(&facts, Some(known))?;
        let next = own_actions(&facts);
        Ok(Blocked { facts, next })
    }

    pub fn from_json(text_given: &str) -> Result<Saved, Problem> {
        let node: Node = serde_json::from_str(text_given).map_err(|_| Problem::NotObject)?;
        let names = ["causes", "tree", "base", "settings", "done", "left", "next"];
        let [causes, tree, base, settings, done, left, next] =
            fields(&node, Problem::NotObject, names)?;
        let facts = Facts {
            causes: list(causes, "causes", read_cause)?,
            tree: text(tree, "tree")?,
            base: text(base, "base")?,
            settings: text(settings, "settings")?,
            done: list(done, "done", read_done)?,
            left: list(left, "left", read_left)?,
        };
        check(&facts, None)?;
        let derived = serde_json::to_string(&own_actions(&facts))
            .and_then(|text| serde_json::from_str::<Node>(&text))
            .map_err(|_| Problem::Value("next"))?;
        require(*next == derived, Problem::Value("next"))?;
        Ok(Saved { facts })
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

/// The lists bind a record that is built. A record that is read may be older than the lists.
fn check(facts: &Facts, lists: Option<&Known<'_>>) -> Result<(), Problem> {
    let Facts {
        causes,
        tree,
        base,
        settings,
        done,
        left,
    } = facts;
    let is_job =
        |name: &String| is_name(name) && lists.is_none_or(|known| known.jobs.contains(name));
    let is_provider =
        |name: &String| is_name(name) && lists.is_none_or(|known| known.approved.contains(name));
    let mut order = Vec::new();
    for cause in causes {
        let (job, provider) = match cause {
            Cause::RunnerStopped { job } => (job, None),
            Cause::Model { job, provider, .. } => (job, Some(provider)),
        };
        require(is_job(job), Problem::Value("causes.job"))?;
        require(
            provider.is_none_or(is_provider),
            Problem::Value("causes.provider"),
        )?;
        order.push(provider);
    }
    require(
        !order.is_empty() && order.is_sorted_by(|one, two| one < two),
        Problem::Value("causes"),
    )?;
    require(is_object(tree), Problem::Value("tree"))?;
    require(are_objects(tree, base), Problem::Value("base"))?;
    require(is_digest(settings), Problem::Value("settings"))?;
    let mut seen = BTreeSet::new();
    for Done { job, inputs } in done {
        require(is_job(job), Problem::Value("done.job"))?;
        require(is_digest(inputs), Problem::Value("done.inputs"))?;
        require(seen.insert(job), Problem::Repeated("done.job"))?;
    }
    let mut waiting = BTreeSet::new();
    for Left { job, needs_blocked } in left {
        require(is_job(job), Problem::Value("left.job"))?;
        require(seen.insert(job), Problem::Repeated("left.job"))?;
        if *needs_blocked {
            waiting.insert(job);
        }
    }
    let is_left = |cause: &Cause| match cause {
        Cause::RunnerStopped { job } | Cause::Model { job, .. } => waiting.contains(job),
    };
    require(causes.iter().all(is_left), Problem::Value("left"))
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

fn actions<'a>(causes: impl Iterator<Item = &'a Cause>, more: &[Next]) -> Vec<Next> {
    let [start_runner, sign_in, _, _, wait_or_choose] = ACTIONS;
    let mut found: Vec<Next> = causes
        .map(|cause| match cause {
            Cause::RunnerStopped { .. } => start_runner,
            Cause::Model { kind, .. } => match kind {
                Kind::SignIn => sign_in,
                Kind::Quota | Kind::Connection | Kind::TimeOut | Kind::Silence => wait_or_choose,
            },
        })
        .collect();
    found.extend(more);
    ACTIONS
        .into_iter()
        .filter(|action| found.contains(action))
        .collect()
}

fn own_actions(facts: &Facts) -> Vec<Next> {
    let free = facts.left.iter().any(|left| !left.needs_blocked);
    actions(facts.causes.iter(), can_run(free))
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    NoApprovedProvider,
    ProviderName,
    JobName,
    OtherJob,
    NoAttempt,
    ModelStopWithNoModel,
}

impl Fault {
    pub fn word(self) -> &'static str {
        match self {
            Fault::NoApprovedProvider => "no-approved-provider",
            Fault::ProviderName => "bad-provider-name",
            Fault::JobName => "bad-job-name",
            Fault::OtherJob => "attempts-of-two-jobs",
            Fault::NoAttempt => "no-attempt",
            Fault::ModelStopWithNoModel => "model-stop-with-no-model",
        }
    }
}

pub fn answer(uses: &Uses<'_>, attempts: &[Attempt]) -> Result<Answer, Fault> {
    let approved = match uses {
        Uses::Model { approved: [] } => return Err(Fault::NoApprovedProvider),
        Uses::Model { approved } if !approved.iter().all(|name| is_name(name)) => {
            return Err(Fault::ProviderName);
        }
        Uses::Model { approved } => *approved,
        Uses::Runner if attempts.iter().any(is_model_stop) => {
            return Err(Fault::ModelStopWithNoModel);
        }
        Uses::Runner if attempts.is_empty() => return Err(Fault::NoAttempt),
        Uses::Runner => &[],
    };
    let jobs: BTreeSet<&String> = attempts.iter().filter_map(stopped_job).collect();
    if !jobs.iter().all(|name| is_name(name)) {
        return Err(Fault::JobName);
    }
    if jobs.len() > 1 {
        return Err(Fault::OtherJob);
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

fn stopped_job(attempt: &Attempt) -> Option<&String> {
    match attempt {
        Attempt::Stopped(Cause::RunnerStopped { job } | Cause::Model { job, .. }) => Some(job),
        Attempt::Finished | Attempt::Running => None,
    }
}

fn is_model_stop(attempt: &Attempt) -> bool {
    matches!(attempt, Attempt::Stopped(Cause::Model { .. }))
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handoff {
    Resume(Work),
    Refused(Refusal),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Unreadable,
    Object,
    Settings,
    Job,
    Provider,
}

impl Refusal {
    pub fn word(self) -> &'static str {
        match self {
            Refusal::Unreadable => "unreadable-record",
            Refusal::Object => "bad-object-id",
            Refusal::Settings => "settings-not-approved",
            Refusal::Job => "bad-job-name",
            Refusal::Provider => "provider-not-approved",
        }
    }
}

pub fn resume(record: &str, now: &Now<'_>) -> Handoff {
    let Ok(saved) = Blocked::from_json(record) else {
        return Handoff::Refused(Refusal::Unreadable);
    };
    let Now {
        tree,
        base,
        settings,
        base_settings,
        inputs,
        known,
        provider,
    } = now;
    if !are_objects(tree, base) {
        return Handoff::Refused(Refusal::Object);
    }
    if !is_digest(settings) || settings != base_settings {
        return Handoff::Refused(Refusal::Settings);
    }
    if !known.jobs.iter().all(|name| is_name(name)) {
        return Handoff::Refused(Refusal::Job);
    }
    let approved = known.approved;
    let is_approved = |name: &str| approved.iter().any(|listed| listed == name);
    let asks = known
        .jobs
        .iter()
        .any(|job| saved.has_model_cause(job, None));
    if !approved.iter().all(|name| is_name(name)) || (asks && !provider.is_some_and(is_approved)) {
        return Handoff::Refused(Refusal::Provider);
    }
    Handoff::Resume(saved.work(known, inputs))
}
