//! `hard-eng drift`: the tables and buckets of a live Appwrite project beside its config file. It only reads.
//! A push of the Appwrite CLI ends well when it left a removed column or a changed type as it was.

mod compare;
mod live;

use crate::environments::is_here;
use crate::git;
use crate::plain::{self, Object, one_line};
use crate::schema_step;
use crate::stack::find::{APPWRITE, is_own, split};
use compare::Stated;
pub(crate) use compare::{Difference, Kind};
use live::Server;
use serde_json::Value;
use std::path::Path;
use std::process::ExitCode;

pub(crate) const USAGE: &str = "drift [--root <dir>] [--config <file>] [--project <id>] [--endpoint <url>] [--strict] (key with read rights in APPWRITE_API_KEY)";
const KEY: &str = "APPWRITE_API_KEY";
const SHOWN: usize = 20;
/// What a config file can hold beside tables and buckets.
const OTHERS: [&str; 7] = [
    "analytics",
    "functions",
    "messages",
    "sites",
    "teams",
    "topics",
    "webhooks",
];

#[derive(Default)]
struct Asked<'a> {
    root: Option<&'a str>,
    config: Option<&'a str>,
    project: Option<&'a str>,
    endpoint: Option<&'a str>,
    is_strict: bool,
}

fn asked<'a>(words: &[&'a str]) -> Result<Asked<'a>, String> {
    let mut asked = Asked::default();
    let mut words = words.iter();
    while let Some(&flag) = words.next() {
        let slot = match flag {
            "--strict" => {
                asked.is_strict = true;
                continue;
            }
            "--root" => &mut asked.root,
            "--config" => &mut asked.config,
            "--project" => &mut asked.project,
            "--endpoint" => &mut asked.endpoint,
            _ => return Err(format!("{} is not a flag of drift", one_line(flag))),
        };
        let value = words.next().filter(|value| !value.is_empty());
        let value = value.ok_or_else(|| format!("{flag} has no value"))?;
        if slot.replace(value).is_some() {
            return Err(format!("{flag} is given twice"));
        }
    }
    Ok(asked)
}

/// The one config file of the project.
fn found(root: &Path) -> Result<String, String> {
    let files = git::tree_files(root, ".").map_err(|error| error.0)?;
    let is_config = |path: &&String| is_own(path) && schema_step::is_config(split(path).1);
    let all: Vec<&String> = files.iter().filter(is_config).collect();
    match all[..] {
        [one] => Ok(one.clone()),
        [] => Err(format!(
            "there is no {} in this project",
            APPWRITE.join(" or ")
        )),
        _ => Err(format!(
            "the project has more than one config file: {}. Next step: name one with --config",
            plain::first_of(&all, SHOWN)
        )),
    }
}

/// The address with `/v1` and no `/` after it. A key goes over an open line only to this machine.
fn endpoint(text: &str) -> Result<(String, bool), String> {
    let wrong = || "the endpoint is no address such as https://<host>/v1".to_owned();
    let url = url::Url::parse(text).map_err(|_| wrong())?;
    let host = url.host_str().ok_or_else(wrong)?;
    let is_local = is_here(host);
    if url.scheme() != "https" && !(is_local && url.scheme() == "http") {
        return Err("the endpoint is not https, and the key would be open to read".into());
    }
    if !url.username().is_empty() || url.password().is_some() || url.query().is_some() {
        return Err(wrong());
    }
    Ok((text.trim_end_matches('/').to_owned(), is_local))
}

fn is_id(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
}

/// The kinds of things that were compared, and what differs.
type Compared = (Vec<&'static str>, Vec<Difference>);

fn compared(server: &Server, file: &Object) -> Result<Compared, String> {
    let stated = Stated::of(file)?;
    let live = server.held(&stated)?;
    Ok((stated.kinds(), compare::compare(&stated, &live)?))
}

/// What a server on this machine lacks of the config file, for `hard-eng stack` after its push.
pub(crate) fn local(
    root: &Path,
    config: &str,
    project: &str,
    (address, key): (&str, &str),
) -> Result<Vec<Difference>, String> {
    let file = schema_step::config_now(root, config)?;
    let server = Server::new(&format!("{address}/v1"), true, project, key);
    Ok(compared(&server, &file)?.1)
}

pub(crate) fn told(differences: &[&Difference]) -> String {
    let lines: Vec<String> = differences
        .iter()
        .map(|one| format!("  {}\n", one_line(&one.said)))
        .collect();
    plain::first_lines(&lines, SHOWN)
}

/// The words of the answer, and if live is what the file states.
fn run(asked: &Asked<'_>) -> Result<(String, bool), String> {
    let root = Path::new(asked.root.unwrap_or("."));
    let config = asked
        .config
        .map_or_else(|| found(root), |it| Ok(it.to_owned()))?;
    let file = schema_step::config_now(root, &config)?;
    let text = |name: &str| file.get(name).and_then(Value::as_str);
    let project = asked.project.or_else(|| text("projectId"));
    let project = project
        .filter(|id| !id.is_empty() && is_id(id))
        .ok_or_else(|| format!("{config} names no projectId. Next step: give it with --project"))?;
    let address = asked.endpoint.or_else(|| text("endpoint"));
    let address = address
        .ok_or_else(|| format!("{config} names no endpoint. Next step: give it with --endpoint"))?;
    let (address, is_local) = endpoint(address)?;
    let key = std::env::var(KEY).unwrap_or_default();
    if key.trim().is_empty() {
        return Err(format!(
            "{KEY} is empty. Next step: make a key that can only read, with the scopes {}",
            live::SCOPES
        ));
    }
    let server = Server::new(&address, is_local, project, key.trim());
    let (kinds, all) = compared(&server, &file)?;
    if kinds.is_empty() {
        return Err(format!("{config} states no tables and no buckets"));
    }
    let (more, wrong): (Vec<&Difference>, Vec<&Difference>) =
        all.iter().partition(|one| one.kind == Kind::More);
    let config = one_line(&config);
    let place = format!("the project {project} at {}", one_line(&address));
    let is_same = wrong.is_empty() && (more.is_empty() || !asked.is_strict);
    let mut said = if wrong.is_empty() {
        format!("{place} holds the {} of {config}\n", kinds.join(", "))
    } else {
        format!("{place} differs from {config}:\n{}", told(&wrong))
    };
    if !more.is_empty() {
        said += &format!(
            "It holds more than the file, so a removal waits there or somebody made it by hand:\n{}",
            told(&more)
        );
    }
    let left: Vec<&str> = OTHERS
        .into_iter()
        .filter(|name| file.contains_key(*name))
        .collect();
    if !left.is_empty() {
        said += &format!("Not compared: {}\n", left.join(", "));
    }
    Ok((said.replace(key.trim(), "[hidden]"), is_same))
}

/// Ends with 0 when live is as stated, with 1 when it differs and with 2 when that is not known.
pub(crate) fn command(words: &[&str]) -> ExitCode {
    let asked = match asked(words) {
        Ok(asked) => asked,
        Err(problem) => {
            eprintln!("hard-eng: {problem}\nusage: hard-eng {USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(&asked) {
        Ok((said, true)) => {
            print!("hard-eng drift: {said}");
            ExitCode::SUCCESS
        }
        Ok((said, false)) => {
            eprint!("hard-eng drift: {said}");
            ExitCode::FAILURE
        }
        Err(problem) => {
            eprintln!("hard-eng drift: not known: {}", one_line(&problem));
            ExitCode::from(2)
        }
    }
}
