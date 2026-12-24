use super::expr::{self, Can, Dialect, Expr, Value, Values, World};
use super::{Branch, Deploy, Deploys, OTHER, Project, Start, WORKFLOWS, is_production};
use fancy_regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value as Yaml;

type Files = BTreeMap<String, Yaml>;
type Inputs = BTreeMap<String, Values>;

/// A person, a clock or a finished release starts these, on purpose.
const ON_PURPOSE: [&str; 6] = [
    "workflow_dispatch",
    "schedule",
    "release",
    "repository_dispatch",
    "deployment",
    "deployment_status",
];
const REQUESTS: [&str; 2] = ["pull_request", "pull_request_target"];
const STATUS: [&str; 4] = ["success", "always", "failure", "cancelled"];
/// The host allows ten levels of called workflows.
const DEEPEST_CALL: usize = 10;

struct Run<'a> {
    event: &'a str,
    start: &'a Start,
    /// The base branch of a request and the branch of a push.
    branch: &'a str,
    actions: Vec<String>,
    default: &'a str,
}

struct Scene<'a> {
    run: &'a Run<'a>,
    inputs: &'a Inputs,
    /// If each needed job can run. `None` stands outside the condition of a job.
    needs: BTreeMap<String, Can>,
    /// If every job before this one runs.
    before: Can,
    matrix: Option<&'a Yaml>,
}

fn known(value: &str) -> Values {
    expr::text(value)
}

impl Run<'_> {
    fn github(&self, field: &str) -> Values {
        let is_request = REQUESTS.contains(&self.event);
        let is_target = self.event == "pull_request_target";
        let is_after = self.event == "workflow_run";
        match field {
            "event_name" => known(self.event),
            "ref" => match self.start {
                Start::Push(branch) => known(&format!("refs/heads/{branch}")),
                Start::Merged(branch) | Start::Closed(branch) | Start::Request(branch)
                    if is_target =>
                {
                    known(&format!("refs/heads/{branch}"))
                }
                Start::Merged(_) | Start::Closed(_) | Start::Request(_) => {
                    known("refs/pull/1/merge")
                }
                Start::Queue(branch) => {
                    known(&format!("refs/heads/gh-readonly-queue/{branch}/pr-1"))
                }
                Start::Event(_) | Start::OnPurpose => {
                    known(&format!("refs/heads/{}", self.default))
                }
            },
            "ref_name" => match self.start {
                Start::Push(branch) => known(branch),
                Start::Merged(branch) | Start::Closed(branch) | Start::Request(branch)
                    if is_target =>
                {
                    known(branch)
                }
                Start::Merged(_) | Start::Closed(_) | Start::Request(_) => known("1/merge"),
                Start::Queue(branch) => known(&format!("gh-readonly-queue/{branch}/pr-1")),
                Start::Event(_) | Start::OnPurpose => known(self.default),
            },
            "ref_type" => known("branch"),
            "base_ref" if is_request => known(self.branch),
            "base_ref" | "head_ref" if !is_request => known(""),
            "head_ref" => vec![Value::Free],
            "ref_protected" => vec![Value::Hidden],
            "event.action" if is_request => self
                .actions
                .iter()
                .map(|action| Value::Text(action.clone()))
                .collect(),
            "event.pull_request.merged" if is_request => {
                vec![Value::Bool(matches!(self.start, Start::Merged(_)))]
            }
            "event.pull_request.base.ref" if is_request => known(self.branch),
            "event.pull_request.state" if is_request => {
                known(if matches!(self.start, Start::Request(_)) {
                    "open"
                } else {
                    "closed"
                })
            }
            "event.pull_request" if is_request => vec![Value::Truthy],
            "event.pull_request" => vec![Value::Null],
            "event.ref" if self.event == "push" => self.github("ref"),
            "event.repository.default_branch" => known(self.default),
            _ if field.starts_with("event.workflow_run") && is_after => vec![Value::Hidden],
            _ if field.starts_with("event.workflow_run")
                || field.starts_with("event.inputs")
                || (field.starts_with("event.pull_request.") && !is_request)
                || (field.starts_with("event.merge_group") && self.event != "merge_group") =>
            {
                vec![Value::Null]
            }
            _ => vec![Value::Free],
        }
    }
}

