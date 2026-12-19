use crate::tools::sha256_hex;
use crate::work::{CheckError, io, unique};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const FORMAT: u32 = 1;
const MANIFEST: &str = "manifest.json";
pub const COVERAGE: &str = "changed-lines-covered.evidence.json";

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
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    code: i32,
    junit: String,
    lcov: Option<String>,
}

fn is_key(key: &str) -> bool {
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

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn lookup(&self, key: &str) -> Lookup {
        if !is_key(key) {
            return Lookup::Miss;
        }
        let entry = self.dir.join(key);
        match fs::symlink_metadata(&entry) {
            Ok(found) if found.is_dir() => {}
            Ok(_) => return Lookup::Damaged("the entry is not a folder".into()),
            Err(_) => return Lookup::Miss,
        }
        match read_entry(&entry, key) {
            Ok(hit) => hit,
            Err(why) => Lookup::Damaged(why),
        }
    }

    pub fn save(&self, key: &str, outputs: &[Output]) -> Result<(), CheckError> {
        self.save_entry(key, outputs, None)
    }

    pub fn save_coverage(&self, key: &str, evidence: &[u8]) -> Result<(), CheckError> {
        self.save_entry(key, &[], Some(evidence))
    }

    fn save_entry(
        &self,
        key: &str,
        outputs: &[Output],
        evidence: Option<&[u8]>,
    ) -> Result<(), CheckError> {
        if !is_key(key) {
            return Err(CheckError("the store key is not a digest".into()));
        }
        fs::create_dir_all(&self.dir).map_err(io)?;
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
        if matches!(self.lookup(key), Lookup::Hit(_) | Lookup::Coverage(_)) {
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
    evidence: Option<&[u8]>,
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
    if let Some(bytes) = evidence {
        fs::write(temp.join(COVERAGE), bytes).map_err(io)?;
    }
    let manifest = Manifest {
        format: FORMAT,
        key: key.to_owned(),
        starts,
        coverage: evidence.map(sha256_hex),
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
