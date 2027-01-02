use super::{InstallError, pin};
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
pub(super) const ANTIGRAVITY: &str = ".agents/hooks.json";
pub(super) const TRUST: &str = "Codex skips the new hooks until the person trusts them. Ask the person to open /hooks in Codex in this project.";
const COMMAND: &str = "hard-eng hook";
/// Where a client starts from another folder than the project, these lead to the top of its files.
const CLAUDE_TOP: &str = "\"$CLAUDE_PROJECT_DIR/";
const GIT_TOP: &str = "\"$(git rev-parse --show-toplevel)/";
/// The name of the group of events that Antigravity shows for Hard Eng.
const NAME: &str = "hard-eng";
/// The tool of Codex that writes files.
const PATCHER: &str = "apply_patch";
const SHORT: u32 = 10;
/// The first hook of a project with its own program can be the fetch of that program, which is about 14 MB.
const WITH_FETCH: u32 = 120;

fn turn_end_seconds() -> String {
    (hook::DART_LIMIT * 2).as_secs().to_string()
}

/// The command of the project's own program, or of the one on the PATH.
fn command_of(name: &str, from_top: Option<&str>) -> String {
    match from_top {
        None => COMMAND.to_owned(),
        // Claude Code reads its file only where the project folder is its own.
        Some(_) if name == CLAUDE => format!("{CLAUDE_TOP}{}\" hook", pin::PROGRAM),
        Some(program) => format!("{GIT_TOP}{program}\" hook"),
    }
}

fn is_pinned(command: &str) -> bool {
    let after = [CLAUDE_TOP, GIT_TOP]
        .iter()
        .find_map(|top| command.strip_prefix(top));
    let below = after.and_then(|rest| rest.strip_suffix("\" hook"));
    below
        .and_then(|below| below.strip_suffix(pin::PROGRAM))
        .is_some_and(|below| {
            (below.is_empty() || below.ends_with('/')) && !below.contains(['"', '$', '`', '\\'])
        })
}

fn handler(command: &str, seconds: String) -> CstInputValue {
    json!({ "type": "command", "command": command, "timeout": (CstInputValue::Number(seconds)) })
}

/// The guard of Claude Code. In a project that fetches its own program, the client refuses the call when that program
/// is missing, crashes or gives no answer in time. Elsewhere a machine that never had the program would run no
/// command at all. A client before 2.1.295 takes no note of `onFailure`.
fn guard_handler(command: &str) -> CstInputValue {
    if !is_pinned(command) {
        return handler(command, SHORT.to_string());
    }
    json!({
        "type": "command",
        "command": command,
        "timeout": (CstInputValue::Number(WITH_FETCH.to_string())),
        "onFailure": "block"
    })
}

/// The events of one file, each with its tool. Only Claude Code has the question tool.
fn wanted(name: &str, command: &str) -> Vec<(&'static str, &'static str, CstInputValue)> {
    let short = || handler(command, SHORT.to_string());
    let (tools, guard) = match name {
        CLAUDE => (
            "Bash|Monitor|PowerShell|AskUserQuestion|Artifact|Write|Edit|NotebookEdit|mcp__github__create_pull_request|mcp__github__update_pull_request|mcp__github__merge_pull_request|mcp__plugin_github_github__create_pull_request|mcp__plugin_github_github__update_pull_request|mcp__plugin_github_github__merge_pull_request|mcp__github__issue_write|mcp__github__create_issue|mcp__plugin_github_github__issue_write|mcp__plugin_github_github__create_issue",
            guard_handler(command),
        ),
        _ => ("Bash", short()),
    };
    let mut all = vec![
        ("SessionStart", "", json!({ "hooks": [(short())] })),
        ("UserPromptSubmit", "", json!({ "hooks": [(short())] })),
        (
            "PreToolUse",
            "Bash",
            json!({ "matcher": (tools), "hooks": [guard] }),
        ),
        (
            "Stop",
            "",
            json!({ "hooks": [(handler(command, turn_end_seconds()))] }),
        ),
    ];
    if name == CODEX {
        // A group of its own: the person's trust in the group for commands holds only while that one stays as it is.
        all.push((
            "PreToolUse",
            PATCHER,
            json!({ "matcher": (PATCHER), "hooks": [(short())] }),
        ));
    }
    all
}

