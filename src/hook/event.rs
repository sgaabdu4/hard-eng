use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Client {
    /// Claude Code and Codex use the same fields and answers.
    ClaudeOrCodex,
    Antigravity,
}

pub(super) enum Kind {
    Guard {
        command: String,
        /// The client does not wait for the command, or does not say.
        in_background: bool,
    },
    /// `is_new` is false when the session goes on with work of its own.
    Start {
        is_new: bool,
    },
    TurnEnd {
        has_helper: bool,
        said: Said,
    },
    /// The agent shows the question tool with this input.
    Card(Value),
    /// A helper shows it.
    HelperCard,
    /// A message to the session, or an answer in the question tool.
    Heard {
        words: Words,
        host: &'static str,
        transcript: Option<PathBuf>,
    },
}

/// The last message of a turn.
#[derive(Default)]
pub(super) struct Said {
    pub message: String,
    /// Whether something is set to wake the session, when the client says it.
    pub is_woken: Option<bool>,
    pub transcript: Option<PathBuf>,
}

pub(super) enum Words {
    Message(String),
    Chosen(Value),
}

pub(super) struct Event {
    pub client: Client,
    pub kind: Kind,
    pub cwd: PathBuf,
    pub session: String,
    pub is_continued: bool,
}

/// A field that only softens the answer: one of another type counts as absent.
fn soft<'de, D, T>(from: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + DeserializeOwned,
{
    let value = Value::deserialize(from)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

#[derive(Deserialize)]
struct Input {
    hook_event_name: String,
    cwd: PathBuf,
    #[serde(default)]
    session_id: String,
    #[serde(default, deserialize_with = "soft")]
    stop_hook_active: Option<bool>,
    #[serde(default)]
    source: String,
    #[serde(default, deserialize_with = "soft")]
    background_tasks: Option<Vec<Task>>,
    #[serde(default, deserialize_with = "soft")]
    session_crons: Option<Vec<Value>>,
    #[serde(default, deserialize_with = "soft")]
    last_assistant_message: String,
    #[serde(default)]
    tool_name: String,
    #[serde(default)]
    tool_input: Value,
    #[serde(default, deserialize_with = "soft")]
    tool_response: Value,
    #[serde(default, deserialize_with = "soft")]
    prompt: String,
    #[serde(default, deserialize_with = "soft")]
    transcript_path: Option<PathBuf>,
    #[serde(default, deserialize_with = "soft")]
    agent_id: Option<String>,
    #[serde(default, deserialize_with = "soft")]
    turn_id: Option<String>,
}

#[derive(Deserialize)]
struct Task {
    #[serde(rename = "type", default)]
    kind: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AntigravityInput {
    hook_event_name: String,
    #[serde(default)]
    cwd: PathBuf,
    #[serde(default)]
    conversation_id: String,
    root_conversation_id: Option<String>,
    termination_reason: Option<String>,
    #[serde(default, deserialize_with = "soft")]
    execution_num: u64,
    #[serde(default, deserialize_with = "soft")]
    continuation_active: bool,
    #[serde(default)]
    tool_call: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Form {
    hook_event_name: Option<Value>,
}

/// The event, or none for one that gets no answer.
pub(super) fn read(text: &str) -> Result<Option<Event>, String> {
    let form: Form = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if form.hook_event_name.is_some() {
        antigravity(serde_json::from_str(text).map_err(|error| error.to_string())?)
    } else {
        claude_or_codex(serde_json::from_str(text).map_err(|error| error.to_string())?)
    }
}

/// The refusal of an unreadable command in Antigravity, which ignores a hook that ends with a fault.
pub(super) fn unread(text: &str, why: &str) -> Option<Value> {
    let input: Value = serde_json::from_str(text).ok()?;
    let reason = format!(
        "hard-eng hook cannot read this call, so it was not judged: {why}. Next step: run the command again in its usual form."
    );
    (input["hookEventName"] == "PreToolUse")
        .then(|| Reply::Deny(reason).json(Client::Antigravity))
        .flatten()
}

fn word(value: Option<&Value>, name: &str) -> Result<String, String> {
    let text = value.and_then(Value::as_str).map(str::to_owned);
    text.ok_or_else(|| format!("{name} is not text"))
}

fn claude_or_codex(input: Input) -> Result<Option<Event>, String> {
    let heard = |words| Kind::Heard {
        words,
        host: if input.turn_id.is_some() {
            "codex"
        } else {
            "claude-code"
        },
        transcript: input.transcript_path.clone(),
    };
    let kind = match input.hook_event_name.as_str() {
        "UserPromptSubmit" if input.agent_id.is_none() => heard(Words::Message(input.prompt)),
        "PostToolUse" if input.tool_name == "AskUserQuestion" => {
            heard(Words::Chosen(input.tool_response))
        }
        "PreToolUse" if input.tool_name == "Bash" => Kind::Guard {
            command: word(input.tool_input.get("command"), "tool_input.command")?,
            in_background: input.tool_input["run_in_background"] == true,
        },
        "PreToolUse" if input.tool_name == "AskUserQuestion" => match input.agent_id {
            None => Kind::Card(input.tool_input),
            Some(_) => Kind::HelperCard,
        },
        "SessionStart" => Kind::Start {
            is_new: ["startup", "clear"].contains(&input.source.as_str()),
        },
        "Stop" => Kind::TurnEnd {
            said: Said {
                // Without the field, a block could not end.
                message: input
                    .stop_hook_active
                    .map(|_| input.last_assistant_message)
                    .unwrap_or_default(),
                is_woken: input
                    .background_tasks
                    .as_ref()
                    .zip(input.session_crons)
                    .map(|(tasks, crons)| !tasks.is_empty() || !crons.is_empty()),
                transcript: input.transcript_path,
            },
            has_helper: input
                .background_tasks
                .iter()
                .flatten()
                .any(|task| ["subagent", "workflow", "teammate"].contains(&task.kind.as_str())),
        },
        _ => return Ok(None),
    };
    Ok(Some(Event {
        client: Client::ClaudeOrCodex,
        kind,
        cwd: input.cwd,
        session: input.session_id,
        is_continued: input.stop_hook_active.unwrap_or_default(),
    }))
}

fn antigravity(input: AntigravityInput) -> Result<Option<Event>, String> {
    let is_helper = input
        .root_conversation_id
        .is_some_and(|root| root != input.conversation_id);
    let is_main = !is_helper && !input.cwd.as_os_str().is_empty();
    let is_own_end = input
        .termination_reason
        .is_none_or(|reason| reason == "NO_TOOL_CALL");
    let kind = match input.hook_event_name.as_str() {
        "PreToolUse" if input.tool_call["name"] == "run_command" => Kind::Guard {
            command: word(
                input.tool_call.pointer("/args/CommandLine"),
                "toolCall.args.CommandLine",
            )?,
            in_background: true,
        },
        "SessionStart" if is_main => Kind::Start { is_new: true },
        "Stop" if is_main && is_own_end => Kind::TurnEnd {
            has_helper: false,
            said: Said::default(),
        },
        _ => return Ok(None),
    };
    Ok(Some(Event {
        client: Client::Antigravity,
        kind,
        cwd: input.cwd,
        session: input.conversation_id,
        is_continued: input.continuation_active || input.execution_num > 0,
    }))
}

pub(super) enum Reply {
    Deny(String),
    Block(String),
    /// Words for the person.
    Tell(String),
    /// Words for the agent, with the name of the event.
    Context(&'static str, String),
}

impl Reply {
    pub(super) fn json(self, client: Client) -> Option<Value> {
        Some(match (client, self) {
            (Client::ClaudeOrCodex, Reply::Deny(reason)) => json!({ "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": reason,
            }}),
            (Client::ClaudeOrCodex, Reply::Block(reason)) => {
                json!({ "decision": "block", "reason": reason })
            }
            (Client::ClaudeOrCodex, Reply::Tell(words)) => json!({ "systemMessage": words }),
            (Client::ClaudeOrCodex, Reply::Context(event, words)) => {
                json!({ "hookSpecificOutput": {
                    "hookEventName": event,
                    "additionalContext": words,
                }})
            }
            (Client::Antigravity, Reply::Deny(reason)) => {
                json!({ "decision": "deny", "reason": reason })
            }
            (Client::Antigravity, Reply::Block(reason)) => {
                json!({ "decision": "continue", "reason": reason })
            }
            (Client::Antigravity, Reply::Tell(_)) => return None,
            (Client::Antigravity, Reply::Context(_, words)) => {
                json!({ "injectSteps": [{ "systemMessage": { "systemMessage": words } }] })
            }
        })
    }
}
