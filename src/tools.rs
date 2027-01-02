use rustls::RootCertStore;
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ureq::tls::{Certificate, RootCerts, TlsConfig};

const LOCK_TEXT: &str = include_str!("../tools.lock.json");
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;
const MAX_TOTAL: u64 = 1024 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const CERTIFICATE_FILE: &str = "SSL_CERT_FILE";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub schema: u32,
    pub tools: BTreeMap<String, Tool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub version: String,
    pub platforms: BTreeMap<String, Artifact>,
    /// Only these files of the archive are kept. The content hash alone holds them, because the host
    /// packs such an archive for each request.
    #[serde(default)]
    pub only: BTreeSet<String>,
    /// A large tool that few projects need: only `tools install <name>` fetches it.
    #[serde(default)]
    pub by_name: bool,
    #[serde(default)]
    pub more: Vec<Part>,
}

fn all_parts<'a>(tool: &'a Tool, found: &'a Artifact) -> impl Iterator<Item = &'a Part> {
    tool.more.iter().chain(&found.more)
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub url: String,
    pub sha256: String,
    pub root: String,
    pub binary: String,
    pub content_sha256: String,
    /// The address gives the program itself and not an archive.
    #[serde(default)]
    pub bare: bool,
    /// The folder of the tool that takes the files of the archive, or empty for the tool itself.
    #[serde(default)]
    pub into: String,
    /// The packages that the tool needs beside its own archive.
    #[serde(default)]
    pub more: Vec<Part>,
    /// The other files that the tool starts as programs.
    #[serde(default)]
    pub programs: Vec<String>,
}

/// One more archive of a tool, with the folder that takes its files.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub url: String,
    pub sha256: String,
    pub root: String,
    pub into: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolsError {
    BadLock(String),
    UnknownTool(String),
    NoPlatform {
        tool: String,
        platform: String,
    },
    NotHttps(String),
    BadRedirect {
        from: String,
        to: String,
    },
    TooManyRedirects(String),
    Fetch {
        url: String,
        reason: String,
    },
    BadCertificates {
        path: String,
        reason: String,
    },
    BadChecksum {
        url: String,
        expected: String,
        actual: String,
    },
    BadArchive(String),
    BadContent {
        tool: String,
        expected: String,
        actual: String,
    },
    Linked(String),
    /// A folder that goes on PATH, and that hard-eng cannot make safe.
    BunxFolder(String),
    Io(String),
    NoDataFolder,
    NotInstalled {
        tool: String,
        version: String,
    },
    Damaged {
        tool: String,
        version: String,
    },
    Missing(Vec<(String, ToolsError)>),
}

impl fmt::Display for ToolsError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ToolsError::Missing(all) => {
                for (name, error) in all {
                    writeln!(out, "{name} is not installed: {error}")?;
                }
                let names: Vec<&str> = all.iter().map(|(name, _)| name.as_str()).collect();
                write!(
                    out,
                    "Missing: {}. Fix each line above, then run hard-eng tools install again.",
                    names.join(", ")
                )
            }
            ToolsError::BadLock(reason) => write!(
                out,
                "tools.lock.json is not valid: {reason}. Restore the file from the repository."
            ),
            ToolsError::UnknownTool(name) => write!(
                out,
                "no tool named {name} is in tools.lock.json. Add it to the lock file first."
            ),
            ToolsError::NoPlatform { tool, platform } => write!(
                out,
                "tools.lock.json has no {platform} entry for {tool}. Add an entry with its https address and SHA-256, then run hard-eng tools install again."
            ),
            ToolsError::NotHttps(url) => write!(
                out,
                "the address {url} is not https. Change it in tools.lock.json to an https address."
            ),
            ToolsError::BadRedirect { from, to } => write!(
                out,
                "{from} redirects to {to}, which is not an https address. The download is refused. Check the address in tools.lock.json."
            ),
            ToolsError::TooManyRedirects(url) => write!(
                out,
                "{url} redirects more than {MAX_REDIRECTS} times. Check the address in tools.lock.json."
            ),
            ToolsError::Fetch { url, reason } => write!(
                out,
                "the download of {url} failed: {reason}. Check the network, then run hard-eng tools install again."
            ),
            ToolsError::BadCertificates { path, reason } => write!(
                out,
                "the certificate file {path}, named by {CERTIFICATE_FILE}, cannot be used: {reason}. Nothing was downloaded. Correct the file or the variable, then run hard-eng tools install again."
            ),
            ToolsError::BadChecksum {
                url,
                expected,
                actual,
            } => write!(
                out,
                "the file from {url} has SHA-256 {actual}, not {expected}. Nothing was installed. Check the entry in tools.lock.json, then run hard-eng tools install again."
            ),
            ToolsError::BadArchive(reason) => write!(
                out,
                "the archive cannot be used: {reason}. Check the binary path in tools.lock.json."
            ),
            ToolsError::BadContent {
                tool,
                expected,
                actual,
            } => write!(
                out,
                "the files of {tool} from the archive have content hash {actual}, not {expected}. Nothing was installed. Check the content_sha256 entry in tools.lock.json, then run hard-eng tools install again."
            ),
            ToolsError::Linked(path) => write!(
                out,
                "{path} is a symbolic link, so the tools installed under it cannot be trusted. Remove the link, then run hard-eng tools install."
            ),
            ToolsError::BunxFolder(path) => write!(
                out,
                "{path} is not safe to put on PATH: it holds more than the bunx that hard-eng writes, or another account owns or can change it. Remove it, or ask its owner to, then run hard-eng tools install bun again."
            ),
            ToolsError::Io(reason) => write!(
                out,
                "a file operation failed: {reason}. Check the data folder, then run hard-eng tools install again."
            ),
            ToolsError::NoDataFolder => write!(
                out,
                "no data folder can be found. Set XDG_DATA_HOME or HOME."
            ),
            ToolsError::NotInstalled { tool, version } => write!(
                out,
                "{tool} {version} is not installed. Run hard-eng tools install."
            ),
            ToolsError::Damaged { tool, version } => write!(
                out,
                "the installed files of {tool} {version} do not match their content hash in tools.lock.json. Run hard-eng tools install {tool} to repair it."
            ),
        }
    }
}

