use crate::booking;
use crate::fault_index;
use crate::git::{self, Between};
use crate::plain;
use crate::private::PrivateFolder;
use crate::registry;
use crate::repair::{self, Events};
use crate::sealed;
use crate::tools::sha256_hex;
use crate::work;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use toml::value::{Datetime, Offset};

const LOCK: &str = "bun.lock";
pub(crate) const EMPTY_TREE_SHA256: &str =
    "6ef19b41225c5369f1c104d45d8d85efa9b057b53b14b4b9b939dd74decc5321";
const LIST_VARIABLE: &str = "OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY";
const LIST_INDEX: &str = "npm-names.json";
const PROBE: &str = "probe";
/// In seconds. A version that passes the release age is looked up in a list from after its release.
pub const LIST_AGE_LIMIT: u64 = 86_400;
/// In seconds. A project can ask for more than these three days, not for less.
pub const RELEASE_AGE_FLOOR: u64 = 259_200;
// Its advisories are about malware, so a scan of a part of the list can prove itself with it.
const KNOWN_BAD: (&str, &str) = List::Npm.known_bad();
// Embedded malicious code, its kinds, and hidden functionality.
const MALWARE: [&str; 8] = [
    "CWE-506", "CWE-507", "CWE-508", "CWE-509", "CWE-510", "CWE-511", "CWE-512", "CWE-912",
];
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

/// The published list of known faults for the packages of one registry.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum List {
    #[default]
    Npm,
    PyPi,
    Pub,
}

impl List {
    pub(crate) const ALL: [List; 3] = [List::Npm, List::PyPi, List::Pub];

    /// The name in an advisory and in a report of the scanner.
    const fn name(self) -> &'static str {
        match self {
            List::Npm => "npm",
            List::PyPi => "PyPI",
            List::Pub => "Pub",
        }
    }

    fn file(self) -> PathBuf {
        Path::new("osv-scalibr").join(self.name()).join("all.zip")
    }

    const fn record(self) -> &'static str {
        match self {
            List::Npm => "npm.json",
            List::PyPi => "pypi.json",
            List::Pub => "pub.json",
        }
    }

    /// A version with published advisories: a list that does not name it cannot be used.
    const fn known_bad(self) -> (&'static str, &'static str) {
        match self {
            List::Npm => ("flatmap-stream", "0.1.1"),
            List::PyPi => ("jinja2", "2.4.1"),
            List::Pub => ("http", "0.13.2"),
        }
    }

    /// The name of the lock that the scanner gets.
    const fn lock_name(self) -> &'static str {
        match self {
            List::Npm => LOCK,
            List::PyPi => "requirements.txt",
            List::Pub => "pubspec.lock",
        }
    }

    /// The spelling under which a registry knows a package.
    pub(crate) fn normal(self, name: &str) -> String {
        if self != List::PyPi {
            return name.to_owned();
        }
        let words = name.split(['-', '_', '.']).filter(|word| !word.is_empty());
        words.collect::<Vec<_>>().join("-").to_lowercase()
    }

    /// A lock with only these packages, in the form that the scanner reads.
    pub(crate) fn lock_text<'a>(
        self,
        packages: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> String {
        let packages = packages.into_iter();
        match self {
            List::Npm => {
                let entries: serde_json::Map<String, Value> = packages
                    .map(|(name, version)| {
                        let id = format!("{name}@{version}");
                        (id.clone(), serde_json::json!([id, "", {}, "sha512-"]))
                    })
                    .collect();
                serde_json::json!({"lockfileVersion": 2, "workspaces": {"": {}}, "packages": entries})
                    .to_string()
            }
            List::PyPi => packages
                .map(|(name, version)| format!("{name}=={version}\n"))
                .collect(),
            List::Pub => {
                let entries: serde_json::Map<String, Value> = packages
                    .map(|(name, version)| {
                        let entry = serde_json::json!({"dependency": "transitive", "description": {"name": name, "url": "https://pub.dev"}, "source": "hosted", "version": version});
                        (name.to_owned(), entry)
                    })
                    .collect();
                // JSON is YAML too.
                serde_json::json!({ "packages": entries }).to_string()
            }
        }
    }
}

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
    /// Name of each package of the project itself.
    pub own: BTreeSet<String>,
    /// The host of each published package that comes from another registry than the public one.
    pub elsewhere: BTreeMap<Package, String>,
    pub list: List,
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
            lock.own.insert(name);
            continue;
        }
        let Some((address, integrity)) = published(source, parts) else {
            lock.other.insert((name, source.to_owned()));
            continue;
        };
        let package = Package {
            name,
            version: source.to_owned(),
            integrity: integrity.to_owned(),
        };
        if let Some(host) = registry::elsewhere(address) {
            lock.elsewhere.insert(package.clone(), host);
        }
        lock.published.insert(package);
    }
    Ok(lock)
}

