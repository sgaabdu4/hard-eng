use crate::address;
use crate::first_scan;
use crate::git::{self, Added, Earlier};
use crate::named_value::{self, beside_its_name};
use crate::plain;
use crate::private::PrivateFolder;
use crate::private_text::{self, Reads};
use crate::report::{Location, Outcome};
use crate::rule_cache;
use crate::tools::sha256_hex;
use crate::work;
use flate2::read::{GzDecoder, MultiGzDecoder};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use zip::ZipArchive;

const FOUND_EXIT: i32 = 200;
/// The scanner whose rules `WINDOWS` names.
const VERSION: &str = "2.25.0";
const AUDIT: &str = "kingfisher.repository-audit.v1";
const REPORT: &str = "report.sarif";
const UNPACKED_BYTES: u64 = 1 << 26;
const PACKED_DEPTH: u8 = 8;
// Bzip2, xz, Zstandard, 7-Zip and RAR.
const CLOSED: [&[u8]; 5] = [
    b"BZh",
    b"\xfd7zXZ\x00",
    b"\x28\xb5\x2f\xfd",
    b"7z\xbc\xaf\x27\x1c",
    b"Rar!\x1a\x07",
];
// The scanner takes a file with one of these endings for a packed one and leaves it out of its count.
const PACKED_NAMES: [&str; 45] = [
    "gz", "gzip", "tgz", "bz2", "bzip2", "xz", "tar", "zlib", "asar", "hwp", "msg", "egg", "zip",
    "zipx", "jar", "war", "ear", "aar", "apk", "aab", "ipa", "jmod", "jhm", "jnlp", "nupkg",
    "vsix", "xap", "docx", "xlsx", "pptx", "odt", "ods", "odp", "odg", "odf", "epub", "gadget",
    "kmz", "widget", "xpi", "sketch", "pages", "key", "numbers", "hwpx",
];
/// Rules of the program beside those of the scanner.
const RULES: &str = include_str!("secret-rules.yml");
const RULES_FILE: &str = "rules.yml";
/// The rule of the scanner for a password in an address.
const ADDRESS: &str = "betterleaks.generic-credential-uri";
const MONGO: &str = "betterleaks.mongodb-connection-string";
/// An own rule, and the rules of the scanner that name the same key.
const TWICE: [(&str, &[&str]); 2] = [
    ("hard-eng.stripe-key", &["betterleaks.stripe-access-token"]),
    (
        "hard-eng.service-key",
        &[
            "betterleaks.supabase-project-api-key",
            "betterleaks.artifactory-api-key",
            "betterleaks.artifactory-reference-token",
        ],
    ),
];
const KEY_STORE: &str = "hard-eng.pkcs12-file";
const PASSWORD: &str = "hard-eng.password";
const FIREBASE: &str = "betterleaks.gcp-api-key";
/// The endings of program text. Settings in a folder of tests can hold a password that works.
const PROGRAM_TEXT: [&str; 22] = [
    "c", "cjs", "cpp", "cs", "cts", "dart", "ex", "exs", "go", "java", "js", "jsx", "kt", "mjs",
    "mts", "php", "py", "rb", "rs", "swift", "ts", "tsx",
];
const DATABASE: &str = "hard-eng.database-address";
const SERVICE: &str = "hard-eng.service-address";
pub(crate) const ADDRESS_RULES: [&str; 4] = [ADDRESS, MONGO, DATABASE, SERVICE];
const FLAGS: [&str; 12] = [
    "scan",
    "--no-validate",
    "--no-update-check",
    "--git-history=none",
    "--no-ignore",
    "--no-safe-list",
    "--no-limits",
    "--no-dedup",
    "--no-extract-archives",
    "--confidence=low",
    "--redact",
    "--format=sarif",
];
const ALL_RULES: [&str; 1] = ["--output=report.sarif"];
const OWN_RULES: &str = "--rules-path=rules.yml";

// Each rule that looks for a second part some lines away, with that number of lines. The scanner
// names only the line of the first part, and the part that it does not name can be the secret.
const WINDOWS: [(&str, u32); 35] = [
    ("betterleaks.adobe-client-secret", 5),
    ("betterleaks.alibaba-secret-key", 5),
    ("betterleaks.alibaba-sts-access-key-secret", 10),
    ("betterleaks.auth0-client-secret.1", 10),
    ("betterleaks.aws-access-token", 5),
    ("betterleaks.aws-session-token", 5),
    ("betterleaks.azure-ad-client-secret", 8),
    ("betterleaks.azure-storage-account-key", 8),
    ("betterleaks.browserstack-access-key.1", 5),
    ("betterleaks.cloudflare-api-key.2", 5),
    ("betterleaks.contentful-delivery-api-token", 5),
    ("betterleaks.cypress-record-key", 5),
    ("betterleaks.dropbox-api-token", 5),
    ("betterleaks.exoscale-api-key", 5),
    ("betterleaks.github-app-client-secret", 5),
    ("betterleaks.github-legacy-oauth-client-secret", 5),
    ("betterleaks.langfuse-secret-key.1", 5),
    ("betterleaks.miro-client-secret", 5),
    ("betterleaks.mux-access-token-secret.1", 5),
    ("betterleaks.ovh-application-secret", 20),
    ("betterleaks.paypal-client-secret.1", 5),
    ("betterleaks.polymarket-api-key", 20),
    ("betterleaks.razorpay-key-secret.1", 5),
    ("betterleaks.salesforce-access-token.1", 30),
    ("betterleaks.snowflake-programmatic-access-token.1", 30),
    ("betterleaks.tableau-personal-access-token.1", 20),
    ("betterleaks.upstash-redis-rest-token.1", 5),
    ("betterleaks.upstash-vector-rest-token.1", 5),
    ("betterleaks.wiz-client-secret.1", 5),
    ("betterleaks.zoho-client-secret.1", 5),
    ("betterleaks.zoom-client-secret", 5),
    ("kingfisher.azure-openai.api-key", 5),
    ("kingfisher.browser-use.api-key", 5),
    ("kingfisher.higgsfield.split", 2),
    ("kingfisher.modal-token-secret", 3),
];

/// One copy that the scanner reads. The copy at place `i` of a list is `n/<i>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub size: u64,
    /// There is a copy under its own name in `p` too.
    pub named: bool,
    /// `None`: the changed lines are not known, so every finding in the file counts.
    pub added: Option<BTreeSet<u32>>,
    /// The commit of the branch that holds this state of the file, when the working tree does not,
    /// or zeros for a staged one.
    pub commit: Option<String>,
    /// The copy holds only the path of the file.
    pub is_name: bool,
    /// For a commit the text of the same file in the base. A secret there is sent already.
    pub sent: Arc<str>,
}

impl File {
    /// The copy in `p` and `q`. Several commits can hold one file, so the commit is the first folder.
    fn copy_name(&self) -> String {
        match &self.commit {
            Some(commit) => format!("{commit}/{}", self.path),
            None => self.path.clone(),
        }
    }
}

// The fields that hold the secret are not declared, so they are never copied out of the report.
#[derive(Deserialize)]
struct Report {
    version: String,
    runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    tool: Tool,
    results: Vec<Finding>,
    properties: Properties,
}

