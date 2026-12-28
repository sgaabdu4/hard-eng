//! The commands of an agent's hooks that can stop the agent.

use serde_json::Value;
use std::collections::BTreeSet;

const CLAUDE: [&str; 5] = [
    "PermissionRequest",
    "PreToolUse",
    "Stop",
    "SubagentStop",
    "UserPromptSubmit",
];
const CURSOR: [&str; 7] = [
    "beforeMCPExecution",
    "beforeReadFile",
    "beforeShellExecution",
    "beforeSubmitPrompt",
    "preToolUse",
    "stop",
    "subagentStop",
];
/// Gemini and Antigravity.
const OTHER: [&str; 6] = [
    "AfterAgent",
    "BeforeAgent",
    "BeforeModel",
    "BeforeTool",
    "PreToolUse",
    "Stop",
];
const ANTIGRAVITY: &str = ".agents/hooks.json";
/// The file of each client with the events that can block it. Codex has the names of Claude Code.
pub(super) const FILES: [(&str, &[&str]); 5] = [
    (ANTIGRAVITY, &OTHER),
    (".claude/settings.json", &CLAUDE),
    (".codex/hooks.json", &CLAUDE),
    (".cursor/hooks.json", &CURSOR),
    (".gemini/settings.json", &OTHER),
];

fn below(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                match value.as_str() {
                    Some(command) if name == "command" => {
                        found.insert(command.trim().to_owned());
                    }
                    _ => below(value, found),
                }
            }
        }
        Value::Array(all) => all.iter().for_each(|value| below(value, found)),
        _ => {}
    }
}

pub(super) fn commands(path: &str, stops: &[&str], text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return found;
    };
    // Antigravity has groups of events by name, and each other client has one group named `hooks`.
    let groups: Vec<&Value> = match path == ANTIGRAVITY {
        true => value
            .as_object()
            .into_iter()
            .flat_map(|all| all.values())
            .collect(),
        false => value.get("hooks").into_iter().collect(),
    };
    for group in groups.into_iter().filter_map(Value::as_object) {
        let events = group
            .iter()
            .filter(|(event, _)| stops.contains(&event.as_str()));
        events.for_each(|(_, entries)| below(entries, &mut found));
    }
    found
}
