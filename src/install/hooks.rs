use super::InstallError;
use crate::guard;
use crate::hook;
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
fn wanted() -> [(&'static str, CstInputValue); 3] {
    let turn_end = CstInputValue::Number((hook::LIMIT * 2).as_secs().to_string());
    [
        (
            "SessionStart",
            json!({
                "hooks": [{ "type": "command", "command": COMMAND, "timeout": 10 }],
            }),
        ),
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
                "hooks": [{ "type": "command", "command": COMMAND, "timeout": (turn_end) }],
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
        place_group(event, &groups, group);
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
                handler.as_object().ok_or_else(place)?;
                if runs_old(handler) {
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

/// The files that the settings of the older program run.
const OLD_FILES: [&str; 4] = ["hard-eng.py", "failures.py", "polling.py", "previews.py"];

/// The command of a handler for a shell, also when its words stand in the list `args`.
fn command(handler: &Value) -> String {
    let command = handler.get("command").and_then(Value::as_str);
    let command = command.unwrap_or_default();
    let args = handler.get("args").and_then(Value::as_array);
    let Some(args) = args.filter(|args| !args.is_empty()) else {
        return command.to_owned();
    };
    let words = [command].into_iter();
    let words = words.chain(args.iter().filter_map(Value::as_str));
    let words = words.map(|word| format!("'{}'", word.replace('\'', "'\\''")));
    words.collect::<Vec<_>>().join(" ")
}

fn runs_old(handler: &Value) -> bool {
    let programs = guard::programs(&command(handler));
    programs.iter().flatten().any(|word| {
        let mut parts = word.rsplit('/');
        let file = parts.next().unwrap_or_default();
        OLD_FILES.contains(&file) && parts.next() == Some(".hooks")
    })
}

fn parsed(text: &str) -> Result<CstRootNode, String> {
    CstRootNode::parse(text, &ParseOptions::default()).map_err(|why| why.to_string())
}

fn value(node: &impl Display) -> Value {
    serde_json::from_str(&node.to_string()).unwrap_or_default()
}

fn is_hook(words: &[String]) -> bool {
    matches!(words, [program, first, ..]
        if program.rsplit('/').next() == Some("hard-eng") && first == "hook")
}

fn is_own(handler: &CstNode) -> bool {
    let command = command(&value(handler));
    guard::is_pair(&command) && matches!(&*guard::programs(&command), [only] if is_hook(only))
}

/// A command of the person that starts the hook among other programs, for shell commands too.
fn is_wrapped(event: &str, group: &CstObject, handler: &CstNode) -> bool {
    let group = value(group);
    let matcher = group.get("matcher").and_then(Value::as_str);
    let mut tools = matcher.unwrap_or_default().split('|');
    let programs = guard::programs(&command(&value(handler)));
    (event == "Stop" || tools.any(|tool| ["", "*", ".*", "Bash"].contains(&tool)))
        && !is_own(handler)
        && programs.iter().any(|words| is_hook(words))
}

/// Leaves one group of Hard Eng in the event, in the place of the first one, or none beside a wrapper of the person.
fn place_group(event: &str, groups: &CstArray, wanted: CstInputValue) {
    let mut own = Vec::new();
    let mut is_there = false;
    for group in groups.elements().iter().filter_map(CstNode::as_object) {
        let Some(handlers) = group.array_value("hooks") else {
            continue;
        };
        let all = handlers.elements();
        is_there |= all.iter().any(|handler| is_wrapped(event, &group, handler));
        let (ours, theirs): (Vec<_>, Vec<_>) = all.into_iter().partition(is_own);
        if ours.is_empty() {
            continue;
        }
        if theirs.is_empty() {
            own.push(group);
        } else {
            ours.into_iter().for_each(CstNode::remove);
        }
    }
    if is_there {
        return own.into_iter().for_each(CstObject::remove);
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