impl std::error::Error for ToolsError {}

fn io_error(error: io::Error) -> ToolsError {
    ToolsError::Io(error.to_string())
}

pub fn embedded_lock() -> Result<Lock, ToolsError> {
    parse_lock(LOCK_TEXT)
}

pub fn parse_lock(text: &str) -> Result<Lock, ToolsError> {
    let lock: Lock =
        serde_json::from_str(text).map_err(|error| ToolsError::BadLock(error.to_string()))?;
    if lock.schema != 1 {
        return Err(ToolsError::BadLock(format!(
            "schema {} is not supported",
            lock.schema
        )));
    }
    for (name, tool) in &lock.tools {
        plain_word("tool name", name)?;
        plain_word("version", &tool.version)?;
        for (platform, found) in &tool.platforms {
            if found.bare
                && !(found.root.is_empty()
                    && !found.binary.contains('/')
                    && archive_kind(&found.url).is_err())
            {
                return Err(ToolsError::BadLock(format!(
                    "{name} for {platform} is a bare program file, so its address names no archive, its root is empty and its binary is one file name"
                )));
            }
            let more: Vec<_> = all_parts(tool, found).collect();
            if !more.is_empty() && (found.bare || !tool.only.is_empty()) {
                return Err(ToolsError::BadLock(format!(
                    "{name} for {platform} has more archives, so it is no bare program file and keeps each file"
                )));
            }
            for part in &more {
                archive_kind(&part.url)?;
            }
            let own = [
                ("sha256", &found.sha256),
                ("content_sha256", &found.content_sha256),
            ];
            let sums = more.iter().map(|part| ("sha256", &part.sha256));
            for (kind, value) in own.into_iter().chain(sums) {
                if value.len() != 64 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(ToolsError::BadLock(format!(
                        "the {kind} of {name} for {platform} is not 64 hexadecimal digits"
                    )));
                }
            }
            let own = [("root", &found.root), ("into", &found.into)];
            let others = more
                .iter()
                .flat_map(|part| [("root", &part.root), ("into", &part.into)]);
            let folders: Vec<_> = own.into_iter().chain(others).collect();
            for (kind, value) in &folders {
                if !value.is_empty() && !value.ends_with('/') {
                    return Err(ToolsError::BadLock(format!(
                        "the {kind} of {name} for {platform} must be empty or end with a slash"
                    )));
                }
            }
            let folders = folders
                .iter()
                .map(|(kind, value)| (*kind, value.strip_suffix('/').unwrap_or(value)));
            let programs = found.programs.iter().map(|one| ("binary", one.as_str()));
            let files = programs.chain([("binary", found.binary.as_str())]);
            for (kind, value) in folders.chain(files) {
                if !(value.is_empty() && kind != "binary") && parts(value).is_none() {
                    return Err(ToolsError::BadLock(format!(
                        "the {kind} {value:?} of {name} for {platform} is not a plain relative path"
                    )));
                }
            }
        }
    }
    Ok(lock)
}

fn plain_word(kind: &str, word: &str) -> Result<(), ToolsError> {
    let plain = !word.is_empty()
        && !word.contains("..")
        && word != "."
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if plain {
        Ok(())
    } else {
        Err(ToolsError::BadLock(format!(
            "the {kind} {word:?} may hold only letters, digits, '.', '_' and '-', and no '..'"
        )))
    }
}

pub fn platform() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux-x64"),
        ("macos", "aarch64") => Some("darwin-arm64"),
        _ => None,
    }
}

pub fn data_dir(xdg: Option<&str>, home: Option<&str>) -> Result<PathBuf, ToolsError> {
    if let Some(base) = xdg.filter(|text| !text.is_empty()) {
        return Ok(PathBuf::from(base).join("hard-eng"));
    }
    match home.filter(|text| !text.is_empty()) {
        Some(home) => Ok(PathBuf::from(home).join(".local/share/hard-eng")),
        None => Err(ToolsError::NoDataFolder),
    }
}

