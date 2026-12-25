//! What the settings files say beside each other: the same names, the same kinds, and nothing of production in another one.
use super::text::{self, Address, Key};
use super::tracker;
use super::values::{leaves, named, names_host};
use super::{Files, Found, MISSING, PRODUCTION, SHARED, TYPE, path_of};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The names of settings that tell one environment from another.
const APART: [&str; 25] = [
    "anonkey",
    "apiurl",
    "appid",
    "appurl",
    "baseurl",
    "callbackurl",
    "domain",
    "frontendurl",
    "hostname",
    "measurementid",
    "origin",
    "phonenumberid",
    "projectid",
    "projectref",
    "publishablekey",
    "redirecturi",
    "redirecturl",
    "siteid",
    "sitekey",
    "siteurl",
    "supabaseurl",
    "vapidpublickey",
    "wabaid",
    "webhookurl",
    "weburl",
];
const WORKER: &str = "workername";
/// One service can have one address for all environments, when an id beside it tells them apart.
const SERVICES: [&str; 3] = ["apiurl", "baseurl", "endpoint"];
const IDS: [&str; 5] = ["accountid", "appid", "projectid", "projectref", "tenantid"];
/// Each project gets a host of its own below these.
const OWN_HOSTS: [&str; 9] = [
    ".firebaseapp.com",
    ".fly.dev",
    ".netlify.app",
    ".pages.dev",
    ".run.app",
    ".supabase.co",
    ".vercel.app",
    ".web.app",
    ".workers.dev",
];

/// The values that stand at one place of each environment. A list gives each of its entries.
type Beside<'v> = BTreeMap<&'v str, Vec<&'v Value>>;

pub(super) fn names(files: &Files, found: &mut Vec<Found>) {
    if files.len() > 1 {
        let tops = files.iter().map(|(name, top)| (name.as_str(), vec![top]));
        beside(&Vec::new(), &tops.collect(), found);
    }
}

fn beside(key: &Key, all: &Beside<'_>, found: &mut Vec<Found>) {
    let kinds: BTreeMap<&str, BTreeSet<&str>> = all
        .iter()
        .map(|(name, values)| (*name, values.iter().map(|it| text::kind(it)).collect()))
        .collect();
    let mut known: BTreeSet<&str> = kinds.values().flatten().copied().collect();
    let has_null = known.remove("null");
    let holds_more = known.contains("a list") || known.contains("an object");
    if known.len() > 1 || has_null && holds_more {
        let each: Vec<String> = kinds
            .iter()
            .map(|(name, kinds)| {
                let kinds: Vec<&str> = kinds.iter().copied().collect();
                format!("{name} {}", kinds.join(" and "))
            })
            .collect();
        let place = if all.contains_key(PRODUCTION) {
            PRODUCTION
        } else {
            all.keys().next().copied().unwrap_or(PRODUCTION)
        };
        let why = format!(
            "has another kind of value in another environment ({})",
            each.join(", ")
        );
        found.push(Found::new(TYPE, &path_of(place), &why, text::shown(key)));
        return;
    }
    if known.contains("a list") {
        let mut inner = key.clone();
        inner.push("[]".to_owned());
        let entries: Beside<'_> = all
            .iter()
            .map(|(name, values)| {
                let lists = values.iter().filter_map(|it| it.as_array());
                (*name, lists.flatten().collect::<Vec<_>>())
            })
            .filter(|(_, entries)| !entries.is_empty())
            .collect();
        if !entries.is_empty() {
            beside(&inner, &entries, found);
        }
        return;
    }
    if !known.contains("an object") {
        return;
    }
    let objects: BTreeMap<&str, Vec<&Map<String, Value>>> = all
        .iter()
        .map(|(name, values)| {
            (
                *name,
                values.iter().filter_map(|it| it.as_object()).collect(),
            )
        })
        .collect();
    let every: BTreeSet<&String> = objects
        .values()
        .flatten()
        .flat_map(|object| object.keys())
        .collect();
    for setting in every {
        let mut inner = key.clone();
        inner.push(setting.clone());
        let mut there = Beside::new();
        let mut lacking = Vec::new();
        for (name, objects) in &objects {
            let values: Vec<&Value> = objects.iter().filter_map(|it| it.get(setting)).collect();
            if values.len() < objects.len() {
                lacking.push(*name);
            }
            if !values.is_empty() {
                there.insert(name, values);
            }
        }
        if !lacking.is_empty() {
            for place in places(&inner, &there) {
                for name in &lacking {
                    let why = "lacks a setting that another environment has";
                    found.push(Found::new(MISSING, &path_of(name), why, place.clone()));
                }
            }
        }
        beside(&inner, &there, found);
    }
}

/// Each setting below a place that is missing as a whole, so that no message says only `api`.
fn places(key: &Key, there: &Beside<'_>) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for value in there.values().flatten() {
        if value.is_object() {
            leaves(value, key, &mut |key, _| {
                all.insert(text::shown(key));
            });
        } else {
            all.insert(text::shown(key));
        }
    }
    all
}

/// The ids that stand beside a setting.
type Ids = BTreeMap<String, String>;

/// One value that production may not share.
struct Mark {
    key: Key,
    ids: Option<Ids>,
}

