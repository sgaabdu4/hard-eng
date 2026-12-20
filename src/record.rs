use serde::{Deserialize, Serialize};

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
