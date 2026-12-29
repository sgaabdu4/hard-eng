use crate::tools::sha256_hex;
use crate::work::{CheckError, io, unique};
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const FORMAT: u32 = 1;
const MANIFEST: &str = "manifest.json";
pub const COVERAGE: &str = "changed-lines-covered.evidence.json";

pub(crate) fn results(data: &Path) -> PathBuf {
    data.join("store")
}
pub(crate) fn bookings(data: &Path) -> PathBuf {
    data.join("bookings")
}
pub(crate) fn child_guard(dir: &Path, id: &str) -> PathBuf {
    dir.join(sha256_hex(id.as_bytes()))
}
pub(crate) const LOCK: &str = "lock";
pub(crate) const TABLE: &str = "table.json";
pub(crate) const BACKUP: &str = "backup.json";
pub(crate) const WRITING: &str = "writing";

#[derive(Clone)]
pub struct Store {
    dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub code: i32,
    pub junit: Vec<u8>,
    pub lcov: Option<Vec<u8>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Lookup {
    Hit(Vec<Output>),
    Coverage(Vec<u8>),
    Report(Vec<u8>),
    Miss,
    Damaged(String),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    key: String,
    starts: Vec<Saved>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    coverage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    report: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    code: i32,
    junit: String,
    lcov: Option<String>,
}

pub(crate) fn is_key(key: &str) -> bool {
    key.len() == 64
        && key
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn junit_name(number: usize) -> String {
    format!("start-{number}.junit.xml")
}

fn lcov_name(number: usize) -> String {
    format!("start-{number}.lcov.info")
}

fn read_checked(entry: &Path, name: &str, digest: &str) -> Result<Vec<u8>, String> {
    let bytes = fs::read(entry.join(name)).map_err(|_| format!("{name} is gone"))?;
    if sha256_hex(&bytes) == digest {
        Ok(bytes)
    } else {
        Err(format!("{name} does not match its digest"))
    }
}

impl Store {
    pub fn new(dir: PathBuf) -> Store {
        Store { dir }
    }

    pub(crate) fn stats(&self, root: &Path) -> PathBuf {
        self.dir
            .with_file_name("install-stat")
            .join(sha256_hex(root.as_os_str().as_encoded_bytes()))
    }

    /// What each test of this checkout ran when it passed last.
    pub(crate) fn ran(&self, root: &Path) -> PathBuf {
        self.dir
            .with_file_name("ran")
            .join(sha256_hex(root.as_os_str().as_encoded_bytes()))
    }

    /// The same of the checkout of this repository whose tests ran last, for one that has no record of its own.
    pub(crate) fn ran_last(&self, root: &Path) -> Option<PathBuf> {
        let common = crate::git::common_dir(root).ok()?.canonicalize().ok()?;
        let inside = root.strip_prefix(crate::git::repository(root).ok()?).ok()?;
        let name = [common.as_os_str(), inside.as_os_str()].map(|one| one.as_encoded_bytes());
        let name = sha256_hex(&name.join(&b'\0'));
        Some(self.dir.with_file_name("ran").join(name))
    }

    /// The compiled form of a tool's own scripts, beside the results. The folder of another version goes, also when a
    /// late write of an earlier run has made this one again.
    pub(crate) fn compiled(&self, tool: &str, version: &str) -> PathBuf {
        let versions = self.dir.with_file_name("compiled-tools").join(tool);
        let folder = versions.join(version);
        for other in fs::read_dir(versions).into_iter().flatten().flatten() {
            if other.file_name() != version {
                let _ = fs::remove_dir_all(other.path());
            }
        }
        // A tool runs what lies there, so no other account can come in.
        let _ = crate::private::shut_folder(&folder);
        folder
    }

    /// The inputs beside the files that the last run of this job had here.
    pub(crate) fn inputs(&self, root: &Path, job: &str) -> PathBuf {
        let place = [root.as_os_str().as_encoded_bytes(), b"\0", job.as_bytes()].concat();
        self.dir
            .with_file_name("last-inputs")
            .join(sha256_hex(&place))
    }

    /// True when no result is stored, so that no lookup can find one.
    pub(crate) fn is_empty(&self) -> bool {
        fs::read_dir(&self.dir).map_or(true, |mut entries| entries.next().is_none())
    }

    pub(crate) fn save_stats(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            crate::private::closed_folder(parent)?;
        }
        let temp = path.with_file_name(format!("writing-{}-{}", std::process::id(), unique()));
        let mut options = fs::OpenOptions::new();
        // Whatever the umask is, no other account can change what is trusted later.
        let mut file = options
            .write(true)
            .create_new(true)
            .mode(0o644)
            .open(&temp)?;
        std::io::Write::write_all(&mut file, bytes)?;
        fs::rename(temp, path)
    }

    pub fn lookup(&self, key: &str) -> Lookup {
        if !is_key(key) {
            return Lookup::Miss;
        }
        let entry = self.dir.join(key);
        let found = match fs::symlink_metadata(&entry) {
            Ok(found) if found.is_dir() => found,
            Ok(_) => return Lookup::Damaged("the entry is not a folder".into()),
            Err(_) => return Lookup::Miss,
        };
        match read_entry(&entry, key) {
            Ok(hit) => {
                crate::clean_store::used_result(&entry, &found);
                hit
            }
            Err(why) => Lookup::Damaged(why),
        }
    }

    pub fn save(&self, key: &str, outputs: &[Output]) -> Result<(), CheckError> {
        self.save_entry(key, outputs, None)
    }

    pub fn save_coverage(&self, key: &str, evidence: &[u8]) -> Result<(), CheckError> {
        self.save_entry(key, &[], Some((COVERAGE, evidence)))
    }

    pub fn save_report(&self, key: &str, evidence: &[u8]) -> Result<(), CheckError> {
        self.save_entry(key, &[], Some(("report", evidence)))
    }

    /// The newest report counts. A reader in between finds the old one, the new one or none.
    pub(crate) fn replace_report(&self, key: &str, evidence: &[u8]) -> Result<(), CheckError> {
        if let Lookup::Report(stored) = self.lookup(key)
            && stored != evidence
        {
            let aside = self
                .dir
                .join(format!("leaving-{}-{}", std::process::id(), unique()));
            fs::rename(self.dir.join(key), &aside).map_err(io)?;
            fs::remove_dir_all(aside).map_err(io)?;
        }
        self.save_report(key, evidence)
    }

    fn save_entry(
        &self,
        key: &str,
        outputs: &[Output],
        evidence: Option<(&str, &[u8])>,
    ) -> Result<(), CheckError> {
        if !is_key(key) {
            return Err(CheckError("the store key is not a digest".into()));
        }
        // A key can come from a secret, so no other account may list the keys.
        let mut made = fs::DirBuilder::new();
        made.recursive(true).mode(0o700);
        made.create(&self.dir).map_err(io)?;
        let temp = self
            .dir
            .join(format!("incoming-{}-{}", std::process::id(), unique()));
        fs::create_dir(&temp).map_err(io)?;
        let built = build(&temp, key, outputs, evidence).and_then(|()| self.publish(&temp, key));
        if built.is_err() {
            let _ = fs::remove_dir_all(&temp);
        }
        built
    }

    fn publish(&self, temp: &Path, key: &str) -> Result<(), CheckError> {
        let target = self.dir.join(key);
        if fs::rename(temp, &target).is_ok() {
            return Ok(());
        }
        if matches!(
            self.lookup(key),
            Lookup::Hit(_) | Lookup::Coverage(_) | Lookup::Report(_)
        ) {
            return fs::remove_dir_all(temp).map_err(io);
        }
        fs::remove_dir_all(&target).map_err(io)?;
        fs::rename(temp, &target).map_err(io)
    }
}

fn build(
    temp: &Path,
    key: &str,
    outputs: &[Output],
    evidence: Option<(&str, &[u8])>,
) -> Result<(), CheckError> {
    let mut starts = Vec::new();
    for (number, output) in outputs.iter().enumerate() {
        fs::write(temp.join(junit_name(number)), &output.junit).map_err(io)?;
        if let Some(lcov) = &output.lcov {
            fs::write(temp.join(lcov_name(number)), lcov).map_err(io)?;
        }
        starts.push(Saved {
            code: output.code,
            junit: sha256_hex(&output.junit),
            lcov: output.lcov.as_deref().map(sha256_hex),
        });
    }
    if let Some((name, bytes)) = evidence {
        fs::write(temp.join(name), bytes).map_err(io)?;
    }
    let manifest = Manifest {
        format: FORMAT,
        key: key.to_owned(),
        starts,
        coverage: evidence
            .filter(|(name, _)| *name == COVERAGE)
            .map(|(_, bytes)| sha256_hex(bytes)),
        report: evidence
            .filter(|(name, _)| *name == "report")
            .map(|(_, bytes)| sha256_hex(bytes)),
    };
    let text = serde_json::to_string(&manifest)
        .map_err(|error| CheckError(format!("a store entry cannot be written: {error}")))?;
    let pending = temp.join(format!("{MANIFEST}.pending"));
    fs::write(&pending, text).map_err(io)?;
    fs::rename(&pending, temp.join(MANIFEST)).map_err(io)
}

fn read_entry(entry: &Path, key: &str) -> Result<Lookup, String> {
    let text = fs::read_to_string(entry.join(MANIFEST)).map_err(|_| "no manifest".to_owned())?;
    let manifest: Manifest =
        serde_json::from_str(&text).map_err(|_| "the manifest is not valid".to_owned())?;
    if manifest.format != FORMAT || manifest.key != key {
        return Err("the manifest is for another key or format".into());
    }
    if let Some(digest) = manifest.report {
        if !manifest.starts.is_empty() || manifest.coverage.is_some() {
            return Err("the entry mixes a check report with other outputs".into());
        }
        return read_checked(entry, "report", &digest).map(Lookup::Report);
    }
    if let Some(digest) = manifest.coverage {
        if !manifest.starts.is_empty() {
            return Err("the entry mixes test reports and coverage evidence".into());
        }
        return read_checked(entry, COVERAGE, &digest).map(Lookup::Coverage);
    }
    if manifest.starts.is_empty() {
        return Err("the entry has no reports".into());
    }
    let mut outputs = Vec::new();
    for (number, saved) in manifest.starts.iter().enumerate() {
        let lcov = match &saved.lcov {
            Some(digest) => Some(read_checked(entry, &lcov_name(number), digest)?),
            None => None,
        };
        outputs.push(Output {
            code: saved.code,
            junit: read_checked(entry, &junit_name(number), &saved.junit)?,
            lcov,
        });
    }
    Ok(Lookup::Hit(outputs))
}