#[derive(Deserialize)]
struct Tool {
    driver: Driver,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Driver {
    semantic_version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Finding {
    rule_id: String,
    locations: Vec<Place>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Place {
    physical_location: Physical,
    #[serde(default)]
    properties: Extra,
}

/// Where Git holds the text, which the scanner tells only for the history.
#[derive(Deserialize, Default)]
struct Extra {
    git_metadata: Option<InGit>,
}

#[derive(Deserialize)]
struct InGit {
    commit: Commit,
    file: InCommit,
}

#[derive(Deserialize)]
struct Commit {
    id: String,
    date: String,
}

#[derive(Deserialize)]
struct InCommit {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Physical {
    artifact_location: Artifact,
    region: Region,
}

#[derive(Deserialize)]
struct Artifact {
    uri: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Region {
    start_line: u32,
    #[serde(default)]
    start_column: u32,
    end_line: u32,
    #[serde(default)]
    end_column: u32,
}

#[derive(Deserialize)]
struct Properties {
    repository_audit: Audit,
}

#[derive(Deserialize)]
struct Audit {
    schema: String,
    summary: Summary,
    repositories: Vec<Folder>,
}

#[derive(Deserialize)]
struct Summary {
    discovered: usize,
    scan_succeeded: usize,
    scan_partial: usize,
    scan_failed: usize,
    pending: usize,
}

#[derive(Deserialize)]
struct Folder {
    repository: String,
    scan: Phase,
    stats: Stats,
}

#[derive(Deserialize)]
struct Phase {
    status: String,
}

#[derive(Deserialize)]
struct Stats {
    findings: usize,
    blobs_scanned: usize,
    bytes_scanned: u64,
}

type Place3 = (String, Option<u32>, String);
type Places = BTreeSet<Place3>;

/// The text that each finding of a scanner points at, or `None` where it cannot be read. It can be
/// a secret, so it is compared and never printed.
pub(crate) type Texts = BTreeMap<Place3, Vec<Option<Vec<u8>>>>;

/// `copies` is the folder that the scanner read.
pub fn read(report: &str, exit: Option<i32>, files: &[File], copies: &Path) -> Outcome {
    let judged = judged(report, exit, files, copies);
    judged.map_or_else(Outcome::Invalid, |(places, _)| outcome(places))
}

const FOUND: &str = "looks like a secret. Remove it, read it from the environment, and replace the key if it left this machine";

fn outcome(places: Places) -> Outcome {
    let locations = places.into_iter().map(|(file, line, rule)| Location {
        file,
        line,
        rule: Some(rule),
        message: Some(FOUND.to_owned()),
    });
    Outcome::of(locations.collect())
}

fn judged(
    text: &str,
    exit: Option<i32>,
    files: &[File],
    copies: &Path,
) -> Result<(Places, Texts), String> {
    let results = results(text, exit, files)?;
    places(&results, files, copies, window)
}

/// Whether the first scan names a candidate that the rules with their filters must judge.
fn has_candidate(
    text: &str,
    exit: Option<i32>,
    files: &[File],
    copies: &Path,
) -> Result<bool, String> {
    let results = results(text, exit, files)?;
    if results
        .iter()
        .any(|finding| ![first_scan::GENERIC, PASSWORD].contains(&finding.rule_id.as_str()))
    {
        return Ok(true);
    }
    let near = places(&results, files, copies, |_| first_scan::GENERIC_LINES)?;
    Ok(!near.0.is_empty())
}

/// What the scanner found, when its report proves that it read each copy.
fn results(text: &str, exit: Option<i32>, files: &[File]) -> Result<Vec<Finding>, String> {
    let run = ran(text, exit)?;
    proved(&run.properties.repository_audit, &run.results, files)?;
    Ok(run.results)
}

/// The run of a report of the right scanner.
fn ran(text: &str, exit: Option<i32>) -> Result<Run, String> {
    let code = exit.ok_or("the secret scanner ended with no exit code")?;
    if code != 0 && code != FOUND_EXIT {
        return Err(format!("the secret scanner failed with exit code {code}"));
    }
    // A parser message can quote the report, so it is dropped.
    let report: Report = serde_json::from_str(text)
        .map_err(|_| "the secret scanner wrote no report in the expected SARIF form".to_owned())?;
    if report.version != "2.1.0" {
        return Err("the secret scanner report has an unknown SARIF version".into());
    }
    let [run] = <[Run; 1]>::try_from(report.runs)
        .map_err(|_| "the secret scanner report does not hold one run".to_owned())?;
    if run.tool.driver.semantic_version != VERSION {
        return Err(format!(
            "the secret scanner is not version {VERSION}, whose rules the program knows"
        ));
    }
    if (code == FOUND_EXIT) == run.results.is_empty() {
        return Err("the exit code of the secret scanner and its report disagree".into());
    }
    Ok(run)
}

/// How far from its line a rule looks for the second part of a secret.
fn window(rule: &str) -> u32 {
    let window = WINDOWS.iter().find(|(name, _)| *name == rule);
    window.map_or(0, |(_, lines)| *lines)
}

/// Whether the finding of a rule names the whole secret. Another rule can leave a part unnamed.
pub(crate) fn is_whole(rule: &str) -> bool {
    // Words behind the name say where the finding stands.
    window(rule.split(' ').next().unwrap_or(rule)) == 0
}

/// The text of the copy that the scanner read, from its columns.
fn span(place: &Place, copies: &Path) -> Option<Vec<u8>> {
    let region = &place.physical_location.region;
    let first = usize::try_from(region.start_line).ok()?.checked_sub(1)?;
    let more = usize::try_from(region.end_line.checked_sub(region.start_line)?).ok()?;
    let copy = fs::read(copies.join(place.uri())).ok()?;
    let lines: Vec<&[u8]> = copy.split(|byte| *byte == b'\n').collect();
    let lines = lines.get(first..=first.checked_add(more)?)?;
    let text = String::from_utf8(lines.join(&b'\n')).ok()?;
    let last = text.rfind('\n').map_or(0, |end| end + 1);
    let at = |line: usize, column: u32| {
        let rest = text.get(line..)?.split('\n').next()?;
        Some(line + address::offset(rest, column)?)
    };
    let found = text.get(at(0, region.start_column)?..at(last, region.end_column)?)?;
    Some(found.as_bytes().to_vec())
}

/// Each folder that the scanner was given is scanned to its end.
fn completed(audit: &Audit) -> Result<(), String> {
    if audit.schema != AUDIT {
        return Err("the secret scanner report has an unknown audit form".into());
    }
    let Summary {
        discovered,
        scan_succeeded,
        scan_partial,
        scan_failed,
        pending,
    } = audit.summary;
    let folders = &audit.repositories;
    if [scan_partial, scan_failed, pending] != [0, 0, 0]
        || scan_succeeded != discovered
        || discovered != folders.len()
        || folders.iter().any(|one| one.scan.status != "completed")
    {
        return Err("the secret scan did not complete".into());
    }
    Ok(())
}

fn proved(audit: &Audit, results: &[Finding], files: &[File]) -> Result<(), String> {
    completed(audit)?;
    let folders = &audit.repositories;
    // The count can be higher: it holds the parts that the scanner does not report by themselves.
    for folder in folders {
        let name = folder.repository.rsplit('/').next().unwrap_or_default();
        let start = format!("./{name}/");
        let named = results.iter().flat_map(|finding| &finding.locations);
        let named = named.filter(|place| place.uri().starts_with(&start));
        if folder.stats.findings < named.count() {
            return Err("the secret scanner report does not hold its own count of findings".into());
        }
    }
    let read = |name: &str| folders.iter().find(|one| one.repository.ends_with(name));
    let named = files.iter().filter(|file| file.named).count();
    if named > 0 {
        let copies =
            read("/p").ok_or("the secret scanner did not read the copies with their own names")?;
        let read = copies.stats.blobs_scanned;
        if read != named {
            return Err(format!(
                "the secret scanner read {read} of {named} copies with their own names"
            ));
        }
    }
    let copies =
        read("/n").ok_or("the secret scanner did not read its copies of the changed files")?;
    let size: u64 = files.iter().map(|file| file.size).sum();
    let Stats {
        blobs_scanned,
        bytes_scanned,
        ..
    } = copies.stats;
    if blobs_scanned != files.len() || bytes_scanned != size {
        return Err(format!(
            "the secret scanner read {bytes_scanned} of {size} bytes in {blobs_scanned} of {} files",
            files.len()
        ));
    }
    Ok(())
}

impl Place {
    fn uri(&self) -> &str {
        &self.physical_location.artifact_location.uri
    }

    /// What the finding names in the text of the copy.
    fn value<'a>(&self, copy: &'a str) -> Option<&'a str> {
        let region = &self.physical_location.region;
        let place = |number: u32, column: u32| {
            let skipped = usize::try_from(number.checked_sub(1)?).ok()?;
            let line = copy.split_inclusive('\n').nth(skipped)?;
            let start = line.as_ptr().addr() - copy.as_ptr().addr();
            Some(start + address::offset(line, column)?)
        };
        let start = place(region.start_line, region.start_column)?;
        copy.get(start..place(region.end_line, region.end_column)?)
    }

    /// The file, whether the changed lines are out of this copy, and the first and last line.
    fn read<'a>(&self, files: &'a [File]) -> Option<(&'a File, bool, (u32, u32))> {
        let uri = self.uri();
        let (folder, name) = uri.strip_prefix("./").unwrap_or(uri).split_once('/')?;
        // A numbered copy starts with one line end that the file does not have.
        let (file, ahead) = match folder {
            "n" | "m" => (name.parse().ok().and_then(|at: usize| files.get(at)), 1),
            "p" | "q" => (
                files
                    .iter()
                    .find(|file| file.named && file.copy_name() == name),
                0,
            ),
            _ => return None,
        };
        let region = &self.physical_location.region;
        let start = region.start_line.saturating_sub(ahead);
        let end = region.end_line.saturating_sub(ahead).max(start);
        Some((file?, matches!(folder, "m" | "q"), (start, end)))
    }
}

/// Whether the text holds the value as a whole one and not as a part of a longer one. A short value
/// can stand anywhere by chance.
fn holds(text: &str, value: &str) -> bool {
    let is_part = |one: char| one.is_alphanumeric() || one == '_' || one == '-';
    value.len() >= 8
        && text.match_indices(value).any(|(at, _)| {
            let front = text.get(..at).unwrap_or_default();
            let rest = text.get(at + value.len()..).unwrap_or_default();
            !front.ends_with(is_part) && !rest.starts_with(is_part)
        })
}

/// The lines of the copies whose value decides whether they count: a password in an address, and
/// what stands under a common name of a key.
fn read_lines<'a>(results: &'a [Finding], copies: &Path) -> BTreeMap<(&'a str, u32), String> {
    let mut wanted: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
    let is_read = |finding: &&Finding| {
        [ADDRESS, MONGO, first_scan::GENERIC].contains(&finding.rule_id.as_str())
    };
    let found = results.iter().filter(is_read);
    for place in found.flat_map(|finding| &finding.locations) {
        let line = place.physical_location.region.start_line;
        wanted.entry(place.uri()).or_default().insert(line);
    }
    let mut lines = BTreeMap::new();
    for (name, wanted) in wanted {
        let copy = fs::read(copies.join(name)).unwrap_or_default();
        for (number, line) in (1..).zip(copy.split(|byte| *byte == b'\n')) {
            if wanted.contains(&number)
                && let Ok(line) = str::from_utf8(line)
            {
                lines.insert((name, number), line.to_owned());
            }
        }
    }
    lines
}

fn places(
    results: &[Finding],
    files: &[File],
    copies: &Path,
    window: impl Fn(&str) -> u32,
) -> Result<(Places, Texts), String> {
    let lines = read_lines(results, copies);
    let opens_nothing = |place: &Place| {
        let region = &place.physical_location.region;
        let line = lines.get(&(place.uri(), region.start_line))?;
        let (start, end) = (region.start_column, region.end_column);
        let is_example = address::is_example_login(line, start, end) == Some(true);
        Some(is_example || address::is_local(line, start, end)?)
    };
    let is_example_address = |place: &Place| {
        let region = &place.physical_location.region;
        let line = lines.get(&(place.uri(), region.start_line))?;
        address::is_example_address(line, region.start_column, region.end_column)
    };
    let is_id = |place: &Place, path: &str| {
        let region = &place.physical_location.region;
        let line = lines.get(&(place.uri(), region.start_line))?;
        let start = address::offset(line, region.start_column)?;
        let end = address::offset(line, region.end_column)?;
        let is_one_line = region.start_line == region.end_line;
        Some(is_one_line && named_value::is_no_secret(line, (start, end), path, is_test_code(path)))
    };
    let mut read: BTreeMap<&str, Option<String>> = BTreeMap::new();
    let is_app_key = |place: &Place, path: &str| {
        let region = &place.physical_location.region;
        let name = path.rsplit('/').next();
        let copy = fs::read_to_string(copies.join(place.uri())).ok();
        copy.filter(|_| name == Some("firebase-messaging-sw.js"))
            .map(|copy| opens_an_app(&copy, region.start_line, region.start_column))
    };
    let mut before = BTreeSet::new();
    let mut now = Vec::new();
    for finding in results {
        if finding.locations.is_empty() {
            return Err("the secret scanner reports a finding with no place".into());
        }
        for place in &finding.locations {
            let (file, is_before, lines) = place
                .read(files)
                .ok_or("the secret scanner names a file that it was not given")?;
            // An old key that an own rule finds alone stays new for the rule that needs its address.
            let is_own = TWICE.iter().any(|(own, _)| *own == finding.rule_id);
            let at = (
                (&file.path, &file.commit),
                lines,
                (place.physical_location.region.start_column, is_own),
            );
            if is_before {
                before.insert(at);
                continue;
            }
            let is_made_up = match finding.rule_id.as_str() {
                ADDRESS => opens_nothing(place) == Some(true),
                MONGO => is_example_address(place) == Some(true),
                PASSWORD => is_example(&file.path),
                first_scan::GENERIC => is_id(place, &file.path) == Some(true),
                FIREBASE => {
                    has_firebase_name(&file.path) || is_app_key(place, &file.path) == Some(true)
                }
                _ => false,
            };
            // The scanner does not name the second part of such a secret, and that one can be new.
            let is_whole = window(&finding.rule_id) == 0 && !file.is_name;
            if !file.sent.is_empty() && is_whole {
                let copy = read
                    .entry(place.uri())
                    .or_insert_with(|| fs::read_to_string(copies.join(place.uri())).ok());
                let value = copy.as_deref().and_then(|copy| place.value(copy));
                if value.is_some_and(|value| holds(&file.sent, value)) {
                    continue;
                }
            }
            if !is_made_up {
                now.push((file, finding.rule_id.as_str(), at, place));
            }
        }
    }
    let mut places = Places::new();
    let mut texts = Texts::new();
    for (file, rule, at, place) in now {
        let (_, (start, end), _) = at;
        let line = match &file.added {
            // The scanner gives line 0 where it counts no lines.
            Some(added) if start > 0 => {
                let window = window(rule);
                let near = start.saturating_sub(window)..=end.saturating_add(window);
                if let Some(line) = added.range(start..=end).next() {
                    Some(*line)
                } else if added.range(near).next().is_some() || !before.contains(&at) {
                    Some(start)
                } else {
                    continue;
                }
            }
            _ => None,
        };
        let rule = if file.is_name {
            format!("{rule} in the name of the file or of a folder")
        } else {
            rule.to_owned()
        };
        let key = (
            file.path.clone(),
            line,
            named_in(&rule, file.commit.as_deref()),
        );
        texts
            .entry(key.clone())
            .or_default()
            .push(span(place, copies));
        places.insert(key);
    }
    // The own rules are for the keys that the filters of the scanner drop.
    let named: Vec<_> = places
        .iter()
        .flat_map(|(file, line, rule)| {
            let same = TWICE
                .iter()
                .filter(|(_, theirs)| theirs.contains(&rule.as_str()));
            same.map(|(own, _)| (file.clone(), *line, (*own).to_owned()))
        })
        .collect();
    for place in &named {
        places.remove(place);
    }
    Ok((places, texts))
}

/// The line belongs to the file in that commit, which a push sends also when a later one takes the
/// secret out, or to its staged text.
fn named_in(rule: &str, commit: Option<&str>) -> String {
    match commit.map(|commit| commit.get(..12).unwrap_or(commit)) {
        Some(_) if commit == Some(git::STAGED) => {
            format!(
                "{rule} in the staged text, which the next commit takes: run `git add` for the repaired file"
            )
        }
        Some(commit) => {
            format!(
                "{rule} in commit {commit}, which a push still sends: rewrite that commit. If other people build on its branch, name the branch as `base_branch` in the hard-eng.json of that branch"
            )
        }
        None => rule.to_owned(),
    }
}

/// A test signs in with a password that it made up, and a skill text shows one. The rule for a
/// plain password cannot tell it from a real one; each rule for a real key still counts there.
fn is_example(path: &str) -> bool {
    let path = path.to_lowercase();
    let is_skill_text = path.ends_with(".md")
        && path
            .split('/')
            .rev()
            .skip(1)
            .any(|folder| folder == "skills");
    is_skill_text || is_test_code(&path)
}

/// The files that Firebase writes for an app. Its key goes out with each app and opens nothing by
/// itself, and the build reads the file from the project.
fn has_firebase_name(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default();
    [
        "google-services.json",
        "GoogleService-Info.plist",
        "firebase_options.dart",
    ]
    .contains(&name)
}

/// Whether the key from this place on is the `apiKey` in the settings of a Firebase app. The worker
/// for push messages holds them as text, because no build fills it in. A person writes this file, so
/// another key of Google can stand in it too.
fn opens_an_app(text: &str, line: u32, column: u32) -> bool {
    let above: usize = (1..line)
        .zip(text.split_inclusive('\n'))
        .map(|(_, line)| line.len())
        .sum();
    let at = text
        .get(above..)
        .and_then(|rest| address::offset(rest.lines().next()?, column));
    let Some((front, rest)) = at.and_then(|at| text.split_at_checked(above + at)) else {
        return false;
    };
    let name = front.trim_end_matches(|one: char| one.is_whitespace() || "\"'`:".contains(one));
    let is_word = |one: char| one.is_alphanumeric() || one == '_' || one == '$';
    let is_named = name
        .strip_suffix("apiKey")
        .is_some_and(|front| !front.ends_with(is_word));
    let object = [
        front.rsplit('{').next().unwrap_or_default(),
        rest.split('}').next().unwrap_or_default(),
    ];
    let has = |word: &str| object.iter().any(|side| side.contains(word));
    is_named && has("messagingSenderId") && (has("projectId") || has("appId"))
}

fn is_test_code(path: &str) -> bool {
    let path = path.to_lowercase();
    let mut folders: Vec<&str> = path.split('/').collect();
    let name = folders.pop().unwrap_or_default();
    let Some((stem, ending)) = name.rsplit_once('.') else {
        return false;
    };
    let is_in = |names: &[&str]| folders.iter().any(|folder| names.contains(folder));
    let is_test_name = [".test", ".spec", "_test", "_spec"]
        .iter()
        .any(|end| stem.ends_with(end))
        || stem.starts_with("test_") && ending == "py";
    PROGRAM_TEXT.contains(&ending)
        && (is_test_name || is_in(&["test", "tests", "__tests__", "integration_test"]))
}

/// A file that a test writes itself. A file in `fixtures` can hold the answer of a real machine.
fn is_snapshot(path: &str) -> bool {
    path.ends_with(".snap") || path.ends_with(".ambr") || path.contains("__snapshots__/")
}

/// Enough for the first run on a machine, which compiles the rules.
pub const TIME_LIMIT: Duration = Duration::from_secs(300);

/// `tree` is the state that is judged. A file with other bytes stops the scan.
pub fn scan(
    scanner: &Path,
    root: &Path,
    (added, tree): (&Added, Option<&str>),
    limit: Duration,
) -> Outcome {
    scan_by(
        (root, tree),
        (added, &[]),
        || first_scan::rules(scanner, None, output),
        |folder, args| {
            let mut command = work::tool_command(scanner, folder);
            within(command.args(args), limit).map(|status| status.code())
        },
    )
    .0
}

fn output(mut command: Command) -> Result<Output, String> {
    command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("the secret scanner cannot start: {}", error.kind()))
}

