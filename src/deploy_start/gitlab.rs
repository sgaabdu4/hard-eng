use super::expr::{self, Can, Dialect, Expr, Pattern, Value, Values, World};
use super::github::known;
use super::names::Names;
use super::repeats::{Flow, Goes, shared};
use super::signs;
use super::{Branch, Deploy, Deploys, GITLAB_FILE, OTHERS, Project, Start, is_production};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use yaml_serde::{Mapping, Value as Yaml};

const NOT_JOBS: [&str; 12] = [
    "after_script",
    "before_script",
    "cache",
    "default",
    "image",
    "include",
    "services",
    "spec",
    "stages",
    "types",
    "variables",
    "workflow",
];
/// What a job does with an environment when it deploys nothing.
const NO_DEPLOY: [&str; 4] = ["access", "prepare", "stop", "verify"];
/// Words of `only` and `except` that name a kind of pipeline and no branch.
const KINDS: [&str; 11] = [
    "api",
    "branches",
    "chat",
    "external",
    "external_pull_requests",
    "merge_requests",
    "pipelines",
    "pushes",
    "schedules",
    "tags",
    "triggers",
];
const DEEPEST: usize = 11;
/// The host takes in no more files.
const MOST_FILES: usize = 150;
/// Folders of the host's own files in which no file has rules for the whole pipeline.
const ONLY_JOBS: [&str; 2] = ["Jobs/", "Security/"];

#[derive(Debug, Clone)]
enum Variable {
    Known(Values),
    /// A text that names other variables.
    Made(String),
}

type Variables = BTreeMap<String, Variable>;

/// Each condition is read one time.
#[derive(Default)]
struct Read(RefCell<BTreeMap<String, Rc<Option<Expr>>>>);

impl Read {
    fn of(&self, source: &str) -> Rc<Option<Expr>> {
        let mut all = self.0.borrow_mut();
        if let Some(read) = all.get(source) {
            return Rc::clone(read);
        }
        let read = Rc::new(expr::parse(source, Dialect::GitLab));
        all.insert(source.to_owned(), Rc::clone(&read));
        read
    }
}

struct Scene<'a> {
    start: &'a Start,
    default: &'a str,
    variables: &'a Variables,
    /// The branches that a request can come from. One from a release branch brings no new work.
    sources: &'a Values,
    read: &'a Read,
}

impl World for Scene<'_> {
    fn name(&self, name: &str) -> Values {
        let is_unclear = matches!(self.start, Start::Unclear(_));
        let start = match self.start {
            Start::Unclear(start) => start,
            start => start,
        };
        let branch = |name: Option<&String>| match name {
            None => vec![Value::Absent],
            Some(_) if is_unclear => vec![Value::Hidden],
            Some(name) => expr::text(name),
        };
        let (push, request) = match start {
            Start::Push(branch) => (Some(branch), None),
            Start::Request(branch) => (None, Some(branch)),
            _ => (None, None),
        };
        let is_request = request.is_some();
        match name {
            "CI_COMMIT_BRANCH" => branch(push),
            "CI_COMMIT_REF_NAME" if is_request => self.sources.clone(),
            "CI_MERGE_REQUEST_SOURCE_BRANCH_NAME" if is_request => self.sources.clone(),
            "CI_COMMIT_REF_NAME" => branch(push),
            "CI_COMMIT_REF_SLUG" => {
                let names = if is_request {
                    self.sources.clone()
                } else {
                    branch(push)
                };
                names.into_iter().map(slug).collect()
            }
            "CI_COMMIT_TAG" => vec![Value::Absent],
            "CI_DEFAULT_BRANCH" => expr::text(self.default),
            "CI_MERGE_REQUEST_TARGET_BRANCH_NAME" => branch(request),
            "CI_PIPELINE_SOURCE" => expr::text(if is_request {
                "merge_request_event"
            } else {
                "push"
            }),
            "CI_COMMIT_REF_PROTECTED" => vec![Value::Hidden],
            "CI" | "GITLAB_CI" => expr::text("true"),
            _ if name.starts_with("CI_MERGE_REQUEST_") && !is_request => vec![Value::Absent],
            "CI_MERGE_REQUEST_ID" | "CI_MERGE_REQUEST_IID" => vec![Value::Truthy],
            _ => match self.variables.get(name) {
                Some(Variable::Known(values)) => values.clone(),
                None if name.starts_with("CI_") => vec![Value::Free],
                Some(Variable::Made(_)) | None => vec![Value::Hidden],
            },
        }
    }

    fn call(&self, _: &str) -> Option<Can> {
        None
    }
}