pub fn data_dir_from_env() -> Result<PathBuf, ToolsError> {
    let xdg = std::env::var("XDG_DATA_HOME").ok();
    #[cfg(debug_assertions)]
    if let Some(guard) = std::env::var_os("HARD_ENG_TEST_GUARD") {
        let root = xdg.as_deref().map(Path::new);
        let caller = std::env::var_os("HARD_ENG_TEST_DATA_HOME");
        if xdg.as_deref().is_none_or(str::is_empty)
            || root == Some(Path::new(&guard))
            || root == caller.as_deref().map(Path::new)
        {
            let mut line = std::env::args_os()
                .map(|arg| {
                    let name = Path::new(&arg).file_name().unwrap_or_default();
                    name.as_encoded_bytes().escape_ascii().to_string()
                })
                .collect::<Vec<_>>()
                .join(" ");
            line.push('\n');
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(Path::new(&guard).join("accessed"))
                .and_then(|mut file| file.write_all(line.as_bytes()))
                .map_err(|e| ToolsError::Io(format!("cannot record a test data lookup: {e}")))?;
            return Err(ToolsError::Io(
                "a test used the caller's data folder. Give it a private XDG_DATA_HOME".into(),
            ));
        }
    }
    let home = std::env::var("HOME").ok();
    data_dir(xdg.as_deref(), home.as_deref())
}

pub trait Fetch {
    fn get(&self, url: &str) -> Result<Vec<u8>, ToolsError>;
}

pub enum Hop {
    Body(Vec<u8>),
    Redirect(String),
}

fn is_https(url: &str) -> bool {
    url.get(..8)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"))
        && url.len() > 8
}

fn resolve(from: &str, location: &str) -> String {
    if location.starts_with('/') && !location.starts_with("//") {
        let origin: Vec<&str> = from.split('/').take(3).collect();
        return format!("{}{location}", origin.join("/"));
    }
    location.to_owned()
}

pub fn follow(
    url: &str,
    hop: &mut dyn FnMut(&str) -> Result<Hop, ToolsError>,
) -> Result<Vec<u8>, ToolsError> {
    if !is_https(url) {
        return Err(ToolsError::NotHttps(url.to_owned()));
    }
    let mut current = url.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        match hop(&current)? {
            Hop::Body(bytes) => return Ok(bytes),
            Hop::Redirect(location) => {
                let next = resolve(&current, &location);
                if !is_https(&next) {
                    return Err(ToolsError::BadRedirect {
                        from: current,
                        to: next,
                    });
                }
                current = next;
            }
        }
    }
    Err(ToolsError::TooManyRedirects(url.to_owned()))
}

/// Why one try to download a file failed.
#[derive(Debug)]
pub struct Refused {
    pub error: ToolsError,
    /// A later try can work: the server is busy, or the connection was cut.
    pub is_passing: bool,
    /// How long the server asks to wait.
    pub wait: Option<Duration>,
}

impl From<ToolsError> for Refused {
    fn from(error: ToolsError) -> Self {
        Self {
            error,
            is_passing: false,
            wait: None,
        }
    }
}

/// The waits between the tries. Several jobs of one run ask a server in the same second.
const WAITS: [Duration; 5] = [
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
];
const LONGEST_WAIT: Duration = Duration::from_secs(60);
const DOWNLOAD_LIMIT: Duration = Duration::from_secs(600);

/// Tries again after a refusal that can pass. The last refusal is the answer.
pub fn tried(
    pause: &mut dyn FnMut(Duration),
    attempt: &mut dyn FnMut() -> Result<Vec<u8>, Refused>,
) -> Result<Vec<u8>, ToolsError> {
    for wait in WAITS {
        match attempt() {
            Ok(bytes) => return Ok(bytes),
            Err(refused) if !refused.is_passing => return Err(refused.error),
            Err(refused) => pause(refused.wait.unwrap_or(wait).clamp(wait, LONGEST_WAIT)),
        }
    }
    attempt().map_err(|refused| refused.error)
}

fn is_cut(error: &ureq::Error) -> bool {
    use io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
    let ureq::Error::Io(error) = error else {
        return false;
    };
    [
        BrokenPipe,
        ConnectionAborted,
        ConnectionReset,
        UnexpectedEof,
    ]
    .contains(&error.kind())
}

fn certificates_in(path: &Path) -> Result<Vec<Certificate<'static>>, ToolsError> {
    let refused = |reason: String| ToolsError::BadCertificates {
        path: crate::git::shown(path),
        reason,
    };
    let bytes = fs::read(path).map_err(|error| refused(error.to_string()))?;
    let mut checked = RootCertStore::empty();
    let mut found = Vec::new();
    for (number, block) in (1..).zip(CertificateDer::pem_slice_iter(&bytes)) {
        let der = block.map_err(|_| refused("it is not valid PEM".into()))?;
        checked.add(der.clone()).map_err(|error| {
            refused(format!(
                "certificate {number} in it cannot be read: {error}"
            ))
        })?;
        found.push(Certificate::from_der(&der).to_owned());
    }
    let begun = bytes
        .split(|byte| matches!(byte, b'\n' | b'\r'))
        .filter(|line| line.starts_with(b"-----BEGIN CERTIFICATE-----"))
        .count();
    if begun > found.len() {
        return Err(refused("a certificate block in it has no end".into()));
    }
    if found.is_empty() {
        return Err(refused("it holds no certificate in PEM form".into()));
    }
    Ok(found)
}

/// The roots of `SSL_CERT_FILE`, when it names a file. They replace the built-in roots.
pub(crate) fn named_roots() -> Result<Option<(PathBuf, RootCerts)>, ToolsError> {
    let Some(path) = std::env::var_os(CERTIFICATE_FILE)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
    else {
        return Ok(None);
    };
    let roots = RootCerts::new_with_certs(&certificates_in(&path)?);
    Ok(Some((path, roots)))
}

pub struct Https;

