use super::expr::{self, Can, Dialect, Expr, Value, Values, World};
use super::{Deploy, Deploys, GITLAB_FILE, OTHER, Project, Start, is_production};
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::{Mapping, Value as Yaml};

const NOT_JOBS: [&str; 13] = [
    "after_script",
    "before_script",
    "cache",
    "default",
    "image",
    "include",
    "pages",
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

type Variables = BTreeMap<String, Values>;

struct Scene<'a> {
    start: &'a Start,
    default: &'a str,
    variables: &'a Variables,
}

impl World for Scene<'_> {
    fn name(&self, name: &str) -> Values {
        let (push, request) = match self.start {
            Start::Push(branch) => (Some(branch), None),
            Start::Request(branch) => (None, Some(branch)),
            _ => (None, None),
        };
        let or_null = |value: Option<&String>| {
            value.map_or_else(|| vec![Value::Null], |text| expr::text(text))
        };
        match name {
            "CI_COMMIT_BRANCH" => or_null(push),
            "CI_COMMIT_REF_NAME" | "CI_COMMIT_REF_SLUG" => {
                push.map_or_else(|| vec![Value::Free], |branch| expr::text(branch))
            }
            "CI_COMMIT_TAG" => vec![Value::Null],
            "CI_DEFAULT_BRANCH" => expr::text(self.default),
            "CI_MERGE_REQUEST_TARGET_BRANCH_NAME" => or_null(request),
            "CI_PIPELINE_SOURCE" => expr::text(if request.is_some() {
                "merge_request_event"
            } else {
                "push"
            }),
            "CI_COMMIT_REF_PROTECTED" => vec![Value::Hidden],
            "CI" | "GITLAB_CI" => expr::text("true"),
            _ if name.starts_with("CI_MERGE_REQUEST_") && request.is_none() => vec![Value::Null],
            "CI_MERGE_REQUEST_ID" | "CI_MERGE_REQUEST_IID" => vec![Value::Truthy],
            _ => match self.variables.get(name) {
                Some(values) => values.clone(),
                None if name.starts_with("CI_") => vec![Value::Free],
                None => vec![Value::Hidden],
            },
        }
    }

    fn call(&self, _: &str) -> Option<Can> {
        None
    }
}

/// The jobs and the settings of the pipeline with the files of the project that it includes.
struct Pipeline {
    fields: Mapping,
    is_whole: bool,
}

fn included(value: &Yaml) -> Vec<Option<String>> {
    match value {
        Yaml::Sequence(all) => all.iter().flat_map(included).collect(),
        Yaml::String(path) if !path.contains("://") => vec![Some(path.clone())],
        Yaml::Mapping(fields) => {
            let is_plain = fields.get("rules").is_none();
            let path = fields.get("local").and_then(Yaml::as_str);
            vec![path.filter(|_| is_plain).map(str::to_owned)]
        }
        _ => vec![None],
    }
}

pub(super) fn includes(text: &Yaml) -> Vec<String> {
    let paths = text.get("include").map(included).unwrap_or_default();
    let plain = |path: String| path.trim_start_matches('/').to_owned();
    paths.into_iter().flatten().map(plain).collect()
}

impl Pipeline {
    fn of(project: &Project<'_>, text: &Yaml, depth: usize) -> Pipeline {
        let mut whole = Pipeline {
            fields: Mapping::new(),
            is_whole: true,
        };
        for path in text.get("include").map(included).unwrap_or_default() {
            let read = path.as_deref().map(|path| path.trim_start_matches('/'));
            let read = read.and_then(|path| project.texts.get(path));
            match read.map(|text| super::yaml(text)) {
                Some(Ok(text)) if depth < DEEPEST => {
                    let inner = Pipeline::of(project, &text, depth + 1);
                    whole.is_whole &= inner.is_whole;
                    whole.fields = over(whole.fields, &inner.fields);
                }
                _ => whole.is_whole = false,
            }
        }
        if let Some(own) = text.as_mapping() {
            whole.fields = over(whole.fields, own);
        }
        whole
    }

