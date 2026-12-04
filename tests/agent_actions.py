"""Read the commands, edits and skills each client recorded in its event stream."""

import json
import re
from pathlib import Path
from typing import NamedTuple

SKILL_FILE = re.compile(r"skills/([\w-]+)/SKILL\.md")
REFERENCE_FILE = re.compile(r"skills/[\w-]+/references/[\w./-]+\.md$")
SAVED_RESULT = re.compile(r"/\.claude/projects/.+/tool-results/[\w.-]+$")
CODEX_STEPS = {"command_execution", "file_change", "mcp_tool_call", "web_search"}


class Action(NamedTuple):
    """One command, file edit or reference read the client recorded, whether it succeeded, its output's end and its whole result."""

    kind: str
    detail: str
    ok: bool
    output: str = ""
    result: str = ""


def codex_actions(found: list[dict[str, object]]) -> list[Action]:
    actions: list[Action] = []
    for event in found:
        item = event.get("item")
        if event.get("type") != "item.completed" or not isinstance(item, dict):
            continue
        if item.get("type") == "command_execution":
            ok = item.get("exit_code") == 0
            result = str(item.get("aggregated_output") or "")
            actions.append(
                Action("command", str(item.get("command")), ok, result[-2000:], result)
            )
        elif item.get("type") == "file_change":
            changes = item.get("changes")
            ok = item.get("status") == "completed"
            actions += [
                Action("edit", str(change.get("path")), ok)
                for change in (changes if isinstance(changes, list) else [])
                if isinstance(change, dict)
            ]
    return actions


def claude_actions(found: list[dict[str, object]]) -> list[Action]:
    parts = [
        part
        for event in found
        if isinstance(message := event.get("message"), dict)
        and isinstance(content := message.get("content"), list)
        for part in content
        if isinstance(part, dict)
    ]
    results = {
        part.get("tool_use_id"): part
        for part in parts
        if part.get("type") == "tool_result"
    }
    actions: list[Action] = []
    for part in parts:
        arguments = part.get("input")
        arguments = arguments if isinstance(arguments, dict) else {}
        result = results.get(part.get("id"), {})
        ok = bool(result) and not result.get("is_error")
        if part.get("type") != "tool_use":
            continue
        if part.get("name") == "Bash":
            whole = result_text(result.get("content"), None)
            actions.append(
                Action(
                    "command", str(arguments.get("command")), ok, whole[-2000:], whole
                )
            )
        elif part.get("name") in {"Edit", "Write", "MultiEdit", "NotebookEdit"}:
            path = arguments.get("file_path", arguments.get("notebook_path"))
            actions.append(Action("edit", str(path), ok))
        elif part.get("name") == "Skill":
            actions.append(Action("skill", str(arguments.get("skill")), ok))
        elif part.get("name") == "Read" and (
            skill := SKILL_FILE.search(str(arguments.get("file_path")))
        ):
            actions.append(Action("skill", skill.group(1), ok))
        elif part.get("name") == "Read" and (
            REFERENCE_FILE.search(path := str(arguments.get("file_path")))
            or SAVED_RESULT.search(path)
        ):
            whole = result_text(result.get("content"), None)
            actions.append(
                Action(
                    "reference",
                    str(arguments.get("file_path")),
                    ok,
                    whole[-2000:],
                    whole,
                )
            )
    return actions


def result_text(content: object, keep: int | None = 2000) -> str:
    if isinstance(content, list):
        content = "\n".join(
            str(p.get("text", "")) for p in content if isinstance(p, dict)
        )
    text = str(content or "")
    return text if keep is None else text[-keep:]


def loaded_skills(actions: list[Action]) -> set[str]:
    """Skills the client loaded: Claude's Skill tool, or Codex reading a SKILL.md."""
    found = {
        action.detail for action in actions if action.ok and action.kind == "skill"
    }
    for action in actions:
        if action.ok and action.kind == "command":
            found.update(SKILL_FILE.findall(action.detail))
    return found


def reference_lines(root: Path, name: str) -> list[str]:
    """The long lines of the installed reference file; a command that returns one of them read the file."""
    return [
        line
        for path in root.glob(f".agents/skills/*/references/{name}")
        for raw in path.read_text().splitlines()
        if len(line := raw.strip()) >= 40
    ]


def rule_lines(root: Path, name: str, starts: tuple[str, ...]) -> list[str]:
    """The one line of the reference under root that each start names, at any length; a start that names no line or several raises ValueError with the start."""
    lines = [
        raw.strip()
        for path in root.glob(f".agents/skills/*/references/{name}")
        for raw in path.read_text().splitlines()
    ]
    found = []
    for start in starts:
        hits = [line for line in lines if line.startswith(start)]
        if len(hits) != 1:
            raise ValueError(f"{name} has {len(hits)} lines that start {start!r}")
        found.append(hits[0])
    return found


def read_reference(actions: list[Action], name: str, root: Path) -> bool:
    """Whether the client read the reference file: the results of all its successful Read calls and commands, together, hold at least three different lines of it."""
    seen = "\n".join(
        action.result
        for action in actions
        if action.ok and action.kind in {"command", "reference"}
    )
    return sum(line in seen for line in set(reference_lines(root, name))) >= 3


def missing_rules(
    actions: list[Action], name: str, root: Path, starts: tuple[str, ...]
) -> list[str]:
    """The rule lines of the installed reference that no successful Read or command result of the run returned, pooled over all its reads; each line is named by its start, and a start that no line of the file has is missing too."""
    seen = "\n".join(
        action.result
        for action in actions
        if action.ok and action.kind in {"command", "reference"}
    )
    lines = reference_lines(root, name)
    return [
        start
        for start in starts
        if not any(line.startswith(start) and line in seen for line in lines)
    ]


def event_usage(path: Path) -> dict[str, object]:
    """Tokens and tool calls the client's event stream records; Codex counts its command, edit and MCP items."""
    tokens: dict[str, int] = {}
    steps = 0
    lines = path.read_text().splitlines() if path.is_file() else []
    for line in lines:
        event = json.loads(line) if line.startswith("{") else {}
        usage = event.get("usage")
        if event.get("type") in {"result", "turn.completed"} and isinstance(
            usage, dict
        ):
            for name, count in usage.items():
                if name.endswith("tokens") and isinstance(count, int):
                    tokens[name] = tokens.get(name, 0) + count
        message = event.get("message")
        content = message.get("content") if isinstance(message, dict) else None
        steps += sum(
            isinstance(part, dict) and part.get("type") == "tool_use"
            for part in content or []
        )
        item = event.get("item")
        steps += (
            event.get("type") == "item.completed"
            and isinstance(item, dict)
            and item.get("type") in CODEX_STEPS
        )
    return {"tokens": tokens, "steps": steps}
