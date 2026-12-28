//! The environments of a Cloudflare Worker in its `wrangler` file. A site for tests with the database of production writes into live data.

use super::text::{domain, is_placeholder, words};
use super::{Found, SHARED};
use crate::plain::{Object, one_line};
use crate::schema_step;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const FILES: [&str; 3] = ["wrangler.json", "wrangler.jsonc", "wrangler.toml"];
const LIVE: [&str; 3] = ["live", "prod", "production"];
/// Words of the name of an environment that is never the live one.
const TESTS: [&str; 23] = [
    "acceptance",
    "ci",
    "demo",
    "dev",
    "develop",
    "development",
    "e2e",
    "integration",
    "local",
    "non",
    "nonprod",
    "pre",
    "preprod",
    "preview",
    "qa",
    "sandbox",
    "stage",
    "staging",
    "stg",
    "test",
    "testing",
    "tst",
    "uat",
];
const BACKENDS: [&str; 2] = ["appwrite", "supabase"];
/// How the name of a setting ends that holds the id of a database inside a project.
const INSIDE: [&str; 7] = [
    "database",
    "databaseid",
    "databasename",
    "db",
    "dbid",
    "dbname",
    "tablesdbid",
];
const IDS: [&str; 3] = ["project", "projectid", "projectref"];
/// Each binding of a database with the name of its id.
const BINDINGS: [(&str, &str); 2] = [("d1_databases", "database_id"), ("hyperdrive", "id")];

fn has(name: &str, list: &[&str]) -> bool {
    words(name).iter().any(|word| {
        let plain = word.trim_end_matches(|sign: char| sign.is_ascii_digit());
        list.contains(&plain) || list.contains(&word.as_str())
    })
}

fn is_test(name: &str) -> bool {
    has(name, &TESTS)
}

fn backend(name: &str) -> Option<&'static str> {
    let joined = words(name).concat();
    BACKENDS.into_iter().find(|one| joined.contains(one))
}

/// What a block names beside the id of a project. One id can stand on two servers, and one project can hold a database for each environment.
#[derive(Default)]
struct Beside {
    server: Option<String>,
    databases: BTreeSet<String>,
}

impl Beside {
    fn of(vars: &Object, backend: &str) -> Beside {
        let texts = || {
            let texts = vars
                .iter()
                .filter_map(|(name, value)| Some((words(name).concat(), value.as_str()?.trim())));
            texts.filter(|(_, text)| is_filled(text))
        };
        // The address of a sign-in or of a redirect is not the one of the server.
        let host = |end: &str| {
            let end = format!("{backend}{end}");
            let (_, text) = texts().find(|(name, _)| name.ends_with(&end))?;
            let address = url::Url::parse(text).ok()?;
            address.host_str().map(str::to_lowercase)
        };
        let databases = texts().filter(|(name, _)| INSIDE.iter().any(|end| name.ends_with(end)));
        Beside {
            server: host("endpoint").or_else(|| host("url")),
            databases: databases.map(|(_, text)| text.to_owned()).collect(),
        }
    }

    fn is_apart(&self, other: &Beside) -> bool {
        let has_both = !self.databases.is_empty() && !other.databases.is_empty();
        has_both && self.databases.is_disjoint(&other.databases)
            || matches!((&self.server, &other.server), (Some(one), Some(two)) if one != two)
    }
}

/// An id that somebody or the pipeline still fills in names no database.
fn is_filled(text: &str) -> bool {
    let is_open = |sign: &str| text.contains(sign);
    !text.is_empty()
        && !is_placeholder(text)
        && !["$", "%", "{{", "@@"].into_iter().any(is_open)
        && !text.starts_with("__")
}

/// The ids of Cloudflare are 32 hex digits, and one of zeros alone is an example.
fn is_id(text: &str) -> bool {
    let digits: Vec<char> = text.chars().filter(|sign| *sign != '-').collect();
    digits.len() == 32
        && digits.iter().all(char::is_ascii_hexdigit)
        && digits.iter().any(|digit| Some(digit) != digits.first())
}