fn split_id(id: &str) -> Option<(String, &str)> {
    let (scope, rest) = match id.strip_prefix('@') {
        Some(rest) => ("@", rest),
        None => ("", id),
    };
    let (name, source) = rest.split_once('@')?;
    let name = format!("{scope}{name}");
    // The name becomes an argument of Bun.
    (!name.is_empty() && !name.starts_with('-')).then_some((name, source))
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
fn published<'a>(source: &str, parts: &'a [Value]) -> Option<(&'a str, &'a str)> {
    let [_, address, _, integrity] = parts else {
        return None;
    };
    let is_version = source.starts_with(|first: char| first.is_ascii_digit());
    is_version
        .then(|| address.as_str().zip(integrity.as_str()))
        .flatten()
}

// `None`: there is no lock and no package that one would hold.
pub(crate) fn head_lock(root: &Path) -> Result<Option<String>, String> {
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

pub(crate) fn tool(program: &Path, root: &Path, args: &[OsString]) -> Command {
    let mut command = work::tool_command(program, root);
    for name in NETWORK_ENV {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command.args(args);
    command
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Advisory {
    pub package: String,
    pub version: String,
    pub id: String,
    pub severity: String,
    /// The advisory names where the affected versions of the package end.
    pub fixed: bool,
    /// The release that ends the fault for this version, when the advisory names one.
    pub release: Option<String>,
    /// The advisory is a record of malware, or it names no kind of fault and so can be one.
    pub malware: bool,
    pub published: Option<String>,
}

/// The score of CVSS from which a fault counts as high.
const HIGH: f64 = 7.0;

impl Advisory {
    /// A fault that must be repaired also when it became public only after the package landed.
    pub(crate) fn is_urgent(&self) -> bool {
        let score = self.severity.strip_prefix("CVSS ");
        // The repair of malware is to take the package out.
        self.id.starts_with("MAL-")
            || self.release.is_some()
                && match score.and_then(|score| score.parse::<f64>().ok()) {
                    Some(score) => score >= HIGH,
                    None => ["HIGH", "CRITICAL"].contains(&self.severity.as_str()),
                }
    }
}

impl fmt::Display for Advisory {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Advisory {
            package,
            version,
            id,
            severity,
            fixed: _,
            release,
            malware: _,
            published: _,
        } = self;
        write!(out, "{package}@{version}: {id} ({severity}), ")?;
        match release {
            Some(release) => write!(out, "fixed in {release}"),
            None => write!(
                out,
                "the advisory names no fixed release that the program can read"
            ),
        }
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

#[derive(Clone, Deserialize)]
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
    published: Option<String>,
    #[serde(default)]
    database_specific: Value,
    #[serde(default)]
    affected: Vec<Affected>,
}

#[derive(Deserialize)]
struct Affected {
    package: Option<Named>,
    #[serde(default)]
    ranges: Vec<Range>,
    #[serde(default)]
    versions: Vec<String>,
}

#[derive(Deserialize)]
struct Range {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    events: Vec<BTreeMap<String, Value>>,
}

fn affected_of<'a>(vulnerability: &'a Vulnerability, list: List, name: &str) -> Vec<&'a Affected> {
    let name = list.normal(name);
    let affected = vulnerability.affected.iter().filter(|affected| {
        let package = affected.package.as_ref();
        package.is_some_and(|package| {
            list.normal(&package.name) == name && package.ecosystem == list.name()
        })
    });
    affected.collect()
}

/// A range of commits says the same as the one of versions beside it, in words that no version has.
fn repaired(
    list: List,
    version: &str,
    affected: &[&Affected],
    ranges: &[&Range],
) -> Option<String> {
    let ranges = ranges.iter().filter(|range| range.kind != "GIT");
    let events: Vec<&Events> = ranges.map(|range| range.events.as_slice()).collect();
    let faulty = affected.iter().flat_map(|affected| &affected.versions);
    let faulty: Vec<&str> = faulty.map(String::as_str).collect();
    let order = if list == List::PyPi {
        repair::Order::Python
    } else {
        repair::Order::Semver
    };
    repair::release(order, version, &events, &faulty)
}

fn states_a_fix(ranges: &[&Range]) -> bool {
    !ranges.is_empty()
        && ranges.iter().all(|range| {
            let mut ends = range.events.iter().flat_map(BTreeMap::keys);
            ends.any(|event| event == "fixed" || event == "last_affected")
        })
}

/// Only the records of npm name the kind of each fault.
fn can_be_malware(list: List, vulnerability: &Vulnerability) -> bool {
    let kinds = vulnerability.database_specific.get("cwe_ids");
    let kinds = kinds.and_then(Value::as_array).map(Vec::as_slice);
    vulnerability.id.starts_with("MAL-")
        || kinds.map_or(list == List::Npm, |kinds| {
            let mut known = kinds.iter().map(Value::as_str);
            kinds.is_empty() || known.any(|kind| kind.is_none_or(|kind| MALWARE.contains(&kind)))
        })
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

/// The list of Python has most faults two times, and the advisory of GitHub says more.
fn is_told_twice(list: List, vulnerability: &Vulnerability, scanned: &Scanned) -> bool {
    let is_of_github = |id: &String| id.starts_with("GHSA-");
    list == List::PyPi
        && vulnerability.id.starts_with("PYSEC-")
        && scanned.groups.iter().any(|group| {
            group.ids.contains(&vulnerability.id) && group.ids.iter().any(is_of_github)
        })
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
        } = scanned.package.clone();
        for vulnerability in &scanned.vulnerabilities {
            if is_told_twice(lock.list, vulnerability, &scanned) {
                continue;
            }
            let affected = affected_of(vulnerability, lock.list, &name);
            let ranges: Vec<&Range> = affected.iter().flat_map(|one| &one.ranges).collect();
            found.insert(Advisory {
                package: name.clone(),
                version: version.clone(),
                id: vulnerability.id.clone(),
                severity: severity(vulnerability, &scanned.groups),
                fixed: states_a_fix(&ranges),
                release: repaired(lock.list, &version, &affected, &ranges),
                malware: can_be_malware(lock.list, vulnerability),
                published: vulnerability.published.clone(),
            });
        }
        if ecosystem == lock.list.name() {
            listed.insert((lock.list.normal(&name), version));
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

/// The pinned osv-scanner and the folder of the program that holds its local advisory list.
pub struct Scanner<'a> {
    pub program: &'a Path,
    pub list: &'a Path,
}

#[derive(Serialize, Deserialize)]
struct Record {
    sha256: String,
    confirmed: u64,
}

impl Scanner<'_> {
    // The empty settings file replaces each osv-scanner.toml of the project.
    fn command(&self, folder: &Path, list: &Path, of: List, mode: &[&str]) -> Command {
        let lock = format!("--lockfile={}", of.lock_name());
        let mut args = vec!["scan", "source"];
        args.extend(mode);
        args.extend([
            "--config=/dev/null",
            &lock,
            "--format=json",
            "--all-packages",
        ]);
        if folder.join(PROBE).is_dir() {
            args.push("--lockfile=probe/bun.lock");
        }
        let args = work::os(&args);
        let mut command = if mode == ["--offline"] {
            let mut command = work::tool_command(self.program, folder);
            command.args(args);
            command
        } else {
            tool(self.program, folder, &args)
        };
        command.env(LIST_VARIABLE, list);
        command
    }

    fn run(&self, folder: &Path, list: &Path, of: List, mode: &[&str]) -> Result<Output, String> {
        let mut command = self.command(folder, list, of, mode);
        booking::output(&mut command, Stdio::null())
            .map_err(|error| cannot_run("the vulnerability scanner", &error))
    }

    fn read(&self, folder: &Path, list: &Path, lock: &Lock) -> Result<Checked<Advisory>, String> {
        let run = self.run(folder, list, lock.list, &["--offline"])?;
        let report = String::from_utf8(run.stdout).unwrap_or_default();
        Ok(read_advisories(&report, run.status.code(), lock))
    }

    fn complete(&self, folder: &Path, list: &Path, lock: &Lock) -> Result<Vec<Advisory>, String> {
        let run = self.run(folder, list, lock.list, &["--offline"])?;
        complete(run, lock)
    }

    /// Every advisory for the packages of a lock. `start` runs the command.
    pub(crate) fn faults(
        &self,
        text: &str,
        lock: &Lock,
        mut start: impl FnMut(Command) -> Result<Output, String>,
    ) -> Result<Vec<Advisory>, String> {
        if let Some(found) = self.faults_in_part(text, lock, &mut start)? {
            return Ok(found);
        }
        let folder = lock_folder(lock.list, text)?;
        let command = self.command(
            folder.path(),
            &self.list_folder(),
            lock.list,
            &["--offline"],
        );
        complete(start(command)?, lock)
    }

    /// The same answer from the records that name a package of the lock. `None`: the stored list has
    /// no index, or the scanner reads the lock in another way than the program.
    fn faults_in_part(
        &self,
        text: &str,
        lock: &Lock,
        start: &mut impl FnMut(Command) -> Result<Output, String>,
    ) -> Result<Option<Vec<Advisory>>, String> {
        // The other lists are short enough to be read whole.
        if lock.list != List::Npm {
            return Ok(None);
        }
        let list = self.list_folder();
        let Some(index) =
            record(&list, List::Npm).and_then(|record| index_of(&list, &record.sha256))
        else {
            return Ok(None);
        };
        let other = lock.other.iter().map(|(name, _)| name.as_str());
        let published = lock.published.iter().map(|package| package.name.as_str());
        let own = lock.own.iter().map(String::as_str);
        let names = published.chain(other).chain(own).chain([KNOWN_BAD.0]);
        let names: BTreeSet<&str> = names.collect();
        let folder = lock_folder(List::Npm, text)?;
        let own = folder.path().join("list");
        let target = own.join(List::Npm.file());
        target
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| probe_in(&folder.path().join(PROBE)))
            .map_err(|error| format!("the lock cannot be stored: {error}"))?;
        fault_index::part(&list.join(List::Npm.file()), &index, &names, &target)?;
        let run = start(self.command(folder.path(), &own, List::Npm, &["--offline"]))?;
        let Some((run, listed)) = without_probe(run)? else {
            return Err("the vulnerability scan does not name the known bad package".into());
        };
        if !listed.iter().all(|name| names.contains(name.as_str())) {
            return Ok(None);
        }
        complete(run, lock).map(Some)
    }

    fn list_folder(&self) -> PathBuf {
        std::path::absolute(self.list).unwrap_or_else(|_| self.list.to_owned())
    }
}