impl World for Scene<'_> {
    fn name(&self, name: &str) -> Values {
        if let Some(field) = name.strip_prefix("github.") {
            return self.run.github(field);
        }
        if let Some(input) = name.strip_prefix("inputs.") {
            return self
                .inputs
                .get(input)
                .cloned()
                .unwrap_or_else(|| vec![Value::Null]);
        }
        if let Some(field) = name.strip_prefix("matrix.") {
            return self.matrix.map_or_else(
                || vec![Value::Hidden],
                |matrix| matrix_values(matrix, field, self),
            );
        }
        if let Some(rest) = name.strip_prefix("needs.")
            && let Some((job, field)) = rest.split_once('.')
        {
            return match self.needs.get(job) {
                Some(can) if *can == Can::NO => {
                    known(if field == "result" { "skipped" } else { "" })
                }
                Some(can) if field == "result" && !can.hidden => ["success", "failure"]
                    .map(|end| Value::Text(end.into()))
                    .to_vec(),
                _ => vec![Value::Hidden],
            };
        }
        vec![Value::Hidden]
    }

    fn call(&self, name: &str) -> Option<Can> {
        let has_jobs = !self.needs.is_empty();
        match name {
            "always" => Some(Can::YES),
            "success" => Some(self.before),
            "cancelled" => Some(Can::FREE),
            "failure" => Some(if has_jobs { Can::FREE } else { Can::NO }),
            _ => None,
        }
    }
}

fn matrix_values(matrix: &Yaml, field: &str, scene: &Scene<'_>) -> Values {
    let (key, rest) = field
        .split_once('.')
        .map_or((field, None), |(key, rest)| (key, Some(rest)));
    let find = |map: &Yaml, key: &str| {
        let map = map.as_mapping()?;
        let mut all = map.iter();
        all.find(|(name, _)| name.as_str().is_some_and(|name| name.to_lowercase() == key))
            .map(|(_, value)| value.clone())
    };
    let mut found = Values::new();
    let mut add = |value: Option<Yaml>| {
        let value = match rest {
            None => value,
            Some(rest) => value.and_then(|value| find(&value, rest)),
        };
        if let Some(value) = value {
            found.extend(written(&value, scene));
        }
    };
    match find(matrix, key) {
        Some(Yaml::Sequence(items)) => items.into_iter().for_each(|item| add(Some(item))),
        Some(_) => return vec![Value::Hidden],
        None => {}
    }
    match find(matrix, "include") {
        Some(Yaml::Sequence(items)) => items.iter().for_each(|item| add(find(item, key))),
        Some(_) => return vec![Value::Hidden],
        None => {}
    }
    if found.is_empty() {
        vec![Value::Hidden]
    } else {
        found
    }
}

/// The value of a field that can hold expressions between other words.
fn written(value: &Yaml, scene: &dyn World) -> Values {
    let text = match value {
        Yaml::Null => return vec![Value::Null],
        Yaml::Bool(is_true) => return vec![Value::Bool(*is_true)],
        Yaml::Number(number) => {
            return vec![number.as_f64().map_or(Value::Hidden, Value::Number)];
        }
        Yaml::String(text) => text.trim(),
        _ => return vec![Value::Hidden],
    };
    let Some((before, rest)) = text.split_once("${{") else {
        return known(text);
    };
    let Some((source, after)) = closed(rest) else {
        return vec![Value::Hidden];
    };
    if before.is_empty() && after.is_empty() {
        return expr::parse(source, Dialect::GitHub)
            .map_or_else(|| vec![Value::Hidden], |read| expr::worked(&read, scene));
    }
    let mut made = vec![String::new()];
    let mut has_unknown = false;
    let mut left = text;
    while let Some((before, rest)) = left.split_once("${{") {
        let Some((source, after)) = closed(rest) else {
            return vec![Value::Hidden];
        };
        let values = expr::parse(source, Dialect::GitHub)
            .map_or_else(|| vec![Value::Hidden], |read| expr::worked(&read, scene));
        let words: Vec<String> = values
            .iter()
            .map(|value| {
                expr::plain(value).unwrap_or_else(|| {
                    has_unknown = true;
                    String::new()
                })
            })
            .collect();
        made = made
            .iter()
            .flat_map(|text| {
                words
                    .iter()
                    .map(move |word| format!("{text}{before}{word}"))
            })
            .take(64)
            .collect();
        left = after;
    }
    made.iter_mut().for_each(|text| text.push_str(left));
    let is_named = |text: &String| text.contains(|c: char| c.is_alphabetic());
    if has_unknown && !made.iter().all(is_named) {
        return vec![Value::Hidden];
    }
    made.into_iter().map(Value::Text).collect()
}

