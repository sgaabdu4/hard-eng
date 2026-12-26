use crate::git;
use crate::guard;
use crate::install::gitlab;
use crate::jobs;
use serde::de::{DeserializeSeed, Deserializer, EnumAccess, MapAccess, SeqAccess, Visitor};
use std::fmt;
use std::path::Path;
use std::process::ExitCode;
use yaml_serde::{Mapping, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    Forbidden {
        job: String,
        name: String,
        form: &'static str,
    },
    Input {
        job: String,
        what: String,
    },
    Manual {
        job: String,
    },
    Unread {
        what: String,
    },
}

impl fmt::Display for Fault {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::Forbidden { job, name, form } => {
                write!(
                    to,
                    "forbidden-variable: job `{job}` sets `{name}` in {form}. Remove it."
                )
            }
            Fault::Input { job, what } => {
                write!(
                    to,
                    "job-input: job `{job}` {what}. Give the job `needs: []`."
                )
            }
            Fault::Manual { job } => write!(
                to,
                "manual-job: job `{job}` has `when: manual`, so it can be left out. Remove that."
            ),
            Fault::Unread { what } => write!(to, "pipeline-unread: {what}."),
        }
    }
}

const FILE: &str = ".gitlab-ci.yml";
pub(crate) const HOSTS: [&str; 2] = [jobs::CHECK_HOST, jobs::VERIFY_HOST];
/// The largest text, and the most values and text bytes that its aliases may make of it.
const MOST_BYTES: usize = 1 << 20;
const MOST_VALUES: usize = 200_000;
const MOST_TEXT: usize = 1 << 23;
const MOST_DEPTH: usize = 64;

const FORBIDDEN: [&str; 10] = [
    "CI",
    "GITLAB_CI",
    "PATH",
    "HOME",
    "BASH_ENV",
    "ENV",
    "NODE_OPTIONS",
    "XDG_DATA_HOME",
    "TMPDIR",
    "GIT_STRATEGY",
];
const FORBIDDEN_STARTS: [&str; 7] = [
    "HARD_ENG_",
    "GITHUB_",
    "CI_",
    "LD_",
    "SSL_CERT_",
    "BUN_",
    "GIT_",
];

pub(crate) fn is_forbidden(name: &str) -> bool {
    name != "GIT_DEPTH"
        && (FORBIDDEN.contains(&name)
            || FORBIDDEN_STARTS.iter().any(|start| name.starts_with(start)))
}

pub(crate) fn command(root: &Path) -> ExitCode {
    let text = |name: &str| {
        let is_there = git::is_project_file(root, name);
        is_there.then(|| std::fs::read_to_string(root.join(name)).ok())?
    };
    let faults = match text(FILE) {
        Some(own) => {
            let written = text(gitlab::PIPELINE);
            let both = written.and_then(|written| with_included(&own, &written));
            judge(both.as_deref().unwrap_or(&own), &HOSTS)
        }
        None => vec![unread(format!("{FILE} is no file that can be read"))],
    };
    if faults.is_empty() {
        println!("hard-eng pipeline: no fault in what reaches the jobs `check` and `verify`");
        return ExitCode::SUCCESS;
    }
    for fault in faults {
        eprintln!("{fault}");
    }
    ExitCode::FAILURE
}

/// The pipeline of the project with the file of install that it includes, when it includes nothing else.
/// GitLab puts its keys over those of the included file, and joins only mappings.
fn with_included(own: &str, written: &str) -> Option<String> {
    let mut own = parse(own).ok()?;
    let entries = match own.remove("include")? {
        Value::Sequence(entries) => entries,
        entry => vec![entry],
    };
    if entries.is_empty() || !entries.iter().all(gitlab::is_ours) {
        return None;
    }
    let mut both = parse(written).ok()?;
    put_over(&mut both, own);
    yaml_serde::to_string(&both).ok()
}

fn put_over(below: &mut Mapping, above: Mapping) {
    for (key, value) in above {
        match (below.get_mut(&key), value) {
            (Some(Value::Mapping(below)), Value::Mapping(above)) => put_over(below, above),
            (_, value) => {
                below.insert(key, value);
            }
        }
    }
}

/// GitLab takes a key with an empty value as one that is not there.
pub(crate) fn given<'v>(map: &'v Mapping, key: &str) -> Option<&'v Value> {
    map.get(key).filter(|value| !value.is_null())
}

