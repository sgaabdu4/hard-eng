use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const LOCK_TEXT: &str = include_str!("../tools.lock.json");
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;
const MAX_BINARY: u64 = 1024 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const MARKER: &str = "archive.sha256";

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
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub url: String,
    pub sha256: String,
    pub binary: String,
    pub binary_sha256: String,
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
    BadChecksum {
        url: String,
        expected: String,
        actual: String,
    },
    BadArchive(String),
    BadBinary {
        tool: String,
        expected: String,
        actual: String,
    },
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
}

impl fmt::Display for ToolsError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
            ToolsError::BadBinary {
                tool,
                expected,
                actual,
            } => write!(
                out,
                "the {tool} binary in the archive has SHA-256 {actual}, not {expected}. Nothing was installed. Check the binary_sha256 entry in tools.lock.json, then run hard-eng tools install again."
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
                "the installed {tool} {version} does not match its install record. Run hard-eng tools install to repair it."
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
            for (kind, value) in [
                ("sha256", &found.sha256),
                ("binary_sha256", &found.binary_sha256),
            ] {
                if value.len() != 64 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(ToolsError::BadLock(format!(
                        "the {kind} of {name} for {platform} is not 64 hexadecimal digits"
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
        let after_scheme = from.find("://").map_or(0, |at| at + 3);
        let origin_end = from[after_scheme..]
            .find('/')
            .map_or(from.len(), |at| after_scheme + at);
        return format!("{}{location}", &from[..origin_end]);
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

pub struct Https;

impl Fetch for Https {
    fn get(&self, url: &str) -> Result<Vec<u8>, ToolsError> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(600)))
            .user_agent(concat!("hard-eng/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        follow(url, &mut |current| {
            let fail = |reason: String| ToolsError::Fetch {
                url: current.to_owned(),
                reason,
            };
            let mut response = agent
                .get(current)
                .call()
                .map_err(|error| fail(error.to_string()))?;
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
                    .map_err(|error| fail(error.to_string())),
                other => Err(fail(format!("the server answered {other}"))),
            }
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
        .ok_or_else(|| ToolsError::NoPlatform {
            tool: name.to_owned(),
            platform: platform.to_owned(),
        })?;
    archive_kind(&found.url)?;
    Ok((tool, found))
}

fn file_name(binary: &str) -> Result<&str, ToolsError> {
    binary
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty() && *name != "." && *name != "..")
        .ok_or_else(|| ToolsError::BadArchive(format!("the binary path {binary} is not a file")))
}

fn version_dir(data: &Path, name: &str, version: &str) -> PathBuf {
    data.join("tools").join(name).join(version)
}

enum Health {
    Missing,
    Damaged,
    Good,
}

fn marker_text(archive: &str, size: u64, binary: &str) -> String {
    format!("{archive}\n{size}\n{binary}\n")
}

fn file_sha256(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(hex(&hasher.finalize()));
        }
        hasher.update(&buffer[..read]);
    }
}

fn health(dir: &Path, found: &Artifact, archive: &str, full: bool) -> Health {
    let binary = found.binary.as_str();
    let Ok(name) = file_name(binary) else {
        return Health::Missing;
    };
    let path = dir.join(name);
    let Ok(text) = fs::read_to_string(dir.join(MARKER)) else {
        return Health::Missing;
    };
    let mut lines = text.lines();
    let (Some(recorded), Some(size), Some(_), None) =
        (lines.next(), lines.next(), lines.next(), lines.next())
    else {
        return Health::Damaged;
    };
    if recorded != archive {
        return Health::Missing;
    }
    let Ok(metadata) = fs::metadata(&path) else {
        return Health::Damaged;
    };
    if !metadata.is_file() || size.parse::<u64>().ok() != Some(metadata.len()) {
        return Health::Damaged;
    }
    if full
        && file_sha256(&path).ok().as_deref()
            != Some(found.binary_sha256.to_ascii_lowercase().as_str())
    {
        return Health::Damaged;
    }
    Health::Good
}

pub fn pin(lock: &Lock, name: &str, platform: &str) -> Result<String, ToolsError> {
    let (tool, found) = artifact(lock, name, platform)?;
    Ok(format!(
        "{name} {} {}",
        tool.version,
        found.binary_sha256.to_ascii_lowercase()
    ))
}

pub fn binary_path(
    lock: &Lock,
    name: &str,
    platform: &str,
    data: &Path,
) -> Result<PathBuf, ToolsError> {
    let (tool, found) = artifact(lock, name, platform)?;
    let dir = version_dir(data, name, &tool.version);
    match health(&dir, found, &found.sha256.to_ascii_lowercase(), false) {
        Health::Good => Ok(dir.join(file_name(&found.binary)?)),
        Health::Damaged => Err(ToolsError::Damaged {
            tool: name.to_owned(),
            version: tool.version.clone(),
        }),
        Health::Missing => Err(ToolsError::NotInstalled {
            tool: name.to_owned(),
            version: tool.version.clone(),
        }),
    }
}

pub fn install(
    lock: &Lock,
    name: &str,
    platform: &str,
    data: &Path,
    fetch: &dyn Fetch,
) -> Result<Installed, ToolsError> {
    let (tool, found) = artifact(lock, name, platform)?;
    if !is_https(&found.url) {
        return Err(ToolsError::NotHttps(found.url.clone()));
    }
    let binary_name = file_name(&found.binary)?;
    let expected = found.sha256.to_ascii_lowercase();
    let dir = version_dir(data, name, &tool.version);
    if matches!(health(&dir, found, &expected, true), Health::Good) {
        return Ok(Installed {
            path: dir.join(binary_name),
            version: tool.version.clone(),
            fresh: false,
        });
    }

    let bytes = fetch.get(&found.url)?;
    let actual = sha256_hex(&bytes);
    if actual != expected {
        return Err(ToolsError::BadChecksum {
            url: found.url.clone(),
            expected,
            actual,
        });
    }

    let parent = dir
        .parent()
        .ok_or_else(|| ToolsError::Io("the install folder has no parent".into()))?;
    fs::create_dir_all(parent).map_err(io_error)?;
    let staging = parent.join(format!(".staging-{}-{}", std::process::id(), unique()));
    fs::create_dir(&staging).map_err(io_error)?;
    let finished =
        stage(&staging, &bytes, found, binary_name, name).and_then(|()| publish(&staging, &dir));
    if let Err(error) = finished {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    Ok(Installed {
        path: dir.join(binary_name),
        version: tool.version.clone(),
        fresh: true,
    })
}

fn unique() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos())
}

