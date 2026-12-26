//! The question on a plainly new look, and what the person said to it.

use crate::approval::{self, Answer};
use crate::design_library::RULES_FILE;
use crate::work::CheckError;
use serde_json::json;
use std::path::Path;

const ACT: &str = "design-rules:";

/// What the person said to the new look.
pub(crate) enum Standing {
    Yes,
    No(String),
    Open(String),
    NotAsked,
}

/// Without a branch the answer counts for exactly this text.
fn scope(branch: Option<&str>) -> String {
    match branch {
        Some(branch) if branch.chars().count() <= 180 => format!("branch {branch}"),
        Some(branch) => format!("branch {}", crate::tools::sha256_hex(branch.as_bytes())),
        None => "this text of the design rules".to_owned(),
    }
}

/// The record of `hard-eng ask`. The act holds the digests of both texts, so a yes is for that text only.
pub(crate) fn record(texts: &str, branch: Option<&str>) -> String {
    json!({
        "act": format!("{ACT}{texts}"),
        "scope": scope(branch),
        "question": format!("Give the product a new look, as this change of {RULES_FILE} says?"),
        "options": [
            {"label": "Yes", "consequence": "Each screen follows the new rules."},
            {"label": "No", "consequence": "The design rules stay as they are."},
        ],
        "recommended": 2,
        "kind": "act",
    })
    .to_string()
}

pub(crate) fn standing(
    root: &Path,
    texts: &str,
    branch: Option<&str>,
) -> Result<Standing, CheckError> {
    // The words of the record are fixed, so an answer to other words has another id.
    let id = approval::id_of(&record(texts, branch)).map_err(CheckError)?;
    let found = approval::find(root, &format!("{ACT}{texts}"), &scope(branch));
    Ok(match found.map_err(CheckError)? {
        Answer::Yes(given) if given.id == id => Standing::Yes,
        Answer::No(given) if given.id == id => Standing::No(id),
        Answer::Open(open) if open == id => Standing::Open(id),
        _ => Standing::NotAsked,
    })
}