/// The index of the package names in the stored list. `None`: the list has an unknown form, so only a
/// scan with the whole list can judge.
fn index_of(list: &Path, sha256: &str) -> Option<Vec<u8>> {
    let file = list.join(LIST_INDEX);
    if let Some(index) = sealed::kept(&file, sha256) {
        return Some(index);
    }
    let index = fault_index::build(&fs::read(list.join(List::Npm.file())).ok()?).ok()?;
    sealed::keep(&file, sha256, &index);
    Some(index)
}

fn probe_in(folder: &Path) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    fs::write(folder.join(LOCK), List::Npm.lock_text([KNOWN_BAD]))
}

/// The run with only the report about the lock itself, and the npm packages that it lists. `None`:
/// the scan found nothing for the known bad package, so it says nothing about the others.
fn without_probe(mut run: Output) -> Result<Option<(Output, BTreeSet<String>)>, String> {
    let failed = |_| "the vulnerability scan wrote no report in the expected JSON form".to_owned();
    match run.status.code() {
        Some(1) => {}
        // The known bad package alone gives 1.
        Some(0) => return Ok(None),
        code => {
            let code =
                code.map_or_else(|| "no exit code".into(), |code| format!("exit code {code}"));
            return Err(format!("the vulnerability scan failed with {code}"));
        }
    }
    let mut report: Value = serde_json::from_slice(&run.stdout).map_err(failed)?;
    let sources = report.get_mut("results").and_then(Value::as_array_mut);
    let sources = sources.ok_or("the vulnerability scan wrote no list of results")?;
    let probe = format!("/{PROBE}/{LOCK}");
    let mut is_named = false;
    sources.retain(|source| {
        let path = source.pointer("/source/path").and_then(Value::as_str);
        let is_probe = path.is_some_and(|path| path.ends_with(&probe));
        let faults = source.pointer("/packages/0/vulnerabilities");
        let has_faults =
            faults.is_some_and(|all| all.as_array().is_some_and(|all| !all.is_empty()));
        is_named |= is_probe && has_faults;
        !is_probe
    });
    if !is_named {
        return Ok(None);
    }
    let text = report.to_string();
    let left: VulnerabilityReport = serde_json::from_str(&text).map_err(failed)?;
    let mut listed = BTreeSet::new();
    let mut has_faults = false;
    for scanned in left.results.into_iter().flat_map(|source| source.packages) {
        has_faults |= !scanned.vulnerabilities.is_empty();
        if scanned.package.ecosystem == "npm" {
            listed.insert(scanned.package.name);
        }
    }
    run.stdout = text.into_bytes();
    // The code stands for both locks. The probe alone gives 1.
    if !has_faults {
        run.status = ExitStatus::default();
    }
    Ok(Some((run, listed)))
}