impl Fetch for Https {
    fn get(&self, url: &str) -> Result<Vec<u8>, ToolsError> {
        let named = named_roots()?;
        let mut config = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .user_agent(concat!("hard-eng/", env!("CARGO_PKG_VERSION")));
        if let Some((_, roots)) = &named {
            config = config.tls_config(TlsConfig::builder().root_certs(roots.clone()).build());
        }
        let trusted = named.as_ref().map_or_else(String::new, |(path, _)| {
            let path = crate::git::shown(path);
            format!("; only the certificates in {path}, named by {CERTIFICATE_FILE}, are trusted")
        });
        let agent: ureq::Agent = config.build().into();
        let start = Instant::now();
        let mut passing = None;
        let hop = |current: &str, passing: &mut Option<Option<Duration>>| {
            let fail = |reason: String| ToolsError::Fetch {
                url: current.to_owned(),
                reason,
            };
            let left = DOWNLOAD_LIMIT.saturating_sub(start.elapsed());
            let mut response = agent
                .get(current)
                .config()
                .timeout_global(Some(left))
                .build()
                .call()
                .map_err(|error| {
                    *passing = is_cut(&error).then_some(None);
                    fail(format!("{error}{trusted}"))
                })?;
            let status = response.status().as_u16();
            match status {
                301 | 302 | 303 | 307 | 308 => {
                    let location = response
                        .headers()
                        .get("location")
                        .and_then(|value| value.to_str().ok())
                        .ok_or_else(|| fail("a redirect has no location".into()))?;
                    Ok(Hop::Redirect(location.to_owned()))
                }
                200 => response
                    .body_mut()
                    .with_config()
                    .limit(MAX_DOWNLOAD)
                    .read_to_vec()
                    .map(Hop::Body)
                    .map_err(|error| {
                        *passing = is_cut(&error).then_some(None);
                        fail(error.to_string())
                    }),
                other => {
                    let asked = response.headers().get("retry-after");
                    let asked = asked.and_then(|value| value.to_str().ok()?.trim().parse().ok());
                    let is_busy = other == 429 || (500..600).contains(&other);
                    *passing = is_busy.then_some(asked.map(Duration::from_secs));
                    Err(fail(format!("the server answered {other}")))
                }
            }
        };
        tried(&mut std::thread::sleep, &mut || {
            passing = None;
            follow(url, &mut |current| hop(current, &mut passing)).map_err(|error| Refused {
                error,
                is_passing: passing.is_some() && start.elapsed() < DOWNLOAD_LIMIT,
                wait: passing.flatten(),
            })
        })
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub path: PathBuf,
    pub version: String,
    pub fresh: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub version: String,
    pub content_sha256: String,
}

fn artifact<'a>(
    lock: &'a Lock,
    name: &str,
    platform: &str,
) -> Result<(&'a Tool, &'a Artifact), ToolsError> {
    plain_word("tool name", name)?;
    let tool = lock
        .tools
        .get(name)
        .ok_or_else(|| ToolsError::UnknownTool(name.to_owned()))?;
    plain_word("version", &tool.version)?;
    let found = tool
        .platforms
        .get(platform)
        .or_else(|| tool.platforms.get("any"))
        .ok_or_else(|| ToolsError::NoPlatform {
            tool: name.to_owned(),
            platform: platform.to_owned(),
        })?;
    if !found.bare {
        archive_kind(&found.url)?;
    }
    Ok((tool, found))
}

fn parts(path: &str) -> Option<Vec<&str>> {
    let found: Vec<&str> = path.split('/').collect();
    found
        .iter()
        .all(|part| {
            !part.is_empty() && *part != "." && *part != ".." && !part.contains(['\\', '\0'])
        })
        .then_some(found)
}

fn version_dir(data: &Path, name: &str, version: &str) -> PathBuf {
    data.join("tools").join(name).join(version)
}

fn refuse_links(data: &Path, name: &str, version: &str) -> Result<(), ToolsError> {
    let mut path = data.join("tools");
    for part in [None, Some(name), Some(version)] {
        if let Some(part) = part {
            path.push(part);
        }
        match fs::symlink_metadata(&path) {
            Ok(found) if found.file_type().is_symlink() => {
                return Err(ToolsError::Linked(crate::git::shown(&path)));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(io_error(error)),
        }
    }
    Ok(())
}

fn list_files(
    dir: &Path,
    prefix: &str,
    found: &mut Vec<(String, PathBuf)>,
) -> Result<(), ToolsError> {
    for entry in fs::read_dir(dir).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        let name = entry.file_name().into_string().map_err(|_| {
            ToolsError::Io(format!(
                "a file name in {} is not text",
                crate::git::shown(dir)
            ))
        })?;
        let relative = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let kind = entry.file_type().map_err(io_error)?;
        if kind.is_symlink() {
            return Err(ToolsError::Linked(crate::git::shown(&entry.path())));
        } else if kind.is_dir() {
            list_files(&entry.path(), &relative, found)?;
        } else if kind.is_file() {
            found.push((relative, entry.path()));
        } else {
            return Err(ToolsError::Io(format!(
                "{} is not a regular file",
                crate::git::shown(&entry.path())
            )));
        }
    }
    Ok(())
}

/// `${0%/*}` is the folder of the script, and needs no program to start.
fn bunx_text(version: &str) -> String {
    format!("#!/bin/sh\nexec \"${{0%/*}}/../{version}/bun\" x \"$@\"\n")
}

