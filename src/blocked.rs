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

/// Each problem of the record that no repair of another value removes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Problems(pub BTreeSet<Problem>);

impl Problems {
    fn holds(&mut self, holds: bool, problem: Problem) -> bool {
        if !holds {
            self.0.insert(problem);
        }
        holds
    }

    fn good<'a>(
        &mut self,
        given: Option<&'a str>,
        is_good: impl Fn(&str) -> bool,
        name: &'static str,
    ) -> Option<&'a str> {
        given.filter(|text| self.holds(is_good(text), Problem::Value(name)))
    }

    fn object(&mut self, node: &Node, no_object: Problem, names: &[&str]) -> bool {
        let Node::Object { fields, .. } = node else {
            return self.holds(false, no_object);
        };
        let is_known = |given: &String| names.iter().any(|name| key(name) == given);
        self.holds(fields.keys().all(is_known), Problem::UnknownField);
        true
    }

    fn field<'a>(&mut self, node: &'a Node, name: &'static str) -> Option<&'a Node> {
        let Node::Object { fields, repeated } = node else {
            return None;
        };
        let found = fields.get(key(name));
        self.holds(found.is_some(), Problem::Missing(name));
        let is_single = !repeated.contains(key(name));
        found.filter(|_| self.holds(is_single, Problem::Repeated(name)))
    }

    fn text<'a>(&mut self, node: &'a Node, name: &'static str) -> Option<&'a str> {
        match self.field(node, name)? {
            Node::Text(text) => Some(text),
            Node::Object { .. } | Node::List(_) | Node::Flag(_) | Node::Other => {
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
            Node::Object { .. } | Node::Text(_) | Node::Flag(_) | Node::Other => {
                self.holds(false, Problem::Value(name));
                None
            }
        }
    }

    fn cause<'a>(&mut self, node: &'a Node) -> DraftCause<'a> {
        let word = self.text(node, "causes.type");
        let is_runner = word == Some("runner_stopped");
        let names: &[&str] = if is_runner {
            &["type", "job"]
        } else {
            &["type", "job", "provider", "kind"]
        };
        self.object(node, Problem::Value("causes"), names);
        let job = self.text(node, "causes.job");
        let source = match word {
            Some("runner_stopped") => Source::Runner,
            Some("model") => Source::Model {
                provider: self.text(node, "causes.provider"),
                kind: self.kind(node),
            },
            Some(_) => {
                self.holds(false, Problem::Value("causes.type"));
                Source::Unknown
            }
            None => Source::Unknown,
        };
        DraftCause { job, source }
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

    fn next(&mut self, node: &Node, own: Option<&[Next]>) {
        let Some(given) = self.field(node, "next") else {
            return;
        };
        let holds = own.map_or_else(
            || is_a_next(given),
            |own| node_of(own).as_ref() == Some(given),
        );
        self.holds(holds, Problem::Value("next"));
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

fn is_a_next(given: &Node) -> bool {
    let [start_runner, sign_in, _, do_left_work, wait_or_choose] = ACTIONS;
    let words = node_of(&[start_runner, sign_in, do_left_work, wait_or_choose]);
    let (Node::List(items), Some(Node::List(words))) = (given, words) else {
        return false;
    };
    let places: Option<Vec<usize>> = items
        .iter()
        .map(|item| words.iter().position(|word| word == item))
        .collect();
    places.is_some_and(|places| !places.is_empty() && places.is_sorted_by(|one, two| one < two))
}

/// The facts before their check. A part with no value has its problem named already.
struct Draft<'a> {
    causes: Option<Vec<DraftCause<'a>>>,
    tree: Option<&'a str>,
    base: Option<&'a str>,
    settings: Option<&'a str>,
    done: Option<Vec<DraftDone<'a>>>,
    left: Option<Vec<DraftLeft<'a>>>,
}

struct DraftCause<'a> {
    job: Option<&'a str>,
    source: Source<'a>,
}