fn slug(name: Value) -> Value {
    match name {
        Value::Text(text) => {
            let plain = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
            Value::Text(text.to_lowercase().chars().map(plain).collect())
        }
        other => other,
    }
}

/// The jobs and the settings of the pipeline with the files of the project that it includes.
#[derive(Default)]
struct Pipeline {
    fields: Mapping,
    /// What it takes in from a place that is not read.
    apart: BTreeSet<String>,
    /// If one of those can hold rules for the whole pipeline.
    has_foreign_rules: bool,
    files: usize,
}

/// One entry of `include`: its name for a person, and its path when it is a file that is always taken in.
struct Include {
    shown: String,
    path: Option<String>,
}

fn included(value: &Yaml) -> Vec<Include> {
    let plain = |path: &str| path.trim_start_matches('/').to_owned();
    match value {
        Yaml::Null => Vec::new(),
        Yaml::Sequence(all) => all.iter().flat_map(included).collect(),
        Yaml::String(path) => vec![Include {
            shown: path.clone(),
            path: (!path.contains("://")).then(|| plain(path)),
        }],
        Yaml::Mapping(fields) => {
            let text = |name: &str| fields.get(name).and_then(Yaml::as_str);
            let place = ["local", "project", "template", "component", "remote"];
            let shown = place.iter().find_map(|name| text(name));
            let is_always = fields.get("rules").is_none_or(Yaml::is_null);
            vec![Include {
                shown: shown.unwrap_or("an entry of `include`").to_owned(),
                path: text("local").filter(|_| is_always).map(plain),
            }]
        }
        _ => vec![Include {
            shown: "an entry of `include`".to_owned(),
            path: None,
        }],
    }
}

pub(super) fn includes(text: &Yaml) -> Vec<String> {
    let all = text.get("include").map(included).unwrap_or_default();
    all.into_iter().filter_map(|one| one.path).collect()
}

impl Pipeline {
    fn of(project: &Project<'_>, text: &Yaml) -> Pipeline {
        let mut whole = Pipeline::default();
        whole.fields = whole.taken(project, text, &mut Vec::new());
        whole
    }

    fn taken(&mut self, project: &Project<'_>, text: &Yaml, above: &mut Vec<String>) -> Mapping {
        let mut fields = Mapping::new();
        for include in text.get("include").map(included).unwrap_or_default() {
            let path = include.path.filter(|path| !above.contains(path));
            let read = path
                .filter(|_| self.files < MOST_FILES)
                .and_then(|path| Some((super::yaml(project.texts.get(&path)?).ok()?, path)));
            if let Some((text, path)) = read {
                self.files += 1;
                above.push(path);
                let inner = self.taken(project, &text, above);
                above.pop();
                fields = over(fields, &inner);
            } else {
                self.has_foreign_rules |= !ONLY_JOBS.iter().any(|it| include.shown.starts_with(it));
                self.apart.insert(include.shown);
            }
        }
        match text.as_mapping() {
            Some(own) => over(fields, own),
            None => fields,
        }
    }