// A package from outside a registry is in no list, so it does not make the scan short.
fn complete(run: Output, lock: &Lock) -> Result<Vec<Advisory>, String> {
    let published = Lock {
        published: lock.published.clone(),
        list: lock.list,
        ..Lock::default()
    };
    let report = String::from_utf8(run.stdout).unwrap_or_default();
    let checked = read_advisories(&report, run.status.code(), &published);
    if !checked.unproved.is_empty() {
        return Err(checked.unproved.join("; "));
    }
    Ok(checked.found)
}

fn lock_folder(list: List, text: &str) -> Result<PrivateFolder, String> {
    PrivateFolder::create(&git::temp_dir(), "hard-eng-lock")
        .and_then(|folder| {
            fs::write(folder.path().join(list.lock_name()), text)?;
            Ok(folder)
        })
        .map_err(|error| format!("the lock cannot be stored: {error}"))
}

pub(crate) fn seconds(time: SystemTime) -> Result<u64, String> {
    time.duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs())
        .map_err(|_| "the clock of this machine is before 1970".to_owned())
}

fn record(list: &Path, of: List) -> Option<Record> {
    serde_json::from_slice(&fs::read(list.join(of.record())).ok()?).ok()
}

/// What the record of the stored list says, without a read of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stored {
    None,
    Old,
    Fresh(String),
}

pub(crate) fn stored(list: &Path, of: List, now: SystemTime) -> Stored {
    let Some(record) = record(list, of).filter(|_| list.join(of.file()).is_file()) else {
        return Stored::None;
    };
    let age = seconds(now)
        .ok()
        .and_then(|now| now.checked_sub(record.confirmed));
    match age {
        Some(age) if age <= LIST_AGE_LIMIT => Stored::Fresh(record.sha256),
        _ => Stored::Old,
    }
}