/// The folder of the compiled rules. They belong to one set of rules and one scanner program.
pub fn rules_folder(data: &Path, scanner: &Path) -> PathBuf {
    let key = sha256_hex(format!("{}\n{RULES}", git::shown(scanner)).as_bytes());
    data.join("secret-rules").join(key)
}

/// Lets the scanner compile its rules for this data folder, with one small file to read.
pub fn compile_rules(scanner: &Path, data: &Path) -> Result<(), String> {
    let kept = rules_folder(data, scanner);
    let first = first_scan::rules(scanner, Some(&kept), output)?;
    if rule_cache::has_rules(&kept) {
        return Ok(());
    }
    let temp = PrivateFolder::create(&git::temp_dir(), "hard-eng-rules")
        .map_err(|error| format!("there is no folder for the rules: {error}"))?;
    write(temp.path(), RULES_FILE, RULES.as_bytes())?;
    write(temp.path(), first_scan::RULES_FILE, &first)?;
    write(temp.path(), "n/0", b"a\n")?;
    // Both scans use the same compiled patterns. The second start is short, and it compiles them
    // too if a scanner ever tells the two sets apart.
    for own in [&ALL_RULES[..], &first_scan::FLAGS] {
        rule_cache::with_rules(&kept, temp.path(), |folder| {
            let mut command = work::tool_command(scanner, temp.path());
            command.args(FLAGS).args(own).arg(OWN_RULES);
            within(command.arg("./n").arg(rule_cache::flag(folder)), TIME_LIMIT)
        })?;
    }
    if rule_cache::has_rules(&kept) {
        return Ok(());
    }
    Err(format!(
        "the scanner left no compiled rules in {}. It takes only a folder in which no other account can write, and the same for each folder above it. Next step: take that right from others there, or name another folder in TMPDIR",
        git::shown(&kept)
    ))
}