    /// The job with all that its templates give it. The names are those of templates that were not found.
    fn job(&self, own: &Mapping, above: &mut Vec<String>) -> (Mapping, BTreeSet<String>) {
        let names = match own.get("extends") {
            Some(Yaml::String(name)) => vec![name.as_str()],
            Some(Yaml::Sequence(all)) => all.iter().filter_map(Yaml::as_str).collect(),
            _ => Vec::new(),
        };
        let mut job = Mapping::new();
        let mut missing = BTreeSet::new();
        for name in names {
            let template = self.fields.get(name).and_then(Yaml::as_mapping);
            // The host refuses a template that extends itself.
            let is_open = above.len() < DEEPEST && !above.iter().any(|it| it == name);
            if let Some(template) = template.filter(|_| is_open) {
                above.push(name.to_owned());
                let (inner, others) = self.job(template, above);
                above.pop();
                missing.extend(others);
                job = over(job, &inner);
            } else {
                missing.insert(name.to_owned());
            }
        }
        (over(job, own), missing)
    }

    /// The value with a `!reference` followed. `None` when its place is not found.
    fn value(&self, value: &Yaml, depth: usize) -> Option<Yaml> {
        let Yaml::Tagged(tagged) = value else {
            return Some(value.clone());
        };
        if tagged.tag != "reference" || depth >= DEEPEST {
            return None;
        }
        let mut path = tagged.value.as_sequence()?.iter();
        let mut place = self.fields.get(path.next()?.as_str()?)?;
        for key in path {
            place = place.get(key.as_str()?)?;
        }
        self.value(place, depth + 1)
    }

    /// The items of a list with each `!reference` in its place. `None` when one is not found.
    fn list(&self, value: &Yaml, depth: usize) -> Option<Vec<Yaml>> {
        let Yaml::Sequence(all) = self.value(value, 0)? else {
            return None;
        };
        let mut items = Vec::new();
        for item in all {
            match self.value(&item, 0)? {
                Yaml::Sequence(_) if depth >= DEEPEST => return None,
                inner @ Yaml::Sequence(_) => items.extend(self.list(&inner, depth + 1)?),
                other => items.push(other),
            }
        }
        Some(items)
    }
}

/// Later fields win, and mappings are joined at each depth.
fn over(mut under: Mapping, upper: &Mapping) -> Mapping {
    for (key, value) in upper {
        let joined = match (under.remove(key), value) {
            (Some(Yaml::Mapping(old)), Yaml::Mapping(new)) => Yaml::Mapping(over(old, new)),
            _ => value.clone(),
        };
        under.insert(key.clone(), joined);
    }
    under
}