// The scanner takes a list with no entry, or with a broken one, and reports no advisory for it.
pub(crate) fn usable(list: &Path, of: List, now: SystemTime) -> Result<(), String> {
    const NONE: &str = "there is no local advisory list. Next step: download it.";
    let record = record(list, of).ok_or(NONE)?;
    let stored = fs::read(list.join(of.file())).map_err(|_| NONE)?;
    if sha256_hex(&stored) != record.sha256 {
        return Err("the local advisory list is damaged. Next step: download it again.".into());
    }
    let age = seconds(now)?
        .checked_sub(record.confirmed)
        .ok_or("the local advisory list was stored later than the clock of this machine says")?;
    if age > LIST_AGE_LIMIT {
        return Err(format!(
            "the local advisory list is {age} seconds old; the limit is {LIST_AGE_LIMIT}. Next step: download it again."
        ));
    }
    Ok(())
}

/// Downloads an advisory list. It is the only step that sends a request for the check,
/// and no name from a project goes with it.
pub fn refresh(scanner: &Scanner, of: List, now: SystemTime) -> Result<(), String> {
    let list = scanner.list_folder();
    let new = PrivateFolder::create(&list, "new").map_err(not_stored)?;
    download(scanner, of, &list, new.path(), now)
}

fn not_stored(error: std::io::Error) -> String {
    format!("the advisory list cannot be stored: {error}")
}

fn download(
    scanner: &Scanner,
    of: List,
    list: &Path,
    new: &Path,
    now: SystemTime,
) -> Result<(), String> {
    let (name, version) = of.known_bad();
    let probe = new.join(PROBE);
    fs::create_dir_all(&probe)
        .and_then(|()| fs::write(probe.join(of.lock_name()), of.lock_text([(name, version)])))
        .map_err(not_stored)?;
    let fetch = [
        "--offline-vulnerabilities",
        "--download-offline-databases",
        "--no-resolve",
    ];
    let code = scanner.run(&probe, new, of, &fetch)?.status.code();
    if code != Some(1) {
        let code = code.map_or_else(
            || "no exit code".to_owned(),
            |code| format!("exit code {code}"),
        );
        return Err(format!(
            "the advisory list cannot be downloaded: the vulnerability scanner ended with {code}"
        ));
    }
    let stored = fs::read(new.join(of.file()))
        .map_err(|_| "the vulnerability scanner stored no list".to_owned())?;
    let one = Lock {
        published: BTreeSet::from([Package {
            name: name.to_owned(),
            version: version.to_owned(),
            integrity: String::new(),
        }]),
        list: of,
        ..Lock::default()
    };
    // The first run can report from memory, so the stored file is proved by a run of its own.
    let checked = scanner.read(&probe, new, &one)?;
    let named = checked
        .found
        .iter()
        .any(|one| one.package == name && one.version == version);
    if !named || !checked.unproved.is_empty() {
        return Err(format!(
            "the downloaded advisory list does not name the known bad package {name}@{version}"
        ));
    }
    let record = serde_json::to_vec(&Record {
        sha256: sha256_hex(&stored),
        confirmed: seconds(now)?,
    })
    .map_err(|error| error.to_string())?;
    let target = list.join(of.file());
    target
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::rename(new.join(of.file()), &target))
        .and_then(|()| fs::write(list.join(of.record()), record))
        .map_err(not_stored)?;
    // The next check needs it. It makes it itself when it is missing.
    if of == List::Npm {
        index_of(list, &sha256_hex(&stored));
    }
    Ok(())
}

