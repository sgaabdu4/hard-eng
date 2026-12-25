//! Which kinds of run can start a production deploy, read from the CI files of the two hosts.

mod codemagic;
mod expr;
mod github;
mod gitlab;
mod names;
mod repeats;
mod signs;
mod together;

use expr::{Can, UNKNOWN, Value};
use repeats::{Flow, Goes};
use std::collections::{BTreeMap, BTreeSet};
use together::Mixed;

pub const BY_REQUEST: &str = "production-deploy-by-request";
pub const BY_BRANCH: &str = "production-deploy-by-branch";
pub const MIXED: &str = "deploy-runs-mix";
pub const REPEATED: &str = "deploy-repeats";
pub(crate) const GITLAB_FILE: &str = ".gitlab-ci.yml";
pub(crate) const STORE_FILE: &str = "codemagic.yaml";
const WORKFLOWS: &str = ".github/workflows/";
const LARGEST: usize = 1 << 20;

/// A file of the project that can start a deploy.
pub(crate) fn is_deploy_file(path: &str) -> bool {
    path == STORE_FILE
        || path.starts_with(WORKFLOWS) && (path.ends_with(".yml") || path.ends_with(".yaml"))
}

const PRODUCTION: [&str; 4] = ["production", "prod", "prd", "live"];
/// With one of these words the name is not the one of production, also when it holds a word for it.
const BESIDE: [&str; 8] = [
    "like", "plan", "preview", "previews", "review", "reviews", "stage", "staging",
];
/// With one of these words an unknown rest of the name does not matter.
const NO_PRODUCTION: [&str; 17] = [
    "branch",
    "demo",
    "dev",
    "develop",
    "development",
    "ephemeral",
    "feature",
    "mr",
    "non",
    "not",
    "pr",
    "pre",
    "qa",
    "sandbox",
    "test",
    "testing",
    "uat",
];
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
/// The second name shares no letter with the first, so a condition that leaves out one still meets the other.
const OTHERS: [&str; 2] = [OTHER, "zq7"];

pub fn is_pipeline(path: &str) -> bool {
    let is_workflow = path.strip_prefix(WORKFLOWS).is_some_and(|name| {
        !name.contains('/')
            && [".yml", ".yaml"]
                .iter()
                .any(|end| name.ends_with(end) && name.len() > end.len())
    });
    is_workflow || [GITLAB_FILE, STORE_FILE].contains(&path)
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
    /// What a pipeline takes in from a place that is not read.
    pub apart: BTreeMap<String, BTreeSet<String>>,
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
        } else if is_work
            || OTHERS.contains(&name)
            || name.contains('/')
            || self.base_branch.is_some()
        {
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
    /// A push or a request on a branch whose name the files do not tell.
    Unclear(Box<Start>),
}

impl Start {
    fn shown(&self) -> String {
        let place = |verb: &str, branch: &str| {
            if OTHERS.contains(&branch) {
                format!("{verb} any branch")
            } else {
                format!("{verb} `{branch}`")
            }
        };
        match self {
            Start::Push(branch) => place("a push to", branch),
            Start::Merged(branch) => place("a merge into", branch),
            Start::Request(_) => "a pull request".to_owned(),
            Start::Closed(_) => "a closed pull request".to_owned(),
            Start::Queue(_) => "a merge queue".to_owned(),
            Start::OnPurpose => "a start on purpose".to_owned(),
            Start::Event(name) => format!("the event `{name}`"),
            Start::Unclear(start) => start.shown(),
        }
    }

