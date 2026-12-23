use crate::git;
use crate::plain;
use crate::work;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::Path;
use std::process::Command;

const LOCK: &str = "bun.lock";
const NETWORK_ENV: [&str; 9] = [
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "NO_PROXY",
    "no_proxy",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "NODE_EXTRA_CA_CERTS",
];
const SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

/// It passes only when nothing is found and nothing is left unproved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked<T> {
    pub found: Vec<T>,
    pub unproved: Vec<String>,
}

impl<T> Checked<T> {
    fn none() -> Checked<T> {
        Checked {
            found: Vec::new(),
            unproved: Vec::new(),
        }
    }

    fn unproved(why: String) -> Checked<T> {
        Checked {
            found: Vec::new(),
            unproved: vec![why],
        }
    }

    pub fn passed(&self) -> bool {
        self.found.is_empty() && self.unproved.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub integrity: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Lock {
    pub published: BTreeSet<Package>,
    /// Name and source of each package that does not come from a registry and is not own code.
    pub other: BTreeSet<(String, String)>,
}

pub fn lock(root: &Path, text: &str) -> Result<Lock, String> {
    let file = plain::object(text).map_err(|why| format!("{LOCK} cannot be read: {why}"))?;
    if !matches!(
        file.get("lockfileVersion").and_then(Value::as_u64),
        Some(1..=3)
    ) {
        return Err(format!(
            "{LOCK} has a version that the program does not know"
        ));
    }
    let entries = file
        .get("packages")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{LOCK} has no packages table"))?;
    let mut lock = Lock::default();
    for (key, entry) in entries {
        let unread =
            || format!("{LOCK}: the entry {key} has a form that the program does not know");
        let parts = entry.as_array().ok_or_else(unread)?;
        let id = parts.first().and_then(Value::as_str).ok_or_else(unread)?;
        let (name, source) = split_id(id).ok_or_else(unread)?;
        if is_own(root, source) {
            continue;
        }
        match published(source, parts) {
            Some(integrity) => lock.published.insert(Package {
                name,
                version: source.to_owned(),
                integrity: integrity.to_owned(),
            }),
            None => lock.other.insert((name, source.to_owned())),
        };
    }
    Ok(lock)
}

fn split_id(id: &str) -> Option<(String, &str)> {
    let (scope, rest) = match id.strip_prefix('@') {
        Some(rest) => ("@", rest),
        None => ("", id),
    };
    let (name, source) = rest.split_once('@')?;
    Some((format!("{scope}{name}"), source))
}

fn is_own(root: &Path, source: &str) -> bool {
    if source.starts_with("workspace:") || source.starts_with("root:") {
        return true;
    }
    let folder = source
        .strip_prefix("file:")
        .or_else(|| source.strip_prefix("link:"));
    folder.is_some_and(|folder| plain::is_inside(Path::new(folder)) && root.join(folder).is_dir())
}

// A registry entry is the version, the tarball address, the metadata and the integrity.
fn published<'a>(source: &str, parts: &'a [Value]) -> Option<&'a str> {
    let [_, address, _, integrity] = parts else {
        return None;
    };
    let is_version = source.starts_with(|first: char| first.is_ascii_digit());
    (is_version && address.is_string())
        .then(|| integrity.as_str())
        .flatten()
}

// `None`: there is no lock and no package that one would hold.
fn head_lock(root: &Path) -> Result<Option<String>, String> {
    let is_there = |name: &str| fs::symlink_metadata(root.join(name)).is_ok();
    let text = |name: &str| {
        git::read_project_file(root, name)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| format!("{name} is not a regular UTF-8 file"))
    };
    if is_there(LOCK) {
        return text(LOCK).map(Some);
    }
    if is_there("bun.lockb") {
        return Err(format!(
            "bun.lockb is a binary lock that the program does not read. Next step: run bun install --save-text-lockfile, then delete bun.lockb, so that there is a {LOCK}."
        ));
    }
    if !is_there("package.json") {
        return Ok(None);
    }
    let manifest = plain::object(&text("package.json")?)
        .map_err(|why| format!("package.json cannot be read: {why}"))?;
    let declares = SECTIONS.iter().any(|section| {
        manifest
            .get(*section)
            .is_some_and(|table| table.as_object().is_none_or(|table| !table.is_empty()))
    });
    if declares || manifest.contains_key("workspaces") {
        return Err(format!(
            "there is no {LOCK}, so the packages are not known. Next step: run bun install."
        ));
    }
    Ok(None)
}

