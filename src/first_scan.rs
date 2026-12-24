//! The first scan for secrets: the pattern of each rule of the scanner and none of its filters.
//! Without filters the scanner starts in half a second, and a filter only drops findings. So a
//! change with no candidate here has no finding, and any other one gets the scan with all rules.
use crate::git;
use crate::store::Store;
use crate::tools::sha256_hex;
use crate::work;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// The rule for a key with a common name. It has by far the most candidates.
pub(crate) const GENERIC: &str = "betterleaks.generic-api-key";
/// Its pattern spans at most 29 line ends, and its filter reads no line outside the match.
pub(crate) const GENERIC_LINES: u32 = 30;
pub(crate) const RULES_FILE: &str = "first.yml";
pub(crate) const FLAGS: [&str; 3] = [
    "--output=first.sarif",
    "--load-builtins=false",
    "--rules-path=first.yml",
];
pub(crate) const REPORT: &str = "first.sarif";
const LIST: [&str; 4] = ["rules", "list", "--format=json", "--no-update-check"];
const STORED: &str = "first-rules";
// The scanner drops a match whose entropy is not above the limit, and one repeated character has 0.
const NO_LIMIT: f64 = -1.0;
// The first test of the filter of that rule is an entropy of at most 3.5.
const GENERIC_ENTROPY: f64 = 3.49;

#[derive(Deserialize)]
struct Listed {
    id: String,
    pattern: String,
    confidence: String,
    visible: bool,
}

#[derive(Serialize)]
struct Rules {
    rules: Vec<Rule>,
}

#[derive(Serialize)]
struct Rule {
    name: String,
    id: String,
    pattern: String,
    confidence: String,
    visible: bool,
    min_entropy: f64,
}

/// The rule file of the first scan. `folder` keeps it beside the compiled rules. `start` runs the
/// scanner.
pub(crate) fn rules(
    scanner: &Path,
    folder: Option<&Path>,
    start: impl FnOnce(Command) -> Result<Output, String>,
) -> Result<Vec<u8>, String> {
    let stored = folder.map(|folder| folder.join(STORED));
    if let Some(rules) = stored.as_deref().and_then(kept) {
        return Ok(rules);
    }
    let mut command = work::tool_command(scanner, &git::temp_dir());
    command.args(LIST);
    let list = start(command)?;
    let rules = Some(list)
        .filter(|list| list.status.success())
        .and_then(|list| without_filters(&list.stdout))
        .ok_or("the secret scanner gave no list of its rules in the expected form")?;
    if let Some(stored) = stored {
        let text = [seal(&rules).as_bytes(), b"\n", &rules].concat();
        let _ = Store::save_stats(&stored, &text);
    }
    Ok(rules)
}

/// A file that was cut, or that another build made in another way, would make the scan miss a
/// secret. So a hash of the build and the rules stands before them.
fn seal(rules: &[u8]) -> String {
    sha256_hex(&[env!("PROGRAM_BUILD").as_bytes(), b"\n", rules].concat())
}

fn kept(stored: &Path) -> Option<Vec<u8>> {
    let text = fs::read(stored).ok()?;
    let end = text.iter().position(|byte| *byte == b'\n')?;
    let (hash, rules) = (text.get(..end)?, text.get(end + 1..)?);
    (seal(rules).as_bytes() == hash).then(|| rules.to_vec())
}

fn without_filters(list: &[u8]) -> Option<Vec<u8>> {
    let list: Vec<Listed> = serde_json::from_slice(list).ok()?;
    list.iter().find(|rule| rule.id == GENERIC)?;
    let rules = list
        .into_iter()
        .map(|rule| Rule {
            name: rule.id.clone(),
            min_entropy: if rule.id == GENERIC {
                GENERIC_ENTROPY
            } else {
                NO_LIMIT
            },
            id: rule.id,
            pattern: rule.pattern,
            confidence: rule.confidence,
            visible: rule.visible,
        })
        .collect();
    serde_json::to_vec(&Rules { rules }).ok()
}
