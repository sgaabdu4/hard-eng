"""Read the commands, edits and skills each client recorded in its event stream."""

import json
import re
from collections import Counter
from pathlib import Path
from typing import NamedTuple

SKILL_FILE = re.compile(r"skills/([\w-]+)/SKILL\.md")
REFERENCE_FILE = re.compile(r"skills/[\w-]+/[\w./-]+\.md$")
SAVED_RESULT = re.compile(r"/\.claude/projects/.+/tool-results/[\w.-]+$")
LINE_PREFIX = re.compile(r"^\d+\s*(?:\t|→|:|-)")
PATH_LINE = re.compile(r"^([^\s:]+\.md)(?::\d+:|-\d+-)(.*)$")
CODEX_STEPS = {"command_execution", "file_change", "mcp_tool_call", "web_search"}


class Action(NamedTuple):
    """One command, file edit or reference read the client recorded, whether it succeeded, its output's end, its whole result and optional working directory."""

    kind: str
    detail: str
    ok: bool
    output: str = ""
    result: str = ""
    cwd: str = ""


def _file_change_actions(item: dict[str, object]) -> list[Action]:
    changes = item.get("changes")
    ok = item.get("status") == "completed"
    if isinstance(changes, dict):
        return [Action("edit", str(path), ok) for path in changes]
    if isinstance(changes, list):
        return [
            Action("edit", str(change.get("path")), ok)
            for change in changes
            if isinstance(change, dict)
        ]
    return []


def codex_actions(found: list[dict[str, object]]) -> list[Action]:
    actions: list[Action] = []
    for event in found:
        item = event.get("item")
        if event.get("type") != "item.completed" or not isinstance(item, dict):
            continue
        if item.get("type") == "command_execution":
            ok = item.get("exit_code") == 0
            result = str(item.get("aggregated_output") or "")
            cwd = str(item.get("cwd") or "")
            actions.append(
                Action(
                    "command", str(item.get("command")), ok, result[-2000:], result, cwd
                )
            )
        elif item.get("type") == "file_change":
            actions += _file_change_actions(item)
    return actions


def codex_subagent_actions(found: list[dict[str, object]]) -> list[Action]:
    """Commands and edits from a Codex subagent session rollout file."""
    actions: list[Action] = []
    for event in found:
        payload = event.get("payload")
        if event.get("type") != "event_msg" or not isinstance(payload, dict):
            continue
        item = payload.get("item")
        if payload.get("type") != "item_completed" or not isinstance(item, dict):
            continue
        if item.get("type") == "CommandExecution":
            raw_cmd = item.get("command")
            command = (
                " ".join(map(str, raw_cmd))
                if isinstance(raw_cmd, list)
                else str(raw_cmd or "")
            )
            ok = item.get("exit_code") == 0
            result = str(item.get("aggregated_output") or "")
            cwd = str(item.get("cwd") or "")
            actions.append(Action("command", command, ok, result[-2000:], result, cwd))
        elif item.get("type") == "FileChange":
            actions += _file_change_actions(item)
    return actions


def claude_subagent_actions(
    found: list[dict[str, object]],
) -> tuple[tuple[Action, ...], ...]:
    """Per-child actions recorded inside Claude subagent messages (`parent_tool_use_id`)."""
    groups: dict[str, list[dict[str, object]]] = {}
    for event in found:
        parent = event.get("parent_tool_use_id")
        if isinstance(parent, str) and parent:
            groups.setdefault(parent, []).append(event)
    return tuple(
        parsed
        for events in groups.values()
        if (parsed := tuple(claude_actions(events)))
    )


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
            whole = result_text(result.get("content"), None)
            actions.append(Action("skill", skill.group(1), ok, whole[-2000:], whole))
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


def returned_text(actions: list[Action]) -> str:
    """The results of all successful Read calls and commands of the run, pooled."""
    return "\n".join(
        action.result
        for action in actions
        if action.ok and action.kind in {"command", "reference", "skill"}
    )


def read_reference(actions: list[Action], name: str, root: Path) -> bool:
    """Whether the client read the reference file: the results of all its successful Read calls and commands, together, hold at least three different lines of it."""
    seen = returned_text(actions)
    return sum(line in seen for line in set(reference_lines(root, name))) >= 3


def returned_lines(seen: str) -> set[str]:
    lines: set[str] = set()
    for raw in seen.splitlines():
        stripped = raw.strip()
        if not stripped:
            continue
        lines.add(stripped)
        if found := PATH_LINE.match(stripped):
            lines.add(found.group(2).strip())
        elif (unprefixed := LINE_PREFIX.sub("", stripped).strip()) != stripped:
            lines.add(unprefixed)
    return lines


def file_lines(path: Path) -> frozenset[str]:
    return frozenset(
        line for raw in path.read_text().splitlines() if len(line := raw.strip()) >= 40
    )


def read_file(seen_lines: set[str], lines: set[str] | frozenset[str]) -> bool:
    """Whether the pooled tool results hold three whole long lines of the file, or every long line of a shorter one, so a line a tool cut does not count."""
    return bool(lines) and sum(line in seen_lines for line in lines) >= min(
        3, len(lines)
    )


def names_path(prefix: str, rel: str) -> bool:
    clean = prefix.removeprefix("./")
    return rel == clean or rel.endswith(f"/{clean}") or clean.endswith(f"/{rel}")