pub fn advisories(scanner: &Scanner, root: &Path, now: SystemTime) -> Checked<Advisory> {
    let lock = match head_lock(root) {
        Ok(Some(text)) => lock(root, &text),
        Ok(None) => return Checked::none(),
        Err(why) => Err(why),
    };
    let lock = match lock {
        Ok(lock) => lock,
        Err(why) => return Checked::unproved(why),
    };
    let not_proved = |why: String| {
        let mut unproved = outside(&lock.other);
        unproved.push(why);
        Checked {
            found: Vec::new(),
            unproved,
        }
    };
    if lock.published.is_empty() {
        return Checked {
            found: Vec::new(),
            unproved: outside(&lock.other),
        };
    }
    let list = scanner.list_folder();
    usable(&list, List::Npm, now)
        .and_then(|()| scanner.read(root, &list, &lock))
        .unwrap_or_else(not_proved)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAge {
    pub seconds: u64,
    pub excludes: Vec<String>,
}

impl ReleaseAge {
    /// A bare name, or a name with exact versions joined by `||`, as Bun reads the list.
    pub fn excludes_version(&self, name: &str, version: &str) -> bool {
        self.excludes
            .iter()
            .any(|entry| match entry.strip_prefix(name) {
                Some("") => true,
                Some(rest) => rest
                    .strip_prefix('@')
                    .is_some_and(|list| list.split("||").any(|one| one.trim() == version)),
                None => false,
            })
    }
}

#[derive(Deserialize)]
struct Bunfig {
    install: Option<Install>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Install {
    minimum_release_age: Option<f64>,
    #[serde(default)]
    minimum_release_age_excludes: Vec<String>,
}

pub fn release_age(bunfig: &str) -> Result<Option<ReleaseAge>, String> {
    let refused = || {
        "bunfig.toml cannot be read: minimumReleaseAge in [install] is a number of seconds, and minimumReleaseAgeExcludes is a list of names".to_owned()
    };
    let file: Bunfig = toml::from_str(bunfig).map_err(|_| refused())?;
    let Some(install) = file.install else {
        return Ok(None);
    };
    let Some(seconds) = install.minimum_release_age else {
        return Ok(None);
    };
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(refused());
    }
    Ok(Some(ReleaseAge {
        seconds: seconds.ceil() as u64,
        excludes: install.minimum_release_age_excludes,
    }))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Young {
    pub package: String,
    pub version: String,
    pub published: String,
    pub age: u64,
    pub required: u64,
    /// How long until the version is old enough.
    pub wait: u64,
    /// Packages with the same version that are too young as well.
    pub others: BTreeSet<String>,
}

impl fmt::Display for Young {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Young {
            package,
            version,
            published,
            age,
            required,
            wait,
            others: _,
        } = self;
        write!(
            out,
            "{package}@{version}{}: published {published}, {} ago; the check asks for {}. Next step: wait {}, or take an older version.",
            self.also(),
            span(*age),
            span(*required),
            span(rounded_up(*wait)),
        )
    }
}

impl Young {
    fn also(&self) -> String {
        if self.others.is_empty() {
            return String::new();
        }
        let names: Vec<&str> = self.others.iter().map(String::as_str).collect();
        format!(" (also {})", names.join(", "))
    }

    /// The parts of one package for each platform come out together with one version. They are one
    /// finding, and the newest of them says how long to wait.
    pub(crate) fn joined(all: Vec<Self>) -> Vec<Self> {
        let mut groups: BTreeMap<(String, String, u64), Self> = BTreeMap::new();
        for one in all {
            let key = (
                family(&one.package).to_owned(),
                one.version.clone(),
                one.required,
            );
            match groups.entry(key) {
                Entry::Vacant(place) => {
                    place.insert(one);
                }
                Entry::Occupied(mut place) => {
                    let first = place.get_mut();
                    if one.age < first.age {
                        (first.age, first.published) = (one.age, one.published);
                        first.wait = one.wait;
                    }
                    first.others.insert(one.package);
                }
            }
        }
        groups.into_values().collect()
    }
}

/// The scope of a package, or the first word of its name: `esbuild` and `@esbuild/linux-x64` are one family.
fn family(package: &str) -> &str {
    let name = package.strip_prefix('@').unwrap_or(package);
    name.split(['/', '-']).next().unwrap_or(name)
}

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// Who waits as long as the text says must not come back too early.
fn rounded_up(seconds: u64) -> u64 {
    let unit = if seconds < HOUR { MINUTE } else { HOUR };
    seconds.div_ceil(unit) * unit
}

fn span(seconds: u64) -> String {
    let count = |many: u64, unit: &str| {
        let end = if many == 1 { "" } else { "s" };
        format!("{many} {unit}{end}")
    };
    let (days, hours) = (seconds / DAY, seconds % DAY / HOUR);
    match (days, hours) {
        (0, 0) => count(seconds / MINUTE, "minute"),
        (0, _) => count(hours, "hour"),
        (_, 0) => count(days, "day"),
        _ => format!("{} and {}", count(days, "day"), count(hours, "hour")),
    }
}

#[derive(Deserialize)]
struct Info {
    name: String,
    version: String,
    dist: Dist,
    #[serde(default)]
    time: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Dist {
    #[serde(default)]
    integrity: String,
}

/// `report` is the output of `bun info <name>@<version> --json`.
pub fn read_release(
    report: &str,
    exit: Option<i32>,
    package: &Package,
    required: u64,
    now: SystemTime,
) -> Result<Option<Young>, String> {
    let published = read_published(report, exit, package)?;
    judge_age(package, &published, required, now)
}

fn read_published(report: &str, exit: Option<i32>, package: &Package) -> Result<String, String> {
    let Package {
        name,
        version,
        integrity,
    } = package;
    let id = format!("{name}@{version}");
    if exit != Some(0) {
        return Err(format!("{id}: the registry gave no answer"));
    }
    let mut info: Info = serde_json::from_str(report)
        .map_err(|_| format!("{id}: the registry answer is not in the expected JSON form"))?;
    if info.name != *name || info.version != *version {
        return Err(format!("{id}: the registry answered for another package"));
    }
    // Bun checks each download against the lock, so this ties the publish time to the locked bytes.
    if info.dist.integrity != *integrity {
        return Err(format!(
            "{id}: the integrity in bun.lock is not the one that the registry gives"
        ));
    }
    let published = info.time.remove(version);
    published
        .filter(|time| unix_seconds(time).is_some())
        .ok_or_else(|| no_time(package))
}

fn no_time(package: &Package) -> String {
    let Package { name, version, .. } = package;
    format!("{name}@{version}: the registry gives no publish time")
}

pub(crate) fn judge_age(
    package: &Package,
    published: &str,
    required: u64,
    now: SystemTime,
) -> Result<Option<Young>, String> {
    let at = unix_seconds(published).ok_or_else(|| no_time(package))?;
    let now = seconds(now)?;
    let at = u64::try_from(at).unwrap_or(0);
    let age = now.saturating_sub(at);
    let wait = (at + required).saturating_sub(now);
    Ok((age < required).then(|| Young {
        package: package.name.clone(),
        version: package.version.clone(),
        published: published.to_owned(),
        age,
        required,
        wait,
        others: BTreeSet::new(),
    }))
}

pub(crate) fn unix_seconds(text: &str) -> Option<i64> {
    let stamp: Datetime = text.parse().ok()?;
    let (date, time) = (stamp.date?, stamp.time?);
    let ahead = match stamp.offset? {
        Offset::Z => 0,
        Offset::Custom { minutes } => i64::from(minutes),
    };
    // Days since 1970 in the Gregorian calendar, with the year starting in March.
    let year = i64::from(date.year) - i64::from(date.month <= 2);
    let month = (i64::from(date.month) + 9) % 12;
    let days = year * 365 + year.div_euclid(4) - year.div_euclid(100)
        + year.div_euclid(400)
        + (153 * month + 2) / 5
        + i64::from(date.day)
        - 1
        - 719_468;
    let minutes = (days * 24 + i64::from(time.hour)) * 60 + i64::from(time.minute) - ahead;
    Some(minutes * 60 + i64::from(time.second.unwrap_or(0)))
}

/// The text of `bun.lock` at the commit that HEAD shares with `base`, `None` when it has none.
pub fn base_lock(root: &Path, base: &str) -> Result<Option<String>, String> {
    base_text(root, base, LOCK)
}

/// `name` is a path in the project folder.
pub(crate) fn base_text(root: &Path, base: &str, name: &str) -> Result<Option<String>, String> {
    let commit = git::compared(root, base).map_err(|error| error.0)?.from;
    let empty = if commit.len() == 64 {
        EMPTY_TREE_SHA256
    } else {
        git::EMPTY_TREE
    };
    let wanted = format!("{}{name}", git::prefix(root).map_err(|error| error.0)?);
    // Every line of a file is an added line against the empty tree.
    let mut files = git::added_between_matching(root, empty, &commit, |path| path == wanted)
        .map_err(|error| error.0)?;
    match files.remove(&wanted) {
        None => Ok(None),
        Some(Between::Added(lines)) => Ok(Some(
            lines.into_iter().map(|(_, line)| line + "\n").collect(),
        )),
        Some(_) => Err(format!("{name} of the base is not a text file")),
    }
}

pub(crate) fn setting(root: &Path) -> Result<Option<ReleaseAge>, String> {
    if fs::symlink_metadata(root.join("bunfig.toml")).is_err() {
        return Ok(None);
    }
    let text = git::read_project_file(root, "bunfig.toml")
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or("bunfig.toml is not a regular UTF-8 file")?;
    release_age(&text)
}

// A raise, not a finding: the fault to stop is a young package, and the setting only names an age.
pub(crate) fn required(age: Option<&ReleaseAge>, package: &Package) -> u64 {
    age.filter(|age| !age.excludes_version(&package.name, &package.version))
        .map_or(RELEASE_AGE_FLOOR, |age| age.seconds.max(RELEASE_AGE_FLOOR))
}

fn release(
    bun: &Path,
    root: &Path,
    (head, package): (&Lock, &Package),
    required: u64,
    now: SystemTime,
) -> Result<Option<Young>, String> {
    let at = registry::asked(bun, root, registry::scope(&package.name))
        .map_err(|why| format!("{}@{}: {why}", package.name, package.version))?;
    let published = ask(bun, root, (head, package), &at)?;
    judge_age(package, &published, required, now)
}

/// The publish time that the registry gives for the locked bytes of the package.
/// `registry` is the one that Bun asks. A package of another registry can be private, so the
/// public one does not get its name.
pub(crate) fn ask(
    bun: &Path,
    root: &Path,
    (head, package): (&Lock, &Package),
    registry: &str,
) -> Result<String, String> {
    let id = format!("{}@{}", package.name, package.version);
    if let Some(host) = head.elsewhere.get(package)
        && registry::is_public(registry)
    {
        return Err(format!(
            "{id}: {LOCK} takes it from {host}, and the Bun settings here name no registry for it, so its name would go to registry.npmjs.org. Next step: name its registry in .npmrc or bunfig.toml, then run the command again"
        ));
    }
    let mut command = tool(bun, root, &work::os(&["info", &id, "--json"]));
    let run =
        booking::output(&mut command, Stdio::null()).map_err(|error| cannot_run("Bun", &error))?;
    let report = String::from_utf8(run.stdout).unwrap_or_default();
    read_published(&report, run.status.code(), package)
}

pub(crate) fn cannot_run(program: &str, error: &std::io::Error) -> String {
    let stopped = booking::stopped_by_limit(error);
    stopped.unwrap_or_else(|| format!("{program} cannot start: {}", error.kind()))
}

// The versions of the package that only the first lock holds.
fn only_in<'a>(one: &'a Lock, other: &Lock, name: &str) -> Vec<&'a Package> {
    let in_other = |package: &Package| {
        let mut all = other.published.iter();
        all.any(|one| one.name == package.name && one.version == package.version)
    };
    let of_name = one.published.iter().filter(|one| one.name == name);
    of_name.filter(|one| !in_other(one)).collect()
}