type AfterTool = (&'static str, &'static [&'static str]);

/// The events after a tool call, each with the tools whose call the hook reads: the question tool of Claude
/// Code, and the MCP tools, which a service row can name. The matcher starts the hook for no other tool.
/// Claude Code tells a failed call as an event of its own.
fn after_tool(name: &str) -> &'static [AfterTool] {
    match name {
        CLAUDE => &[
            ("PostToolUse", &["AskUserQuestion", "mcp__.*"]),
            ("PostToolUseFailure", &["mcp__.*"]),
        ],
        _ => &[("PostToolUse", &["mcp__.*"])],
    }
}

fn place_after_tool((event, read): AfterTool, command: &str, groups: &CstArray) {
    let open: Vec<&str> = read
        .iter()
        .copied()
        .filter(|tool| !has_wrapper(event, tool, groups))
        .collect();
    if open.is_empty() {
        remove_own(groups, "", None);
        return;
    }
    let matcher = open.join("|");
    let group = json!({ "matcher": (matcher), "hooks": [(handler(command, SHORT.to_string()))] });
    put_own(groups, "", group);
}

/// The text of a hook file with the hooks of Hard Eng, and each other byte as it was where the form allows it.
pub(super) fn place(
    name: &str,
    existing: Option<&str>,
    from_top: Option<&str>,
    is_styled: bool,
) -> Result<String, InstallError> {
    let command = command_of(name, from_top);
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
    if name == ANTIGRAVITY {
        place_antigravity(&object, &value, &command)?;
        return Ok(root.to_string());
    }
    check_shape(name, &value)?;
    let hooks = object
        .object_value_or_create("hooks")
        .ok_or_else(|| shape(name, "hooks"))?;
    for (event, tool, group) in wanted(name, &command) {
        let groups = hooks
            .array_value_or_create(event)
            .ok_or_else(|| shape(name, &format!("hooks.{event}")))?;
        place_group(event, tool, &groups, group);
    }
    if name == CLAUDE && value.get("attribution").is_none() {
        object.append(
            "attribution",
            json!({ "commit": "", "pr": "", "sessionUrl": false }),
        );
    }
    if name == CLAUDE && is_styled && value.get("outputStyle").is_none() {
        object.append("outputStyle", json!("Plain STE"));
    }
    for &(event, read) in after_tool(name) {
        let groups = hooks
            .array_value_or_create(event)
            .ok_or_else(|| shape(name, &format!("hooks.{event}")))?;
        place_after_tool((event, read), &command, &groups);
    }
    Ok(root.to_string())
}

fn antigravity_shape(place: &str) -> InstallError {
    InstallError::new(
        format!("{place} in {ANTIGRAVITY} has a shape that install does not know."),
        "give each name an object, each event in it a list, each entry of PreToolUse and PostToolUse a list of objects named hooks, and make each entry of another event an object"
            .into(),
    )
}

/// The entries of an event hold a matcher and a list of handlers, or are handlers.
fn is_grouped(event: &str) -> bool {
    ["PreToolUse", "PostToolUse"].contains(&event)
}

fn check_antigravity(value: &Value) -> Result<(), InstallError> {
    for (name, hook) in value.as_object().into_iter().flatten() {
        let hook = hook.as_object().ok_or_else(|| antigravity_shape(name))?;
        if name == NAME && hook.get("enabled") == Some(&Value::Bool(false)) {
            return Err(InstallError::new(
                format!(
                    "{ANTIGRAVITY} turns the hooks of Hard Eng off: enabled of {name} is false."
                ),
                format!("remove enabled from {name} in {ANTIGRAVITY}, or set it to true"),
            ));
        }
        for (event, entries) in hook.iter().filter(|(event, _)| *event != "enabled") {
            let place = || antigravity_shape(&format!("{name}.{event}"));
            for entry in entries.as_array().ok_or_else(place)? {
                entry.as_object().ok_or_else(place)?;
                let grouped = entry.get("hooks").and_then(Value::as_array);
                let handlers = if is_grouped(event) {
                    grouped.ok_or_else(place)?.iter().collect()
                } else {
                    vec![entry]
                };
                for handler in handlers {
                    handler.as_object().ok_or_else(place)?;
                    refuse_old(ANTIGRAVITY, &format!("{name}.{event}"), handler)?;
                }
            }
        }
    }
    Ok(())
}

fn place_antigravity(object: &CstObject, value: &Value, command: &str) -> Result<(), InstallError> {
    check_antigravity(value)?;
    let hooks = object.properties().into_iter().filter_map(|property| {
        let name = property.name()?.decoded_value().ok()?;
        Some((name, property.object_value()?))
    });
    let hooks: Vec<_> = hooks.collect();
    let short = || handler(command, SHORT.to_string());
    for (event, tool, wanted) in [
        ("SessionStart", "", short()),
        (
            "PreToolUse",
            "run_command",
            json!({ "matcher": "run_command|write_file|edit_file", "hooks": [(short())] }),
        ),
        ("Stop", "", handler(command, turn_end_seconds())),
    ] {
        let mut is_there = false;
        for (name, hook) in &hooks {
            let Some(entries) = hook.array_value(event) else {
                continue;
            };
            is_there |= self::value(hook).get("enabled") != Some(&Value::Bool(false))
                && has_wrapper(event, tool, &entries);
            if name != NAME {
                remove_own(&entries, tool, None);
            }
        }
        if is_there {
            if let Some(entries) = object
                .object_value(NAME)
                .and_then(|own| own.array_value(event))
            {
                remove_own(&entries, tool, None);
            }
            continue;
        }
        let entries = object
            .object_value_or_create(NAME)
            .and_then(|own| own.array_value_or_create(event))
            .ok_or_else(|| antigravity_shape(NAME))?;
        put_own(&entries, tool, wanted);
    }
    Ok(())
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
                refuse_old(name, &format!("hooks.{event}"), handler)?;
            }
        }
    }
    Ok(())
}