    fn branch(&self) -> Option<&str> {
        match self {
            Start::Push(branch)
            | Start::Request(branch)
            | Start::Closed(branch)
            | Start::Merged(branch)
            | Start::Queue(branch) => Some(branch),
            Start::Unclear(start) => start.branch(),
            Start::Event(_) | Start::OnPurpose => None,
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Start::Push(_) | Start::Merged(_) => BY_BRANCH,
            Start::Unclear(start) => start.kind(),
            _ => BY_REQUEST,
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
            Start::Unclear(start) => Some((start.kind(), false)),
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

#[derive(Default)]
struct Deploys {
    found: Vec<Deploy>,
    /// How many names the default branch can have.
    defaults: usize,
    /// Runs of a file that are in the way of each other.
    mixed: Vec<(String, Mixed)>,
    goes: Vec<Goes>,
    apart: BTreeMap<String, BTreeSet<String>>,
}

/// If the name of an environment stands for production.
fn is_production(names: &[Value]) -> Can {
    let mut all = Can::default();
    for name in names {
        let can = match name {
            Value::Free | Value::Hidden | Value::Truthy | Value::List(_) => Can::HIDDEN,
            Value::Text(text) | Value::Shaped(text) => names_production(text),
            _ => Can::NO,
        };
        all.yes |= can.yes;
        all.no |= can.no;
        all.hidden |= can.hidden;
    }
    all
}

fn names_production(text: &str) -> Can {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphabetic() && c != UNKNOWN)
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let has = |all: &[&str]| words.iter().any(|word| all.contains(&word.as_str()));
    let is_before = words.windows(2).any(|two| {
        matches!(two, [one, two] if ["pre", "non", "not"].contains(&one.as_str()) && PRODUCTION.contains(&two.as_str()))
    });
    if is_before || has(&BESIDE) {
        Can::NO
    } else if has(&PRODUCTION) {
        Can::YES
    } else if text.contains(UNKNOWN) && !has(&NO_PRODUCTION) {
        Can::HIDDEN
    } else {
        Can::NO
    }
}

/// The name of a workflow, a script or a job that deploys.
pub(crate) fn is_deploy_name(name: &str) -> bool {
    signs::is_script_name(name)
}

/// The line that holds the key of a job. Only the place of a finding depends on it.
fn line_of(text: &str, job: &str, file: &str) -> u32 {
    let top = if file == STORE_FILE {
        "workflows"
    } else {
        "jobs"
    };
    let is_start = |line: &str| {
        [top.to_owned(), format!("'{top}'"), format!("\"{top}\"")]
            .iter()
            .any(|key| {
                line.strip_prefix(key)
                    .is_some_and(|it| it.trim_start().starts_with(':'))
            })
    };
    let skipped = text
        .lines()
        .position(is_start)
        .filter(|_| file != GITLAB_FILE)
        .unwrap_or(0);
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
    let lines = || text.lines().zip(1_u32..).skip(skipped);
    lines()
        .find(|(line, _)| is_key(line))
        .or_else(|| lines().find(|(line, _)| line.contains(&named)))
        .map_or(1, |(_, number)| number)
}

pub(crate) fn yaml(text: &str) -> Result<yaml_serde::Value, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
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
    if path.starts_with(WORKFLOWS) || path == STORE_FILE {
        return Vec::new();
    }
    yaml(text).map_or_else(|_| Vec::new(), |text| gitlab::includes(&text))
}

fn holds_workflows(path: &str, file: &yaml_serde::Value) -> bool {
    let workflows = file.get("workflows");
    path != STORE_FILE || workflows.is_none_or(yaml_serde::Value::is_mapping)
}

pub fn judge(project: &Project<'_>) -> Judged {
    let mut judged = Judged::default();
    let mut read = BTreeMap::new();
    for (path, text) in project.texts.iter().filter(|(path, _)| is_pipeline(path)) {
        match yaml(text) {
            Ok(value) if value.is_mapping() && holds_workflows(path, &value) => {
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
    let mut deploys = vec![github::deploys(project, &read)];
    if let Some(pipeline) = read.get(GITLAB_FILE) {
        deploys.push(gitlab::deploys(project, pipeline));
    }
    if let Some(file) = read.get(STORE_FILE) {
        deploys.push(codemagic::deploys(project, file));
    }
    for mut deploys in deploys {
        if let Some(flow) = Flow::of(project) {
            let goes = std::mem::take(&mut deploys.goes);
            deploys.mixed.extend(flow.found(goes));
        }
        judged.weigh(project, deploys);
    }
    judged
}

impl Judged {
    fn weigh(&mut self, project: &Project<'_>, deploys: Deploys) {
        self.apart.extend(deploys.apart);
        for (file, one) in deploys.mixed {
            let text = project.texts.get(&file).map_or("", String::as_str);
            let found = Found {
                line: line_of(text, &one.job, &file),
                by: one.by,
                job: one.job,
                rule: one.rule,
                file,
            };
            if one.is_sure {
                self.refused.insert(found);
            } else {
                self.unknown.insert(found);
            }
        }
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
                line: line_of(text, &job, &file),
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

/// A job that any branch starts needs no line for each named branch, and a branch none for a longer name.
fn narrow(found: &mut BTreeSet<Found>) {
    let ways: BTreeSet<(String, String, String)> = found
        .iter()
        .map(|one| (one.file.clone(), one.job.clone(), one.by.clone()))
        .collect();
    let any = Start::Push(OTHER.to_owned()).shown();
    let quoted = |by: &str| {
        let (verb, rest) = by.split_once('`')?;
        Some((verb.to_owned(), rest.strip_suffix('`')?.to_owned()))
    };
    found.retain(|one| {
        let Some((verb, name)) = quoted(&one.by).filter(|_| one.rule == BY_BRANCH) else {
            return true;
        };
        let job = (one.file.clone(), one.job.clone());
        let has_any = one.is_push() && ways.contains(&(job.0.clone(), job.1.clone(), any.clone()));
        let is_longer = ways
            .iter()
            .filter(|(file, name, _)| (file, name) == (&job.0, &job.1))
            .filter_map(|(_, _, by)| quoted(by))
            .any(|(other, shorter)| other == verb && names::is_longer(&name, &shorter));
        !has_any && !is_longer
    });
}

impl Found {
    /// If `by` holds the whole sentence.
    pub(crate) fn is_told(&self) -> bool {
        [MIXED, REPEATED].contains(&self.rule)
    }

    fn is_push(&self) -> bool {
        self.by.starts_with("a push to ")
    }

    /// If a job that this way starts is started by the other way too.
    pub(crate) fn is_within(&self, other: &Found) -> bool {
        self.by == other.by || (self.is_push() && other.by == Start::Push(OTHER.to_owned()).shown())
    }
}