/// A step of CI calls `bunx`, which the archive of bun does not hold as a file. It goes into a folder
/// beside the version folder, because each program judges that folder by its content hash.
/// The folder goes on PATH and may come back from a cache, so it holds that script and no more. It, the
/// script and the folder of the tool are of this account, and no other one can write into them.
pub(crate) fn bunx_beside(version: &Path) -> Result<Option<PathBuf>, ToolsError> {
    let named = version.file_name().and_then(|name| name.to_str());
    let named = named.filter(|name| name.starts_with(|first: char| first.is_ascii_digit()));
    let (Some(tool), Some(named)) = (version.parent(), named) else {
        return Ok(None);
    };
    let folder = tool.join(format!("bin-{named}"));
    let script = folder.join("bunx");
    let text = bunx_text(named);
    // Who can write into the folder of the tool can swap the folder below it.
    let above = fs::symlink_metadata(tool).map_err(io_error)?;
    if !is_own_or_root(&above) {
        return Err(ToolsError::BunxFolder(crate::git::shown(tool)));
    }
    if is_open_to_others(&above) {
        close_to_others(tool, &above)?;
    }
    match fs::symlink_metadata(&folder) {
        Ok(found) if !found.is_dir() => fs::remove_file(&folder).map_err(io_error)?,
        // Its owner can fill it again at any time.
        Ok(found) if !is_own_or_root(&found) => fs::remove_dir_all(&folder).map_err(io_error)?,
        _ => {}
    }
    fs::create_dir_all(&folder).map_err(io_error)?;
    if is_open_to_others(&fs::symlink_metadata(&folder).map_err(io_error)?) {
        set_executable(&folder)?;
    }
    for entry in fs::read_dir(&folder).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        let is_folder = entry.file_type().map_err(io_error)?.is_dir();
        if is_folder {
            fs::remove_dir_all(entry.path()).map_err(io_error)?;
        } else if entry.file_name() != "bunx" {
            fs::remove_file(entry.path()).map_err(io_error)?;
        }
    }
    if is_bunx(&script, &text) {
        return Ok(Some(folder));
    }
    // Made beside the folder, so that no other job reads half of it.
    let name = format!("writing-{}-{}", std::process::id(), crate::work::unique());
    let made = tool.join(name);
    let written = fs::write(&made, text)
        .map_err(io_error)
        .and_then(|()| set_executable(&made))
        .and_then(|()| fs::rename(&made, &script).map_err(io_error));
    if written.is_err() {
        let _ = fs::remove_file(&made);
    }
    written.map(|()| Some(folder))
}

/// If the file is the script as it is written here: no link, of this account, mode 0755 and this text.
fn is_bunx(script: &Path, text: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::symlink_metadata(script).is_ok_and(|found| {
        found.is_file() && is_own_or_root(&found) && found.permissions().mode() & 0o7777 == 0o755
    }) && fs::read(script).is_ok_and(|held| held == text.as_bytes())
}

/// If the account that runs or root owns it. Root can change anything anyway, and a store built into an image is its own.
fn is_own_or_root(found: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    is_taken_owner(found.uid(), nix::unistd::geteuid().as_raw())
}

fn is_taken_owner(owner: u32, runs: u32) -> bool {
    owner == 0 || owner == runs
}

/// Takes the right to write from the group and the others, and leaves the other bits.
fn close_to_others(folder: &Path, found: &fs::Metadata) -> Result<(), ToolsError> {
    use std::os::unix::fs::PermissionsExt;
    let mode = found.permissions().mode() & 0o7755;
    fs::set_permissions(folder, fs::Permissions::from_mode(mode)).map_err(io_error)
}

/// If the group or others can write into it.
fn is_open_to_others(folder: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    folder.permissions().mode() & 0o022 != 0
}

/// A store that cannot be written keeps a right bun usable, so this only tells. None: bunx is left out,
/// and the folder is not to go on PATH.
pub(crate) fn bunx_or_tell(version: &Path) -> Option<PathBuf> {
    bunx_beside(version).unwrap_or_else(|error| {
        tell_left_out(&error);
        None
    })
}

fn tell_left_out(error: &ToolsError) {
    eprintln!("hard-eng: bunx is left out, because it cannot be written beside bun: {error}");
}

/// The folder that stops `tools install`, which puts the folder beside the version on PATH for later
/// steps: that of the tool when another account owns it or can write into it, else the one beside the
/// version when it holds anything but the script as it is written here, or cannot be read.
fn unsafe_folder(version: &Path) -> Option<PathBuf> {
    let (tool, named) = (version.parent()?, version.file_name()?.to_str()?);
    let is_kept = |found: &fs::Metadata| is_own_or_root(found) && !is_open_to_others(found);
    if !fs::symlink_metadata(tool).is_ok_and(|found| is_kept(&found)) {
        return Some(tool.to_owned());
    }
    let folder = tool.join(format!("bin-{named}"));
    let is_unsafe = match fs::symlink_metadata(&folder) {
        Err(error) => error.kind() != io::ErrorKind::NotFound,
        Ok(found) if !found.is_dir() || !is_kept(&found) => true,
        Ok(_) => fs::read_dir(&folder).map_or(true, |mut entries| {
            entries.any(|entry| {
                !entry.is_ok_and(|entry| {
                    entry.file_name() == "bunx" && is_bunx(&entry.path(), &bunx_text(named))
                })
            })
        }),
    };
    is_unsafe.then_some(folder)
}

