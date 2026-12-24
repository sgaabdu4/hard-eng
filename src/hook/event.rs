use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;

pub(super) enum Kind {
    Guard(String),
    TurnEnd,
}

pub(super) struct Event {
    pub kind: Kind,
    pub cwd: PathBuf,
    pub session: String,
    pub is_continued: bool,
}

#[derive(Deserialize)]
struct Input {
    hook_event_name: String,
    cwd: PathBuf,
    #[serde(default)]
    session_id: String,
    #[serde(default)]
    stop_hook_active: bool,
    #[serde(default)]
    tool_name: String,
    #[serde(default)]
    tool_input: Value,
}

/// The event, or none for one that gets no answer.
pub(super) fn read(text: &str) -> Result<Option<Event>, String> {
    claude_or_codex(serde_json::from_str(text).map_err(|error| error.to_string())?)
}

fn word(value: Option<&Value>, name: &str) -> Result<String, String> {
    let text = value.and_then(Value::as_str).map(str::to_owned);
    text.ok_or_else(|| format!("{name} is not text"))
}

fn claude_or_codex(input: Input) -> Result<Option<Event>, String> {
    let kind = match input.hook_event_name.as_str() {
        "PreToolUse" if input.tool_name == "Bash" => {
            Kind::Guard(word(input.tool_input.get("command"), "tool_input.command")?)
        }
        "Stop" => Kind::TurnEnd,
        _ => return Ok(None),
    };
    Ok(Some(Event {
        kind,
        cwd: input.cwd,
        session: input.session_id,
        is_continued: input.stop_hook_active,
    }))
}

pub(super) enum Reply {
    Deny(String),
    Block(String),
    /// Words for the person.
    Tell(String),
}

impl Reply {
    pub(super) fn json(self) -> Value {
        match self {
            Reply::Deny(reason) => json!({ "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": reason,
            }}),
            Reply::Block(reason) => json!({ "decision": "block", "reason": reason }),
            Reply::Tell(words) => json!({ "systemMessage": words }),
        }
    }
}