/// `first` gives the rules of the first scan. `start` starts the scanner in the folder with the
/// arguments and gives its exit code. The second value is the number of copies that it read.
pub(crate) fn scan_by(
    state: (&Path, Option<&str>),
    changes: (&Added, &[Earlier]),
    first: impl FnOnce() -> Result<Vec<u8>, String>,
    start: impl FnMut(&Path, &[OsString]) -> Result<Option<i32>, String>,
) -> (Outcome, usize, Texts) {
    match scanned(state, changes, first, start) {
        Ok((places, count, texts)) => (outcome(places), count, texts),
        Err(why) => (Outcome::Invalid(why), 0, Texts::new()),
    }
}

const IN_HISTORY: &str = "was committed, so removing the line does not take it out of the history: revoke this key and make a new one";

/// Each key in the Git history of the project folder `root` that no file of `now` holds and whose fingerprint
/// is not in `revoked`, named one time with a commit that holds it. `now` is the files in which the scan of the files named a key. The rules and filters are those of that scan.
pub(crate) fn history_by(
    (root, store): (&Path, &Path),
    (now, revoked): (&[String], &[String]),
    start: impl FnOnce(&Path, &[OsString]) -> Result<Option<i32>, String>,
) -> Outcome {
    history(root, store, (now, revoked), start).map_or_else(Outcome::Invalid, Outcome::of)
}