fn refuse_old(name: &str, place: &str, handler: &Value) -> Result<(), InstallError> {
    if !runs_old(handler) {
        return Ok(());
    }
    Err(InstallError::new(
        format!(
            "{place} in {name} runs a file in .hooks/, which is an older Hard Eng. Two of them would check each turn end and guard each command."
        ),
        format!("remove the older Hard Eng first: its groups in {name}, and its .hooks folder"),
    ))
}

/// The text of a hook file without the hooks of the older version, or `None` where it has none.
pub(super) fn without_old(name: &str, text: &str) -> Result<Option<String>, InstallError> {
    let root = parsed(text).map_err(|why| {
        InstallError::new(
            format!("{name} is not JSON: {why}."),
            format!("repair {name}"),
        )
    })?;
    let mut has_old = false;
    let object = root.object_value();
    let events = match name {
        ANTIGRAVITY => object.iter().flat_map(CstObject::properties).collect(),
        _ => object
            .and_then(|all| all.get("hooks"))
            .into_iter()
            .collect(),
    };
    let events: Vec<_> = events;
    let events = events.iter().filter_map(|named| named.object_value());
    for event in events.flat_map(|events| events.properties()) {
        let Some(entries) = event.array_value() else {
            continue;
        };
        for entry in entries.elements() {
            let all = handlers(&entry).unwrap_or_default();
            let count = all.len();
            let old = all.into_iter().filter(|one| runs_old(&value(one)));
            let old: Vec<_> = old.collect();
            has_old |= !old.is_empty();
            if count > 0 && old.len() == count {
                entry.remove();
            } else {
                old.into_iter().for_each(CstNode::remove);
            }
        }
        if has_old && entries.elements().is_empty() {
            event.remove();
        }
    }
    Ok(has_old.then(|| root.to_string()))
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
    is_pinned(&command)
        || guard::is_pair(&command)
            && matches!(&*guard::programs(&command), [only] if is_hook(only))
}