fn tool(program: &Path, root: &Path, args: &[OsString]) -> Command {
    let mut command = work::tool_command(program, root);
    for name in NETWORK_ENV {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command.args(args);
    command
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Advisory {
    pub package: String,
    pub version: String,
    pub id: String,
    pub severity: String,
}

impl fmt::Display for Advisory {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Advisory {
            package,
            version,
            id,
            severity,
        } = self;
        write!(out, "{package}@{version}: {id} ({severity})")
    }
}

#[derive(Deserialize)]
struct VulnerabilityReport {
    results: Vec<ScannedSource>,
}

#[derive(Deserialize)]
struct ScannedSource {
    packages: Vec<Scanned>,
}

#[derive(Deserialize)]
struct Scanned {
    package: Named,
    #[serde(default)]
    groups: Vec<Group>,
    #[serde(default)]
    vulnerabilities: Vec<Vulnerability>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    ecosystem: String,
}

#[derive(Deserialize)]
struct Group {
    ids: Vec<String>,
    #[serde(default)]
    max_severity: String,
}

#[derive(Deserialize)]
struct Vulnerability {
    id: String,
    #[serde(default)]
    database_specific: Value,
}

fn severity(vulnerability: &Vulnerability, groups: &[Group]) -> String {
    let word = vulnerability.database_specific.get("severity");
    if let Some(word) = word.and_then(Value::as_str) {
        return word.to_owned();
    }
    let score = groups
        .iter()
        .find(|group| group.ids.contains(&vulnerability.id))
        .map(|group| group.max_severity.as_str())
        .filter(|score| !score.is_empty());
    match score {
        Some(score) => format!("CVSS {score}"),
        None if vulnerability.id.starts_with("MAL-") => "malicious package".to_owned(),
        None => "unrated".to_owned(),
    }
}

pub fn read_advisories(report: &str, exit: Option<i32>, lock: &Lock) -> Checked<Advisory> {
    let mut checked = Checked {
        found: Vec::new(),
        unproved: outside(&lock.other),
    };
    // A failed request leaves a full package list with no advisory, so only 0 and 1 are read.
    let code = match exit {
        Some(code @ (0 | 1)) => code,
        Some(code) => {
            let why = format!("the vulnerability scan failed with exit code {code}");
            checked.unproved.push(why);
            return checked;
        }
        None => {
            let why = "the vulnerability scan ended with no exit code".to_owned();
            checked.unproved.push(why);
            return checked;
        }
    };
    let Ok(report) = serde_json::from_str::<VulnerabilityReport>(report) else {
        let why = "the vulnerability scan wrote no report in the expected JSON form".to_owned();
        checked.unproved.push(why);
        return checked;
    };
    let mut listed = BTreeSet::new();
    let mut found = BTreeSet::new();
    for scanned in report
        .results
        .into_iter()
        .flat_map(|source| source.packages)
    {
        let Named {
            name,
            version,
            ecosystem,
        } = scanned.package;
        for vulnerability in &scanned.vulnerabilities {
            found.insert(Advisory {
                package: name.clone(),
                version: version.clone(),
                id: vulnerability.id.clone(),
                severity: severity(vulnerability, &scanned.groups),
            });
        }
        if ecosystem == "npm" {
            listed.insert((name, version));
        }
    }
    let wanted: BTreeSet<(&str, &str)> = lock
        .published
        .iter()
        .map(|package| (package.name.as_str(), package.version.as_str()))
        .collect();
    let missing: Vec<String> = wanted
        .iter()
        .filter(|(name, version)| !listed.contains(&((*name).to_owned(), (*version).to_owned())))
        .map(|(name, version)| format!("{name}@{version}"))
        .collect();
    if !missing.is_empty() {
        checked.unproved.push(format!(
            "the vulnerability report does not cover {} of {} packages: {}",
            missing.len(),
            wanted.len(),
            missing.join(", ")
        ));
    }
    if (code == 1) == found.is_empty() {
        checked
            .unproved
            .push("the exit code of the vulnerability scan and its report disagree".to_owned());
    }
    checked.found = found.into_iter().collect();
    checked
}

fn outside(other: &BTreeSet<(String, String)>) -> Vec<String> {
    other
        .iter()
        .map(|(name, source)| {
            format!("{name}@{source} is not from a package registry, so no advisory list covers it")
        })
        .collect()
}

pub fn advisories(scanner: &Path, root: &Path) -> Checked<Advisory> {
    let lock = match head_lock(root) {
        Ok(Some(text)) => lock(root, &text),
        Ok(None) => return Checked::none(),
        Err(why) => Err(why),
    };
    let lock = match lock {
        Ok(lock) => lock,
        Err(why) => return Checked::unproved(why),
    };
    if lock.published.is_empty() {
        return Checked {
            found: Vec::new(),
            unproved: outside(&lock.other),
        };
    }
    // The empty settings file replaces each osv-scanner.toml of the project.
    let args = work::os(&[
        "scan",
        "source",
        "--config=/dev/null",
        "--lockfile=bun.lock",
        "--format=json",
        "--all-packages",
    ]);
    match tool(scanner, root, &args).output() {
        Ok(run) => {
            let report = String::from_utf8(run.stdout).unwrap_or_default();
            read_advisories(&report, run.status.code(), &lock)
        }
        Err(error) => Checked::unproved(format!(
            "the vulnerability scanner cannot start: {}",
            error.kind()
        )),
    }
}