fn history(
    root: &Path,
    store: &Path,
    (now, revoked): (&[String], &[String]),
    start: impl FnOnce(&Path, &[OsString]) -> Result<Option<i32>, String>,
) -> Result<Vec<Location>, String> {
    let temp = PrivateFolder::create(&git::temp_dir(), "hard-eng-history")
        .map_err(|error| format!("there is no folder for the history: {error}"))?;
    write(temp.path(), RULES_FILE, RULES.as_bytes())?;
    let flags = FLAGS.map(|flag| match flag {
        "--git-history=none" => "--git-history=full",
        other => other,
    });
    let mut args = work::os(&flags);
    args.extend(work::os(&ALL_RULES));
    args.push(OsString::from(OWN_RULES));
    args.push(store.into());
    let code = start(temp.path(), &args)?;
    let report = fs::read_to_string(temp.path().join(REPORT)).unwrap_or_default();
    let run = ran(&report, code)?;
    completed(&run.properties.repository_audit)?;
    // The history names each file from the top folder, and the project can be a folder in it.
    let prefix = git::prefix(root).map_err(|error| error.0)?;
    // One text of one file of one commit, so it is read one time.
    let mut texts: BTreeMap<(String, String, String), Vec<Finding>> = BTreeMap::new();
    for finding in run.results {
        for place in finding.locations {
            // Without it the scanner read a file of Git itself, which no commit holds.
            let Some(of) = &place.properties.git_metadata else {
                continue;
            };
            if !of.file.path.starts_with(&prefix) {
                continue;
            }
            let at = (
                of.commit.date.clone(),
                of.commit.id.clone(),
                of.file.path.clone(),
            );
            texts.entry(at).or_default().push(Finding {
                rule_id: finding.rule_id.clone(),
                locations: vec![place],
            });
        }
    }
    // The files are read only where the history names a key.
    let files = now.iter().filter(|_| !texts.is_empty());
    let held: Vec<String> = files
        .filter_map(|path| git::project_text(root, path))
        .collect();
    let mut told = BTreeSet::new();
    let mut locations = Vec::new();
    for ((_, commit, path), mut findings) in texts {
        // A text that Git cannot give leaves the filters nothing to read, so the finding counts.
        let content = git::blob_from_top(root, &commit, &path).unwrap_or_default();
        write(temp.path(), "n/0", &read_as_is(&content))?;
        let mut added = BTreeSet::new();
        // The numbered copy starts with one line end that the text does not have.
        for place in findings.iter_mut().flat_map(|one| &mut one.locations) {
            "./n/0".clone_into(&mut place.physical_location.artifact_location.uri);
            let region = &mut place.physical_location.region;
            added.insert(region.start_line);
            region.start_line += 1;
            region.end_line += 1;
        }
        let file = File {
            path: path.strip_prefix(&prefix).unwrap_or(&path).to_owned(),
            size: 0,
            named: false,
            added: Some(added),
            commit: None,
            is_name: false,
            sent: "".into(),
        };
        let (places, spans) = places(&findings, &[file], temp.path(), window)?;
        let short = commit.get(..12).unwrap_or(&commit);
        for key in places {
            let value = spans
                .get(&key)
                .and_then(|all| all.first().cloned().flatten());
            let (file, line, rule) = key;
            let shown = value
                .as_deref()
                .and_then(|value| str::from_utf8(value).ok());
            if shown.is_some_and(|value| held.iter().any(|text| holds(text, value))) {
                continue;
            }
            // One key stands in many states of a file, and is named one time.
            let same = value.unwrap_or_else(|| format!("{commit} {file} {line:?}").into_bytes());
            // Tells one key from another in the settings without holding it.
            let digest = sha256_hex(&[rule.as_bytes(), b"\n", &same].concat());
            let fingerprint = digest.get(..16).unwrap_or(&digest);
            if !revoked.iter().any(|one| one == fingerprint) && told.insert((rule.clone(), same)) {
                locations.push(Location {
                    file,
                    line,
                    rule: Some(format!(
                        "{rule} in commit {short} of the Git history (key {fingerprint}): revoke and replace this key, then list {fingerprint} under revoked_keys in hard-eng.json"
                    )),
                    message: Some(IN_HISTORY.to_owned()),
                });
            }
        }
    }
    Ok(locations)
}