/// Whether the entry runs for each event of its kind, or for the tool that Hard Eng needs.
fn reaches(event: &str, tool: &str, entry: &Value) -> bool {
    let matcher = entry.get("matcher").and_then(Value::as_str);
    let mut parts = matcher.unwrap_or_default().split('|');
    ["Stop", "UserPromptSubmit"].contains(&event)
        || parts.any(|part| ["", "*", ".*"].contains(&part) || part == tool)
}

/// The handlers of an entry: those in its list, or the entry itself.
fn handlers(entry: &CstNode) -> Option<Vec<CstNode>> {
    let group = entry.as_object()?;
    if group.get("hooks").is_none() && group.get("command").is_some() {
        return Some(vec![entry.clone()]);
    }
    Some(group.array_value("hooks")?.elements())
}

/// Whether a command of the person starts the hook among other programs.
fn has_wrapper(event: &str, tool: &str, entries: &CstArray) -> bool {
    entries.elements().iter().any(|entry| {
        reaches(event, tool, &value(entry))
            && handlers(entry).into_iter().flatten().any(|handler| {
                let programs = guard::programs(&command(&value(&handler)));
                !is_own(&handler) && programs.iter().any(|words| is_hook(words))
            })
    })
}

/// Whether an entry is the one for this tool: only the tool of Codex that writes files has an entry of its own.
fn is_for(tool: &str, entry: &CstNode) -> bool {
    (tool == PATCHER) == (value(entry)["matcher"] == PATCHER)
}

/// Removes each handler of Hard Eng for this tool, but the entry `wanted`. Gives the place of the first entry that was all its own.
fn remove_own(entries: &CstArray, tool: &str, wanted: Option<&CstInputValue>) -> Option<Place> {
    let mut own = Vec::new();
    for entry in entries.elements() {
        let Some(all) = handlers(&entry).filter(|_| is_for(tool, &entry)) else {
            continue;
        };
        let (ours, theirs): (Vec<_>, Vec<_>) = all.into_iter().partition(is_own);
        if ours.is_empty() {
            continue;
        }
        if theirs.is_empty() {
            own.push(entry);
        } else {
            ours.into_iter().for_each(CstNode::remove);
        }
    }
    let kept = wanted.and_then(|wanted| own.iter().position(|entry| is_present(entry, wanted)));
    let place = match kept {
        Some(kept) => {
            own.remove(kept);
            Some(Place::Present)
        }
        None => own.first().and_then(|first| {
            let all = entries.elements();
            let at = all
                .iter()
                .position(|entry| entry.child_index() == first.child_index());
            at.map(Place::At)
        }),
    };
    own.into_iter().for_each(CstNode::remove);
    place
}

enum Place {
    Present,
    At(usize),
}

/// Leaves one entry of Hard Eng in the event, in the place of the first one.
fn put_own(entries: &CstArray, tool: &str, wanted: CstInputValue) {
    match remove_own(entries, tool, Some(&wanted)) {
        Some(Place::Present) => {}
        Some(Place::At(at)) => {
            entries.insert(at, wanted);
        }
        None => {
            entries.append(wanted);
        }
    }
}

/// Leaves one group of Hard Eng in the event, or none beside a wrapper of the person.
fn place_group(event: &str, tool: &str, groups: &CstArray, wanted: CstInputValue) {
    if has_wrapper(event, tool, groups) {
        remove_own(groups, tool, None);
    } else {
        put_own(groups, tool, wanted);
    }
}

fn is_present(group: &CstNode, wanted: &CstInputValue) -> bool {
    parsed("{}").is_ok_and(|root| {
        root.set_value(wanted.clone());
        value(&root) == value(group)
    })
}