fn length(value: usize) -> [u8; 8] {
    u64::try_from(value).unwrap_or(u64::MAX).to_le_bytes()
}

pub fn content_hash(dir: &Path) -> Result<String, ToolsError> {
    content_hash_with(dir, None)
}

pub(crate) fn content_hash_with(
    dir: &Path,
    store: Option<&crate::store::Store>,
) -> Result<String, ToolsError> {
    let mut files = Vec::new();
    list_files(dir, "", &mut files)?;
    files.sort();
    match store {
        Some(store) => crate::key::Disk::pin(dir, store, &files, || read_files(&files)),
        None => read_files(&files),
    }
}

/// The data folder of each test holds hard links to the same tools, so the tests share one reading of them. A file of the test's own has one name and is read.
fn read_files(files: &[(String, PathBuf)]) -> Result<String, ToolsError> {
    #[cfg(debug_assertions)]
    if let Some(kept) = std::env::var_os("HARD_ENG_TEST_DIGESTS") {
        use std::os::unix::fs::MetadataExt;
        let mut words = String::new();
        let mut is_shared = !files.is_empty();
        for (name, path) in files {
            let found = fs::symlink_metadata(path).map_err(io_error)?;
            let place = [found.dev(), found.ino(), found.size()];
            let time = [found.mtime(), found.mtime_nsec()];
            words.push_str(&format!("{name:?} {place:?} {time:?}\n"));
            is_shared &= found.nlink() > 1;
        }
        if !is_shared {
            return hash_files(files);
        }
        let place = Path::new(&kept).join(sha256_hex(words.as_bytes()));
        if let Ok(digest) = fs::read_to_string(&place) {
            return Ok(digest);
        }
        let digest = hash_files(files)?;
        crate::store::Store::save_stats(&place, digest.as_bytes()).map_err(io_error)?;
        return Ok(digest);
    }
    hash_files(files)
}

fn hash_files(files: &[(String, PathBuf)]) -> Result<String, ToolsError> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    for (name, path) in files {
        let mut file = fs::File::open(path).map_err(io_error)?;
        let size = file.metadata().map_err(io_error)?.len();
        hasher.update(length(name.len()));
        hasher.update(name.as_bytes());
        hasher.update(size.to_le_bytes());
        let mut counted = 0u64;
        loop {
            let read = file.read(&mut buffer).map_err(io_error)?;
            if read == 0 {
                break;
            }
            counted += u64::try_from(read).unwrap_or(u64::MAX);
            hasher.update(&buffer[..read]);
        }
        if counted != size {
            return Err(ToolsError::Io(format!(
                "{} changed while it was read",
                crate::git::shown(path)
            )));
        }
    }
    Ok(hex(&hasher.finalize()))
}

/// What proves the files of an installed tool.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Proof {
    Content,
    /// The last reading counts while the size, the times and the inode of each file are the same.
    Stats,
}

impl Proof {
    pub(crate) fn of(is_turn_end: bool) -> Proof {
        if is_turn_end {
            Proof::Stats
        } else {
            Proof::Content
        }
    }

    pub(crate) fn path(
        self,
        lock: &Lock,
        name: &str,
        platform: &str,
        data: &Path,
    ) -> Result<PathBuf, ToolsError> {
        let store =
            (self == Proof::Stats).then(|| crate::store::Store::new(crate::store::results(data)));
        verified(lock, name, platform, data, store.as_ref())
    }
}

pub(crate) fn verified(
    lock: &Lock,
    name: &str,
    platform: &str,
    data: &Path,
    store: Option<&crate::store::Store>,
) -> Result<PathBuf, ToolsError> {
    let (tool, found) = artifact(lock, name, platform)?;
    refuse_links(data, name, &tool.version)?;
    let dir = version_dir(data, name, &tool.version);
    let damaged = || ToolsError::Damaged {
        tool: name.to_owned(),
        version: tool.version.clone(),
    };
    match fs::symlink_metadata(&dir) {
        Ok(found) if found.is_dir() => {}
        Ok(_) => return Err(damaged()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(ToolsError::NotInstalled {
                tool: name.to_owned(),
                version: tool.version.clone(),
            });
        }
        Err(error) => return Err(io_error(error)),
    }
    let actual = match content_hash_with(&dir, store) {
        Ok(actual) => actual,
        Err(error @ ToolsError::Linked(_)) => return Err(error),
        Err(_) => return Err(damaged()),
    };
    if actual != found.content_sha256.to_ascii_lowercase() {
        return Err(damaged());
    }
    let binary = dir.join(&found.binary);
    if !fs::metadata(&binary).is_ok_and(|found| found.is_file()) {
        return Err(damaged());
    }
    crate::clean_store::used_tool(&dir);
    Ok(binary)
}

pub fn pin(lock: &Lock, name: &str, platform: &str) -> Result<Pin, ToolsError> {
    let (tool, found) = artifact(lock, name, platform)?;
    Ok(Pin {
        version: tool.version.clone(),
        content_sha256: found.content_sha256.to_ascii_lowercase(),
    })
}

pub fn binary_path(
    lock: &Lock,
    name: &str,
    platform: &str,
    data: &Path,
) -> Result<PathBuf, ToolsError> {
    verified(lock, name, platform, data, None)
}