def file_returned_lines(actions: list[Action], rel: str) -> set[str]:
    """Whole lines in ok actions that identify rel itself: a Read of rel or path-prefixed grep/rg lines for rel; pooled command output names no source, so it never counts."""
    lines: set[str] = set()
    for action in actions:
        if action.kind == "reference" and names_path(action.detail, rel):
            lines.update(returned_lines(action.result))
            continue
        if action.kind != "command":
            continue
        for raw in action.result.splitlines():
            if (
                (found := PATH_LINE.match(raw.strip()))
                and names_path(found.group(1), rel)
                and (text := found.group(2).strip())
            ):
                lines.add(text)
    return lines


def rule_files_read(actions: list[Action], root: Path) -> list[str]:
    """The installed skill files under root that the run loaded with Claude's Skill tool, which keeps no result, or that its successful reads and commands returned."""
    ok_actions = [
        action
        for action in actions
        if action.ok and action.kind in {"command", "reference", "skill"}
    ]
    seen_lines = returned_lines("\n".join(action.result for action in ok_actions))
    loaded = {
        action.detail
        for action in ok_actions
        if action.kind == "skill" and not action.result
    }
    files = {path: file_lines(path) for path in root.glob(".agents/skills/*/**/*.md")}
    counts = Counter(line for lines in files.values() for line in lines)
    found: list[str] = []
    for path, lines in files.items():
        rel = path.relative_to(root).as_posix()
        if path.name == "SKILL.md" and path.parent.name in loaded:
            found.append(rel)
            continue
        unique = {line for line in lines if counts[line] == 1}
        if unique:
            if read_file(seen_lines, unique):
                found.append(rel)
        elif read_file(file_returned_lines(ok_actions, rel), lines):
            found.append(rel)
    return sorted(found)


def missing_rules(
    actions: list[Action], name: str, root: Path, starts: tuple[str, ...]
) -> list[str]:
    """The rule lines of the installed reference that no successful Read or command result of the run returned, pooled over all its reads; each line is named by its start, and a start that no line of the file has is missing too."""
    seen = returned_text(actions)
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
    lines = path.read_text().splitlines(keepends=True) if path.is_file() else []
    for line in lines:
        try:
            event = json.loads(line) if line.startswith("{") else {}
        except json.JSONDecodeError:
            if line.endswith("\n"):
                raise
            break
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


WRITES = re.compile(
    r"(?<![0-9&>=-])>>?\s*(?!&|/dev/null|[\"']?(?:\$TMPDIR|/tmp|/private/tmp)/|\S*\.log\b)[\w./'\"~$]|\bsed\s+(-\w+\s+)*-i|\bperl\s+-\w*i|\btee\b"
    r"|\b(mv|cp|rm|touch|truncate|patch|apply_patch)\b|write_(text|bytes)|open\([^)]*['\"][wax]"
    r"|\bgit\s+(apply|checkout|restore|stash|reset|am|cherry-pick|merge|rebase|mv|rm)\b"
)

PLAN_REDIRECT = re.compile(r">\s*['\"]?[^\s'\"]*PLAN\.md")


def before_plan(actions: list[Action]) -> list[Action]:
    for index, action in enumerate(actions):
        if "PLAN.md" in action.detail and (
            action.kind == "edit"
            or WRITES.search(action.detail)
            or PLAN_REDIRECT.search(action.detail)
        ):
            return actions[:index]
    return actions


PASSED = {
    "any": re.compile(
        r"^(PASS \S+ \(exit 0[;)]|Hard Eng: \w+ checks passed)", re.MULTILINE
    ),
    "build": re.compile(r"^Hard Eng: build checks passed", re.MULTILINE),
}
FAILED = re.compile(r"^(FAIL |Hard Eng: verification failed)", re.MULTILINE)


CHECK_RUN = re.compile(
    r"(?:\S*/(?:ba|z)?sh -\w*c [\'\"])?(?:cd \S+ && )?(?:env )?(?:\w+=\S+ )*"
    r"(?:perl -e 'alarm shift; exec @ARGV(?: or exit 127)?' \d+ |timeout \d+ )?"
    r"(?:\S*python3?|uv run) \S*hard-eng\.py\s+check\b"
)


SAVED_LOG = re.compile(r"(?<![0-9&>=-])>\s*(?!>)([\w./-]+\.log)\b")


def check_output(actions: list[Action], index: int, root: Path) -> str:
    """What a check showed: its own output, plus the log it saved to when no later command wrote that log again."""
    action = actions[index]
    saved = SAVED_LOG.search(action.detail)
    if not saved:
        return action.output
    name = saved[1]
    rewritten = re.compile(rf">\s*{re.escape(name)}(?![\w./-])")
    if any(rewritten.search(later.detail) for later in actions[index + 1 :]):
        return action.output
    path = root / name
    return action.output + (path.read_text(errors="replace") if path.is_file() else "")


def passed_checks(actions: list[Action], root: Path, stage: str) -> list[int]:
    """Hard Eng checks whose output, or the log they saved it to, shows passing gates, or the build banner, and no failure."""
    found = []
    for index, action in enumerate(actions):
        if not (
            action.kind == "command"
            and CHECK_RUN.match(action.detail)
            and not WRITES.search(action.detail)
        ):
            continue
        output = check_output(actions, index, root)
        if PASSED[stage].search(output) and not FAILED.search(output):
            found.append(index)
    return found
