use crate::patch;
use crate::start;
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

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
        /// The conversation is there whole, unlike after a compaction.
        is_resumed: bool,
        /// A helper does not hear of a newer version: the move is not its to decide.
        is_helper: bool,
    },
    TurnEnd {
        has_helper: bool,
        /// A task of the session still runs and can write after the turn end.
        is_busy: bool,
        transcript: Option<PathBuf>,
        /// The last message of the turn.
        message: String,
    },
    /// The agent shows the question tool with this input.
    Card(Value),
    /// A helper shows it.
    HelperCard,
    /// A tool of the client writes these files.
    Edit(Vec<PathBuf>),
    /// The agent publishes a page with this input.
    Page {
        input: Value,
        transcript: Option<PathBuf>,
    },
    /// A call of an MCP tool has ended.
    Called {
        tool: String,
        input: Value,
        /// None when the client told that the call failed.
        answer: Option<Value>,
    },
    /// A message to the session, or an answer in the question tool.
    Heard {
        words: Words,
        host: &'static str,
        transcript: Option<PathBuf>,
    },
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
    /// The helper of the session that starts the tool, where the client names it.
    pub helper: Option<String>,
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
    #[serde(default)]
    tool_name: String,
    #[serde(default)]
    tool_input: Value,
    #[serde(default, deserialize_with = "soft")]
    tool_response: Value,
    #[serde(default, deserialize_with = "soft")]
    prompt: String,
    #[serde(default, deserialize_with = "soft")]
    last_assistant_message: String,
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

/// The command of `gh` that does the same as this call of a connected GitHub, so that one guard judges both.
fn request(cwd: &Path, tool: &str, input: &Value) -> Option<String> {
    let (kind, action) = match tool.rsplit("__").next()? {
        "create_pull_request" => ("pr", "create"),
        "update_pull_request" => ("pr", "edit"),
        "merge_pull_request" => ("pr", "merge"),
        "create_issue" => ("issue", "create"),
        "issue_write" if input["method"] == "create" => ("issue", "create"),
        _ => return None,
    };
    let text = |name: &str| input[name].as_str();
    let quoted = |text: &str| format!("'{}'", text.replace('\'', "'\\''"));
    let mut words = format!("gh {kind} {action}");
    if let (Some(owner), Some(repo)) = (text("owner"), text("repo")) {
        let repo = format!("{owner}/{repo}");
        // `hard-eng merge` takes only a request of the project in this folder.
        if action == "merge" && crate::guard::is_foreign(cwd, &repo) {
            return None;
        }
        words += &format!(" --repo {}", quoted(&repo));
    }
    if let Some(number) = input["pullNumber"].as_u64() {
        words += &format!(" {number}");
    }
    for name in ["title", "base", "head", "body"] {
        if let Some(value) = text(name).filter(|_| action != "merge") {
            words += &format!(" --{name} {}", quoted(value));
        }
    }
    if action == "create" && input["draft"] == true {
        words += " --draft";
    }
    Some(words)
}

/// The tools that run a shell command. Claude Code before 2.1.314 does not name a monitor as `Bash`.
const SHELLS: [&str; 3] = ["Bash", "Monitor", "PowerShell"];