enum Source<'a> {
    Runner,
    Model {
        provider: Option<&'a str>,
        kind: Option<Kind>,
    },
    Unknown,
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
                job: Some(job),
                source: Source::Runner,
            },
            Cause::Model {
                job,
                provider,
                kind,
            } => DraftCause {
                job: Some(job),
                source: Source::Model {
                    provider: Some(provider),
                    kind: Some(*kind),
                },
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
        Draft {
            causes: Some(causes.collect()),
            tree: Some(&facts.tree),
            base: Some(&facts.base),
            settings: Some(&facts.settings),
            done: Some(done.collect()),
            left: Some(left.collect()),
        }
    }

    fn facts(&self) -> Option<Facts> {
        let causes = self.causes.as_ref()?.iter().map(|cause| {
            let job = cause.job?.into();
            match cause.source {
                Source::Runner => Some(Cause::RunnerStopped { job }),
                Source::Model { provider, kind } => Some(Cause::Model {
                    job,
                    provider: provider?.into(),
                    kind: kind?,
                }),
                Source::Unknown => None,
            }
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

    fn next(&self) -> Option<Vec<Next>> {
        let steps = self
            .causes
            .as_ref()?
            .iter()
            .map(|cause| match cause.source {
                Source::Runner => Some(step(None)),
                Source::Model { kind, .. } => Some(step(Some(kind?))),
                Source::Unknown => None,
            });
        let steps: Vec<Next> = steps.collect::<Option<_>>()?;
        let needs = self.left.as_ref()?.iter().map(|left| left.needs_blocked);
        let needs: Vec<bool> = needs.collect::<Option<_>>()?;
        Some(actions(steps, can_run(needs.contains(&false))))
    }

    /// The lists bind a record that is built. A record that is read may be older than the lists.
    fn check(&self, lists: Option<&Known<'_>>, found: &mut Problems) {
        let is_on = |names: Option<&[String]>, name: &str| {
            is_name(name) && names.is_none_or(|names| holds(names, name) || !are_names(names))
        };
        let is_job = |name: &str| is_on(lists.map(|known| known.jobs), name);
        let is_provider = |name: &str| is_on(lists.map(|known| known.approved), name);
        let mut stopped = BTreeSet::new();
        let mut order = Vec::new();
        let mut is_runner_first = true;
        for (place, cause) in self.causes.iter().flatten().enumerate() {
            stopped.extend(found.good(cause.job, is_job, "causes.job"));
            match cause.source {
                Source::Runner => is_runner_first &= place == 0,
                Source::Model { provider, .. } => {
                    order.extend(found.good(provider, is_provider, "causes.provider"));
                }
                Source::Unknown => {}
            }
        }
        let is_empty = self.causes.as_ref().is_some_and(Vec::is_empty);
        found.holds(
            !is_empty && is_runner_first && order.is_sorted_by(|one, two| one < two),
            Problem::Value("causes"),
        );
        let tree = found.good(self.tree, is_object, "tree");
        let base = found.good(self.base, is_object, "base");
        if let (Some(tree), Some(base)) = (tree, base) {
            found.holds(tree.len() == base.len(), Problem::Value("base"));
        }
        found.good(self.settings, is_digest, "settings");
        let mut seen = BTreeSet::new();
        for done in self.done.iter().flatten() {
            found.good(done.inputs, is_digest, "done.inputs");
            if let Some(job) = found.good(done.job, is_job, "done.job") {
                found.holds(seen.insert(job), Problem::Repeated("done.job"));
            }
        }
        let Some(left) = &self.left else {
            return;
        };
        let has_cause = self.causes.iter().flatten().next().is_some();
        let mut can_hold = !has_cause;
        let mut unnamed = 0;
        for left in left {
            let may_wait = left.needs_blocked != Some(false);
            can_hold |= may_wait;
            if let Some(job) = found.good(left.job, is_job, "left.job") {
                found.holds(seen.insert(job), Problem::Repeated("left.job"));
                if may_wait {
                    stopped.remove(job);
                }
            } else if may_wait {
                unnamed += 1;
            }
        }
        found.holds(can_hold && stopped.len() <= unnamed, Problem::Value("left"));
    }
}

fn are_names(names: &[String]) -> bool {
    names.iter().all(|name| is_name(name))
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
    if !inputs.keys().all(|name| is_name(name)) {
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

fn is_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_object(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && is_hex(text)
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
    pub fn next(
        &self,
        now: &Known<'_>,
        inputs: &BTreeMap<String, String>,
    ) -> Result<Vec<Next>, Refused> {
        let is_model = |cause: &Cause| matches!(cause, Cause::Model { .. });
        let needs_provider = self.asks(now) && !self.active_causes(now).any(is_model);
        let why = faults_now(now, inputs);
        if why.is_empty() {
            Ok(self.plan(now, needs_provider, self.can_start(now, inputs)))
        } else {
            let next = self.plan(now, needs_provider, false);
            Err(Refused { why, next })
        }
    }

    fn plan(&self, now: &Known<'_>, needs_provider: bool, can_start: bool) -> Vec<Next> {
        let [_, _, approve, _, wait_or_choose] = ACTIONS;
        let mut found = self.steps(now);
        if needs_provider {
            let can_choose = now.approved.iter().any(|name| is_name(name));
            found.push(if can_choose { wait_or_choose } else { approve });
        }
        actions(found, can_run(can_start))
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
        let draft = Draft::of(&facts);
        draft.check(Some(known), &mut found);
        match draft.next() {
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
        };
        draft.check(None, &mut found);
        found.next(&node, draft.next().as_deref());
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
    let mut jobs = BTreeSet::new();
    let mut providers = Vec::new();
    for attempt in attempts {
        match attempt {
            Attempt::Stopped(Cause::RunnerStopped { job }) => {
                jobs.insert(job);
            }
            Attempt::Stopped(Cause::Model { job, provider, .. }) => {
                jobs.insert(job);
                providers.push(provider);
            }
            Attempt::Finished | Attempt::Running => {}
        }
    }
    let good_jobs = jobs.iter().filter(|name| is_name(name)).count();
    let faults: BTreeSet<Fault> = [
        (!is_runner && approved.is_empty(), Fault::NoApprovedProvider),
        (!are_names(approved), Fault::ProviderName("approved")),
        (
            !providers.iter().all(|name| is_name(name)),
            Fault::ProviderName("attempts"),
        ),
        (good_jobs < jobs.len(), Fault::JobName),
        (good_jobs > 1, Fault::OtherJob),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handoff {
    Resume(Work),
    Refused(Refused),
}

/// `next` holds the steps that are true for the record and the lists of now.
/// It has the left work only when a provider that is not approved is the one fault.
/// It is empty when nothing is to do but the repair of `why`.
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
    if !is_object(tree) {
        why.insert(Refusal::Object("tree"));
    }
    if !is_object(base) || (is_object(tree) && tree.len() != base.len()) {
        why.insert(Refusal::Object("base"));
    }
    if !is_digest(settings) || settings != base_settings {
        why.insert(Refusal::Settings);
    }
    let needs_provider = saved.as_ref().is_some_and(|saved| saved.asks(known))
        && !provider.is_some_and(|name| holds(known.approved, name));
    match provider {
        Some(name) if !is_name(name) => {
            why.insert(Refusal::ProviderName("provider"));
        }
        Some(_) if !are_names(known.approved) => {}
        Some(_) | None if needs_provider => {
            why.insert(Refusal::Provider);
        }
        Some(_) | None => {}
    }
    match saved {
        Some(saved) if why.is_empty() => Handoff::Resume(saved.work(known, inputs)),
        Some(saved) => {
            let is_provider = why.iter().all(|fault| *fault == Refusal::Provider);
            let can_start = is_provider && saved.can_start(known, inputs);
            let next = saved.plan(known, needs_provider, can_start);
            Handoff::Refused(Refused { why, next })
        }
        None => Handoff::Refused(Refused {
            why,
            next: Vec::new(),
        }),
    }
}