    /// The job with all that its templates give it. The flag tells that each template was found.
    fn job(&self, own: &Mapping, depth: usize) -> (Mapping, bool) {
        let names = match own.get("extends") {
            Some(Yaml::String(name)) => vec![name.as_str()],
            Some(Yaml::Sequence(all)) => all.iter().filter_map(Yaml::as_str).collect(),
            _ => Vec::new(),
        };
        let mut job = Mapping::new();
        let mut is_whole = true;
        for name in names {
            match self.fields.get(name).and_then(Yaml::as_mapping) {
                Some(template) if depth < DEEPEST => {
                    let (inner, all) = self.job(template, depth + 1);
                    is_whole &= all;
                    job = over(job, &inner);
                }
                _ => is_whole = false,
            }
        }
        (over(job, own), is_whole)
    }

    /// The items of a list with each `!reference` in its place. `None` when one is not found.
    fn list(&self, value: &Yaml, depth: usize) -> Option<Vec<Yaml>> {
        match value {
            Yaml::Sequence(all) => {
                let mut items = Vec::new();
                for item in all {
                    match item {
                        Yaml::Tagged(_) | Yaml::Sequence(_) => {
                            items.extend(self.list(item, depth)?);
                        }
                        other => items.push(other.clone()),
                    }
                }
                Some(items)
            }
            Yaml::Tagged(tagged) if depth < DEEPEST && tagged.tag == "reference" => {
                let mut path = tagged.value.as_sequence()?.iter();
                let mut place = self.fields.get(path.next()?.as_str()?)?;
                for key in path {
                    place = place.get(key.as_str()?)?;
                }
                self.list(place, depth + 1)
            }
            _ => None,
        }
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

fn read_variables(value: Option<&Yaml>, into: &mut Variables) {
    for (name, value) in value.and_then(Yaml::as_mapping).into_iter().flatten() {
        let Some(name) = name.as_str() else { continue };
        let value = match value {
            Yaml::Mapping(fields) => fields.get("value").unwrap_or(&Yaml::Null),
            other => other,
        };
        let values = match value {
            Yaml::String(text) if text.contains('$') => vec![Value::Hidden],
            Yaml::String(text) => expr::text(text),
            Yaml::Bool(is_true) => expr::text(&is_true.to_string()),
            Yaml::Number(number) => expr::text(&number.to_string()),
            _ => vec![Value::Hidden],
        };
        into.insert(name.to_owned(), values);
    }
}

fn holds(source: &str, scene: &Scene<'_>) -> Can {
    expr::parse(source, Dialect::GitLab)
        .map_or(Can::HIDDEN, |read| Can::of(&expr::worked(&read, scene)))
}

/// One way through a list of rules: if it is taken, and the variables that it sets.
type Way = (Can, Variables);

/// The host takes the first rule that matches.
fn ways(rules: &[Yaml], scene: &Scene<'_>) -> Vec<Way> {
    let mut found = Vec::new();
    let mut open = Can::YES;
    for rule in rules {
        let Some(fields) = rule.as_mapping() else {
            found.push((open.and(Can::HIDDEN), scene.variables.clone()));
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
            found.push((open.and(hit), variables));
        }
        open = open.and(hit.not());
        if open == Can::NO {
            break;
        }
    }
    found
}

fn any(ways: &[Way]) -> Can {
    ways.iter().fold(Can::NO, |all, (can, _)| all.or(*can))
}

/// The answer of `only` or `except` for one kind of pipeline.
fn listed(value: &Yaml, scene: &Scene<'_>) -> Can {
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
                .map(|name| is_ref(name, scene.start))
                .fold(Can::NO, Can::or)
        })
    };
    let Some(fields) = value.as_mapping() else {
        return refs(value);
    };
    let mut all = fields.get("refs").map_or(Can::YES, refs);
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

fn is_ref(name: &str, start: &Start) -> Can {
    let name = name.split_once('@').map_or(name, |(name, _)| name);
    let yes = |answer: bool| if answer { Can::YES } else { Can::NO };
    let Start::Push(branch) = start else {
        return yes(name == "merge_requests" && matches!(start, Start::Request(_)));
    };
    if matches!(name, "branches" | "pushes") {
        return Can::YES;
    }
    if KINDS.contains(&name) || name == "web" {
        return Can::NO;
    }
    if name.starts_with('/') {
        let source = format!("$CI_COMMIT_BRANCH =~ {name}");
        let none = Variables::new();
        let scene = Scene {
            start,
            default: "",
            variables: &none,
        };
        return holds(&source, &scene);
    }
    yes(name == branch)
}