fn plain(value: &Yaml) -> Option<String> {
    match value {
        Yaml::String(text) => Some(text.clone()),
        Yaml::Bool(is_true) => Some(is_true.to_string()),
        Yaml::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn read_variables(value: Option<&Yaml>, into: &mut Variables) {
    for (name, value) in value.and_then(Yaml::as_mapping).into_iter().flatten() {
        let Some(name) = name.as_str() else { continue };
        let value = match value {
            Yaml::Mapping(fields) => fields.get("value").unwrap_or(&Yaml::Null),
            other => other,
        };
        let read = match plain(value) {
            Some(text) if text.contains('$') => Variable::Made(text),
            Some(text) => Variable::Known(expr::text(&text)),
            None => Variable::Known(vec![Value::Hidden]),
        };
        into.insert(name.to_owned(), read);
    }
}

fn holds(source: &str, scene: &Scene<'_>) -> Can {
    match scene.read.of(source).as_ref() {
        Some(read) => Can::of(&expr::worked(read, scene)),
        None => Can::HIDDEN,
    }
}

/// One way through a list of rules: if it is taken, and what it sets.
#[derive(Clone)]
struct Way {
    can: Can,
    variables: Variables,
    /// The jobs that this way needs in place of those of the job.
    needs: Option<Needs>,
}

impl Way {
    fn of(can: Can, variables: &Variables) -> Way {
        Way {
            can,
            variables: variables.clone(),
            needs: None,
        }
    }
}

/// The host takes the first rule that matches.
fn ways(rules: &[Yaml], pipeline: &Pipeline, scene: &Scene<'_>) -> Vec<Way> {
    let mut found = Vec::new();
    let mut open = Can::YES;
    for rule in rules {
        let Some(fields) = rule.as_mapping() else {
            found.push(Way::of(open.and(Can::HIDDEN), scene.variables));
            continue;
        };
        let mut hit = match fields.get("if") {
            None => Can::YES,
            Some(Yaml::String(source)) => holds(source, scene),
            Some(_) => Can::HIDDEN,
        };
        if fields.contains_key("changes") || fields.contains_key("exists") {
            hit = hit.and(Can::FREE);
        }
        if fields.get("when").and_then(Yaml::as_str) != Some("never") {
            let mut variables = scene.variables.clone();
            read_variables(fields.get("variables"), &mut variables);
            let needs = fields.get("needs").filter(|it| !it.is_null());
            found.push(Way {
                needs: needs.map(|needs| Needs::of(needs, pipeline)),
                ..Way::of(open.and(hit), &variables)
            });
        }
        open = open.and(hit.not());
        if open == Can::NO {
            break;
        }
    }
    found
}

fn any(ways: &[Way]) -> Can {
    ways.iter().fold(Can::NO, |all, way| all.or(way.can))
}

/// The answer of `only` or `except` for one kind of pipeline. A mapping without `refs` has those of the host.
fn listed(value: &Yaml, usual: Can, scene: &Scene<'_>) -> Can {
    let texts = |value: &Yaml| match value {
        Yaml::String(one) => Some(vec![one.clone()]),
        Yaml::Sequence(all) => all
            .iter()
            .map(|one| one.as_str().map(str::to_owned))
            .collect(),
        _ => None,
    };
    let refs = |value: &Yaml| {
        texts(value).map_or(Can::HIDDEN, |all| {
            all.iter()
                .map(|name| is_ref(name, scene))
                .fold(Can::NO, Can::or)
        })
    };
    let Some(fields) = value.as_mapping() else {
        return refs(value);
    };
    let mut all = fields.get("refs").map_or(usual, refs);
    if let Some(conditions) = fields.get("variables") {
        all = all.and(texts(conditions).map_or(Can::HIDDEN, |sources| {
            sources
                .iter()
                .map(|source| holds(source, scene))
                .fold(Can::NO, Can::or)
        }));
    }
    if fields.contains_key("changes") {
        all = all.and(Can::FREE);
    }
    if fields.contains_key("kubernetes") {
        all = all.and(Can::HIDDEN);
    }
    all
}

/// A name of `only` without the project that can stand after it.
fn without_project(name: &str) -> &str {
    let found = if name.starts_with('/') {
        name.match_indices('@')
            .find_map(|(at, _)| name.get(..at).filter(|it| Pattern::read(it).is_some()))
    } else {
        name.split_once('@').map(|(name, _)| name)
    };
    found.unwrap_or(name)
}

fn is_ref(name: &str, scene: &Scene<'_>) -> Can {
    let name = without_project(name);
    let yes = |answer: bool| if answer { Can::YES } else { Can::NO };
    let start = match scene.start {
        Start::Unclear(start) => start,
        start => start,
    };
    if !matches!(start, Start::Push(_)) {
        return yes(name == "merge_requests" && matches!(start, Start::Request(_)));
    }
    if matches!(name, "branches" | "pushes") {
        return Can::YES;
    }
    if KINDS.contains(&name) || name == "web" {
        return Can::NO;
    }
    let sign = if name.starts_with('/') {
        format!("$CI_COMMIT_BRANCH =~ {name}")
    } else {
        format!("$CI_COMMIT_BRANCH == \"{name}\"")
    };
    holds(&sign, scene)
}

/// The words of a text with its variables filled in, also those in the text of another variable.
fn written(text: &str, scene: &Scene<'_>, depth: usize) -> Values {
    if !text.contains('$') {
        return expr::text(text);
    }
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('$') {
        pieces.push(expr::text(before));
        if let Some(left) = after.strip_prefix('$') {
            pieces.push(expr::text("$"));
            rest = left;
            continue;
        }
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let (name, left) = match after.strip_prefix('{').and_then(|it| it.split_once('}')) {
            Some(both) => both,
            None => {
                let end = after.find(|c| !is_name(c)).unwrap_or(after.len());
                after.split_at_checked(end).unwrap_or((after, ""))
            }
        };
        pieces.push(match scene.variables.get(name) {
            Some(Variable::Made(inner)) if depth < DEEPEST => written(inner, scene, depth + 1),
            _ => scene.name(name),
        });
        rest = left;
    }
    pieces.push(expr::text(rest));
    pieces.retain(|piece| *piece != expr::text(""));
    match pieces.as_slice() {
        [one] => one.clone(),
        all => expr::pieced(all),
    }
}

/// The jobs that have to be in the pipeline too.
#[derive(Clone)]
struct Needs {
    names: Vec<String>,
    is_whole: bool,
}

impl Needs {
    fn of(value: &Yaml, pipeline: &Pipeline) -> Needs {
        let Some(all) = pipeline.list(value, 0) else {
            return Needs {
                names: Vec::new(),
                is_whole: false,
            };
        };
        let name = |need: &Yaml| match need {
            Yaml::Mapping(fields) => {
                let is_free = ["project", "pipeline"]
                    .iter()
                    .any(|it| fields.contains_key(*it))
                    || fields.get("optional").and_then(Yaml::as_bool) == Some(true);
                fields.get("job").filter(|_| !is_free).and_then(plain)
            }
            other => plain(other),
        };
        Needs {
            names: all.iter().filter_map(name).collect(),
            is_whole: true,
        }
    }
}

/// What the job states for the time when a pipeline holds it.
enum Limit {
    Rules(Option<Vec<Yaml>>),
    Lists {
        only: Option<Yaml>,
        except: Option<Yaml>,
    },
}

struct Job {
    fields: Mapping,
    missing: BTreeSet<String>,
    limit: Limit,
    needs: Option<Needs>,
}

impl Job {
    fn of(own: &Mapping, pipeline: &Pipeline) -> Job {
        let (fields, missing) = pipeline.job(own, &mut Vec::new());
        let has = |name: &str| fields.get(name).filter(|it| !it.is_null());
        let limit = match has("rules") {
            Some(rules) => Limit::Rules(pipeline.list(rules, 0)),
            None => Limit::Lists {
                only: has("only").and_then(|it| pipeline.value(it, 0)),
                except: has("except").and_then(|it| pipeline.value(it, 0)),
            },
        };
        let needs = has("needs").map(|needs| Needs::of(needs, pipeline));
        Job {
            missing,
            limit,
            needs,
            fields,
        }
    }

    /// The ways in which a pipeline holds this job.
    fn ways(&self, pipeline: &Pipeline, rules: Can, scene: &Scene<'_>) -> Vec<Way> {
        let taken = self
            .fields
            .get("inherit")
            .and_then(|it| it.get("variables"));
        let mut variables = match taken {
            Some(Yaml::Bool(false)) => Variables::new(),
            Some(Yaml::Sequence(names)) => {
                let mut kept = scene.variables.clone();
                kept.retain(|name, _| names.iter().any(|it| it.as_str() == Some(name)));
                kept
            }
            _ => scene.variables.clone(),
        };
        read_variables(self.fields.get("variables"), &mut variables);
        let scene = &Scene {
            variables: &variables,
            ..*scene
        };
        let (mut found, is_limited) = match &self.limit {
            Limit::Rules(Some(rules)) => (ways(rules, pipeline, scene), true),
            Limit::Rules(None) => (vec![Way::of(Can::HIDDEN, &variables)], true),
            Limit::Lists { only, except } => {
                let is_push = match scene.start {
                    Start::Unclear(start) => matches!(**start, Start::Push(_)),
                    start => matches!(start, Start::Push(_)),
                };
                let usual = if is_push { Can::YES } else { Can::NO };
                // With rules for the whole pipeline the host does not keep requests out.
                let free = usual.or(rules);
                let can = only.as_ref().map_or(free, |it| listed(it, usual, scene));
                let out = except.as_ref();
                let out = out.map_or(Can::NO, |it| listed(it, Can::YES, scene));
                (
                    vec![Way::of(can.and(out.not()), &variables)],
                    only.is_some(),
                )
            }
        };
        if !self.missing.is_empty() && !is_limited {
            found.iter_mut().for_each(|way| way.can = Can::HIDDEN);
        }
        found
    }

    /// The variables that `parallel: matrix` sets.
    fn matrix(&self, into: &mut Variables) {
        let matrix = self.fields.get("parallel").and_then(|it| it.get("matrix"));
        let mut all: BTreeMap<&str, Values> = BTreeMap::new();
        for (name, value) in matrix
            .and_then(Yaml::as_sequence)
            .into_iter()
            .flatten()
            .filter_map(Yaml::as_mapping)
            .flatten()
        {
            let Some(name) = name.as_str() else { continue };
            let values = match value {
                Yaml::Sequence(all) => all.as_slice(),
                one => std::slice::from_ref(one),
            };
            let read = values.iter().map(|one| match plain(one) {
                Some(text) if !text.contains('$') => Value::Text(text),
                _ => Value::Hidden,
            });
            all.entry(name).or_default().extend(read);
        }
        for (name, values) in all {
            into.insert(name.to_owned(), Variable::Known(values));
        }
    }

    /// If the job names an environment that it can deploy to.
    fn deploys(&self, pipeline: &Pipeline) -> bool {
        let environment = self.fields.get("environment").filter(|it| !it.is_null());
        environment.is_some_and(|it| {
            let action = pipeline
                .value(it, 0)
                .and_then(|it| it.get("action")?.as_str().map(str::to_owned));
            action.is_none_or(|action| !NO_DEPLOY.contains(&action.as_str()))
        })
    }

    fn lines(&self) -> Vec<&str> {
        let mut lines = Vec::new();
        let keys = ["before_script", "script"];
        let texts = keys.iter().filter_map(|key| self.fields.get(key));
        texts.for_each(|it| super::github::texts(it, &mut lines));
        lines
    }

    /// How a job that names no environment goes to production by its own words.
    fn by_command(&self) -> Option<(signs::Live, bool)> {
        if self
            .fields
            .get("environment")
            .is_some_and(|it| !it.is_null())
        {
            return None;
        }
        let lines = self.lines();
        lines.into_iter().filter_map(signs::to_production).max()
    }

    /// If the job brings something to its environment, which can also only hold the secrets of a test.
    fn brings(&self, name: &str) -> Can {
        let lines = self.lines();
        let stage = self.fields.get("stage").and_then(Yaml::as_str);
        if signs::is_name(name)
            || stage.is_some_and(signs::is_name)
            || lines.into_iter().any(signs::is_script)
        {
            Can::YES
        } else {
            Can::HIDDEN
        }
    }

    fn environment(&self, pipeline: &Pipeline, scene: &Scene<'_>) -> Values {
        let hidden = || vec![Value::Hidden];
        let Some(value) = self.fields.get("environment") else {
            return Values::new();
        };
        let name = match pipeline.value(value, 0) {
            Some(Yaml::Mapping(fields)) => match fields.get("name") {
                Some(name) => pipeline.value(name, 0),
                None => return Values::new(),
            },
            other => other,
        };
        let Some(name) = name.as_ref().and_then(plain) else {
            return hidden();
        };
        let mut variables = scene.variables.clone();
        self.matrix(&mut variables);
        let scene = Scene {
            variables: &variables,
            ..*scene
        };
        written(&name, &scene, 0)
    }
}

/// Each branch that these jobs and the rules of the whole pipeline name.
fn branches(jobs: &[&Job], pipeline: &Pipeline, read: &Read) -> (BTreeSet<String>, Vec<String>) {
    let mut names = Names::default();
    let mut sources = Vec::new();
    let mut variables = Variables::new();
    let workflow = pipeline.fields.get("workflow");
    let workflow = workflow.and_then(|it| pipeline.list(it.get("rules")?, 0));
    read_variables(pipeline.fields.get("variables"), &mut variables);
    let mut rules = workflow.unwrap_or_default();
    for job in jobs {
        let mut own = Variables::new();
        read_variables(job.fields.get("variables"), &mut own);
        job.matrix(&mut own);
        for (name, value) in own {
            variables.insert(format!("{name} {}", variables.len()), value);
        }
        match &job.limit {
            Limit::Rules(all) => rules.extend(all.iter().flatten().cloned()),
            Limit::Lists { only, except } => {
                for value in only.iter().chain(except) {
                    let texts = |value: Option<&Yaml>| -> Vec<String> {
                        match value {
                            Some(Yaml::String(one)) => vec![one.clone()],
                            Some(Yaml::Sequence(all)) => all.iter().filter_map(plain).collect(),
                            _ => Vec::new(),
                        }
                    };
                    let refs = texts(value.get("refs").or(Some(value)));
                    for name in refs.iter().map(|it| without_project(it)) {
                        if !KINDS.contains(&name) && name != "web" {
                            names.text(name);
                        }
                    }
                    sources.extend(texts(value.get("variables")));
                }
            }
        }
    }
    for rule in &rules {
        sources.extend(rule.get("if").and_then(Yaml::as_str).map(str::to_owned));
        let mut own = Variables::new();
        read_variables(rule.get("variables"), &mut own);
        for (name, value) in own {
            variables.insert(format!("{name} {}", variables.len()), value);
        }
    }
    for source in &sources {
        if let Some(read) = read.of(source).as_ref() {
            names.condition(read);
        }
    }
    for variable in variables.values() {
        if let Variable::Known(values) = variable {
            for value in values {
                if let Value::Text(text) = value {
                    names.text(text);
                }
            }
        }
    }
    let (mut names, unclear) = names.made();
    names.extend(OTHERS.iter().chain(&["main"]).map(|one| (*one).to_owned()));
    (names, unclear)
}

pub(super) fn deploys(project: &Project<'_>, text: &Yaml) -> Deploys {
    let pipeline = Pipeline::of(project, text);
    let read = Read::default();
    let mut deploys = Deploys::default();
    let mut apart = pipeline.apart.clone();
    let jobs: BTreeMap<String, Job> = pipeline
        .fields
        .iter()
        .filter_map(|(name, own)| Some((plain(name)?, own.as_mapping()?)))
        .filter(|(name, _)| !name.starts_with('.') && !NOT_JOBS.contains(&name.as_str()))
        .map(|(name, own)| (name, Job::of(own, &pipeline)))
        .collect();
    for job in jobs.values() {
        if job.fields.get("environment").is_none() {
            apart.extend(job.missing.iter().cloned());
        }
        let started = job.fields.get("trigger").and_then(|it| it.get("include"));
        apart.extend(
            started
                .map(included)
                .into_iter()
                .flatten()
                .map(|it| it.shown),
        );
    }
    if !apart.is_empty() {
        deploys.apart.insert(GITLAB_FILE.to_owned(), apart);
    }
    let going: Vec<(&String, &Job)> = jobs
        .iter()
        .filter(|(_, it)| it.deploys(&pipeline) || it.by_command().is_some())
        .collect();
    if going.is_empty() {
        return deploys;
    }
    let mut asked: Vec<&Job> = going.iter().map(|(_, job)| *job).collect();
    let needed: BTreeSet<&String> = asked
        .iter()
        .filter_map(|job| job.needs.as_ref())
        .flat_map(|needs| &needs.names)
        .collect();
    asked.extend(needed.into_iter().filter_map(|name| jobs.get(name)));
    let (mut names, unclear) = branches(&asked, &pipeline, &read);
    names.extend(project.base_branch.map(str::to_owned));
    let defaults = project.defaults(&names);
    deploys.defaults = defaults.len();
    let sources: Values = names
        .iter()
        .filter(|name| project.branch(name) != Branch::Release)
        .map(|name| Value::Text(name.clone()))
        .collect();
    let mut global = Variables::new();
    read_variables(pipeline.fields.get("variables"), &mut global);
    let rules = pipeline
        .fields
        .get("workflow")
        .and_then(|it| it.get("rules"))
        .filter(|it| !it.is_null());
    let both = |name: &String| [Start::Push(name.clone()), Start::Request(name.clone())];
    let hidden = unclear.iter().flat_map(both);
    let starts = names
        .iter()
        .flat_map(both)
        .chain(hidden.map(|start| Start::Unclear(Box::new(start))));
    let limits = match rules {
        Some(_) => Can::YES,
        None if pipeline.has_foreign_rules => Can::HIDDEN,
        None => Can::NO,
    };
    let reached = |start: &Start,
                   default: &str,
                   sources: &Values,
                   goes_to: &mut dyn FnMut(&str, &Values, Can)| {
        let scene = Scene {
            start,
            default,
            variables: &global,
            sources,
            read: &read,
        };
        let lines = match rules {
            None if pipeline.has_foreign_rules => vec![Way::of(Can::HIDDEN, &global)],
            None => vec![Way::of(Can::YES, &global)],
            Some(rules) => match pipeline.list(rules, 0) {
                Some(rules) => ways(&rules, &pipeline, &scene),
                None => vec![Way::of(Can::HIDDEN, &global)],
            },
        };
        for line in lines.iter().filter(|line| line.can != Can::NO) {
            let scene = Scene {
                variables: &line.variables,
                ..scene
            };
            let held = |job: &Job| job.ways(&pipeline, limits, &scene);
            let mut seen: BTreeMap<&str, Can> = BTreeMap::new();
            for (name, job) in &going {
                for way in held(job) {
                    let own = Scene {
                        variables: &way.variables,
                        ..scene
                    };
                    let mut can = way.can;
                    // The host makes no pipeline when a job needs one that the pipeline does not hold.
                    if let Some(needs) = way.needs.as_ref().or(job.needs.as_ref())
                        && can != Can::NO
                    {
                        for need in &needs.names {
                            let Some((need, other)) = jobs.get_key_value(need) else {
                                continue;
                            };
                            let is_held = seen.entry(need).or_insert_with(|| any(&held(other)));
                            can = can.and(*is_held);
                        }
                        if !needs.is_whole {
                            can = can.and(Can::HIDDEN);
                        }
                    }
                    goes_to(name, &job.environment(&pipeline, &own), line.can.and(can));
                }
            }
        }
    };
    for start in starts {
        for default in &defaults {
            reached(&start, default, &sources, &mut |job, names, can| {
                let by_command = jobs.get(job).and_then(Job::by_command);
                let goes = by_command.map_or_else(
                    || is_production(names),
                    |(live, is_sure)| known(live, is_sure, &start),
                );
                deploys.found.push(Deploy {
                    file: GITLAB_FILE.to_owned(),
                    job: job.to_owned(),
                    start: start.clone(),
                    default: default.clone(),
                    can: can.and(goes),
                });
            });
        }
    }
    if let Some(flow) = Flow::of(project) {
        let sources = expr::text(flow.work);
        let starts = flow.names(&names);
        for start in starts.iter().flat_map(both).filter(|it| flow.has(it)) {
            for default in &defaults {
                reached(&start, default, &sources, &mut |job, names, can| {
                    let brings = jobs.get(job).map_or(Can::HIDDEN, |own| own.brings(job));
                    for (place, is_there) in shared(names) {
                        deploys.goes.push(Goes {
                            file: GITLAB_FILE.to_owned(),
                            job: job.to_owned(),
                            place,
                            start: start.clone(),
                            default: default.clone(),
                            can: can.and(is_there).and(brings),
                            // One pipeline holds each job one time.
                            work: job.to_owned(),
                        });
                    }
                });
            }
        }
    }
    deploys
}