fn unread(what: impl Into<String>) -> Fault {
    Fault::Unread { what: what.into() }
}

/// The faults of what reaches the host jobs of a pipeline file as it is written.
pub fn judge(text: &str, hosts: &[&str]) -> Vec<Fault> {
    judged(text, hosts, &["extends", "run", "trigger"])
}

/// The same for the merged configuration of GitLab, which has applied `extends` and keeps the key.
pub(crate) fn judge_merged(merged_yaml: &str, hosts: &[&str]) -> Vec<Fault> {
    judged(merged_yaml, hosts, &["run", "trigger"])
}

fn judged(merged_yaml: &str, hosts: &[&str], hidden: &[&str]) -> Vec<Fault> {
    let top = match parse(merged_yaml) {
        Ok(top) => top,
        Err(why) => return vec![unread(why)],
    };
    let mut faults = Vec::new();
    if given(&top, "include").is_some() {
        faults.push(unread("`include` is resolved only by GitLab"));
    }
    for host in hosts {
        let mut judged = Judged {
            job: host,
            faults: &mut faults,
        };
        match top.get(*host) {
            Some(Value::Mapping(job)) => judged.judge(job, &top, hidden),
            _ => judged.add(unread(format!("the job `{host}` is not in the pipeline"))),
        }
    }
    faults
}

/// Reads each value that an alias stands for, so a small text cannot grow without end.
struct Bound<'b> {
    values: &'b mut usize,
    text: &'b mut usize,
}

impl Bound<'_> {
    fn take<E: serde::de::Error>(&mut self, bytes: usize) -> Result<(), E> {
        match (self.values.checked_sub(1), self.text.checked_sub(bytes)) {
            (Some(values), Some(text)) => {
                (*self.values, *self.text) = (values, text);
                Ok(())
            }
            _ => Err(E::custom("its aliases make it too large")),
        }
    }

    fn again(&mut self) -> Bound<'_> {
        Bound {
            values: self.values,
            text: self.text,
        }
    }
}

impl<'de> DeserializeSeed<'de> for Bound<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<(), D::Error> {
        from.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Bound<'_> {
    type Value = ();

    fn expecting(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str("a YAML value")
    }

    fn visit_bool<E: serde::de::Error>(mut self, _: bool) -> Result<(), E> {
        self.take(0)
    }

    fn visit_i64<E: serde::de::Error>(mut self, _: i64) -> Result<(), E> {
        self.take(0)
    }

    fn visit_u64<E: serde::de::Error>(mut self, _: u64) -> Result<(), E> {
        self.take(0)
    }

    fn visit_f64<E: serde::de::Error>(mut self, _: f64) -> Result<(), E> {
        self.take(0)
    }

    fn visit_str<E: serde::de::Error>(mut self, text: &str) -> Result<(), E> {
        self.take(text.len())
    }

    fn visit_unit<E: serde::de::Error>(mut self) -> Result<(), E> {
        self.take(0)
    }

    fn visit_seq<A: SeqAccess<'de>>(mut self, mut list: A) -> Result<(), A::Error> {
        self.take(0)?;
        while list.next_element_seed(self.again())?.is_some() {}
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut map: A) -> Result<(), A::Error> {
        self.take(0)?;
        while map.next_key_seed(self.again())?.is_some() {
            map.next_value_seed(self.again())?;
        }
        Ok(())
    }

    /// GitLab alone knows what a tag such as `!reference` stands for.
    fn visit_enum<A: EnumAccess<'de>>(self, tagged: A) -> Result<(), A::Error> {
        let (tag, _) = tagged.variant::<String>()?;
        Err(serde::de::Error::custom(format!("the tag `!{tag}`")))
    }
}

/// The top mapping, with each alias and `<<` key filled in.
fn parse(text: &str) -> Result<Mapping, String> {
    if text.len() > MOST_BYTES {
        return Err("the pipeline is larger than 1 MiB".into());
    }
    let broken = |error: yaml_serde::Error| format!("the YAML cannot be read: {error}");
    let (mut values, mut bytes) = (MOST_VALUES, MOST_TEXT);
    let bound = Bound {
        values: &mut values,
        text: &mut bytes,
    };
    bound
        .deserialize(yaml_serde::Deserializer::from_str(text))
        .map_err(broken)?;
    let mut value: Value = yaml_serde::from_str(text).map_err(broken)?;
    resolve(&mut value, 0)?;
    match value {
        Value::Mapping(top) => Ok(top),
        _ => Err("the pipeline is no mapping".into()),
    }
}