// The scanner sees only copies: no setting, ignore file or skipped path of the project reaches it.
fn scanned(
    state: (&Path, Option<&str>),
    changes: (&Added, &[Earlier]),
    first: impl FnOnce() -> Result<Vec<u8>, String>,
    mut start: impl FnMut(&Path, &[OsString]) -> Result<Option<i32>, String>,
) -> Result<(Places, usize, Texts), String> {
    let temp = PrivateFolder::create(&git::temp_dir(), "hard-eng-secrets")
        .map_err(|error| format!("there is no folder for the copies: {error}"))?;
    let (files, own) = copy_changes(state, changes, temp.path())?;
    if files.is_empty() {
        return Ok((Places::new(), 0, Texts::new()));
    }
    write(temp.path(), RULES_FILE, RULES.as_bytes())?;
    write(temp.path(), first_scan::RULES_FILE, &first()?)?;
    let mut scan = |own: &[&str], report: &str| {
        let mut args = work::os(&FLAGS);
        args.extend(work::os(own));
        args.push(OsString::from(OWN_RULES));
        args.push(OsString::from("./n"));
        for name in ["p", "m", "q"] {
            if temp.path().join(name).is_dir() {
                args.push(OsString::from(format!("./{name}")));
            }
        }
        let code = start(temp.path(), &args)?;
        let report = fs::read_to_string(temp.path().join(report)).unwrap_or_default();
        Ok::<_, String>((report, code))
    };
    let (report, code) = scan(&first_scan::FLAGS, first_scan::REPORT)?;
    let (mut places, texts) = if has_candidate(&report, code, &files, temp.path())? {
        let (report, code) = scan(&ALL_RULES, REPORT)?;
        judged(&report, code, &files, temp.path())?
    } else {
        (Places::new(), Texts::new())
    };
    for (file, line, rule) in own {
        // The scanner names most of these addresses too, by a rule of its own.
        let is_named = places.iter().any(|one| one.0 == file && one.1 == line);
        if ![DATABASE, SERVICE].contains(&rule.as_str()) || !is_named {
            places.insert((file, line, rule));
        }
    }
    Ok((places, files.len(), texts))
}