type Databases = BTreeMap<(&'static str, String), (String, Beside)>;

/// Each database that a block names, with the setting that names it.
fn databases(block: &Object) -> Databases {
    let mut all = Databases::new();
    let empty = Object::new();
    let vars = block
        .get("vars")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    for (name, value) in vars {
        let Some(text) = value.as_str().map(str::trim).filter(|text| is_filled(text)) else {
            continue;
        };
        let place = format!("vars.{name}");
        let address = url::Url::parse(text).ok();
        // A public picture is read by everybody and changes nothing.
        let is_public = |url: &url::Url| url.path().starts_with("/storage/v1/object/public/");
        if address.as_ref().is_some_and(is_public) {
            continue;
        }
        let host = address
            .as_ref()
            .and_then(url::Url::host_str)
            .unwrap_or(text);
        if let Some(host) = domain(host).filter(|host| host.ends_with(".supabase.co")) {
            all.insert(("host", host), (place, Beside::default()));
        } else if let Some(backend) = backend(name)
            && IDS.iter().any(|id| words(name).concat().ends_with(id))
        {
            all.insert(
                (backend, text.to_owned()),
                (place, Beside::of(vars, backend)),
            );
        }
    }
    for (binding, id) in BINDINGS {
        let list = block.get(binding).and_then(Value::as_array);
        for held in list.into_iter().flatten() {
            let text = held.get(id).and_then(Value::as_str).map(str::trim);
            if let Some(text) = text.filter(|text| is_id(text)) {
                let name = held.get("binding").and_then(Value::as_str);
                let place = format!("{binding}.{}", name.unwrap_or(id));
                all.insert((binding, text.to_owned()), (place, Beside::default()));
            }
        }
    }
    all
}

/// If the block answers at an address that is not named after a test. The domain itself and the path say nothing.
fn has_route(block: &Object) -> bool {
    let routes = block.get("routes").and_then(Value::as_array);
    let routes = routes.into_iter().flatten().chain(block.get("route"));
    let mut patterns = routes.filter_map(|route| route.get("pattern").unwrap_or(route).as_str());
    patterns.any(|pattern| {
        let host = pattern.rsplit("://").next().unwrap_or(pattern);
        let host = host.split('/').next().unwrap_or(host);
        !host.rsplit('.').skip(2).any(is_test)
    })
}

pub(super) fn judge(path: &str, text: &str, found: &mut Vec<Found>) {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    if !FILES.contains(&name) {
        return;
    }
    // A file that cannot be read is said by wrangler itself, and nothing is known of it here.
    let Ok(top) = schema_step::settings(name, text) else {
        return;
    };
    let environments = top.get("env").and_then(Value::as_object);
    let blocks = environments.into_iter().flatten();
    let blocks = blocks.filter_map(|(name, block)| Some((name, block.as_object()?)));
    let (tests, others): (Vec<_>, Vec<_>) = blocks.partition(|(name, _)| is_test(name));
    let mut live: Vec<(String, Databases)> = others
        .iter()
        .filter(|(name, _)| has(name, &LIVE))
        .map(|(name, block)| (format!("env.{name}"), databases(block)))
        .collect();
    let name = top.get("name").and_then(Value::as_str).unwrap_or_default();
    // The top level of a file of Pages is production, and that file has no routes.
    let is_live = has_route(&top) || top.contains_key("pages_build_output_dir");
    if live.is_empty() && is_live && !is_test(name) {
        live.push(("the top level".to_owned(), databases(&top)));
    }
    for (name, block) in tests {
        for (database, (setting, beside)) in databases(block) {
            let shared = live.iter().find(|(_, held)| {
                let other = held.get(&database);
                other.is_some_and(|(_, other)| !beside.is_apart(other))
            });
            if let Some((place, _)) = shared {
                let why = format!(
                    "gives env.{name} the same database as {place}, which is production, so a test there changes live data. Next step: give env.{name} a project or database of its own"
                );
                let key = one_line(&format!("env.{name}.{setting}"));
                found.push(Found {
                    // Another form of the file or another name of the live block is no new fault.
                    same: format!("{folder} has a test site on live data"),
                    ..Found::new(SHARED, path, &one_line(&why), key)
                });
            }
        }
    }
}
