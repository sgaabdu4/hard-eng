//! The environments of a Cloudflare Worker in its `wrangler` file. A site for tests with the database of production writes into live data.

use super::text::{domain, words};
use super::{Found, SHARED};
use crate::plain::Object;
use crate::schema_step;
use serde_json::Value;
use std::collections::BTreeMap;

const FILES: [&str; 3] = ["wrangler.json", "wrangler.jsonc", "wrangler.toml"];
const LIVE: [&str; 3] = ["live", "prod", "production"];
/// Words of the name of an environment that is never the live one.
const TESTS: [&str; 13] = [
    "demo",
    "dev",
    "develop",
    "development",
    "integration",
    "preview",
    "qa",
    "sandbox",
    "stage",
    "staging",
    "test",
    "testing",
    "uat",
];
const BACKENDS: [&str; 2] = ["appwrite", "supabase"];
const IDS: [&str; 2] = ["projectid", "projectref"];
/// Each binding of a database with the name of its id.
const BINDINGS: [(&str, &str); 2] = [("d1_databases", "database_id"), ("hyperdrive", "id")];

fn has(name: &str, list: &[&str]) -> bool {
    words(name).iter().any(|word| list.contains(&word.as_str()))
}

fn is_test(name: &str) -> bool {
    has(name, &TESTS)
}

fn backend(name: &str) -> Option<&'static str> {
    let joined = words(name).concat();
    BACKENDS.into_iter().find(|one| joined.contains(one))
}

/// The address of the server that the block names beside a project id. One id can stand on two servers.
fn server(vars: &Object, backend: &str) -> Option<String> {
    let mut named = vars.iter().filter(|(name, _)| {
        let joined = words(name).concat();
        joined.contains(backend) && (joined.ends_with("endpoint") || joined.ends_with("url"))
    });
    let address = url::Url::parse(named.next()?.1.as_str()?.trim()).ok()?;
    address.host_str().map(str::to_lowercase)
}

/// Each database that a block names, with the setting that names it.
fn databases(block: &Object) -> BTreeMap<(&'static str, String), (String, Option<String>)> {
    let mut all = BTreeMap::new();
    let empty = Object::new();
    let vars = block
        .get("vars")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    for (name, value) in vars {
        let Some(text) = value
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
        else {
            continue;
        };
        let place = format!("vars.{name}");
        let address = url::Url::parse(text).ok();
        let host = address
            .as_ref()
            .and_then(url::Url::host_str)
            .unwrap_or(text);
        if let Some(host) = domain(host).filter(|host| host.ends_with(".supabase.co")) {
            all.insert(("host", host), (place, None));
        } else if let Some(backend) = backend(name)
            && IDS.iter().any(|id| words(name).concat().ends_with(id))
        {
            all.insert((backend, text.to_owned()), (place, server(vars, backend)));
        }
    }
    for (binding, id) in BINDINGS {
        let list = block.get(binding).and_then(Value::as_array);
        for held in list.into_iter().flatten() {
            if let Some(text) = held.get(id).and_then(Value::as_str) {
                let name = held.get("binding").and_then(Value::as_str);
                let place = format!("{binding}.{}", name.unwrap_or(id));
                all.insert((binding, text.to_owned()), (place, None));
            }
        }
    }
    all
}

fn has_route(block: &Object) -> bool {
    let routes = block.get("routes").and_then(Value::as_array);
    routes.is_some_and(|routes| !routes.is_empty()) || block.contains_key("route")
}

pub(super) fn judge(path: &str, text: &str, found: &mut Vec<Found>) {
    let name = path.rsplit('/').next().unwrap_or(path);
    if !FILES.contains(&name) {
        return;
    }
    // A file that cannot be read is said by wrangler itself, and nothing is known of it here.
    let Ok(top) = schema_step::settings(name, text) else {
        return;
    };
    let environments = top.get("env").and_then(Value::as_object);
    let blocks: Vec<(&String, &Object)> = environments
        .into_iter()
        .flatten()
        .filter_map(|(name, block)| Some((name, block.as_object()?)))
        .collect();
    let named = blocks
        .iter()
        .find(|(name, _)| has(name, &LIVE) && !is_test(name));
    let is_top_live = || {
        let name = top.get("name").and_then(Value::as_str).unwrap_or_default();
        has_route(&top) && !is_test(name)
    };
    let (place, live) = match named {
        Some((name, block)) => (format!("env.{name}"), *block),
        None if is_top_live() => ("the top level".to_owned(), &top),
        None => return,
    };
    let live = databases(live);
    for (name, block) in blocks.iter().filter(|(name, _)| is_test(name)) {
        for (database, (setting, server)) in databases(block) {
            let is_shared = live
                .get(&database)
                .is_some_and(|(_, other)| server.is_none() || other.is_none() || server == *other);
            if is_shared {
                let why = format!(
                    "gives env.{name} the same database as {place}, which is production, so a test there changes live data. Next step: give env.{name} a project or database of its own"
                );
                found.push(Found::new(
                    SHARED,
                    path,
                    &why,
                    format!("env.{name}.{setting}"),
                ));
            }
        }
    }
}