// What the scanner prints can hold the secret, so it is never read.
fn within(command: &mut Command, limit: Duration) -> Result<ExitStatus, String> {
    let failed = |error: std::io::Error| format!("the secret scanner cannot run: {}", error.kind());
    let end = Instant::now() + limit;
    let mut run = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("the secret scanner cannot start: {}", error.kind()))?;
    loop {
        if let Some(status) = run.try_wait().map_err(failed)? {
            return Ok(status);
        }
        if Instant::now() >= end {
            run.kill().and_then(|()| run.wait()).map_err(failed)?;
            return Err(format!(
                "the secret scanner did not end within {} seconds",
                limit.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Writes `n/<i>` for each file and packed member, and `p/<path>` for each file that is not packed
/// and has no packed name.
/// `m/<i>` and `q/<path>` are the same without the text of the changed lines: a finding that they
/// do not have is new, also on a line that did not change. The second value names each file that is
/// or holds a key store: it is encrypted, so its name is all that there is to find.
fn copy_changes(
    (root, tree): (&Path, Option<&str>),
    (added, earlier): (&Added, &[Earlier]),
    folder: &Path,
) -> Result<(Vec<File>, Places), String> {
    let mut lines: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
    for line in &added.lines {
        lines.entry(&line.path).or_default().insert(line.line);
    }
    let mut changed: BTreeMap<&str, Option<BTreeSet<u32>>> = lines
        .into_iter()
        .map(|(path, lines)| (path, Some(lines)))
        .collect();
    // A link or a submodule holds no file content of its own.
    for path in &added.unknown {
        if git::is_project_file(root, path) {
            changed.insert(path, None);
        }
    }
    let mut files = Vec::new();
    let mut own = Places::new();
    let mut shared = UNPACKED_BYTES;
    let held = tree.map(|tree| git::Held::of(root, tree)).transpose();
    let held = held.map_err(|error| error.0)?;
    let now = |(path, lines): (_, Option<BTreeSet<u32>>)| {
        let content = fs::read(root.join(path))
            .map_err(|error| format!("the changed file {path} cannot be read: {error}"))?;
        // A file can change and come back before the end of the run, and only these bytes are scanned.
        let found = held.as_ref().map(|held| held.compare(path, &content));
        let object = match found.transpose().map_err(|error| error.0)? {
            None | Some(git::Match::Same) => None,
            Some(git::Match::Filtered(object)) => Some((Some(git::STAGED), object)),
            Some(git::Match::Other) => {
                return Err(format!(
                    "{path} changed while the secret check read it. Next step: run the check again"
                ));
            }
        };
        // The changed lines are those of the file on the disk, so all of the stored form counts as new.
        let object = object.map(|(of, bytes)| {
            let all = (1..).zip(bytes.split(|byte| *byte == b'\n'));
            let lines = all.map(|(line, _)| line).collect();
            (path, of, bytes, Some(lines), Arc::default())
        });
        let own = (path, None, content, lines, Arc::default());
        Ok::<_, String>(std::iter::once(own).chain(object))
    };
    // One file at a time, because all of them together can be large.
    let now = changed.into_iter().flat_map(|one| match now(one) {
        Ok(all) => all.map(Ok).collect(),
        Err(why) => vec![Err(why)],
    });
    let earlier = earlier.iter().map(|one| {
        let commit = Some(one.commit.as_str());
        Ok((
            one.path.as_str(),
            commit,
            one.content.clone(),
            one.lines.clone(),
            one.sent.clone(),
        ))
    });
    for one in now.chain(earlier) {
        let (path, commit, content, mut lines, sent): (_, Option<&str>, _, _, Arc<str>) = one?;
        // A file that ten commits write counts one time for each of them, and not ten times for all.
        let mut for_commit = UNPACKED_BYTES;
        let budget = if commit.is_some() {
            &mut for_commit
        } else {
            &mut shared
        };
        let unread = |why: String| named_in(&format!("{path} {why}"), commit);
        let mut here = Places::new();
        let members = members(&content, PACKED_DEPTH, budget)
            .map_err(|why| unread(format!("{why}, so the secret check cannot read it")))?;
        let packed = members.is_some();
        if packed {
            lines = None;
        }
        let members = members.unwrap_or_default();
        if is_key_store(Path::new(path)) || members.iter().any(|member| member.is_key_store) {
            here.insert((path.to_owned(), None, KEY_STORE.to_owned()));
        }
        let members = members.into_iter().map(|member| member.content);
        let named = !packed && !has_packed_name(path);
        let part = |added: Option<BTreeSet<u32>>, sent: Arc<str>| File {
            path: path.to_owned(),
            size: 0,
            named: false,
            added,
            commit: commit.map(str::to_owned),
            is_name: false,
            sent,
        };
        for bytes in std::iter::once(content).chain(members) {
            let text = unicode(bytes).map_err(|why| unread(why.to_owned()))?;
            here.extend(address_passwords(path, &text, lines.as_ref(), &sent));
            // Such a text is no secret, so it is not worth a new history.
            if commit.is_none() {
                here.extend(private_texts(path, &text, lines.as_ref()));
            }
            let file = File {
                named,
                ..part(lines.clone(), sent.clone())
            };
            let name = file.copy_name();
            if named {
                write(folder, &format!("p/{name}"), &text)?;
            }
            let old = lines.as_ref().and_then(|lines| without(&text, lines));
            if let Some(old) = &old {
                write(folder, &format!("m/{}", files.len()), &read_as_is(old))?;
                if named {
                    write(folder, &format!("q/{name}"), old)?;
                }
            }
            numbered(folder, &mut files, file, &read_as_is(&text))?;
            if let Some(again) = beside_its_name(&text) {
                if let Some(old) = old {
                    let old = beside_its_name(&old).unwrap_or(old);
                    write(folder, &format!("m/{}", files.len()), &read_as_is(&old))?;
                }
                let file = part(lines.clone(), sent.clone());
                numbered(folder, &mut files, file, &read_as_is(&again))?;
            }
            if let Some(text) = without_zeros(&text) {
                here.extend(address_passwords(path, &text, None, &sent));
                let file = part(None, sent.clone());
                numbered(folder, &mut files, file, &read_as_is(&text))?;
            }
        }
        if can_hold_a_key(path) {
            let file = File {
                is_name: true,
                ..part(None, Arc::default())
            };
            let copy = read_as_is(name_lines(path).as_bytes());
            numbered(folder, &mut files, file, &copy)?;
        }
        let place = |(path, line, rule): (_, _, String)| (path, line, named_in(&rule, commit));
        own.extend(here.into_iter().map(place));
    }
    Ok((files, own))
}

fn numbered(folder: &Path, files: &mut Vec<File>, file: File, copy: &[u8]) -> Result<(), String> {
    write(folder, &format!("n/{}", files.len()), copy)?;
    files.push(File {
        size: copy.len() as u64,
        ..file
    });
    Ok(())
}

/// A key has at least 16 letters and digits in one piece. It has a digit, or it is long and mixes
/// large and small letters.
fn can_hold_a_key(path: &str) -> bool {
    let is_part = |one: char| one.is_ascii_alphanumeric() || one == '_' || one == '-';
    path.split(|one| !is_part(one)).any(|part| {
        let has = |is: fn(&u8) -> bool| part.as_bytes().iter().any(is);
        let is_mixed = has(u8::is_ascii_uppercase) && has(u8::is_ascii_lowercase);
        part.len() >= 16 && has(u8::is_ascii_digit) || part.len() >= 30 && is_mixed
    })
}

/// The path, and each part of it on a line of its own, with and without its ending: many rules want
/// a line end or a blank behind the key, and a key can hold a dot.
fn name_lines(path: &str) -> String {
    let parts = path.split('/').filter(|part| can_hold_a_key(part));
    let stems = parts
        .clone()
        .flat_map(|part| {
            part.match_indices('.')
                .filter_map(|(dot, _)| part.get(..dot))
        })
        .filter(|stem| can_hold_a_key(stem));
    let mut lines: Vec<&str> = std::iter::once(path).chain(parts).chain(stems).collect();
    lines.sort_unstable();
    lines.dedup();
    lines.iter().flat_map(|line| [line, "\n"]).collect()
}

/// Kingfisher drops such an address when its own database code cannot read a parameter of it, and
/// one with a weak password on every host.
fn address_passwords(
    path: &str,
    text: &[u8],
    changed: Option<&BTreeSet<u32>>,
    sent: &str,
) -> Places {
    let is_new = |line: &str, schemes: &[&str]| {
        let ends = |one: char| one.is_whitespace() || "\"'`".contains(one);
        let mut words = line
            .split(ends)
            .filter(|word| address::opens(word, schemes));
        address::opens(line, schemes)
            && (words.clone().next().is_none() || words.any(|word| !holds(sent, word)))
    };
    let rules = |line: &[u8]| {
        let line =
            str::from_utf8(line).map_or_else(|_| line.escape_ascii().to_string(), str::to_owned);
        let kinds = [
            (DATABASE, &address::DATABASES[..]),
            (SERVICE, &address::SERVICES),
        ];
        kinds.map(|(rule, schemes)| is_new(&line, schemes).then_some(rule))
    };
    (1..)
        .zip(text.split(|byte| *byte == b'\n'))
        .filter(|(number, _)| changed.is_none_or(|changed| changed.contains(number)))
        .flat_map(|(number, line)| {
            rules(line)
                .into_iter()
                .flatten()
                .map(move |rule| (number, rule))
        })
        .map(|(number, rule)| (path.to_owned(), changed.map(|_| number), rule.to_owned()))
        .collect()
}

/// A test of a tool for one machine makes up the folder of a person, also in the snapshot that it
/// writes, and a container has its own, so there only a session counts.
/// Content with no lines, such as a built program, was not written by hand and is not read.
fn private_texts(path: &str, text: &[u8], changed: Option<&BTreeSet<u32>>) -> Places {
    let is_made_up = is_test_code(path) || is_snapshot(path);
    let reads = if is_made_up || private_text::makes_a_machine(path) {
        Reads::None
    } else if private_text::is_of_a_container(path, text) {
        Reads::NoHome
    } else {
        Reads::All
    };
    let lines = (1..).zip(text.split(|byte| *byte == b'\n'));
    lines
        .filter(|(number, _)| changed.is_some_and(|changed| changed.contains(number)))
        .filter_map(|(number, line)| Some((number, str::from_utf8(line).ok()?)))
        .flat_map(|(number, line)| private_text::found(line, reads).map(move |rule| (number, rule)))
        .map(|(number, rule)| (path.to_owned(), Some(number), rule.to_owned()))
        .collect()
}

fn is_key_store(path: &Path) -> bool {
    let ending = path.extension().and_then(|end| end.to_str());
    ending.is_some_and(|end| ["p12", "pfx"].contains(&end.to_ascii_lowercase().as_str()))
}

fn has_packed_name(path: &str) -> bool {
    let ending = Path::new(path).extension().and_then(|end| end.to_str());
    ending.is_some_and(|end| PACKED_NAMES.contains(&end.to_lowercase().as_str()))
}

fn write(folder: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    if !plain::is_inside(Path::new(name)) {
        return Err(format!("{name} is not a path inside the project"));
    }
    let path = folder.join(name);
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&path, bytes))
        .map_err(|error| format!("the copy {name} cannot be written: {error}"))
}

struct Member {
    is_key_store: bool,
    content: Vec<u8>,
}

impl Member {
    fn unnamed(content: Vec<u8>) -> Member {
        Member {
            is_key_store: false,
            content,
        }
    }
}

type Members = Vec<Member>;

// Each member of a zip, gzip or tar file, at each depth. `None` for a file that is not packed.
fn members(bytes: &[u8], depth: u8, budget: &mut u64) -> Result<Option<Members>, &'static str> {
    if CLOSED.iter().any(|start| bytes.starts_with(start)) {
        return Err("is packed in a form that the program cannot open");
    }
    let inner = if bytes.starts_with(b"\x1f\x8b") {
        vec![Member::unnamed(unpacked(
            MultiGzDecoder::new(bytes),
            budget,
        )?)]
    } else if let Some(entries) = tar_entries(bytes, budget)? {
        entries
    } else if let Some(entries) = zip_entries(bytes, budget)? {
        entries
    } else {
        let found = later_gzips(bytes, budget)?;
        if found.is_empty() {
            return Ok(None);
        }
        found
    };
    let depth = depth.checked_sub(1).ok_or("is packed too many times")?;
    let mut all = Vec::new();
    for one in inner {
        let deeper = members(&one.content, depth, budget)?;
        all.push(one);
        all.extend(deeper.unwrap_or_default());
    }
    Ok(Some(all))
}

fn tar_entries(bytes: &[u8], budget: &mut u64) -> Result<Option<Members>, &'static str> {
    const BROKEN: &str = "is a tar file that cannot be opened";
    let mut tar = tar::Archive::new(bytes);
    tar.set_ignore_zeros(true);
    let mut entries = Vec::new();
    // The first header has a checksum, so bytes that are no tar file do not pass for one.
    for (place, entry) in tar.entries().map_err(|_| BROKEN)?.enumerate() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) if place == 0 && bytes.get(257..262) != Some(b"ustar") => return Ok(None),
            Err(_) => return Err(BROKEN),
        };
        let is_key_store = entry.path().is_ok_and(|path| is_key_store(&path));
        let content = unpacked(entry, budget)?;
        entries.push(Member {
            is_key_store,
            content,
        });
    }
    Ok((!entries.is_empty()).then_some(entries))
}

