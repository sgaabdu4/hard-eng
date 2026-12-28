use super::expr::{self, Can, Dialect, Expr, Pattern, Value, Values, World};
use super::names::Names;
use super::repeats::{Flow, Goes, shared};
use super::signs::{self, Live};
use super::together::{self, Together};
use super::{
    BY_REQUEST, Branch, Deploy, Deploys, OTHER, OTHERS, Project, Start, WORKFLOWS, is_production,
};
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value as Yaml;

pub(super) type Files = BTreeMap<String, Yaml>;
pub(super) type Inputs = BTreeMap<String, Values>;

/// A person, a clock or a finished release starts these, on purpose.
const ON_PURPOSE: [&str; 3] = ["workflow_dispatch", "schedule", "release"];
const REQUESTS: [&str; 2] = ["pull_request", "pull_request_target"];
const STATUS: [&str; 4] = ["success", "always", "failure", "cancelled"];
/// The host allows ten levels of called workflows.
pub(super) const DEEPEST_CALL: usize = 10;

pub(super) struct Run<'a> {
    pub(super) event: &'a str,
    pub(super) start: &'a Start,
    /// The base branch of a request and the branch of a push.
    pub(super) branch: &'a str,
    /// The branch that a request comes from, when it is known.
    pub(super) head: Option<&'a str>,
    pub(super) actions: Vec<String>,
    pub(super) default: &'a str,
}

pub(super) struct Scene<'a> {
    pub(super) run: &'a Run<'a>,
    inputs: &'a Inputs,
    /// The results that each needed job can have.
    needs: BTreeMap<String, Values>,
    /// If every job before this one runs.
    before: Can,
    matrix: Option<&'a Yaml>,
}

impl<'a> Scene<'a> {
    /// A job that runs, outside of its condition.
    pub(super) fn of(run: &'a Run<'a>, inputs: &'a Inputs, job: &'a Yaml) -> Scene<'a> {
        Scene {
            run,
            inputs,
            needs: BTreeMap::new(),
            before: Can::YES,
            matrix: job.get("strategy").and_then(|it| it.get("matrix")),
        }
    }
}

