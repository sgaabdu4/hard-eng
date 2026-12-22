use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read};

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
    Review { target: String },
    Approval { act: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Writer {
    CiRun {
        workflow: String,
        run_id: String,
        attempt: u32,
    },
    DeveloperMachine {},
    Person {
        login: String,
    },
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
    HostRun { url: String },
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
        Ok(record)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

const MAX_RECORD: u64 = 8 * 1024 * 1024;
const MAX_ENTRIES: usize = 512;
const MAX_UNPACKED: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    NotZip,
    Doubled,
    Entries,
    Unpacked,
    Large,
    Broken,
}

impl Unread {
    pub fn word(self) -> &'static str {
        match self {
            Unread::NotZip => "not a zip archive",
            Unread::Doubled => "two entries with one name",
            Unread::Entries => "more than 512 entries",
            Unread::Unpacked => "more than 64 MiB unpacked",
            Unread::Large => "a record over 8 MiB",
            Unread::Broken => "a record that does not read to its end",
        }
    }
}

pub struct Archive {
    pub files: usize,
    pub records: Vec<(String, String)>,
}

pub fn read_archive(bytes: &[u8]) -> Result<Archive, Unread> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| Unread::NotZip)?;
    if archive.has_duplicate_names() {
        return Err(Unread::Doubled);
    }
    if archive.len() > MAX_ENTRIES {
        return Err(Unread::Entries);
    }
    let mut unpacked: u64 = 0;
    for index in 0..archive.len() {
        let entry = archive.by_index_data(index).map_err(|_| Unread::Unpacked)?;
        unpacked = unpacked.saturating_add(entry.size());
    }
    if unpacked > MAX_UNPACKED {
        return Err(Unread::Unpacked);
    }
    let mut found = Archive {
        files: 0,
        records: Vec::new(),
    };
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|_| Unread::NotZip)?;
        let name = entry.name().map_err(|_| Unread::NotZip)?.into_owned();
        if !entry.is_file() {
            continue;
        }
        found.files += 1;
        if !name.ends_with(".json") {
            continue;
        }
        if entry.size() > MAX_RECORD {
            return Err(Unread::Large);
        }
        let mut text = String::new();
        (&mut entry)
            .take(MAX_RECORD + 1)
            .read_to_string(&mut text)
            .map_err(|_| Unread::Broken)?;
        if text.len() as u64 > MAX_RECORD {
            return Err(Unread::Large);
        }
        found.records.push((name, text));
    }
    Ok(found)
}
