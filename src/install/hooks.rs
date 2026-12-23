use super::InstallError;
use crate::plain;
use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstArray, CstInputValue, CstNode, CstObject, CstRootNode};
use jsonc_parser::json;
use serde::de::IgnoredAny;
use serde_json::Value;
use std::fmt::Display;

pub(super) const CLAUDE: &str = ".claude/settings.json";
pub(super) const CODEX: &str = ".codex/hooks.json";
pub(super) const TRUST: &str = "Codex skips the new hooks until the person trusts them. Ask the person to open /hooks in Codex in this project.";
const COMMAND: &str = "hard-eng hook";
fn wanted() -> [(&'static str, CstInputValue); 2] {
    [
        (
            "PreToolUse",
            json!({
                "matcher": "Bash",
                "hooks": [{ "type": "command", "command": COMMAND, "timeout": 10 }],
            }),
        ),
        (
            "Stop",
            json!({
                "hooks": [{ "type": "command", "command": COMMAND, "timeout": 600 }],
            }),
        ),
    ]
}

/// The text of a hook file with the hooks of Hard Eng, and each other byte as it was where the form allows it.
pub(super) fn place(name: &str, existing: Option<&str>) -> Result<String, InstallError> {
    let text = existing.filter(|text| !text.is_empty()).unwrap_or("{}\n");
    if text.starts_with('\u{feff}') {
        return Err(InstallError::new(
            format!("{name} starts with a byte order mark."),
            format!("save {name} as UTF-8 without a byte order mark"),
        ));
    }
    let not_json = |why: String| {
        InstallError::new(
            format!("{name} is not one strict JSON object with each name once: {why}."),
            format!("repair {name}: no comment, no comma after a last item, and each name once"),
        )
    };
    serde_json::from_str::<IgnoredAny>(text).map_err(|why| not_json(why.to_string()))?;
    let value = Value::Object(plain::object(text).map_err(not_json)?);
    let root = parsed(text).map_err(not_json)?;
    let object = root
        .object_value()
        .ok_or_else(|| not_json("it holds no object".into()))?;
    if name == CLAUDE && value.get("disableAllHooks") == Some(&Value::Bool(true)) {
        return Err(InstallError::new(
            format!("{name} turns every hook off: its disableAllHooks is true."),
            format!("remove disableAllHooks from {name}, or set it to false"),
        ));
    }
    check_shape(name, &value)?;
    let hooks = object
        .object_value_or_create("hooks")
        .ok_or_else(|| shape(name, "hooks"))?;
    for (event, group) in wanted() {
        let groups = hooks
            .array_value_or_create(event)
            .ok_or_else(|| shape(name, &format!("hooks.{event}")))?;
        place_group(&groups, group);
    }
    Ok(root.to_string())
}

fn shape(name: &str, place: &str) -> InstallError {
    InstallError::new(
        format!("{place} in {name} has a shape that install does not know."),
        "give hooks an object, each event in it a list of groups, and each group an object with a list of objects named hooks"
            .into(),
    )
}

fn check_shape(name: &str, value: &Value) -> Result<(), InstallError> {
    let Some(hooks) = value.get("hooks") else {
        return Ok(());
    };
    for (event, groups) in hooks.as_object().ok_or_else(|| shape(name, "hooks"))? {
        let place = || shape(name, &format!("hooks.{event}"));
        for group in groups.as_array().ok_or_else(place)? {
            let handlers = group.get("hooks").and_then(Value::as_array);
            for handler in handlers.ok_or_else(place)? {
                let fields = handler.as_object().ok_or_else(place)?;
                if fields.values().any(runs_old) {
                    return Err(InstallError::new(
                        format!(
                            "hooks.{event} in {name} runs a file in .hooks/, which is an older Hard Eng. Two of them would check each turn end and guard each command."
                        ),
                        format!(
                            "remove the older Hard Eng first: its groups in {name}, and its .hooks folder"
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn runs_old(field: &Value) -> bool {
    match field {
        Value::String(text) => text.match_indices(".hooks/").any(|(at, _)| {
            let before = text.get(..at).unwrap_or_default();
            !before.ends_with(|c: char| c.is_alphanumeric() || "_-.".contains(c))
        }),
        Value::Array(items) => items.iter().any(runs_old),
        _ => false,
    }
}

fn parsed(text: &str) -> Result<CstRootNode, String> {
    CstRootNode::parse(text, &ParseOptions::default()).map_err(|why| why.to_string())
}

fn value(node: &impl Display) -> Value {
    serde_json::from_str(&node.to_string()).unwrap_or_default()
}

fn is_own(handler: &CstNode) -> bool {
    let command = handler
        .as_object()
        .and_then(|handler| handler.get("command"))
        .and_then(|command| command.value())
        .map(|command| value(&command));
    let Some(Value::String(command)) = command else {
        return false;
    };
    let mut words = command.split_whitespace();
    let program = words.next().unwrap_or_default().trim_matches(['"', '\'']);
    program.rsplit('/').next() == Some("hard-eng") && words.next() == Some("hook")
}

/// Leaves one group of Hard Eng in the event, in the place of the first one, and the handlers of the person as they are.
fn place_group(groups: &CstArray, wanted: CstInputValue) {
    let mut own = Vec::new();
    for group in groups.elements().iter().filter_map(CstNode::as_object) {
        let Some(handlers) = group.array_value("hooks") else {
            continue;
        };
        let (ours, theirs): (Vec<_>, Vec<_>) = handlers.elements().into_iter().partition(is_own);
        if ours.is_empty() {
            continue;
        }
        if theirs.is_empty() {
            own.push(group);
        } else {
            ours.into_iter().for_each(CstNode::remove);
        }
    }
    let kept = own.iter().position(|group| is_present(group, &wanted));
    match (kept, own.first()) {
        (Some(kept), _) => drop(own.remove(kept)),
        (None, Some(first)) => {
            let at = groups
                .elements()
                .iter()
                .position(|group| group.child_index() == first.child_index());
            groups.insert(at.unwrap_or_default(), wanted);
        }
        (None, None) => {
            groups.append(wanted);
        }
    }
    own.into_iter().for_each(CstObject::remove);
}

fn is_present(group: &CstObject, wanted: &CstInputValue) -> bool {
    parsed("{}").is_ok_and(|root| {
        root.set_value(wanted.clone());
        value(&root) == value(group)
    })
}