/// The words of a text with its variables filled in.
fn written(text: &str, scene: &Scene<'_>) -> Values {
    let mut made = vec![String::new()];
    let mut has_unknown = false;
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('$') {
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let (name, left) = match after.strip_prefix('{').and_then(|it| it.split_once('}')) {
            Some((name, left)) => (name, left),
            None => {
                let end = after.find(|c| !is_name(c)).unwrap_or(after.len());
                (
                    after.get(..end).unwrap_or_default(),
                    after.get(end..).unwrap_or_default(),
                )
            }
        };
        let words: Vec<String> = scene
            .name(name)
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
        rest = left;
    }
    made.iter_mut().for_each(|text| text.push_str(rest));
    if has_unknown
        && !made
            .iter()
            .all(|text| text.contains(|c: char| c.is_alphabetic()))
    {
        return vec![Value::Hidden];
    }
    made.into_iter().map(Value::Text).collect()
}

struct Job {
    fields: Mapping,
    is_whole: bool,
}

impl Job {
    /// The ways in which a pipeline holds this job.
    fn ways(&self, pipeline: &Pipeline, scene: &Scene<'_>) -> Vec<Way> {
        let mut variables = scene.variables.clone();
        read_variables(self.fields.get("variables"), &mut variables);
        let scene = &Scene {
            variables: &variables,
            ..*scene
        };
        let has = |name: &str| self.fields.get(name).filter(|it| !it.is_null());
        let mut found = if let Some(rules) = has("rules") {
            match pipeline.list(rules, 0) {
                Some(rules) => ways(&rules, scene),
                None => vec![(Can::HIDDEN, variables.clone())],
            }
        } else {
            let is_push = matches!(scene.start, Start::Push(_));
            let only = has("only").map_or(if is_push { Can::YES } else { Can::NO }, |only| {
                listed(only, scene)
            });
            let except = has("except").map_or(Can::NO, |except| listed(except, scene));
            vec![(only.and(except.not()), variables.clone())]
        };
        let is_limited = has("rules").is_some() || has("only").is_some();
        if !self.is_whole && !is_limited {
            found.iter_mut().for_each(|(can, _)| *can = Can::HIDDEN);
        }
        found
    }

    fn environment(&self, scene: &Scene<'_>) -> Values {
        let (name, action) = match self.fields.get("environment") {
            Some(Yaml::Mapping(fields)) => (fields.get("name"), fields.get("action")),
            name => (name, None),
        };
        let is_other = action
            .and_then(Yaml::as_str)
            .is_some_and(|action| NO_DEPLOY.contains(&action));
        match name {
            Some(Yaml::String(name)) if !is_other => written(name, scene),
            _ => Values::new(),
        }
    }

    /// The jobs that have to be in the pipeline too.
    fn needs(&self) -> Vec<String> {
        let Some(Yaml::Sequence(all)) = self.fields.get("needs") else {
            return Vec::new();
        };
        all.iter()
            .filter_map(|need| match need {
                Yaml::String(name) => Some(name.clone()),
                Yaml::Mapping(fields) => {
                    let is_free = ["project", "pipeline"]
                        .iter()
                        .any(|it| fields.contains_key(*it))
                        || fields.get("optional").and_then(Yaml::as_bool) == Some(true);
                    let name = fields.get("job").and_then(Yaml::as_str);
                    name.filter(|_| !is_free).map(str::to_owned)
                }
                _ => None,
            })
            .collect()
    }
}

fn branches(jobs: &BTreeMap<String, Job>, pipeline: &Pipeline) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = [OTHER, "main"].map(str::to_owned).into();
    let mut sources = Vec::new();
    let mut lists = Vec::new();
    let workflow = pipeline.fields.get("workflow").and_then(Yaml::as_mapping);
    for fields in jobs.values().map(|job| &job.fields).chain(workflow) {
        let rules = fields.get("rules").and_then(|it| pipeline.list(it, 0));
        for rule in rules.into_iter().flatten() {
            sources.extend(rule.get("if").and_then(Yaml::as_str).map(str::to_owned));
        }
        for key in ["only", "except"] {
            let Some(value) = fields.get(key) else {
                continue;
            };
            match value.get("refs").unwrap_or(value) {
                Yaml::String(one) => lists.push(one.clone()),
                Yaml::Sequence(all) => {
                    lists.extend(all.iter().filter_map(Yaml::as_str).map(str::to_owned));
                }
                _ => {}
            }
            if let Some(Yaml::Sequence(all)) = value.get("variables") {
                sources.extend(all.iter().filter_map(Yaml::as_str).map(str::to_owned));
            }
        }
    }
    let read: Vec<Expr> = sources
        .iter()
        .filter_map(|source| expr::parse(source, Dialect::GitLab))
        .collect();
    for expr in &read {
        let mut texts = Vec::new();
        expr.texts(&mut texts);
        lists.extend(texts.into_iter().map(str::to_owned));
        lists.extend(expr.patterns().into_iter().filter_map(of_pattern));
    }
    let is_name = |name: &String| {
        !KINDS.contains(&name.as_str())
            && !matches!(
                name.as_str(),
                "web" | "push" | "merge_request_event" | "true" | "false"
            )
            && name.len() < 100
            && name.starts_with(char::is_alphabetic)
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || "._/-".contains(c))
    };
    let patterns: Vec<String> = lists
        .iter()
        .filter_map(|it| of_pattern(it.strip_prefix('/')?.strip_suffix('/')?))
        .collect();
    names.extend(lists.into_iter().chain(patterns).filter(is_name));
    names
}

