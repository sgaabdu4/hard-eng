//! Which kinds of run can start a production deploy, read from the CI files of the two hosts.

mod expr;
mod github;
mod gitlab;

use expr::{Can, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const BY_REQUEST: &str = "production-deploy-by-request";
pub const BY_BRANCH: &str = "production-deploy-by-branch";
pub(crate) const GITLAB_FILE: &str = ".gitlab-ci.yml";
const WORKFLOWS: &str = ".github/workflows/";
const LARGEST: usize = 1 << 20;

const PRODUCTION: [&str; 4] = ["production", "prod", "prd", "live"];
const RELEASES: [&str; 5] = ["main", "master", "production", "prod", "release"];
const WORK: [&str; 9] = [
    "dev",
    "develop",
    "development",
    "integration",
    "next",
    "preview",
    "qa",
    "stage",
    "staging",
];
/// Stands for each branch that no file names.
const OTHER: &str = "a-branch-with-no-name-here";

pub fn is_pipeline(path: &str) -> bool {
    let is_workflow = path.strip_prefix(WORKFLOWS).is_some_and(|name| {
        !name.contains('/')
            && [".yml", ".yaml"]
                .iter()
                .any(|end| name.ends_with(end) && name.len() > end.len())
    });
    is_workflow || path == GITLAB_FILE
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Found {
    pub file: String,
    pub job: String,
    pub line: u32,
    pub rule: &'static str,
    /// The kind of run, such as "a push to `develop`".
    pub by: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Judged {
    pub refused: BTreeSet<Found>,
    /// The same places where the files do not tell if the deploy can start.
    pub unknown: BTreeSet<Found>,
    /// Files that hold no pipeline that can be read, with the cause.
    pub unread: BTreeMap<String, String>,
}

/// The texts of the repository by path, and the branch that work goes to when the project names one.
pub struct Project<'a> {
    pub texts: &'a BTreeMap<String, String>,
    pub base_branch: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Branch {
    Release,
    Work,
    Unknown,
}

impl Project<'_> {
    fn branch(&self, name: &str) -> Branch {
        let is_work = WORK.contains(&name);
        if !is_work && (RELEASES.contains(&name) || self.base_branch == Some(name)) {
            Branch::Release
        } else if is_work || name == OTHER || name.contains('/') || self.base_branch.is_some() {
            Branch::Work
        } else {
            Branch::Unknown
        }
    }

    /// The names that the default branch of the host can have. The files do not tell it when work goes to a branch such as `develop`.
    fn defaults(&self, named: &BTreeSet<String>) -> Vec<String> {
        let base = self.base_branch.unwrap_or("main");
        let mut all = vec![base.to_owned()];
        if WORK.contains(&base) {
            all.push("main".to_owned());
        } else if self.base_branch.is_none() {
            all.extend(named.iter().filter(|n| *n == "develop").cloned());
        }
        all
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Start {
    Push(String),
    /// Open, with the branch that it goes to.
    Request(String),
    /// Closed with no merge.
    Closed(String),
    Merged(String),
    Queue(String),
    /// A tag, a clock, a finished release or a person who starts it by hand.
    OnPurpose,
    /// Another event, by its name.
    Event(String),
}

impl Start {
    fn shown(&self) -> String {
        let place = |verb: &str, branch: &str| {
            if branch == OTHER {
                format!("{verb} any branch")
            } else {
                format!("{verb} `{branch}`")
            }
        };
        match self {
            Start::Push(branch) => place("a push to", branch),
            Start::Merged(branch) => place("a merge into", branch),
            Start::Request(_) | Start::Closed(_) => "a pull request".to_owned(),
            Start::Queue(_) => "a merge queue".to_owned(),
            Start::OnPurpose => "a start on purpose".to_owned(),
            Start::Event(name) => format!("the event `{name}`"),
        }
    }

    /// What the rule says when the deploy can start in this way. `None` is allowed.
    fn rule(&self, project: &Project<'_>) -> Option<(&'static str, bool)> {
        match self {
            Start::Push(branch) | Start::Merged(branch) => match project.branch(branch) {
                Branch::Release => None,
                Branch::Work => Some((BY_BRANCH, true)),
                Branch::Unknown => Some((BY_BRANCH, false)),
            },
            Start::Request(_) | Start::Closed(_) | Start::Queue(_) => Some((BY_REQUEST, true)),
            Start::OnPurpose => None,
            Start::Event(_) => Some((BY_REQUEST, false)),
        }
    }
}

/// One job in one kind of run: if it runs, and if it then goes to production.
#[derive(Debug, Clone)]
struct Deploy {
    file: String,
    job: String,
    start: Start,
    /// The name of the default branch of the host in this answer.
    default: String,
    can: Can,
}

struct Deploys {
    found: Vec<Deploy>,
    /// How many names the default branch can have.
    defaults: usize,
}

/// If the name of an environment stands for production. Words around an unknown part count, an unknown name does not.
fn is_production(names: &[Value]) -> Can {
    let mut all = Can::default();
    for name in names {
        let can = match name {
            Value::Free | Value::Hidden | Value::Truthy | Value::List(_) => Can::HIDDEN,
            Value::Text(text) if has_production_word(text) => Can::YES,
            _ => Can::NO,
        };
        all.yes |= can.yes;
        all.no |= can.no;
        all.hidden |= can.hidden;
    }
    all
}

fn has_production_word(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let is_before = words
        .iter()
        .any(|word| matches!(word.as_str(), "pre" | "non" | "not"));
    !is_before && words.iter().any(|word| PRODUCTION.contains(&word.as_str()))
}

/// The line that holds the key of a job. Only the place of a finding depends on it.
fn line_of(text: &str, job: &str) -> u32 {
    let is_key = |line: &str| {
        let line = line.trim_start_matches(|c: char| c.is_whitespace() || "{,".contains(c));
        ["", "'", "\""].iter().any(|mark| {
            line.strip_prefix(mark)
                .and_then(|rest| rest.strip_prefix(job))
                .and_then(|rest| rest.strip_prefix(mark))
                .is_some_and(|rest| rest.trim_start().starts_with(':'))
        })
    };
    let named = format!("{job}:");
    let lines = || text.lines().zip(1_u32..);
    lines()
        .find(|(line, _)| is_key(line))
        .or_else(|| lines().find(|(line, _)| line.contains(&named)))
        .map_or(1, |(_, number)| number)
}

fn yaml(text: &str) -> Result<yaml_serde::Value, String> {
    if text.len() > LARGEST {
        return Err("it is larger than 1 MB".to_owned());
    }
    let mut value: yaml_serde::Value =
        yaml_serde::from_str(text).map_err(|error| error.to_string())?;
    value.apply_merge().map_err(|error| error.to_string())?;
    Ok(value)
}

/// The files of the project that a CI file takes in.
pub(crate) fn includes(path: &str, text: &str) -> Vec<String> {
    if path.starts_with(WORKFLOWS) {
        return Vec::new();
    }
    yaml(text).map_or_else(|_| Vec::new(), |text| gitlab::includes(&text))
}

pub fn judge(project: &Project<'_>) -> Judged {
    let mut judged = Judged::default();
    let mut read = BTreeMap::new();
    for (path, text) in project.texts.iter().filter(|(path, _)| is_pipeline(path)) {
        match yaml(text) {
            Ok(value) if value.is_mapping() => {
                read.insert(path.clone(), value);
            }
            Ok(_) => {
                let why = "it holds no pipeline".to_owned();
                judged.unread.insert(path.clone(), why);
            }
            Err(why) => {
                judged.unread.insert(path.clone(), why);
            }
        }
    }
    judged.weigh(project, github::deploys(project, &read));
    if let Some(pipeline) = read.get(GITLAB_FILE) {
        judged.weigh(project, gitlab::deploys(project, pipeline));
    }
    judged
}

impl Judged {
    fn weigh(&mut self, project: &Project<'_>, deploys: Deploys) {
        let is_open = |can: &Can| can.yes || can.hidden;
        let mut answers: BTreeMap<(String, String, Start), BTreeMap<String, Can>> = BTreeMap::new();
        // A default branch with which the job never deploys at all is not the one that the project has.
        let mut alive: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
        for deploy in deploys.found.into_iter().filter(|it| is_open(&it.can)) {
            let job = (deploy.file.clone(), deploy.job.clone());
            let names = alive.entry(job).or_default();
            names.insert(deploy.default.clone());
            let answer = answers
                .entry((deploy.file, deploy.job, deploy.start))
                .or_default()
                .entry(deploy.default)
                .or_insert(Can::NO);
            *answer = answer.or(deploy.can);
        }
        for ((file, job, start), cans) in answers {
            let Some((rule, is_sure)) = start.rule(project) else {
                continue;
            };
            let worlds = alive
                .get(&(file.clone(), job.clone()))
                .map_or(deploys.defaults, BTreeSet::len);
            let is_each = cans.len() >= worlds && cans.values().all(|can| can.yes);
            let text = project.texts.get(&file).map_or("", String::as_str);
            let found = Found {
                line: line_of(text, &job),
                by: start.shown(),
                file,
                job,
                rule,
            };
            if is_sure && is_each {
                self.refused.insert(found);
            } else {
                self.unknown.insert(found);
            }
        }
        narrow(&mut self.refused);
        narrow(&mut self.unknown);
        let refused = &self.refused;
        self.unknown.retain(|one| !refused.contains(one));
    }
}

/// A job that any branch starts needs no line for each named branch.
fn narrow(found: &mut BTreeSet<Found>) {
    let any: BTreeSet<(String, String)> = found
        .iter()
        .filter(|one| one.by == Start::Push(OTHER.to_owned()).shown())
        .map(|one| (one.file.clone(), one.job.clone()))
        .collect();
    let push = "a push to `";
    found.retain(|one| {
        !one.by.starts_with(push) || !any.contains(&(one.file.clone(), one.job.clone()))
    });
}