fn advisories_of<'a>(found: &'a [Advisory], package: &Package) -> Vec<&'a Advisory> {
    let is_of = |one: &&Advisory| one.package == package.name && one.version == package.version;
    found.iter().filter(is_of).collect()
}

fn is_fix(old: &[&Advisory], new: &[&Advisory]) -> bool {
    let listed = |list: &[&Advisory], id: &str| list.iter().any(|one| one.id == id);
    // After a takeover the next releases are the most suspect, and no list holds them yet.
    !old.iter().any(|one| one.malware)
        && new.iter().all(|one| listed(old, &one.id))
        && old.iter().any(|one| one.fixed && !listed(new, &one.id))
}

// A young version that leaves a known fault behind, by the advisories of both locks.
fn fixes(
    scanner: &Scanner,
    root: &Path,
    (base_text, base): (&str, &Lock),
    head: &Lock,
    now: SystemTime,
) -> Result<BTreeSet<(String, String)>, String> {
    let list = scanner.list_folder();
    usable(&list, List::Npm, now)?;
    let folder = lock_folder(List::Npm, base_text)?;
    let before = scanner.complete(folder.path(), &list, base)?;
    let after = scanner.complete(root, &list, head)?;
    Ok(fixed(base, &before, head, &after))
}

/// Name and version of each package that takes the place of faulty ones.
pub(crate) fn fixed(
    base: &Lock,
    before: &[Advisory],
    head: &Lock,
    after: &[Advisory],
) -> BTreeSet<(String, String)> {
    let mut fixes = BTreeSet::new();
    for new in &head.published {
        let gone = only_in(base, head, &new.name);
        // More new versions than old ones: which one takes the place of a faulty one is not known.
        let replaces = !gone.is_empty() && only_in(head, base, &new.name).len() <= gone.len();
        let brought = advisories_of(after, new);
        let mut old = gone.iter().map(|old| advisories_of(before, old));
        if replaces && old.all(|old| is_fix(&old, &brought)) {
            fixes.insert((new.name.clone(), new.version.clone()));
        }
    }
    fixes
}

