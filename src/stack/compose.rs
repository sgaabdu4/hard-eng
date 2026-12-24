//! The names in compose files that two checkouts would share.
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use serde_saphyr::Spanned;
use std::collections::BTreeMap;
use std::fmt;

const OWN: [&str; 2] = ["${COMPOSE_PROJECT_NAME", "$COMPOSE_PROJECT_NAME"];
const NETWORK_LABEL: &str = "traefik.docker.network";
const PROJECT: &str = "${COMPOSE_PROJECT_NAME}";

#[derive(Default, Deserialize)]
struct File {
    #[serde(default)]
    services: Option<BTreeMap<String, Option<Service>>>,
    #[serde(default)]
    networks: Option<BTreeMap<String, Option<Resource>>>,
    #[serde(default)]
    volumes: Option<BTreeMap<String, Option<Resource>>>,
    include: Option<Value>,
}

#[derive(Deserialize)]
struct Service {
    image: Option<String>,
    container_name: Option<Spanned<String>>,
    labels: Option<Labels>,
    deploy: Option<Deploy>,
    extends: Option<Value>,
    environment: Option<Value>,
}

#[derive(Deserialize)]
struct Deploy {
    labels: Option<Labels>,
}

#[derive(Deserialize)]
struct Resource {
    name: Option<Spanned<String>>,
    external: Option<Value>,
}

impl Resource {
    fn is_external(&self) -> bool {
        !matches!(self.external, None | Some(Value::Bool(false)))
    }
}

/// Each label as its key, its value and its line. Compose takes a list and a map.
struct Labels(Vec<(String, String, u64)>);

impl<'de> Deserialize<'de> for Labels {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Labels;

            fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str("a list or a map of labels")
            }

            fn visit_unit<E: de::Error>(self) -> Result<Labels, E> {
                Ok(Labels(Vec::new()))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Labels, A::Error> {
                let mut found = Vec::new();
                while let Some(label) = list.next_element::<Spanned<String>>()? {
                    let (key, value) = label.value.split_once('=').unwrap_or((&label.value, ""));
                    found.push((key.to_owned(), value.to_owned(), label.referenced.line()));
                }
                Ok(Labels(found))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Labels, A::Error> {
                let mut found = Vec::new();
                while let Some(key) = map.next_key::<String>()? {
                    let value = map.next_value::<Spanned<Value>>()?;
                    let line = value.referenced.line();
                    let value = match value.value {
                        Value::String(text) => text,
                        other => other.to_string(),
                    };
                    found.push((key, value, line));
                }
                Ok(Labels(found))
            }
        }
        deserializer.deserialize_any(Read)
    }
}

fn parse(text: &str) -> Result<File, String> {
    serde_saphyr::from_str::<Option<File>>(text)
        .map(Option::unwrap_or_default)
        .map_err(|error| {
            let error = error.to_string();
            error.lines().next().unwrap_or_default().to_owned()
        })
}

pub(crate) fn names_image(text: &str, image: &str) -> Result<bool, String> {
    let services = parse(text)?.services.unwrap_or_default();
    Ok(services.values().flatten().any(|service| {
        service
            .image
            .as_deref()
            .is_some_and(|it| it.contains(image))
    }))
}

#[derive(Default)]
pub(crate) struct Environment {
    /// Each value that a service gets in `environment`.
    pub values: Vec<String>,
    /// The names of the services, networks and volumes.
    pub names: Vec<String>,
}

pub(crate) fn environment(files: &[(String, String)]) -> Result<Environment, String> {
    let mut found = Environment::default();
    let text = |value: &Value| match value {
        Value::String(text) => Some(text.clone()),
        Value::Null => None,
        other => Some(other.to_string()),
    };
    for (path, held) in files {
        let file = parse(held).map_err(|why| format!("{path} cannot be read: {why}"))?;
        for (name, service) in file.services.into_iter().flatten() {
            found.names.push(name);
            match service.and_then(|service| service.environment) {
                Some(Value::Object(map)) => found.values.extend(map.values().filter_map(text)),
                Some(Value::Array(list)) => found.values.extend(list.iter().filter_map(|entry| {
                    let (_, value) = entry.as_str()?.split_once('=')?;
                    Some(value.to_owned())
                })),
                _ => {}
            }
        }
        found
            .names
            .extend(file.networks.into_iter().flatten().map(|(name, _)| name));
        found
            .names
            .extend(file.volumes.into_iter().flatten().map(|(name, _)| name));
    }
    Ok(found)
}