fn is_service(key: &[String]) -> bool {
    SERVICES.contains(&text::last_words(key).concat().as_str())
}

fn is_apart(key: &[String]) -> bool {
    let words = text::last_words(key);
    let last = words
        .get(words.len().saturating_sub(2)..)
        .unwrap_or_default();
    let is_one = |text: &str| APART.contains(&text) || text == WORKER;
    is_one(&words.concat())
        || is_one(&last.concat())
        || words.last().is_some_and(|it| it == "domain")
}

fn number(value: &Value) -> Option<String> {
    let number = value.as_f64()?;
    Some(format!("number {number}"))
}

/// The value in the one form in which it is compared. `None` for one that all environments may share.
fn mark(key: &[String], value: &Value) -> Option<String> {
    if value.is_number() {
        return is_apart(key).then(|| number(value)).flatten();
    }
    let text = value.as_str()?.trim();
    if text.is_empty() {
        return None;
    }
    let own = |host: &str| {
        let host = text::domain(host)?;
        let is_own = OWN_HOSTS.iter().any(|end| host.ends_with(end));
        is_own.then(|| format!("host {host}"))
    };
    if let Address::Good(url) = text::address(text) {
        if tracker::is_address(key, &url) {
            return None;
        }
        let host = url.host_str().and_then(own);
        return host.or_else(|| text::one_form(&url).map(|url| format!("address {url}")));
    }
    let bare = text::bare_host(text).and_then(|(host, port)| Some((text::domain(host)?, port)));
    if let Some((host, port)) = bare {
        if let Some(own) = own(&host) {
            return Some(own);
        }
        if is_apart(key) || names_host(key) {
            let port = port.map(|port| format!(":{port}")).unwrap_or_default();
            return Some(format!("domain {host}{port}"));
        }
    }
    is_apart(key).then(|| format!("text {text}"))
}

fn ids(object: &Map<String, Value>) -> Ids {
    object
        .iter()
        .filter(|(name, _)| IDS.contains(&text::words(name).concat().as_str()))
        .filter_map(|(name, value)| {
            let text = value
                .as_str()
                .map(str::trim)
                .filter(|text| !text.is_empty());
            Some((
                name.clone(),
                text.map(str::to_owned).or_else(|| number(value))?,
            ))
        })
        .collect()
}

fn marks(value: &Value, key: &Key, ids_here: &Ids, all: &mut BTreeMap<String, Vec<Mark>>) {
    let below = |name: &str| {
        key.iter()
            .cloned()
            .chain([name.to_owned()])
            .collect::<Key>()
    };
    match value {
        Value::Object(inner) => {
            let own = ids(inner);
            for (name, value) in inner {
                marks(value, &below(name), &own, all);
            }
        }
        Value::Array(items) => {
            for item in items {
                marks(item, &below("[]"), ids_here, all);
            }
        }
        value => {
            let plain = named(key);
            if let Some(mark) = mark(&plain, value) {
                // A host of its own is never the address of one service for all.
                let is_open = is_service(&plain) && !mark.starts_with("host ");
                let ids = is_open.then(|| ids_here.clone());
                all.entry(mark).or_default().push(Mark {
                    key: key.clone(),
                    ids,
                });
            }
        }
    }
}

/// If one id beside each of these addresses is another one in production than anywhere else.
fn told_apart(live: &[Mark], others: &[&Mark]) -> bool {
    let first = live.first().and_then(|mark| mark.ids.as_ref());
    first.into_iter().flat_map(Ids::keys).any(|name| {
        let of = |mark: &Mark| mark.ids.as_ref()?.get(name).cloned();
        let live: Option<BTreeSet<String>> = live.iter().map(of).collect();
        let others: Option<BTreeSet<String>> = others.iter().map(|mark| of(mark)).collect();
        matches!((live, others), (Some(live), Some(others)) if live.is_disjoint(&others))
    })
}

pub(super) fn shared(files: &Files, found: &mut Vec<Found>) {
    let mut all: BTreeMap<&str, BTreeMap<String, Vec<Mark>>> = BTreeMap::new();
    for (name, top) in files {
        marks(top, &Vec::new(), &Ids::new(), all.entry(name).or_default());
    }
    let Some(live) = all.remove(PRODUCTION) else {
        return;
    };
    for (mark, here) in &live {
        let beside: BTreeMap<&str, &Vec<Mark>> = all
            .iter()
            .filter_map(|(name, marks)| Some((*name, marks.get(mark)?)))
            .collect();
        let others: Vec<&Mark> = beside.values().copied().flatten().collect();
        if others.is_empty() || told_apart(here, &others) {
            continue;
        }
        let keys = here.iter().chain(others.iter().copied());
        let keys: BTreeSet<String> = keys.map(|mark| text::shown(&mark.key)).collect();
        let keys: Vec<String> = keys.into_iter().collect();
        let names: Vec<String> = beside.keys().map(|name| path_of(name)).collect();
        let why = format!("has one value with {}", names.join(" and "));
        found.push(Found::new(
            SHARED,
            &path_of(PRODUCTION),
            &why,
            keys.join(" and "),
        ));
    }
}