pub fn install(
    lock: &Lock,
    name: &str,
    platform: &str,
    data: &Path,
    fetch: &dyn Fetch,
) -> Result<Installed, ToolsError> {
    let (tool, found) = artifact(lock, name, platform)?;
    let addresses = all_parts(tool, found).map(|part| &part.url);
    for url in std::iter::once(&found.url).chain(addresses) {
        if !is_https(url) {
            return Err(ToolsError::NotHttps(url.clone()));
        }
    }
    refuse_links(data, name, &tool.version)?;
    let bunx = |dir: &Path| match name {
        "bun" => match bunx_beside(dir) {
            Ok(_) => Ok(()),
            Err(error) => match unsafe_folder(dir) {
                Some(folder) => Err(ToolsError::BunxFolder(crate::git::shown(&folder))),
                None => {
                    tell_left_out(&error);
                    Ok(())
                }
            },
        },
        _ => Ok(()),
    };
    match binary_path(lock, name, platform, data) {
        Ok(path) => {
            bunx(&version_dir(data, name, &tool.version))?;
            return Ok(Installed {
                path,
                version: tool.version.clone(),
                fresh: false,
            });
        }
        Err(ToolsError::NotInstalled { .. } | ToolsError::Damaged { .. }) => {}
        Err(other) => return Err(other),
    }

    // The content hash alone holds an archive of which only some files are kept.
    let bytes = fetched(fetch, &found.url, &found.sha256, !tool.only.is_empty())?;
    let mut others = Vec::new();
    for part in all_parts(tool, found) {
        others.push(fetched(fetch, &part.url, &part.sha256, false)?);
    }

    let dir = version_dir(data, name, &tool.version);
    let parent = dir
        .parent()
        .ok_or_else(|| ToolsError::Io("the install folder has no parent".into()))?;
    fs::create_dir_all(parent).map_err(io_error)?;
    refuse_links(data, name, &tool.version)?;
    let staging = parent.join(format!(
        ".staging-{}-{}",
        std::process::id(),
        crate::work::unique()
    ));
    fs::create_dir(&staging).map_err(io_error)?;
    let finished = stage(&staging, (&bytes, &others), (tool, found), name)
        .and_then(|()| publish(&staging, &dir, &found.content_sha256));
    if let Err(error) = finished {
        let _ = fs::remove_dir_all(&staging);
        // A folder that holds something stays.
        for made in parent.ancestors().take(2) {
            let _ = fs::remove_dir(made);
        }
        return Err(error);
    }
    bunx(&dir)?;
    crate::clean_store::new_tool(&dir);
    Ok(Installed {
        path: dir.join(&found.binary),
        version: tool.version.clone(),
        fresh: true,
    })
}

fn fetched(
    fetch: &dyn Fetch,
    url: &str,
    sha256: &str,
    is_any: bool,
) -> Result<Vec<u8>, ToolsError> {
    let bytes = fetch.get(url)?;
    let (expected, actual) = (sha256.to_ascii_lowercase(), sha256_hex(&bytes));
    if actual != expected && !is_any {
        return Err(ToolsError::BadChecksum {
            url: url.to_owned(),
            expected,
            actual,
        });
    }
    Ok(bytes)
}

fn stage(
    staging: &Path,
    (archive_bytes, others): (&[u8], &[Vec<u8>]),
    (tool, found): (&Tool, &Artifact),
    name: &str,
) -> Result<(), ToolsError> {
    let mut budget = MAX_TOTAL;
    if found.bare {
        write_member(staging, &found.binary, archive_bytes, &mut budget)?;
    } else {
        let own = (&tool.only, found.root.as_str());
        let into = staging.join(&found.into);
        extract(&found.url, archive_bytes, own, &into, &mut budget)?;
    }
    for (part, bytes) in all_parts(tool, found).zip(others) {
        let into = staging.join(&part.into);
        let all = BTreeSet::new();
        extract(&part.url, bytes, (&all, &part.root), &into, &mut budget)?;
    }
    let binary = staging.join(&found.binary);
    if !fs::metadata(&binary).is_ok_and(|made| made.is_file()) {
        return Err(ToolsError::BadArchive(format!(
            "{} is not in the archive under {:?}",
            found.binary, found.root
        )));
    }
    set_executable(&binary)?;
    for program in &found.programs {
        set_executable(&staging.join(program))?;
    }
    let actual = content_hash(staging)?;
    let expected = found.content_sha256.to_ascii_lowercase();
    if actual != expected {
        return Err(ToolsError::BadContent {
            tool: name.to_owned(),
            expected,
            actual,
        });
    }
    Ok(())
}

fn extract(
    url: &str,
    archive_bytes: &[u8],
    kept: Kept<'_>,
    into: &Path,
    budget: &mut u64,
) -> Result<(), ToolsError> {
    match archive_kind(url)? {
        Kind::Zip => extract_zip(archive_bytes, kept, into, budget),
        Kind::TarGz => extract_tar_gz(archive_bytes, kept, into, budget),
    }
}

/// The files that are kept, or none for all, and the folder in the archive that holds them.
type Kept<'a> = (&'a BTreeSet<String>, &'a str);

fn bad_archive(error: impl fmt::Display) -> ToolsError {
    ToolsError::BadArchive(error.to_string())
}

