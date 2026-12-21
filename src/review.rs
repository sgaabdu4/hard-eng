use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};
use std::num::NonZeroU32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    pub place: Place,
    #[serde(default)]
    pub other_places: Vec<Place>,
    pub kind: Kind,
    pub claim: String,
    pub trigger: String,
    pub remedy: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    #[serde(deserialize_with = "plain_path")]
    pub file: String,
    pub line: Option<NonZeroU32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    MustFix,
    WorthFixing,
}

fn plain_path<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    let file = String::deserialize(from)?;
    if file.is_empty() {
        return Err(Error::custom("the file name is empty"));
    }
    if file.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return Err(Error::custom(format!(
            "the file name {file:?} is not a plain path from the repository root"
        )));
    }
    Ok(file)
}

impl Reply {
    pub fn from_json(text: &str) -> Result<Reply, serde_json::Error> {
        serde_json::from_str(text)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}