// A zip file is read from its end, so bytes in front of it do not hide it. They can hold another
// one, so they count as a member.
fn zip_entries(bytes: &[u8], budget: &mut u64) -> Result<Option<Members>, &'static str> {
    const BROKEN: &str = "is a zip file that cannot be opened";
    let is_whole = ends_as_zip(bytes);
    let is_zip = bytes.starts_with(b"PK\x03\x04") || is_whole;
    let mut zip = match ZipArchive::new(Cursor::new(bytes)) {
        Ok(zip) if is_zip || !zip.is_empty() => zip,
        Err(_) if is_zip => return Err(BROKEN),
        _ => return Ok(None),
    };
    if !is_whole {
        return Err("holds bytes behind its end as a zip file");
    }
    if zip.has_duplicate_names() {
        return Err("is a zip file with two members with one name");
    }
    let before = usize::try_from(zip.offset()).ok();
    let before = before.and_then(|end| bytes.get(..end)).ok_or(BROKEN)?;
    let mut entries = Vec::new();
    if !before.is_empty() {
        entries.push(Member::unnamed(before.to_vec()));
    }
    for place in 0..zip.len() {
        let entry = zip.by_index(place).map_err(|_| BROKEN)?;
        let name = entry.name().map_err(|_| BROKEN)?;
        entries.push(Member {
            is_key_store: is_key_store(Path::new(name.as_ref())),
            content: unpacked(entry, budget)?,
        });
    }
    Ok(Some(entries))
}

// The last record of a zip file ends with a comment and its length, so the file ends there.
fn ends_as_zip(bytes: &[u8]) -> bool {
    let mut ends = bytes.windows(22).enumerate();
    ends.any(|(at, record)| {
        let comment = record.last_chunk().map(|size| u16::from_le_bytes(*size));
        record.starts_with(b"PK\x05\x06")
            && comment.is_some_and(|size| at + 22 + usize::from(size) == bytes.len())
    })
}

// The three bytes also stand in other files by chance, so only what unpacks whole counts.
fn later_gzips(bytes: &[u8], budget: &mut u64) -> Result<Members, &'static str> {
    let mut found = Vec::new();
    let starts = bytes.windows(3).enumerate();
    for (at, _) in starts.filter(|(_, three)| three == b"\x1f\x8b\x08") {
        let mut content = Vec::new();
        let packed = GzDecoder::new(bytes.get(at..).unwrap_or_default());
        let is_whole = packed.take(*budget + 1).read_to_end(&mut content).is_ok();
        spend(budget, &content)?;
        if is_whole {
            found.push(Member::unnamed(content));
        }
    }
    Ok(found)
}

fn unpacked(packed: impl Read, budget: &mut u64) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::new();
    packed
        .take(*budget + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "is a packed file that cannot be opened")?;
    spend(budget, &bytes)?;
    Ok(bytes)
}

fn spend(budget: &mut u64, bytes: &[u8]) -> Result<(), &'static str> {
    *budget = budget
        .checked_sub(bytes.len() as u64)
        .ok_or("unpacks to more than the 64 MiB that the program reads (each layer counts)")?;
    Ok(())
}

// The scanner guesses at UTF-16, so the program turns a marked text into UTF-8 itself.
fn unicode(bytes: Vec<u8>) -> Result<Vec<u8>, &'static str> {
    const WRONG: &str =
        "is UTF-16 or UTF-32 text that cannot be read. Next step: save it as UTF-8.";
    if bytes.starts_with(&[0xff, 0xfe, 0, 0]) || bytes.starts_with(&[0, 0, 0xfe, 0xff]) {
        return Err(WRONG);
    }
    let (order, marked): (fn([u8; 2]) -> u16, _) = match bytes.as_slice() {
        [0xff, 0xfe, rest @ ..] => (u16::from_le_bytes, rest),
        [0xfe, 0xff, rest @ ..] => (u16::from_be_bytes, rest),
        _ => return Ok(bytes),
    };
    let (pairs, odd) = marked.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|pair| order(*pair)).collect();
    match String::from_utf16(&units) {
        Ok(text) if odd.is_empty() => Ok(text.into_bytes()),
        _ => Err(WRONG),
    }
}

// UTF-16 text with no byte order mark, in either order and at any place of a file: the scanner reads
// it only where it guesses right. `None` where no eight characters have a zero between them.
fn without_zeros(bytes: &[u8]) -> Option<Vec<u8>> {
    let is_text = |byte: &u8| byte.is_ascii_graphic() || byte.is_ascii_whitespace();
    let is_wide = |run: &[u8]| {
        let mut zeros = run.iter().skip(1).step_by(2);
        zeros.all(|byte| *byte == 0) && run.iter().step_by(2).all(is_text)
    };
    if !bytes.windows(15).any(is_wide) {
        return None;
    }
    let mut text = Vec::new();
    for run in bytes.chunk_by(|one, next| (*one == 0) == (*next == 0)) {
        match run {
            [0] => {}
            // Two zeros end a text, so they keep it apart from the next one.
            [0, ..] => text.push(b'\n'),
            _ => text.extend_from_slice(run),
        }
    }
    Some(text)
}

// `None` when every line with text changed.
fn without(text: &[u8], changed: &BTreeSet<u32>) -> Option<Vec<u8>> {
    let mut old = Vec::new();
    for (number, line) in (1..).zip(text.split_inclusive(|byte| *byte == b'\n')) {
        if !changed.contains(&number) {
            old.extend_from_slice(line);
        } else if line.ends_with(b"\n") {
            old.push(b'\n');
        }
    }
    old.iter().any(|byte| *byte != b'\n').then_some(old)
}

// The scanner skips or decodes a file by its first bytes and by an even length.
fn read_as_is(bytes: &[u8]) -> Vec<u8> {
    let mut copy = vec![b'\n'];
    copy.extend_from_slice(bytes);
    if copy.len().is_multiple_of(2) {
        copy.push(b'\n');
    }
    copy
}