fn member_path<'a>((only, root): Kept<'_>, name: &'a str) -> Result<Option<&'a str>, ToolsError> {
    let Some(rest) = name.strip_prefix(root) else {
        return Ok(None);
    };
    let rest = rest.trim_end_matches('/');
    if rest.is_empty() {
        return Ok(None);
    }
    if parts(rest).is_none() {
        return Err(ToolsError::BadArchive(format!(
            "the member {name:?} is not a plain relative path"
        )));
    }
    Ok((only.is_empty() || only.contains(rest)).then_some(rest))
}

fn write_member(
    staging: &Path,
    relative: &str,
    entry: impl Read,
    budget: &mut u64,
) -> Result<(), ToolsError> {
    let target = staging.join(relative);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(io_error)?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(io_error)?;
    let mut limited = entry.take(budget.saturating_add(1));
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = limited.read(&mut buffer).map_err(io_error)?;
        if read == 0 {
            break;
        }
        let read = u64::try_from(read).unwrap_or(u64::MAX);
        if read > *budget {
            return Err(ToolsError::BadArchive(format!(
                "the archive holds more than {MAX_TOTAL} bytes under its root"
            )));
        }
        *budget -= read;
        file.write_all(&buffer[..usize::try_from(read).unwrap_or(0)])
            .map_err(io_error)?;
    }
    file.flush().map_err(io_error)
}

fn extract_zip(
    archive_bytes: &[u8],
    kept: Kept<'_>,
    staging: &Path,
    budget: &mut u64,
) -> Result<(), ToolsError> {
    let mut archive = zip::ZipArchive::new(io::Cursor::new(archive_bytes)).map_err(bad_archive)?;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(bad_archive)?;
        let name = entry.name().map_err(bad_archive)?.into_owned();
        let Some(relative) = member_path(kept, &name)? else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let linked = entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170_000 == 0o120_000);
        if linked {
            return Err(ToolsError::BadArchive(format!(
                "{name} is not a regular file"
            )));
        }
        write_member(staging, relative, entry, budget)?;
    }
    Ok(())
}

fn extract_tar_gz(
    archive_bytes: &[u8],
    kept: Kept<'_>,
    staging: &Path,
    budget: &mut u64,
) -> Result<(), ToolsError> {
    let mut archive =
        tar::Archive::new(flate2::read::GzDecoder::new(io::Cursor::new(archive_bytes)));
    for entry in archive.entries().map_err(bad_archive)? {
        let entry = entry.map_err(bad_archive)?;
        let path = entry.path().map_err(bad_archive)?.into_owned();
        let name = path
            .to_str()
            .ok_or_else(|| ToolsError::BadArchive("a member name is not text".into()))?
            .to_owned();
        let Some(relative) = member_path(kept, &name)? else {
            continue;
        };
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            continue;
        }
        if !kind.is_file() {
            return Err(ToolsError::BadArchive(format!(
                "{name} is not a regular file"
            )));
        }
        write_member(staging, relative, entry, budget)?;
    }
    Ok(())
}

enum Kind {
    Zip,
    TarGz,
}

fn archive_kind(url: &str) -> Result<Kind, ToolsError> {
    // A wheel of Python is a zip archive.
    if url.ends_with(".zip") || url.ends_with(".whl") {
        Ok(Kind::Zip)
    } else if url.ends_with(".tar.gz") || url.ends_with(".tgz") {
        Ok(Kind::TarGz)
    } else {
        Err(ToolsError::BadLock(format!(
            "the address {url} ends in .zip, .whl, .tar.gz or .tgz in no case, so the archive kind is not known. An address of the program itself needs \"bare\": true"
        )))
    }
}

fn set_executable(path: &Path) -> Result<(), ToolsError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(io_error)
}

fn publish(staging: &Path, dir: &Path, content_sha256: &str) -> Result<(), ToolsError> {
    if let Ok(found) = fs::symlink_metadata(dir) {
        if !found.is_dir() {
            fs::remove_file(dir).map_err(io_error)?;
        } else if is_content(dir, content_sha256) {
            return fs::remove_dir_all(staging).map_err(io_error);
        } else {
            fs::remove_dir_all(dir).map_err(io_error)?;
        }
    }
    match fs::rename(staging, dir) {
        // Another job on this machine was faster, and may run the program already.
        Err(_) if is_content(dir, content_sha256) => fs::remove_dir_all(staging).map_err(io_error),
        done => done.map_err(io_error),
    }
}

fn is_content(dir: &Path, sha256: &str) -> bool {
    content_hash(dir).is_ok_and(|actual| actual == sha256.to_ascii_lowercase())
}

/// A tool that cannot be installed stops no other tool.
pub fn install_all(
    lock: &Lock,
    platform: &str,
    data: &Path,
    fetch: &dyn Fetch,
) -> Vec<(String, Result<Installed, ToolsError>)> {
    lock.tools
        .iter()
        .filter(|(_, tool)| !tool.by_name)
        .map(|(name, _)| (name.clone(), install(lock, name, platform, data, fetch)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{is_own_or_root, is_taken_owner};
    use std::fs;

    #[test]
    fn what_root_or_the_running_account_owns_is_taken() -> std::io::Result<()> {
        let own = std::env::current_exe()?;
        for path in [std::path::Path::new("/"), &own] {
            assert!(is_own_or_root(&fs::symlink_metadata(path)?));
        }
        Ok(())
    }

    #[test]
    fn what_a_third_account_owns_is_not_taken() {
        assert!(is_taken_owner(0, 1000) && is_taken_owner(1000, 1000));
        assert!(!is_taken_owner(1001, 1000) && !is_taken_owner(1000, 0));
    }
}