/// The text up to the `}}` that stands in no quotes.
fn closed(rest: &str) -> Option<(&str, &str)> {
    let mut is_quoted = false;
    let end = rest.char_indices().find_map(|(at, c)| {
        is_quoted ^= c == '\'';
        (!is_quoted && rest.get(at..).is_some_and(|it| it.starts_with("}}"))).then_some(at)
    })?;
    Some((rest.get(..end)?, rest.get(end + 2..)?))
}

/// The condition of a job. A condition is an expression with or without its marks.
enum Gate {
    Open,
    Read(Expr),
    Fixed(Can),
}

fn gate(job: &Yaml) -> Gate {
    let text = match job.get("if") {
        None | Some(Yaml::Null) => return Gate::Open,
        Some(Yaml::Bool(true)) => return Gate::Open,
        Some(Yaml::Bool(false)) => return Gate::Fixed(Can::NO),
        Some(Yaml::String(text)) => text.trim(),
        Some(_) => return Gate::Fixed(Can::HIDDEN),
    };
    let inner = match text.strip_prefix("${{").map(closed) {
        Some(Some((inner, ""))) => inner,
        Some(_) => return Gate::Fixed(Can::HIDDEN),
        None if text.contains("${{") => return Gate::Fixed(Can::HIDDEN),
        None => text,
    };
    if inner.trim().is_empty() {
        return Gate::Open;
    }
    expr::parse(inner, Dialect::GitHub).map_or(Gate::Fixed(Can::HIDDEN), Gate::Read)
}