/// A branch that a plain pattern such as `^release/.*$` lets in.
fn of_pattern(body: &str) -> Option<String> {
    let body = body.strip_prefix('^')?;
    let is_plain = |c: char| c.is_alphanumeric() || "_/-\\".contains(c);
    let end = body.find(|c| !is_plain(c)).unwrap_or(body.len());
    let name = body.get(..end)?.replace('\\', "");
    Some(match name.as_bytes().last()? {
        b'/' | b'-' => format!("{name}x"),
        _ => name,
    })
}

pub(super) fn deploys(project: &Project<'_>, text: &Yaml) -> Deploys {
    let pipeline = Pipeline::of(project, text, 0);
    let jobs: BTreeMap<String, Job> = pipeline
        .fields
        .iter()
        .filter_map(|(name, own)| Some((name.as_str()?, own.as_mapping()?)))
        .filter(|(name, _)| !name.starts_with('.') && !NOT_JOBS.contains(name))
        .map(|(name, own)| {
            let (fields, is_found) = pipeline.job(own, 0);
            let is_whole = is_found || fields.get("extends").is_none();
            (name.to_owned(), Job { fields, is_whole })
        })
        .collect();
    let mut names = branches(&jobs, &pipeline);
    names.extend(project.base_branch.map(str::to_owned));
    let defaults = project.defaults(&names);
    let mut global = Variables::new();
    read_variables(pipeline.fields.get("variables"), &mut global);
    let rules = pipeline
        .fields
        .get("workflow")
        .and_then(|it| it.get("rules"))
        .filter(|it| !it.is_null());
    let mut found = Vec::new();
    let starts = names
        .iter()
        .flat_map(|name| [Start::Push(name.clone()), Start::Request(name.clone())]);
    for start in starts {
        for default in &defaults {
            let scene = Scene {
                start: &start,
                default,
                variables: &global,
            };
            let lines = match rules {
                None => vec![(Can::YES, global.clone())],
                Some(rules) => match pipeline.list(rules, 0) {
                    Some(rules) => ways(&rules, &scene),
                    None => vec![(Can::HIDDEN, global.clone())],
                },
            };
            for (created, variables) in lines {
                if created == Can::NO {
                    continue;
                }
                let scene = Scene {
                    variables: &variables,
                    ..scene
                };
                let held: BTreeMap<&str, Vec<Way>> = jobs
                    .iter()
                    .map(|(name, job)| (name.as_str(), job.ways(&pipeline, &scene)))
                    .collect();
                for (name, job) in &jobs {
                    // The host makes no pipeline when a job needs one that the pipeline does not hold.
                    let needed = job
                        .needs()
                        .iter()
                        .filter_map(|need| held.get(need.as_str()))
                        .fold(Can::YES, |all, ways| all.and(any(ways)));
                    let goes = held
                        .get(name.as_str())
                        .into_iter()
                        .flatten()
                        .map(|(can, variables)| {
                            let scene = Scene { variables, ..scene };
                            can.and(is_production(&job.environment(&scene)))
                        })
                        .fold(Can::NO, Can::or);
                    found.push(Deploy {
                        file: GITLAB_FILE.to_owned(),
                        job: name.clone(),
                        start: start.clone(),
                        default: default.clone(),
                        can: created.and(needed).and(goes),
                    });
                }
            }
        }
    }
    Deploys {
        found,
        defaults: defaults.len(),
    }
}