/// Holds each package that the change adds to `bun.lock` to a release age. A version that fixes
/// a known fault is not held to it.
pub fn young(
    bun: &Path,
    scanner: &Scanner,
    root: &Path,
    base_lock: Option<&str>,
    now: SystemTime,
) -> Checked<Young> {
    let head = match head_lock(root) {
        Ok(Some(text)) => lock(root, &text),
        Ok(None) => return Checked::none(),
        Err(why) => Err(why),
    };
    let head = match head {
        Ok(head) => head,
        Err(why) => return Checked::unproved(why),
    };
    // With no readable base every package counts as new.
    let base = base_lock
        .and_then(|text| lock(root, text).ok())
        .unwrap_or_default();
    let added: Vec<&Package> = head.published.difference(&base.published).collect();
    let other: Vec<&(String, String)> = head.other.difference(&base.other).collect();
    if added.is_empty() && other.is_empty() {
        return Checked::none();
    }
    let age = match setting(root) {
        Ok(age) => age,
        Err(why) => return Checked::unproved(why),
    };
    let mut checked = Checked::none();
    for package in added {
        match release(
            bun,
            root,
            (&head, package),
            required(age.as_ref(), package),
            now,
        ) {
            Ok(young) => checked.found.extend(young),
            Err(why) => checked.unproved.push(why),
        }
    }
    for (name, source) in other {
        checked.unproved.push(format!(
            "{name}@{source} is not from a package registry, so no publish time is known for it"
        ));
    }
    let replaces = |young: &Young| !only_in(&base, &head, &young.package).is_empty();
    if checked.found.iter().any(replaces) {
        let before = (base_lock.unwrap_or_default(), &base);
        match fixes(scanner, root, before, &head, now) {
            Ok(fixes) => checked
                .found
                .retain(|one| !fixes.contains(&(one.package.clone(), one.version.clone()))),
            Err(why) => checked.unproved.push(format!(
                "whether a young version fixes a known fault is not known: {why}"
            )),
        }
    }
    checked
}