fn stage(
    staging: &Path,
    archive_bytes: &[u8],
    found: &Artifact,
    binary_name: &str,
    tool: &str,
) -> Result<(), ToolsError> {
    let member = found.binary.as_str();
    let sha256 = found.sha256.to_ascii_lowercase();
    let target = staging.join(binary_name);
    let (copied, actual) = match archive_kind(&found.url)? {
        Kind::Zip => copy_from_zip(archive_bytes, member, &target)?,
        Kind::TarGz => copy_from_tar_gz(archive_bytes, member, &target)?,
    };
    let expected = found.binary_sha256.to_ascii_lowercase();
    if actual != expected {
        return Err(ToolsError::BadBinary {
            tool: tool.to_owned(),
            expected,
            actual,
        });
    }
    set_executable(&target)?;
    fs::write(staging.join(MARKER), marker_text(&sha256, copied, &actual)).map_err(io_error)
}

fn bad_archive(error: impl fmt::Display) -> ToolsError {
    ToolsError::BadArchive(error.to_string())
}

fn copy_from_zip(
    archive_bytes: &[u8],
    member: &str,
    target: &Path,
) -> Result<(u64, String), ToolsError> {
    let mut archive = zip::ZipArchive::new(io::Cursor::new(archive_bytes)).map_err(bad_archive)?;
    let entry = archive
        .by_name(member)
        .map_err(|error| ToolsError::BadArchive(format!("{member}: {error}")))?;
    if entry.is_dir() {
        return Err(ToolsError::BadArchive(format!("{member} is a folder")));
    }
    copy_limited(entry, member, target)
}

fn copy_from_tar_gz(
    archive_bytes: &[u8],
    member: &str,
    target: &Path,
) -> Result<(u64, String), ToolsError> {
    let mut archive =
        tar::Archive::new(flate2::read::GzDecoder::new(io::Cursor::new(archive_bytes)));
    for entry in archive.entries().map_err(bad_archive)? {
        let entry = entry.map_err(bad_archive)?;
        let named = entry.path().map_err(bad_archive)?.as_ref() == Path::new(member);
        if !named {
            continue;
        }
        if !entry.header().entry_type().is_file() {
            return Err(ToolsError::BadArchive(format!(
                "{member} is not a regular file"
            )));
        }
        return copy_limited(entry, member, target);
    }
    Err(ToolsError::BadArchive(format!(
        "{member} is not in the archive"
    )))
}

fn copy_limited(
    entry: impl Read,
    member: &str,
    target: &Path,
) -> Result<(u64, String), ToolsError> {
    let mut file = fs::File::create(target).map_err(io_error)?;
    let mut limited = entry.take(MAX_BINARY + 1);
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut copied = 0u64;
    loop {
        let read = limited.read(&mut buffer).map_err(io_error)?;
        if read == 0 {
            break;
        }
        copied += read as u64;
        if copied > MAX_BINARY {
            return Err(ToolsError::BadArchive(format!(
                "{member} is larger than {MAX_BINARY} bytes"
            )));
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read]).map_err(io_error)?;
    }
    file.flush().map_err(io_error)?;
    Ok((copied, hex(&hasher.finalize())))
}

enum Kind {
    Zip,
    TarGz,
}

fn archive_kind(url: &str) -> Result<Kind, ToolsError> {
    if url.ends_with(".zip") {
        Ok(Kind::Zip)
    } else if url.ends_with(".tar.gz") {
        Ok(Kind::TarGz)
    } else {
        Err(ToolsError::BadLock(format!(
            "the address {url} ends in neither .zip nor .tar.gz, so the archive kind is not known"
        )))
    }
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<(), ToolsError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(io_error)
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<(), ToolsError> {
    Ok(())
}

fn publish(staging: &Path, dir: &Path) -> Result<(), ToolsError> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(io_error)?;
    }
    fs::rename(staging, dir).map_err(io_error)
}

pub fn install_all(
    lock: &Lock,
    platform: &str,
    data: &Path,
    fetch: &dyn Fetch,
) -> Result<Vec<(String, Installed)>, ToolsError> {
    lock.tools
        .keys()
        .map(|name| install(lock, name, platform, data, fetch).map(|done| (name.clone(), done)))
        .collect()
}
