use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;

pub(super) enum Kind {
    Guard(String),
    /// `is_new` is false when the session goes on with work of its own.
    Start {
        is_new: bool,
    },
    TurnEnd {
        has_helper: bool,
    },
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
    source: String,
    #[serde(default)]
    background_tasks: Vec<Task>,
    #[serde(default)]
    tool_name: String,
    #[serde(default)]
    tool_input: Value,
}

#[derive(Deserialize)]
struct Task {
    #[serde(rename = "type", default)]
    kind: String,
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
        "SessionStart" => Kind::Start {
            is_new: ["startup", "clear"].contains(&input.source.as_str()),
        },
        "Stop" => Kind::TurnEnd {
            has_helper: input
                .background_tasks
                .iter()
                .any(|task| ["subagent", "workflow", "teammate"].contains(&task.kind.as_str())),
        },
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
    /// Words for the agent at the start of a session.
    Context(String),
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
            Reply::Context(words) => json!({ "hookSpecificOutput": {
                "hookEventName": "SessionStart",
                "additionalContext": words,
            }}),
        }
    }
}
