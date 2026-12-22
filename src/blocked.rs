use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blocked {
    pub cause: Cause,
    pub tree: String,
    pub base: String,
    pub settings: String,
    pub done: Vec<Done>,
    pub left: Vec<Left>,
    pub next: Next,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Cause {
    RunnerStopped { job: String },
    Model { provider: String, kind: Kind },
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Done {
    pub job: String,
    pub inputs: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Left {
    pub job: String,
    pub needs_blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Next {
    DoLeftWork {},
    StartRunner { by: Owner },
    SignIn { by: Owner },
    WaitOrChoose { by: Owner },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    Person,
    AgentApp,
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
    text.split('-').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    })
}

impl Blocked {
    pub fn from_json(text: &str) -> Result<Blocked, serde_json::Error> {
        let record: Blocked = serde_json::from_str(text)?;
        record.check()?;
        let read: Value = serde_json::from_str(text)?;
        if serde_json::to_value(&record)? != read {
            return Err(refuse(
                "the blocked record is not one JSON object in its written form",
            ));
        }
        Ok(record)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        self.check()?;
        serde_json::to_string(self)
    }

    fn check(&self) -> Result<(), serde_json::Error> {
        self.fields()?;
        self.jobs()?;
        if self.next != next(&self.cause, &self.left) {
            return Err(refuse(
                "the blocked record's field `next` does not follow from its cause and its left work",
            ));
        }
        Ok(())
    }

    fn fields(&self) -> Result<(), serde_json::Error> {
        let name = "a name of lower-case letters, digits and single hyphens";
        let object = "a Git object ID";
        let digest = "a SHA-256 digest";
        let cause = match &self.cause {
            Cause::RunnerStopped { job } => ("cause.job", is_name(job), name),
            Cause::Model { provider, kind: _ } => ("cause.provider", is_name(provider), name),
        };
        let mut fields = vec![
            cause,
            ("tree", is_object(&self.tree), object),
            ("base", is_object(&self.base), object),
            ("settings", is_digest(&self.settings), digest),
        ];
        for Done { job, inputs } in &self.done {
            fields.push(("done.job", is_name(job), name));
            fields.push(("done.inputs", is_digest(inputs), digest));
        }
        for Left {
            job,
            needs_blocked: _,
        } in &self.left
        {
            fields.push(("left.job", is_name(job), name));
        }
        match fields.iter().find(|(_, holds, _)| !holds) {
            Some((field, _, form)) => Err(refuse(&format!(
                "the blocked record's field `{field}` is not {form}"
            ))),
            None => Ok(()),
        }
    }

    fn jobs(&self) -> Result<(), serde_json::Error> {
        let mut seen = BTreeSet::new();
        let done = self.done.iter().map(|done| &done.job);
        let left = self.left.iter().map(|left| &left.job);
        if let Some(job) = done.chain(left).find(|job| !seen.insert(*job)) {
            return Err(refuse(&format!(
                "the blocked record names the job `{job}` twice"
            )));
        }
        let holds = |left: &Left| match &self.cause {
            Cause::RunnerStopped { job } => left.job == *job,
            Cause::Model { .. } => true,
        };
        if !self
            .left
            .iter()
            .any(|left| left.needs_blocked && holds(left))
        {
            return Err(refuse(
                "the blocked record's field `left` lacks the blocked job",
            ));
        }
        Ok(())
    }
}

fn refuse(text: &str) -> serde_json::Error {
    serde::de::Error::custom(text)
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
    NoAttempt,
    ModelStopWithNoModel,
}

impl Fault {
    pub fn word(self) -> &'static str {
        match self {
            Fault::NoApprovedProvider => "no-approved-provider",
            Fault::ProviderName => "bad-provider-name",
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

pub fn next(cause: &Cause, left: &[Left]) -> Next {
    if left.iter().any(|left| !left.needs_blocked) {
        return Next::DoLeftWork {};
    }
    match cause {
        Cause::RunnerStopped { .. } => Next::StartRunner { by: Owner::Person },
        Cause::Model { kind, .. } => match kind {
            Kind::SignIn => Next::SignIn { by: Owner::Person },
            Kind::Quota | Kind::Connection | Kind::TimeOut | Kind::Silence => Next::WaitOrChoose {
                by: Owner::AgentApp,
            },
        },
    }
}

pub struct Now<'a> {
    pub tree: &'a str,
    pub base: &'a str,
    pub settings: &'a str,
    pub base_settings: &'a str,
    pub inputs: &'a BTreeMap<String, String>,
    pub approved: &'a [String],
    pub provider: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handoff {
    Resume(Vec<String>),
    Refused(Refusal),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Unreadable(String),
    Settings,
    Provider,
}

impl Refusal {
    pub fn word(&self) -> &'static str {
        match self {
            Refusal::Unreadable(_) => "unreadable-record",
            Refusal::Settings => "settings-not-approved",
            Refusal::Provider => "provider-not-approved",
        }
    }
}

pub fn resume(record: &str, now: &Now<'_>) -> Handoff {
    let record = match Blocked::from_json(record) {
        Ok(record) => record,
        Err(error) => return Handoff::Refused(Refusal::Unreadable(error.to_string())),
    };
    let Now {
        tree: _,
        base: _,
        settings,
        base_settings,
        inputs,
        approved,
        provider,
    } = now;
    if !is_digest(settings) || settings != base_settings {
        return Handoff::Refused(Refusal::Settings);
    }
    let may_run = match (provider, &record.cause) {
        (Some(provider), _) => approved.iter().any(|name| name == provider),
        (None, Cause::RunnerStopped { .. }) => true,
        (None, Cause::Model { .. }) => false,
    };
    if !may_run || !approved.iter().all(|name| is_name(name)) {
        return Handoff::Refused(Refusal::Provider);
    }
    let again = record
        .done
        .into_iter()
        .filter(|done| inputs.get(&done.job) != Some(&done.inputs))
        .map(|done| done.job);
    let left = record.left.into_iter().map(|left| left.job);
    Handoff::Resume(again.chain(left).collect())
}