/// Fills in each `<<` key from the inside out, so a source has no `<<` of its own left.
pub(crate) fn resolve(value: &mut Value, depth: usize) -> Result<(), String> {
    if depth > MOST_DEPTH {
        return Err("its values are nested too deep".into());
    }
    match value {
        Value::Sequence(list) => list.iter_mut().try_for_each(|one| resolve(one, depth + 1)),
        Value::Tagged(tagged) => resolve(&mut tagged.value, depth + 1),
        Value::Mapping(map) => {
            map.values_mut()
                .try_for_each(|one| resolve(one, depth + 1))?;
            merge(map)
        }
        _ => Ok(()),
    }
}

fn merge(map: &mut Mapping) -> Result<(), String> {
    let before: Vec<Value> = map
        .keys()
        .take_while(|key| key.as_str() != Some("<<"))
        .cloned()
        .collect();
    let Some(source) = map.remove("<<") else {
        return Ok(());
    };
    let sources = match source {
        Value::Sequence(list) => list,
        one => vec![one],
    };
    for source in sources.into_iter().filter(|source| !source.is_null()) {
        let Value::Mapping(source) = source else {
            return Err("a `<<` key takes a value that is no mapping".into());
        };
        // GitLab's parser lets a later `<<` replace a key; here the stated one would stay.
        if before.iter().any(|key| source.contains_key(key)) {
            return Err("a `<<` key stands after a key that it brings again, and GitLab then takes the merged one. Put `<<` first".into());
        }
        for (key, value) in source {
            map.entry(key).or_insert(value);
        }
    }
    Ok(())
}

/// The items of a list with each list inside it, as GitLab flattens them.
fn flat<'v>(value: Option<&'v Value>, found: &mut Vec<&'v Value>) {
    match value {
        Some(Value::Sequence(list)) => list.iter().for_each(|one| flat(Some(one), found)),
        Some(Value::Null) | None => {}
        Some(one) => found.push(one),
    }
}

fn is_empty_list(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_sequence)
        .is_some_and(Vec::is_empty)
}

/// True for a value of a `GIT_` name that still gets the files of the commit.
fn is_checkout(name: &str, value: &Value) -> bool {
    let allowed: &[&str] = match name {
        "GIT_STRATEGY" => &["clone", "fetch"],
        "GIT_SUBMODULE_STRATEGY" => &["normal", "recursive"],
        _ => return false,
    };
    let value = value.get("value").unwrap_or(value);
    match value {
        Value::Sequence(list) => list.iter().all(|one| is_checkout(name, one)),
        other => other.as_str().is_some_and(|text| allowed.contains(&text)),
    }
}

/// The faults of one host job so far.
struct Judged<'j> {
    job: &'j str,
    faults: &'j mut Vec<Fault>,
}