pub(crate) struct Fault {
    pub file: String,
    pub line: u64,
    /// What stands there, and what to write in its place.
    pub found: String,
    pub wanted: String,
}

#[derive(Default)]
pub(crate) struct Faults {
    pub faults: Vec<Fault>,
    pub not_judged: Vec<String>,
}

enum Name {
    Own,
    Fixed,
    Unknown,
}

fn kind(name: &str) -> Name {
    if OWN.iter().any(|own| name.contains(own)) {
        Name::Own
    } else if name.contains('$') {
        Name::Unknown
    } else {
        Name::Fixed
    }
}

impl Faults {
    /// True when the name is fixed; a name from a variable is told as not judged.
    fn is_fixed(&mut self, file: &str, line: u64, name: &str) -> bool {
        match kind(name) {
            Name::Fixed => true,
            Name::Own => false,
            Name::Unknown => {
                self.not_judged.push(format!(
                    "{file}:{line} is not judged: a variable gives the name {name}"
                ));
                false
            }
        }
    }

    fn add(&mut self, file: &str, line: u64, found: String, wanted: String) {
        self.faults.push(Fault {
            file: file.to_owned(),
            line,
            found,
            wanted,
        });
    }
}

/// `files` are the compose file of one app and its overrides, as path and text.
pub(crate) fn faults(files: &[(String, String)]) -> Result<Faults, String> {
    let mut parsed = Vec::new();
    for (path, text) in files {
        let file = parse(text).map_err(|why| format!("{path} cannot be read: {why}"))?;
        parsed.push((path.as_str(), file));
    }
    let mut external = Vec::new();
    let mut fixed = Vec::new();
    for (_, file) in &parsed {
        for (key, network) in file.networks.iter().flatten() {
            let name = network.as_ref().and_then(|it| it.name.as_ref());
            let name = name.map_or(key, |name| &name.value);
            if network.as_ref().is_some_and(Resource::is_external) {
                external.push(name.clone());
            } else if matches!(kind(name), Name::Fixed) && *name != *key {
                fixed.push(name.clone());
            }
        }
    }
    let mut out = Faults::default();
    for (path, file) in &parsed {
        if file.include.is_some() {
            out.not_judged.push(format!(
                "{path}: the files that include names are not judged"
            ));
        }
        for (name, service) in file.services.iter().flatten() {
            let Some(service) = service else { continue };
            if service.extends.is_some() {
                out.not_judged.push(format!(
                    "{path}: what the service {name} takes with extends is not judged"
                ));
            }
            if let Some(held) = &service.container_name {
                let line = held.referenced.line();
                if out.is_fixed(path, line, &held.value) {
                    out.add(
                        path,
                        line,
                        format!("container_name: {}", held.value),
                        format!("remove the line or write {PROJECT}-{name}, and use the service name {name} where another setting takes {} as a host", held.value),
                    );
                }
            }
            let deploy = service.deploy.as_ref().and_then(|it| it.labels.as_ref());
            for Labels(labels) in service.labels.iter().chain(deploy) {
                for (key, value, line) in labels {
                    let is_known = external.contains(value) || fixed.contains(value);
                    if key == NETWORK_LABEL && !is_known && out.is_fixed(path, *line, value) {
                        out.add(
                            path,
                            *line,
                            format!("{NETWORK_LABEL}={value}"),
                            format!("write {NETWORK_LABEL}={PROJECT}_{value}"),
                        );
                    }
                }
            }
        }
        let held = [("network", &file.networks), ("volume", &file.volumes)];
        for (what, entries) in held {
            for (key, resource) in entries.iter().flatten() {
                let Some(resource) = resource else { continue };
                let Some(name) = &resource.name else { continue };
                let line = name.referenced.line();
                if !resource.is_external() && out.is_fixed(path, line, &name.value) {
                    out.add(
                        path,
                        line,
                        format!("{what} name: {}", name.value),
                        format!("write name: {PROJECT}_{key} or remove the line, and give that value to each setting and label that names {}", name.value),
                    );
                }
            }
        }
    }
    out.faults
        .sort_by(|one, two| (&one.file, one.line).cmp(&(&two.file, two.line)));
    Ok(out)
}