fn words(value: Option<&Yaml>) -> Vec<String> {
    match value {
        Some(Yaml::String(one)) => vec![one.clone()],
        Some(Yaml::Sequence(all)) => all
            .iter()
            .filter_map(|one| one.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

struct Workflow<'a> {
    file: &'a str,
    jobs: BTreeMap<String, &'a Yaml>,
}

impl<'a> Workflow<'a> {
    fn of(file: &'a str, text: &'a Yaml) -> Workflow<'a> {
        let jobs = text.get("jobs").and_then(Yaml::as_mapping);
        let named = |(name, job): (&Yaml, &'a Yaml)| Some((name.as_str()?.to_owned(), job));
        Workflow {
            file,
            jobs: jobs.into_iter().flatten().filter_map(named).collect(),
        }
    }

    /// If each job runs. The host skips a job when one before it was skipped, unless its condition asks for the state itself.
    fn runs(&self, run: &Run<'_>, inputs: &Inputs) -> BTreeMap<String, Can> {
        let mut done: BTreeMap<String, Can> = BTreeMap::new();
        let mut before: BTreeMap<String, Can> = BTreeMap::new();
        while done.len() < self.jobs.len() {
            let mut is_moved = false;
            for (name, job) in &self.jobs {
                let needed = words(job.get("needs"));
                if done.contains_key(name)
                    || needed
                        .iter()
                        .any(|need| self.jobs.contains_key(need) && !done.contains_key(need))
                {
                    continue;
                }
                is_moved = true;
                let all = needed.iter().fold(Can::YES, |all, need| {
                    let ran = done.get(need).copied().unwrap_or(Can::HIDDEN);
                    let earlier = before.get(need).copied().unwrap_or(Can::HIDDEN);
                    all.and(ran).and(earlier)
                });
                let needs = needed
                    .iter()
                    .map(|need| {
                        let can = done.get(need).copied().unwrap_or(Can::HIDDEN);
                        (need.to_lowercase(), can)
                    })
                    .collect();
                let scene = Scene {
                    run,
                    inputs,
                    needs,
                    before: all,
                    matrix: None,
                };
                let can = match gate(job) {
                    Gate::Open => all,
                    Gate::Fixed(can) => can.and(all),
                    Gate::Read(read) => {
                        let own = Can::of(&expr::worked(&read, &scene));
                        if read.has_call(&STATUS) {
                            own
                        } else {
                            own.and(all)
                        }
                    }
                };
                before.insert(name.clone(), all);
                done.insert(name.clone(), can);
            }
            if !is_moved {
                for name in self.jobs.keys() {
                    done.entry(name.clone()).or_insert(Can::HIDDEN);
                }
            }
        }
        done
    }

    fn deploys(
        &self,
        run: &Run<'_>,
        inputs: &Inputs,
        files: &Files,
        depth: usize,
    ) -> Vec<(String, String, Can)> {
        let mut found = Vec::new();
        let runs = self.runs(run, inputs);
        for (name, job) in &self.jobs {
            let can = runs.get(name).copied().unwrap_or(Can::HIDDEN);
            if can == Can::NO {
                continue;
            }
            let scene = Scene {
                run,
                inputs,
                needs: BTreeMap::new(),
                before: Can::YES,
                matrix: job.get("strategy").and_then(|it| it.get("matrix")),
            };
            if let Some(target) = environment(job) {
                let goes = is_production(&written(target, &scene));
                found.push((self.file.to_owned(), name.clone(), can.and(goes)));
            }
            if let Some(uses) = job.get("uses").and_then(Yaml::as_str) {
                let given = given(job, &scene);
                let called = local(uses).and_then(|path| Some((files.get_key_value(&path)?, path)));
                match called {
                    Some(((path, text), _)) if depth < DEEPEST_CALL => {
                        let inputs = filled(text, &given);
                        let inner =
                            Workflow::of(path, text).deploys(run, &inputs, files, depth + 1);
                        let reached =
                            |(file, job, goes): (String, String, Can)| (file, job, can.and(goes));
                        found.extend(inner.into_iter().map(reached));
                    }
                    _ if given.values().any(|values| is_production(values).yes) => {
                        found.push((self.file.to_owned(), name.clone(), can.and(Can::HIDDEN)));
                    }
                    _ => {}
                }
            }
        }
        found
    }
}

/// The name of the environment that a job deploys to.
fn environment(job: &Yaml) -> Option<&Yaml> {
    match job.get("environment")? {
        Yaml::Null => None,
        Yaml::Mapping(fields) => {
            let is_plain = fields.get("deployment").and_then(Yaml::as_bool) == Some(false);
            fields.get("name").filter(|_| !is_plain)
        }
        name => Some(name),
    }
}

fn local(uses: &str) -> Option<String> {
    let path = uses.strip_prefix("./").unwrap_or(uses);
    path.starts_with(WORKFLOWS).then(|| path.to_owned())
}

fn given(job: &Yaml, scene: &Scene<'_>) -> Inputs {
    let with = job.get("with").and_then(Yaml::as_mapping);
    with.into_iter()
        .flatten()
        .filter_map(|(name, value)| Some((name.as_str()?.to_lowercase(), written(value, scene))))
        .collect()
}

/// The inputs of a called workflow with the defaults that it states.
fn filled(text: &Yaml, given: &Inputs) -> Inputs {
    let mut all = given.clone();
    let stated = triggers(text)
        .and_then(|on| on.get("workflow_call"))
        .and_then(|call| call.get("inputs"))
        .and_then(Yaml::as_mapping);
    for (name, input) in stated.into_iter().flatten() {
        let Some(name) = name.as_str() else { continue };
        let default = match input.get("default") {
            Some(Yaml::String(text)) => known(text),
            Some(Yaml::Bool(is_true)) => vec![Value::Bool(*is_true)],
            None | Some(Yaml::Null) => vec![Value::Null],
            Some(_) => vec![Value::Hidden],
        };
        all.entry(name.to_lowercase()).or_insert(default);
    }
    all
}

fn triggers(text: &Yaml) -> Option<&Yaml> {
    text.get("on").or_else(|| {
        let fields = text.as_mapping()?;
        fields.get(Yaml::Bool(true))
    })
}

/// The events of a workflow with their filters.
fn events(text: &Yaml) -> Vec<(String, Option<&Yaml>)> {
    match triggers(text) {
        Some(Yaml::Mapping(all)) => all
            .iter()
            .filter_map(|(name, filter)| Some((name.as_str()?.to_owned(), Some(filter))))
            .collect(),
        other => words(other).into_iter().map(|name| (name, None)).collect(),
    }
}

/// A branch filter of the host as a pattern.
fn glob(filter: &str) -> Option<Regex> {
    let mut body = String::from("^");
    let mut rest = filter.chars().peekable();
    while let Some(c) = rest.next() {
        match c {
            '*' if rest.next_if_eq(&'*').is_some() => body.push_str(".*"),
            '*' => body.push_str("[^/]*"),
            '\\' => {
                if let Some(next) = rest.next() {
                    body.push_str(&fancy_regex::escape(&next.to_string()));
                }
            }
            '?' | '+' | '[' | ']' => body.push(c),
            _ => body.push_str(&fancy_regex::escape(&c.to_string())),
        }
    }
    body.push('$');
    Regex::new(&body).ok()
}

/// The last filter that matches decides.
fn is_let_through(filters: &[String], branch: &str) -> bool {
    filters.iter().fold(false, |is_in, filter| {
        let (is_out, body) = match filter.strip_prefix('!') {
            Some(body) => (true, body),
            None => (false, filter.as_str()),
        };
        let is_hit = glob(body)
            .and_then(|it| it.is_match(branch).ok())
            .unwrap_or(false);
        if is_hit { !is_out } else { is_in }
    })
}

/// If the filters of an event let a branch in.
fn admits(filter: Option<&Yaml>, branch: &str) -> Can {
    let list = |name: &str| {
        filter
            .and_then(|it| it.get(name))
            .filter(|it| !it.is_null())
    };
    let (names, is_ignored) = match (list("branches"), list("branches-ignore")) {
        (Some(only), _) => (words(Some(only)), false),
        (None, Some(ignored)) => (words(Some(ignored)), true),
        (None, None) => return Can::YES,
    };
    if is_let_through(&names, branch) == is_ignored {
        Can::NO
    } else {
        Can::YES
    }
}

/// YAML reads a branch such as `1.10` as the number 1.1, so its name is not known.
fn numbers(filter: Option<&Yaml>) -> Vec<String> {
    let only = filter.and_then(|it| it.get("branches"));
    let all = match only {
        Some(Yaml::Sequence(all)) => all.as_slice(),
        Some(one) => std::slice::from_ref(one),
        None => &[],
    };
    all.iter()
        .filter_map(|one| one.as_f64().map(|number| number.to_string()))
        .collect()
}

/// Each branch that the files name, one for each pattern, and one for all others.
fn branches(files: &Files) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = [OTHER, "main"].map(str::to_owned).into();
    let mut add = |name: &str| {
        let name = name.strip_prefix("refs/heads/").unwrap_or(name);
        let name = name
            .trim_start_matches('!')
            .replace("**", "x")
            .replace('*', "x");
        let name = match name.as_bytes().last() {
            Some(b'/' | b'-') => format!("{name}x"),
            _ => name,
        };
        let is_name = |c: char| c.is_alphanumeric() || "._/-".contains(c);
        if !name.is_empty()
            && name.len() < 100
            && name.starts_with(char::is_alphabetic)
            && name.chars().all(is_name)
        {
            names.insert(name);
        }
    };
    for text in files.values() {
        for (_, filter) in events(text) {
            for key in ["branches", "branches-ignore"] {
                for name in words(filter.and_then(|it| it.get(key))) {
                    add(&name);
                }
            }
        }
        for job in Workflow::of("", text).jobs.values() {
            let mut sources = Vec::new();
            if let Gate::Read(read) = gate(job) {
                sources.push(read);
            }
            if let Some(name) = environment(job).and_then(Yaml::as_str) {
                let inner = name.split("${{").skip(1).filter_map(closed);
                sources.extend(inner.filter_map(|(it, _)| expr::parse(it, Dialect::GitHub)));
            }
            for read in &sources {
                let mut texts = Vec::new();
                read.texts(&mut texts);
                texts.into_iter().for_each(&mut add);
            }
        }
    }
    names
}

const NOT_BRANCHES: [&str; 12] = [
    "push",
    "pull_request",
    "pull_request_target",
    "workflow_dispatch",
    "schedule",
    "closed",
    "true",
    "false",
    "success",
    "failure",
    "skipped",
    "workflow_run",
];

pub(super) fn deploys(project: &Project<'_>, files: &Files) -> Deploys {
    let workflows: Files = files
        .iter()
        .filter(|(path, _)| path.starts_with(WORKFLOWS))
        .map(|(path, text)| (path.clone(), text.clone()))
        .collect();
    let mut names = branches(&workflows);
    names.retain(|name| !NOT_BRANCHES.contains(&name.as_str()));
    names.extend(project.base_branch.map(str::to_owned));
    let defaults = project.defaults(&names);
    let called: BTreeSet<String> = workflows
        .values()
        .flat_map(|text| Workflow::of("", text).jobs.into_values())
        .filter_map(|job| local(job.get("uses")?.as_str()?))
        .collect();
    let mut found = Vec::new();
    for (path, text) in &workflows {
        let workflow = Workflow::of(path, text);
        for (event, filter) in events(text) {
            if event == "workflow_call" && called.contains(path) {
                continue;
            }
            for (start, let_in, actions) in starts(project, &event, filter, &names) {
                for default in &defaults {
                    let branch = match &start {
                        Start::Push(branch)
                        | Start::Request(branch)
                        | Start::Closed(branch)
                        | Start::Merged(branch)
                        | Start::Queue(branch) => branch,
                        Start::Event(_) | Start::OnPurpose => default,
                    };
                    let run = Run {
                        event: &event,
                        start: &start,
                        branch,
                        actions: actions.clone(),
                        default,
                    };
                    let is_called = event == "workflow_call";
                    let inputs = if is_called {
                        open_inputs(text)
                    } else {
                        Inputs::new()
                    };
                    for (file, job, can) in workflow.deploys(&run, &inputs, &workflows, 0) {
                        found.push(Deploy {
                            file,
                            job,
                            start: start.clone(),
                            default: default.clone(),
                            can: let_in.and(can),
                        });
                    }
                }
            }
        }
    }
    Deploys {
        found,
        defaults: defaults.len(),
    }
}

fn open_inputs(text: &Yaml) -> Inputs {
    filled(text, &Inputs::new())
        .into_keys()
        .map(|name| (name, vec![Value::Hidden]))
        .collect()
}

fn starts(
    project: &Project<'_>,
    event: &str,
    filter: Option<&Yaml>,
    names: &BTreeSet<String>,
) -> Vec<(Start, Can, Vec<String>)> {
    let has = |name: &str| {
        filter
            .and_then(|it| it.get(name))
            .is_some_and(|it| !it.is_null())
    };
    let mut found = Vec::new();
    match event {
        "push" => {
            let is_tags_only =
                (has("tags") || has("tags-ignore")) && !has("branches") && !has("branches-ignore");
            if has("tags") || has("tags-ignore") {
                found.push((Start::OnPurpose, Can::YES, Vec::new()));
            }
            if !is_tags_only {
                for name in names {
                    found.push((Start::Push(name.clone()), admits(filter, name), Vec::new()));
                }
                for name in numbers(filter) {
                    found.push((Start::Push(name), Can::HIDDEN, Vec::new()));
                }
            }
        }
        "pull_request" | "pull_request_target" => {
            let mut types = words(filter.and_then(|it| it.get("types")));
            if types.is_empty() {
                types = ["opened", "synchronize", "reopened"]
                    .map(str::to_owned)
                    .into();
            }
            let is_closed = types.iter().any(|kind| kind == "closed");
            types.retain(|kind| kind != "closed");
            for name in names {
                let can = admits(filter, name);
                if !types.is_empty() {
                    found.push((Start::Request(name.clone()), can, types.clone()));
                }
                if is_closed {
                    let closed = vec!["closed".to_owned()];
                    found.push((Start::Closed(name.clone()), can, closed.clone()));
                    found.push((Start::Merged(name.clone()), can, closed));
                }
            }
        }
        "merge_group" => {
            for name in names {
                found.push((Start::Queue(name.clone()), admits(filter, name), Vec::new()));
            }
        }
        "workflow_run" => {
            // A filter with only release branches is a chain after a run on such a branch.
            let is_narrow = has("branches")
                && words(filter.and_then(|it| it.get("branches")))
                    .iter()
                    .all(|name| project.branch(name) == Branch::Release);
            if !is_narrow {
                found.push((Start::Event(event.to_owned()), Can::HIDDEN, Vec::new()));
            }
        }
        _ if ON_PURPOSE.contains(&event) => {
            found.push((Start::OnPurpose, Can::YES, Vec::new()));
        }
        _ => found.push((Start::Event(event.to_owned()), Can::HIDDEN, Vec::new())),
    }
    found.retain(|(_, can, _)| *can != Can::NO);
    found
}