impl Run<'_> {
    pub(super) fn is_request(&self) -> bool {
        REQUESTS.contains(&self.event)
    }

    /// A field that holds the branch, when the files do not tell its name.
    fn is_hidden(&self, field: &str) -> bool {
        match self.start {
            Start::Unclear(start) if matches!(**start, Start::Push(_) | Start::Queue(_)) => {
                matches!(field, "ref" | "ref_name" | "event.ref")
            }
            Start::Unclear(_) => {
                let is_target = self.event == "pull_request_target";
                matches!(field, "base_ref" | "event.pull_request.base.ref")
                    || (is_target && matches!(field, "ref" | "ref_name"))
            }
            _ => false,
        }
    }

    fn github(&self, field: &str) -> Values {
        let is_request = self.is_request();
        let is_target = self.event == "pull_request_target";
        let is_after = self.event == "workflow_run";
        if self.is_hidden(field) {
            return vec![Value::Hidden];
        }
        let start = match self.start {
            Start::Unclear(start) => start,
            start => start,
        };
        match field {
            "event_name" => expr::text(self.event),
            "ref" | "ref_name" => {
                let (folder, name): (_, String) = match start {
                    Start::Push(branch) => ("refs/heads/", branch.into()),
                    Start::Merged(branch) | Start::Closed(branch) | Start::Request(branch)
                        if is_target =>
                    {
                        ("refs/heads/", branch.into())
                    }
                    Start::Merged(_) | Start::Closed(_) | Start::Request(_) => {
                        ("refs/pull/", "1/merge".into())
                    }
                    Start::Queue(branch) => {
                        ("refs/heads/", format!("gh-readonly-queue/{branch}/pr-1"))
                    }
                    Start::Event(_) | Start::OnPurpose | Start::Unclear(_) => {
                        ("refs/heads/", self.default.into())
                    }
                };
                if field == "ref" {
                    expr::text(&format!("{folder}{name}"))
                } else {
                    expr::text(&name)
                }
            }
            "ref_type" => expr::text("branch"),
            "base_ref" if is_request => expr::text(self.branch),
            "base_ref" | "head_ref" if !is_request => expr::text(""),
            "head_ref" | "event.pull_request.head.ref" if is_request => {
                self.head.map_or_else(|| vec![Value::Free], expr::text)
            }
            "ref_protected" => vec![Value::Hidden],
            "event.action" if is_request => self
                .actions
                .iter()
                .map(|action| Value::Text(action.clone()))
                .collect(),
            "event.pull_request.merged" if is_request => {
                vec![Value::Bool(matches!(start, Start::Merged(_)))]
            }
            "event.pull_request.base.ref" if is_request => expr::text(self.branch),
            "event.pull_request.state" if is_request => {
                expr::text(if matches!(start, Start::Request(_)) {
                    "open"
                } else {
                    "closed"
                })
            }
            "event.pull_request" if is_request => vec![Value::Truthy],
            "event.pull_request" => vec![Value::Null],
            "event.ref" if self.event == "push" => self.github("ref"),
            "event.repository.default_branch" => expr::text(self.default),
            _ if field.starts_with("event.workflow_run") && is_after => vec![Value::Hidden],
            _ if field.starts_with("event.inputs") && self.event == "workflow_dispatch" => {
                vec![Value::Hidden]
            }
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
            let skipped = expr::text("skipped");
            return match self.needs.get(job) {
                Some(ends) if field == "result" => ends.clone(),
                Some(ends) if *ends == skipped => expr::text(""),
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
    let excluded = match find(matrix, "exclude") {
        Some(Yaml::Sequence(items)) => items,
        Some(_) => return vec![Value::Hidden],
        None => Vec::new(),
    };
    let mut is_partly_out = false;
    match find(matrix, key) {
        Some(Yaml::Sequence(items)) => {
            for item in items {
                match is_left(matrix, key, &item, &excluded) {
                    Some(true) => add(Some(item)),
                    Some(false) => {}
                    None => is_partly_out = true,
                }
            }
        }
        Some(_) => return vec![Value::Hidden],
        None => {}
    }
    match find(matrix, "include") {
        Some(Yaml::Sequence(items)) => items.iter().for_each(|item| add(find(item, key))),
        Some(_) => return vec![Value::Hidden],
        None => {}
    }
    if is_partly_out || found.is_empty() {
        found.push(Value::Hidden);
    }
    found
}

/// If the matrix keeps a job with this value of the key. `None`: a value that only the run knows decides.
fn is_left(matrix: &Yaml, key: &str, item: &Yaml, excluded: &[Yaml]) -> Option<bool> {
    const MOST: usize = 256;
    let same = |name: &str, other: &str| name.eq_ignore_ascii_case(other);
    let mut entries = Vec::new();
    for entry in excluded {
        let mut rest = Vec::new();
        let mut is_for_item = true;
        for (name, value) in entry.as_mapping()? {
            let name = name.as_str()?;
            if same(name, key) {
                is_for_item = value == item;
            } else {
                rest.push((name, value));
            }
        }
        if is_for_item {
            entries.push(rest);
        }
    }
    if entries.is_empty() {
        return Some(true);
    }
    if entries.iter().any(Vec::is_empty) {
        return Some(false);
    }
    let mut jobs = vec![Vec::new()];
    for (name, values) in matrix.as_mapping()? {
        let name = name.as_str()?;
        if [key, "include", "exclude"]
            .iter()
            .any(|own| same(name, own))
        {
            continue;
        }
        let values = values.as_sequence()?;
        let is_written = |value: &Yaml| match value {
            Yaml::String(text) => !text.contains("${{"),
            Yaml::Bool(_) | Yaml::Number(_) => true,
            _ => false,
        };
        if !values.iter().all(is_written) || jobs.len().saturating_mul(values.len()) > MOST {
            return None;
        }
        jobs = jobs
            .iter()
            .flat_map(|job| {
                values.iter().map(move |value| {
                    let mut job: Vec<(&str, &Yaml)> = job.clone();
                    job.push((name, value));
                    job
                })
            })
            .collect();
    }
    let holds = |job: &[(&str, &Yaml)], (name, value): &(&str, &Yaml)| {
        let mut all = job.iter();
        all.any(|(own, held)| same(own, name) && held == value)
    };
    let is_out = |job: &Vec<(&str, &Yaml)>| {
        let mut entries = entries.iter();
        entries.any(|entry| entry.iter().all(|one| holds(job, one)))
    };
    Some(!jobs.iter().all(is_out))
}

/// The value of a field that can hold expressions between other words.
pub(super) fn written(value: &Yaml, scene: &dyn World) -> Values {
    let text = match value {
        Yaml::Null => return vec![Value::Null],
        Yaml::Bool(is_true) => return vec![Value::Bool(*is_true)],
        Yaml::Number(number) => {
            return vec![number.as_f64().map_or(Value::Hidden, Value::Number)];
        }
        Yaml::String(text) => text.trim(),
        _ => return vec![Value::Hidden],
    };
    let mut pieces = Vec::new();
    let mut left = text;
    while let Some((before, rest)) = left.split_once("${{") {
        let Some((source, after)) = closed(rest) else {
            return vec![Value::Hidden];
        };
        let values = expr::parse(source, Dialect::GitHub)
            .map_or_else(|| vec![Value::Hidden], |read| expr::worked(&read, scene));
        if before.is_empty() && after.is_empty() && pieces.is_empty() {
            return values;
        }
        pieces.push(expr::text(before));
        pieces.push(values);
        left = after;
    }
    pieces.push(expr::text(left));
    expr::pieced(&pieces)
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

/// If a step of a job that runs does so too.
pub(super) fn step(step: &Yaml, scene: &Scene<'_>) -> Can {
    match gate(step) {
        Gate::Open => Can::YES,
        Gate::Fixed(can) => can,
        Gate::Read(read) => Can::of(&expr::worked(&read, scene)),
    }
}

pub(crate) fn words(value: Option<&Yaml>) -> Vec<String> {
    match value {
        Some(Yaml::String(one)) => vec![one.clone()],
        Some(Yaml::Sequence(all)) => all
            .iter()
            .filter_map(|one| one.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// The host also skips a job when one before it fails.
fn results(can: Can, is_after_others: bool) -> Values {
    if can.hidden {
        return vec![Value::Hidden];
    }
    let mut all = Vec::new();
    if can.yes {
        all.extend(["success", "failure", "cancelled"]);
    }
    if can.no || is_after_others {
        all.push("skipped");
    }
    all.into_iter().map(|end| Value::Text(end.into())).collect()
}

/// A job of a file that a run reaches, and if the run gets to its deploy.
pub(super) type Reached = (String, String, Can);

/// The called workflows of one run with what they are given.
pub(super) struct Calls<'a> {
    pub(super) files: &'a Files,
    pub(super) seen: BTreeMap<(String, String), Vec<Reached>>,
}

impl<'a> Calls<'a> {
    /// The workflow of the project that a job calls, with its inputs.
    pub(super) fn called(
        &self,
        job: &Yaml,
        scene: &Scene<'_>,
    ) -> Option<(Workflow<'a>, &'a Yaml, Inputs)> {
        let path = local(job.get("uses")?.as_str()?)?;
        let (path, text) = self.files.get_key_value(&path)?;
        let inputs = filled(text, &given(job, scene));
        Some((Workflow::of(path, text), text, inputs))
    }
}

pub(super) struct Workflow<'a> {
    pub(super) file: &'a str,
    pub(super) jobs: BTreeMap<String, &'a Yaml>,
}

impl<'a> Workflow<'a> {
    pub(super) fn of(file: &'a str, text: &'a Yaml) -> Workflow<'a> {
        let jobs = text.get("jobs").and_then(Yaml::as_mapping);
        let named = |(name, job): (&Yaml, &'a Yaml)| Some((name.as_str()?.to_owned(), job));
        Workflow {
            file,
            jobs: jobs.into_iter().flatten().filter_map(named).collect(),
        }
    }

    /// If each job runs. The host skips a job when one before it was skipped, unless its condition asks for the state itself.
    pub(super) fn runs(&self, run: &Run<'_>, inputs: &Inputs) -> BTreeMap<String, Can> {
        let mut done: BTreeMap<String, Can> = BTreeMap::new();
        let mut before: BTreeMap<String, Can> = BTreeMap::new();
        let mut ends: BTreeMap<String, Values> = BTreeMap::new();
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
                        let end = ends.get(need).cloned();
                        let end = end.unwrap_or_else(|| vec![Value::Hidden]);
                        (need.to_lowercase(), end)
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
                ends.insert(name.clone(), results(can, !needed.is_empty()));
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
        calls: &mut Calls<'_>,
        above: &[&str],
    ) -> Vec<Reached> {
        let down = [above, &[self.file]].concat();
        let mut found = Vec::new();
        let runs = self.runs(run, inputs);
        for (name, job) in &self.jobs {
            let can = runs.get(name).copied().unwrap_or(Can::HIDDEN);
            if can == Can::NO {
                continue;
            }
            let scene = Scene::of(run, inputs, job);
            if let Some(target) = environment(job) {
                let goes = is_production(&written(target, &scene));
                found.push((self.file.to_owned(), name.clone(), can.and(goes)));
            } else if let Some(goes) = by_command(job, &scene) {
                found.push((self.file.to_owned(), name.clone(), can.and(goes)));
            }
            if starts_a_deploy(job, calls.files) {
                found.push((self.file.to_owned(), name.clone(), can.and(Can::HIDDEN)));
            }
            if let Some(uses) = job.get("uses").and_then(Yaml::as_str) {
                let given = given(job, &scene);
                let called = local(uses).and_then(|path| calls.files.get_key_value(&path));
                match called {
                    // The host refuses a workflow that calls itself, also through another one.
                    Some((path, text))
                        if down.len() <= DEEPEST_CALL && !down.contains(&path.as_str()) =>
                    {
                        let inputs = filled(text, &given);
                        let key = (path.clone(), format!("{inputs:?}"));
                        let inner = if let Some(inner) = calls.seen.get(&key) {
                            inner.clone()
                        } else {
                            let inner =
                                Workflow::of(path, text).deploys(run, &inputs, calls, &down);
                            calls.seen.insert(key, inner.clone());
                            inner
                        };
                        let reached = |(file, job, goes): Reached| (file, job, can.and(goes));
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

/// The name of the environment that a job works in. With `deployment: false` the job has its secrets all the same.
pub(super) fn environment(job: &Yaml) -> Option<&Yaml> {
    match job.get("environment")? {
        Yaml::Null => None,
        Yaml::Mapping(fields) => fields.get("name"),
        name => Some(name),
    }
}

/// Each step whose own words say that it goes to production.
fn commands(job: &Yaml) -> impl Iterator<Item = (&Yaml, Live, bool)> {
    let steps = job.get("steps").and_then(Yaml::as_sequence);
    steps.into_iter().flatten().filter_map(|step| {
        let found = if let Some(run) = step.get("run").and_then(Yaml::as_str) {
            signs::to_production(run)
        } else {
            let mut inputs = Vec::new();
            texts(step.get("with")?, &mut inputs);
            signs::action_to_production(step.get("uses")?.as_str()?, &inputs)
        };
        found.map(|(live, is_sure)| (step, live, is_sure))
    })
}

/// `--prod` can be the main place of a test project, which a push of work may reach.
pub(super) fn known(live: Live, is_sure: bool, start: &Start) -> Can {
    if is_sure && (live == Live::Named || start.kind() == BY_REQUEST) {
        Can::YES
    } else {
        Can::HIDDEN
    }
}

/// If a job that names no environment goes to production in this run.
fn by_command(job: &Yaml, scene: &Scene<'_>) -> Option<Can> {
    let goes = commands(job)
        .map(|(own, live, is_sure)| step(own, scene).and(known(live, is_sure, scene.run.start)));
    goes.reduce(Can::or)
}

pub(super) fn local(uses: &str) -> Option<String> {
    // `$/` stands for the repository that holds the calling file.
    let path = ["./", "$/"]
        .iter()
        .find_map(|start| uses.strip_prefix(start))
        .unwrap_or(uses);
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
            Some(Yaml::String(text)) => expr::text(text),
            Some(Yaml::Bool(is_true)) => vec![Value::Bool(*is_true)],
            None | Some(Yaml::Null) => vec![Value::Null],
            Some(_) => vec![Value::Hidden],
        };
        all.entry(name.to_lowercase()).or_insert(default);
    }
    all
}

pub(super) fn triggers(text: &Yaml) -> Option<&Yaml> {
    text.get("on").or_else(|| {
        let fields = text.as_mapping()?;
        fields.get(Yaml::Bool(true))
    })
}

/// The events of a workflow with their filters.
pub(super) fn events(text: &Yaml) -> Vec<(String, Option<&Yaml>)> {
    match triggers(text) {
        Some(Yaml::Mapping(all)) => all
            .iter()
            .filter_map(|(name, filter)| Some((name.as_str()?.to_owned(), Some(filter))))
            .collect(),
        other => words(other).into_iter().map(|name| (name, None)).collect(),
    }
}

/// A branch filter of the host as a pattern.
fn glob(filter: &str) -> Pattern {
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
    Pattern::of(body)
}

struct Filter {
    is_out: bool,
    text: String,
    pattern: Pattern,
}

/// The branch filters of one event.
struct Filters {
    all: Vec<Filter>,
    is_given: bool,
    is_ignored: bool,
    /// YAML reads a branch such as `1.10` as the number 1.1, so its name is not known.
    unclear: Vec<String>,
}

impl Filters {
    fn of(filter: Option<&Yaml>) -> Filters {
        let list = |name: &str| filter?.get(name).filter(|it| !it.is_null());
        let only = list("branches");
        let is_ignored = only.is_none();
        let given = only.or_else(|| list("branches-ignore"));
        let items = match given {
            Some(Yaml::Sequence(all)) => all.as_slice(),
            Some(one) => std::slice::from_ref(one),
            None => &[],
        };
        let mut filters = Filters {
            all: Vec::new(),
            is_given: given.is_some(),
            is_ignored,
            unclear: Vec::new(),
        };
        for item in items {
            if let Some(text) = item.as_str() {
                let body = text.strip_prefix('!');
                filters.all.push(Filter {
                    is_out: body.is_some(),
                    text: text.to_owned(),
                    pattern: glob(body.unwrap_or(text)),
                });
            } else if !is_ignored {
                let number = item.as_f64().map(|it| it.to_string());
                let shown = number.unwrap_or_else(|| "a name that is no text".to_owned());
                filters.unclear.push(shown);
            }
        }
        filters
    }

    /// If the filters let a branch in. The last one that matches decides.
    fn admits(&self, branch: &str) -> Can {
        if !self.is_given {
            return Can::YES;
        }
        let is_in = self.all.iter().fold(Can::NO, |is_in, filter| {
            match filter.pattern.matches(branch) {
                Can::YES if filter.is_out => Can::NO,
                Can::YES => Can::YES,
                Can::NO => is_in,
                _ => Can::HIDDEN,
            }
        });
        if self.is_ignored { is_in.not() } else { is_in }
    }

    /// The names that come in, and each filter for which no name was found.
    fn starts(&self, names: &BTreeSet<String>) -> Vec<(String, Option<Can>)> {
        let mut found: Vec<(String, Option<Can>)> = names
            .iter()
            .map(|name| (name.clone(), Some(self.admits(name))))
            .filter(|(_, can)| *can != Some(Can::NO))
            .collect();
        let mut unclear = self.unclear.clone();
        if self.is_ignored {
            if found.is_empty() {
                unclear.push(OTHER.to_owned());
            }
        } else {
            let lets_none = |filter: &&Filter| {
                let is_hit = |name: &String| filter.pattern.matches(name) == Can::YES;
                !filter.is_out && !found.iter().any(|(name, _)| is_hit(name))
            };
            unclear.extend(self.all.iter().filter(lets_none).map(|it| it.text.clone()));
        }
        found.extend(unclear.into_iter().map(|name| (name, None)));
        found
    }
}

/// If a push to this branch passes the filter of the event.
pub(super) fn admits(filter: Option<&Yaml>, branch: &str) -> bool {
    Filters::of(filter).admits(branch) == Can::YES
}

/// Each text below a field.
pub(super) fn texts<'a>(value: &'a Yaml, found: &mut Vec<&'a str>) {
    match value {
        Yaml::String(text) => found.push(text),
        Yaml::Sequence(all) => all.iter().for_each(|one| texts(one, found)),
        Yaml::Mapping(all) => all.values().for_each(|one| texts(one, found)),
        _ => {}
    }
}

/// Each branch that the files name, one for each pattern, and one for all others.
pub(super) fn branches(files: &[&Yaml]) -> BTreeSet<String> {
    let mut names = Names::default();
    for text in files {
        for (_, filter) in events(text) {
            for filter in Filters::of(filter).all {
                names.pattern(filter.pattern);
            }
        }
        let mut found = Vec::new();
        for job in Workflow::of("", text).jobs.values() {
            if let Gate::Read(read) = gate(job) {
                names.condition(&read);
            }
            for key in ["environment", "with", "strategy"] {
                job.get(key)
                    .into_iter()
                    .for_each(|it| texts(it, &mut found));
            }
        }
        for (event, filter) in events(text) {
            if event == "workflow_call"
                && let Some(filter) = filter
            {
                texts(filter, &mut found);
            }
        }
        for text in found {
            if !text.contains("${{") {
                names.text(text);
            }
            for (source, _) in text.split("${{").skip(1).filter_map(closed) {
                if let Some(read) = expr::parse(source, Dialect::GitHub) {
                    names.condition(&read);
                }
            }
        }
    }
    let (mut names, _) = names.made();
    names.extend(OTHERS.iter().chain(&["main"]).map(|one| (*one).to_owned()));
    names
}

/// A file with each workflow of the project that it calls, also through another one.
pub(super) fn reached<'a>(files: &'a Files, path: &str) -> Vec<&'a Yaml> {
    let mut seen = BTreeSet::new();
    let mut waiting = vec![path.to_owned()];
    let mut found = Vec::new();
    while let Some(path) = waiting.pop() {
        if let Some(text) = files.get(&path)
            && seen.insert(path)
        {
            found.push(text);
            waiting.extend(calls(text));
        }
    }
    found
}

fn calls(text: &Yaml) -> Vec<String> {
    let jobs = Workflow::of("", text).jobs;
    let uses = jobs.values().filter_map(|job| job.get("uses")?.as_str());
    uses.filter_map(local).collect()
}

/// If a step starts another workflow that can go to production.
fn starts_a_deploy(job: &Yaml, files: &Files) -> bool {
    let steps = job.get("steps").and_then(Yaml::as_sequence);
    let scripts = steps
        .into_iter()
        .flatten()
        .filter_map(|step| step.get("run")?.as_str());
    let started: Vec<String> = scripts.flat_map(signs::started_workflows).collect();
    started.iter().any(|name| {
        files.iter().any(|(path, text)| {
            let is_it = path.rsplit('/').next() == Some(name)
                || text.get("name").and_then(Yaml::as_str) == Some(name);
            is_it && may_reach_production(text)
        })
    })
}

fn may_reach_production(text: &Yaml) -> bool {
    let jobs = Workflow::of("", text).jobs;
    jobs.values().any(|job| {
        let away = job.get("uses").is_some();
        let goes = environment(job).and_then(Yaml::as_str).is_some_and(|name| {
            name.contains("${{") || is_production(&expr::text(name)) != Can::NO
        });
        away || goes || environment(job).is_none() && commands(job).next().is_some()
    })
}

/// A workflow in which no job names an environment or gives its work away deploys nothing.
fn can_deploy(text: &Yaml) -> bool {
    let jobs = Workflow::of("", text).jobs;
    jobs.values().any(|job| {
        let away = job.get("uses").and_then(Yaml::as_str);
        environment(job).is_some()
            || commands(job).next().is_some()
            || away.is_some_and(|uses| local(uses).is_none())
    })
}

pub(super) fn deploys(project: &Project<'_>, files: &Files) -> Deploys {
    let workflows: Files = files
        .iter()
        .filter(|(path, _)| path.starts_with(WORKFLOWS))
        .map(|(path, text)| (path.clone(), text.clone()))
        .collect();
    let called: BTreeSet<String> = workflows.values().flat_map(calls).collect();
    let mut deploys = Deploys::default();
    for (path, text) in &workflows {
        let reached = reached(&workflows, path);
        let starts_one = |text: &&Yaml| {
            let jobs = Workflow::of("", text).jobs;
            jobs.values().any(|job| starts_a_deploy(job, &workflows))
        };
        if !reached
            .iter()
            .any(|text| can_deploy(text) || starts_one(text))
        {
            continue;
        }
        let mut names = branches(&reached);
        names.extend(project.base_branch.map(str::to_owned));
        let defaults = project.defaults(&names);
        deploys.defaults = deploys.defaults.max(defaults.len());
        let workflow = Workflow::of(path, text);
        let mut together = Together::default();
        for (event, filter) in events(text) {
            if event == "workflow_call" && called.contains(path) {
                continue;
            }
            for (start, let_in, actions) in starts(project, &event, filter, &names) {
                for default in &defaults {
                    let run = Run {
                        event: &event,
                        start: &start,
                        branch: start.branch().unwrap_or(default),
                        head: None,
                        actions: actions.clone(),
                        default,
                    };
                    let is_called = event == "workflow_call";
                    let mut calls = Calls {
                        files: &workflows,
                        seen: BTreeMap::new(),
                    };
                    if !is_called {
                        together.add(&workflow, text, &run, let_in, &calls);
                    }
                    let inputs = if is_called {
                        open_inputs(text)
                    } else {
                        Inputs::new()
                    };
                    for (file, job, can) in workflow.deploys(&run, &inputs, &mut calls, &[]) {
                        deploys.found.push(Deploy {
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
        let mixed = together.found().into_iter();
        deploys.mixed.extend(mixed.map(|one| (path.clone(), one)));
        if let Some(flow) = Flow::of(project) {
            let calls = Calls {
                files: &workflows,
                seen: BTreeMap::new(),
            };
            deploys
                .goes
                .extend(goes(project, flow, &workflow, text, &names, &calls));
        }
    }
    deploys
}

/// Each deploy to a shared place by a push to the work branch or a request from it into a release branch.
fn goes(
    project: &Project<'_>,
    flow: Flow<'_>,
    workflow: &Workflow<'_>,
    text: &Yaml,
    named: &BTreeSet<String>,
    calls: &Calls<'_>,
) -> Vec<Goes> {
    let names = flow.names(named);
    let mut found = Vec::new();
    for (event, filter) in events(text) {
        // With a filter for paths the two runs can be about different files.
        let has_paths = |key: &str| filter.and_then(|it| it.get(key)).is_some();
        let by_paths = if has_paths("paths") || has_paths("paths-ignore") {
            Can::HIDDEN
        } else {
            Can::YES
        };
        for (start, let_in, actions) in starts(project, &event, filter, &names) {
            if !flow.has(&start) {
                continue;
            }
            for default in project.defaults(&names) {
                let run = Run {
                    event: &event,
                    start: &start,
                    branch: start.branch().unwrap_or(flow.work),
                    head: Some(flow.work),
                    actions: actions.clone(),
                    default: &default,
                };
                let held = &mut together::Held::new();
                let places =
                    together::places(workflow, text, &run, &Inputs::new(), calls, (held, &[]));
                for place in places {
                    for (name, _) in shared(&[Value::Text(place.name)]) {
                        found.push(Goes {
                            file: workflow.file.to_owned(),
                            job: place.job.clone(),
                            place: name,
                            start: start.clone(),
                            default: default.clone(),
                            can: let_in.and(place.can).and(by_paths),
                            work: place.work.clone(),
                        });
                    }
                }
            }
        }
    }
    found
}

fn open_inputs(text: &Yaml) -> Inputs {
    filled(text, &Inputs::new())
        .into_keys()
        .map(|name| (name, vec![Value::Hidden]))
        .collect()
}

pub(super) fn starts(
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
    let filters = Filters::of(filter);
    let mut found = Vec::new();
    // A filter for which no name was found starts a run on a branch that is not known.
    let mut add = |kind: fn(String) -> Start, actions: &[String]| {
        for (name, can) in filters.starts(names) {
            let start = kind(name);
            found.push(match can {
                Some(can) => (start, can, actions.to_vec()),
                None => (Start::Unclear(Box::new(start)), Can::YES, actions.to_vec()),
            });
        }
    };
    match event {
        "push" => {
            let is_tags_only =
                (has("tags") || has("tags-ignore")) && !has("branches") && !has("branches-ignore");
            if !is_tags_only {
                add(Start::Push, &[]);
            }
            if has("tags") || has("tags-ignore") {
                found.push((Start::OnPurpose, Can::YES, Vec::new()));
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
            if !types.is_empty() {
                add(Start::Request, &types);
            }
            if is_closed {
                let closed = ["closed".to_owned()];
                add(Start::Closed, &closed);
                add(Start::Merged, &closed);
            }
        }
        "merge_group" => add(Start::Queue, &[]),
        "workflow_run" => {
            // A filter with only release branches is a chain after a run on such a branch.
            let is_narrow = has("branches")
                && filters.unclear.is_empty()
                && filters
                    .all
                    .iter()
                    .all(|one| project.branch(&one.text) == Branch::Release);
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