/// The tools of Claude Code that write one file.
const EDITORS: [&str; 3] = ["Write", "Edit", "NotebookEdit"];
/// The tool of Codex that writes files.
const PATCHER: &str = "apply_patch";
/// The tools of Antigravity that write one file.
const ANTIGRAVITY_EDITORS: [&str; 2] = ["write_file", "edit_file"];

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
    let helper = input.agent_id.clone();
    let kind = match input.hook_event_name.as_str() {
        "UserPromptSubmit" if input.agent_id.is_none() => heard(Words::Message(input.prompt)),
        "PostToolUse" if input.tool_name == "AskUserQuestion" => {
            heard(Words::Chosen(input.tool_response))
        }
        // A monitor of a WebSocket has no command.
        "PreToolUse" if input.tool_name == "Monitor" && input.tool_input["ws"].is_object() => {
            return Ok(None);
        }
        "PreToolUse" if SHELLS.contains(&input.tool_name.as_str()) => Kind::Guard {
            command: word(input.tool_input.get("command"), "tool_input.command")?,
            in_background: input.tool_name == "Monitor"
                || input.tool_input["run_in_background"] == true,
        },
        "PreToolUse" if input.tool_name == "AskUserQuestion" => match input.agent_id {
            None => Kind::Card(input.tool_input),
            Some(_) => Kind::HelperCard,
        },
        "PreToolUse" if EDITORS.contains(&input.tool_name.as_str()) => {
            let paths = ["file_path", "notebook_path"];
            let mut paths = paths
                .iter()
                .filter_map(|name| input.tool_input[name].as_str());
            match paths.next() {
                Some(path) => Kind::Edit(vec![PathBuf::from(path)]),
                None => return Ok(None),
            }
        }
        "PreToolUse" if input.tool_name == PATCHER => {
            let patch = word(input.tool_input.get("command"), "tool_input.command")?;
            let files: Vec<PathBuf> = patch::files(&patch).map(PathBuf::from).collect();
            if files.is_empty() {
                return Err("tool_input.command is a patch that names no file".into());
            }
            Kind::Edit(files)
        }
        "PreToolUse" if input.tool_name.starts_with("mcp__") => {
            match request(&input.cwd, &input.tool_name, &input.tool_input) {
                Some(command) => Kind::Guard {
                    command,
                    in_background: false,
                },
                None => return Ok(None),
            }
        }
        "PreToolUse" if input.tool_name == "Artifact" => Kind::Page {
            input: input.tool_input,
            transcript: input.transcript_path,
        },
        "PostToolUse" if input.tool_name.starts_with("mcp__") => Kind::Called {
            tool: input.tool_name,
            input: input.tool_input,
            answer: Some(input.tool_response),
        },
        "PostToolUseFailure" if input.tool_name.starts_with("mcp__") => Kind::Called {
            tool: input.tool_name,
            input: input.tool_input,
            answer: None,
        },
        "SessionStart" => Kind::Start {
            is_new: ["startup", "clear"].contains(&input.source.as_str()),
            is_resumed: input.source == "resume",
            is_helper: input.agent_id.is_some(),
        },
        "Stop" => Kind::TurnEnd {
            has_helper: input
                .background_tasks
                .iter()
                .flatten()
                .any(|task| ["subagent", "workflow", "teammate"].contains(&task.kind.as_str())),
            is_busy: input.background_tasks.iter().flatten().next().is_some(),
            transcript: input.transcript_path,
            message: input.last_assistant_message,
        },
        _ => return Ok(None),
    };
    Ok(Some(Event {
        client: Client::ClaudeOrCodex,
        kind,
        cwd: input.cwd,
        session: input.session_id,
        helper,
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
        "PreToolUse"
            if input.tool_call["name"]
                .as_str()
                .is_some_and(|name| ANTIGRAVITY_EDITORS.contains(&name)) =>
        {
            let path = word(input.tool_call.pointer("/args/Path"), "toolCall.args.Path")?;
            Kind::Edit(vec![path.into()])
        }
        "SessionStart" if is_main => Kind::Start {
            is_new: true,
            is_resumed: false,
            is_helper: false,
        },
        "Stop" if is_main && is_own_end => Kind::TurnEnd {
            has_helper: false,
            is_busy: false,
            transcript: None,
            message: String::new(),
        },
        _ => return Ok(None),
    };
    Ok(Some(Event {
        client: Client::Antigravity,
        kind,
        cwd: input.cwd,
        session: input.conversation_id,
        helper: None,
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
    /// The same words with commands that can be typed.
    pub(super) fn named(self, program: &str) -> Self {
        let named = |words: String| start::named(&words, program);
        match self {
            Self::Deny(words) => Self::Deny(named(words)),
            Self::Block(words) => Self::Block(named(words)),
            Self::Tell(words) => Self::Tell(named(words)),
            Self::Context(event, words) => Self::Context(event, named(words)),
        }
    }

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
            // Antigravity has no note beside a command that runs.
            (Client::Antigravity, Reply::Tell(_) | Reply::Context("PreToolUse", _)) => return None,
            (Client::Antigravity, Reply::Context(_, words)) => {
                json!({ "injectSteps": [{ "systemMessage": { "systemMessage": words } }] })
            }
        })
    }
}