impl Judged<'_> {
    fn add(&mut self, fault: Fault) {
        if !self.faults.contains(&fault) {
            self.faults.push(fault);
        }
    }

    fn cannot(&mut self, what: &str) {
        let what = format!("job `{}`: {what}", self.job);
        self.add(unread(what));
    }

    fn mapping<'v>(&mut self, value: Option<&'v Value>, what: &str) -> Option<&'v Mapping> {
        match value {
            Some(Value::Mapping(map)) => Some(map),
            Some(Value::Null) | None => None,
            Some(_) => {
                self.cannot(&format!("{what} is no mapping"));
                None
            }
        }
    }

    fn rules<'v>(&mut self, value: Option<&'v Value>) -> Vec<&'v Mapping> {
        let mut items = Vec::new();
        flat(value, &mut items);
        items
            .into_iter()
            .filter_map(|item| self.mapping(Some(item), "a rule"))
            .collect()
    }

    fn set(&mut self, name: &str, form: &'static str) {
        if is_forbidden(name) {
            self.add(Fault::Forbidden {
                job: self.job.to_owned(),
                name: name.to_owned(),
                form,
            });
        }
    }

    /// The names that are the keys of a mapping.
    fn names(&mut self, value: Option<&Value>, form: &'static str) {
        for (name, value) in self.mapping(value, form).into_iter().flatten() {
            match name.as_str() {
                Some(name) if is_checkout(name, value) => {}
                Some(name) => self.set(name, form),
                None => self.cannot(&format!("a name in {form} is no text")),
            }
        }
    }

    fn shell(&mut self, parts: &[Option<&Value>], form: &'static str) {
        let mut lines = Vec::new();
        for part in parts {
            flat(*part, &mut lines);
        }
        let mut text = Vec::new();
        for line in lines {
            match line.as_str() {
                Some(line) => text.push(line),
                None => self.cannot(&format!("a line of {form} is no text")),
            }
        }
        let found = guard::settings(&text.join("\n"));
        for name in &found.names {
            self.set(name, form);
        }
        for what in &found.unread {
            self.cannot(&format!("{what}, in {form}"));
        }
    }

    fn judge(&mut self, job: &Mapping, top: &Mapping, hidden: &[&str]) {
        for key in hidden {
            if given(job, key).is_some() {
                self.cannot(&format!("`{key}` hides what the job runs"));
            }
        }
        let default = self.mapping(top.get("default"), "`default`");
        let shared = |key: &str| default.and_then(|default| given(default, key));
        let effective = |key: &str| {
            given(job, key)
                .or_else(|| shared(key))
                .or_else(|| given(top, key))
        };

        for variables in [
            top.get("variables"),
            shared("variables"),
            job.get("variables"),
        ] {
            self.names(variables, "`variables`");
        }
        let workflow = self.mapping(top.get("workflow"), "`workflow`");
        for rule in self.rules(workflow.and_then(|workflow| workflow.get("rules"))) {
            self.names(rule.get("variables"), "`workflow:rules:variables`");
        }
        let rules = self.rules(job.get("rules"));
        for rule in &rules {
            self.names(rule.get("variables"), "`rules:variables`");
        }
        for (key, form) in [("secrets", "`secrets`"), ("id_tokens", "`id_tokens`")] {
            self.names(shared(key), form);
            self.names(job.get(key), form);
        }
        if !matches!(job.get("parallel"), Some(Value::Number(_))) {
            let parallel = self.mapping(job.get("parallel"), "`parallel`");
            for row in self.rules(parallel.and_then(|parallel| parallel.get("matrix"))) {
                for (name, value) in row {
                    match name.as_str() {
                        Some(name) if is_checkout(name, value) => {}
                        Some(name) => self.set(name, "`parallel:matrix`"),
                        None => self.cannot("a name in `parallel:matrix` is no text"),
                    }
                }
            }
        }

        self.shell(&[effective("before_script"), job.get("script")], "`script`");
        self.shell(&[effective("after_script")], "`after_script`");
        let hooks = self.mapping(effective("hooks"), "`hooks`");
        let hook = hooks.and_then(|hooks| hooks.get("pre_get_sources_script"));
        self.shell(&[hook], "`hooks:pre_get_sources_script`");

        self.input(job, &rules);
        let is_manual = |map: &Mapping| map.get("when").and_then(Value::as_str) == Some("manual");
        if is_manual(job) || rules.iter().any(|rule| is_manual(rule)) {
            let job = self.job.to_owned();
            self.add(Fault::Manual { job });
        }
    }

    /// Refuses artifacts and `dotenv` variables of an earlier job.
    fn input(&mut self, job: &Mapping, rules: &[&Mapping]) {
        let dependencies = job.get("dependencies");
        let mut others = Vec::new();
        flat(dependencies, &mut others);
        let mut needs = vec![job.get("needs")];
        needs.extend(
            rules
                .iter()
                .filter_map(|rule| given(rule, "needs"))
                .map(Some),
        );
        let is_open = needs.into_iter().any(|needs| {
            let mut entries = Vec::new();
            flat(needs, &mut entries);
            let elsewhere = entries
                .iter()
                .filter_map(|entry| entry.as_mapping())
                .any(|entry| {
                    given(entry, "pipeline").is_some() || given(entry, "project").is_some()
                });
            let takes_none = !entries.is_empty()
                && entries
                    .iter()
                    .all(|entry| entry.get("artifacts").and_then(Value::as_bool) == Some(false));
            elsewhere || !(takes_none || is_empty_list(needs) || is_empty_list(dependencies))
        });
        if is_open || !others.is_empty() {
            self.add(Fault::Input {
                job: self.job.to_owned(),
                what: "can take files and variables of an earlier job".into(),
            });
        }
    }
}
