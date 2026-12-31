use crate::forms::is_object_id;
use crate::verify::report_of;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use zip::CompressionMethod::{Deflated, Stored};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub kind: Kind,
    pub writer: Writer,
    pub subject: Subject,
    pub inputs: String,
    pub result: Outcome,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Kind {
    CheckJob { job: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Writer {
    CiRun {
        workflow: String,
        run_id: String,
        attempt: u32,
    },
    GitlabJob {
        project: String,
        pipeline: String,
        job: String,
    },
    DeveloperMachine {},
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subject {
    pub tree: String,
    pub base: String,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Success,
    Failure,
    Skipped,
    Cancelled,
    Neutral,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Evidence {
    ToolReport { path: String },
    StoreHit { path: String, key: String },
}

pub fn decimal(text: &str) -> Option<u64> {
    let plain =
        text == "0" || (text.bytes().all(|byte| byte.is_ascii_digit()) && !text.starts_with('0'));
    if text.is_empty() || !plain {
        return None;
    }
    text.parse().ok()
}

impl Record {
    pub fn from_json(text: &str) -> Result<Record, serde_json::Error> {
        let record: Record = serde_json::from_str(text)?;
        if let Writer::CiRun {
            workflow,
            run_id,
            attempt,
        } = &record.writer
        {
            let empty = [
                ("workflow", workflow.is_empty()),
                ("run_id", run_id.is_empty()),
            ];
            if let Some((field, _)) = empty.iter().find(|(_, is_empty)| *is_empty) {
                return Err(serde::de::Error::custom(format!(
                    "the CI writer has an empty {field}"
                )));
            }
            if *attempt == 0 {
                return Err(serde::de::Error::custom(
                    "the CI writer has attempt 0 (the field attempt starts at 1)",
                ));
            }
        }
        if let Writer::GitlabJob {
            project,
            pipeline,
            job,
        } = &record.writer
            && (project.is_empty() || decimal(pipeline).is_none() || decimal(job).is_none())
        {
            return Err(serde::de::Error::custom(
                "the GitLab writer needs a project, and a pipeline and a job number",
            ));
        }
        Ok(record)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

const MAX_RECORD: u64 = 8 * 1024 * 1024;
const MAX_ENTRIES: usize = 512;
const MAX_UNPACKED: u64 = 64 * 1024 * 1024;
const END_RECORD: usize = 22;
const LIST_HEADER: usize = 46;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    NotZip,
    NotPlain,
    Doubled,
    Entries,
    Unpacked,
    Large,
    Unopenable,
    Broken,
    NotText,
}

impl Unread {
    pub fn word(self) -> &'static str {
        match self {
            Unread::NotZip => "not a zip archive",
            Unread::NotPlain => "a zip archive that is not in the plain form",
            Unread::Doubled => "two entries with one name",
            Unread::Entries => "more than 512 entries",
            Unread::Unpacked => "more than 64 MiB unpacked",
            Unread::Large => "an entry over 8 MiB",
            Unread::Unopenable => "an entry that cannot be opened",
            Unread::Broken => "an entry that does not read to its end",
            Unread::NotText => "an entry that is not text",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub tree: String,
    pub start: usize,
    pub bytes: Vec<u8>,
}

pub struct Archive {
    pub files: usize,
    pub records: Vec<(String, String)>,
    pub reports: Vec<Report>,
}

fn number(bytes: &[u8], at: usize, width: usize) -> Option<u64> {
    let field = bytes.get(at..at.checked_add(width)?)?;
    Some(
        field
            .iter()
            .rev()
            .fold(0, |value, byte| value << 8 | u64::from(*byte)),
    )
}

fn walk(bytes: &[u8], mut at: usize, end: usize) -> Option<u64> {
    let mut walked = 0;
    while at < end {
        if bytes.get(at..at.checked_add(4)?)? != b"PK\x01\x02" {
            return None;
        }
        let names = number(bytes, at.checked_add(28)?, 2)?
            + number(bytes, at.checked_add(30)?, 2)?
            + number(bytes, at.checked_add(32)?, 2)?;
        at = at
            .checked_add(LIST_HEADER)?
            .checked_add(usize::try_from(names).ok()?)?;
        walked += 1;
    }
    (at == end).then_some(walked)
}

fn plain_count(bytes: &[u8]) -> Option<usize> {
    let end = bytes.len().checked_sub(END_RECORD)?;
    let field = |at: usize, width: usize| number(bytes, end + at, width);
    let count = field(10, 2)?;
    let size = field(12, 4)?;
    let start = field(16, 4)?;
    let record = bytes.get(end..end + 4) == Some(b"PK\x05\x06".as_slice())
        && field(4, 4)? == 0
        && field(8, 2)? == count
        && field(20, 2)? == 0;
    let small = count != 0xFFFF && size != 0xFFFF_FFFF && start != 0xFFFF_FFFF;
    let abuts = start.checked_add(size) == u64::try_from(end).ok();
    let list_end = usize::try_from(start.checked_add(size)?).ok()?;
    let walked = walk(bytes, usize::try_from(start).ok()?, list_end) == Some(count);
    usize::try_from(count)
        .ok()
        .filter(|_| record && small && abuts && walked)
}

/// The folder for the records of `hard-eng whole` in the records of `check`.
pub(crate) const WHOLE: &str = "whole";

/// The folder that the jobs of GitLab keep. A pipeline can also keep what stands in it, a folder for each tree.
pub(crate) const KEPT: &str = "hard-eng-records/";

/// Whose archive it is. GitLab packs every file that a job keeps into one, and GitHub only what the step names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packed {
    ByGithub,
    ByGitlab,
}

impl Packed {
    fn is_ours(self, name: &str) -> bool {
        let is_of_tree = || {
            name.split_once('/')
                .is_some_and(|(tree, _)| is_object_id(tree))
        };
        self == Self::ByGithub || name.starts_with(KEPT) || is_of_tree()
    }
}

pub fn read_archive(bytes: &[u8], packed: Packed) -> Result<Archive, Unread> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| Unread::NotZip)?;
    let count = plain_count(bytes).ok_or(Unread::NotPlain)?;
    if archive.has_duplicate_names() {
        return Err(Unread::Doubled);
    }
    if archive.len() != count {
        return Err(Unread::NotPlain);
    }
    let mut ours = 0;
    let mut unpacked: u64 = 0;
    let mut names = BTreeSet::new();
    for index in 0..archive.len() {
        let entry = archive.by_index_data(index).map_err(|_| Unread::Unpacked)?;
        let name = entry.name().map_err(|_| Unread::Unopenable)?.into_owned();
        let is_ours = packed.is_ours(&name);
        if !names.insert(name) {
            return Err(Unread::Doubled);
        }
        if !is_ours {
            continue;
        }
        ours += 1;
        if ours > MAX_ENTRIES {
            return Err(Unread::Entries);
        }
        if !matches!(entry.compression(), Stored | Deflated) {
            return Err(Unread::Unopenable);
        }
        unpacked = unpacked.saturating_add(entry.size());
    }
    if unpacked > MAX_UNPACKED {
        return Err(Unread::Unpacked);
    }
    let mut found = Archive {
        files: 0,
        records: Vec::new(),
        reports: Vec::new(),
    };
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|_| Unread::Unopenable)?;
        let name = entry.name().map_err(|_| Unread::Unopenable)?.into_owned();
        if !packed.is_ours(&name) {
            continue;
        }
        let file = entry.is_file();
        found.files += usize::from(file);
        // `check` keeps the run over the whole project beside its own records, for the old findings.
        // Its records hold the names of the same jobs and answer for no change.
        if name.rsplit('/').nth(2) == Some(WHOLE) {
            continue;
        }
        // GitLab keeps the folder of the job in its archive, and GitHub does not.
        let inner = name.strip_prefix(KEPT).unwrap_or(&name);
        if let Some((tree, start)) = report_of(inner).filter(|_| file) {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).map_err(|_| Unread::Broken)?;
            found.reports.push(Report {
                tree: tree.to_owned(),
                start,
                bytes,
            });
            continue;
        }
        if !name.ends_with(".json") {
            continue;
        }
        if entry.size() > MAX_RECORD {
            return Err(Unread::Large);
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|_| Unread::Broken)?;
        let text = String::from_utf8(bytes).map_err(|_| Unread::NotText)?;
        if file {
            found.records.push((name, text));
        }
    }
    Ok(found)
}
