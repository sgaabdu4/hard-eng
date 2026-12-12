"""What the agent's own transcript (Claude Code's session log, Codex's rollout) shows: the words the person typed in this session, and whether Hard Eng refused a merge of the agent. Hook feedback, tool results, summaries and notices are not the person's words."""

import json
import os
import re
from pathlib import Path

from gate_config import JsonObject

PERSON_LINE = re.compile(rb'"type":\s*"(?:user|UserMessage)"')
TOOL_RESULT = re.compile(rb'"type":\s*"tool_result"').search
REFUSALS = (
    (
        b" hook error: Merge refused: ",
        re.compile(rb'"(?:content|text)":\s*"PreToolUse:[^"\\\s]+\Z'),
        False,
    ),
    (
        b"rejected: policy forbids commands starting with `",
        re.compile(rb"[^`\"\\\n]{0,40}gh pr merge`"),
        True,
    ),
)


def folded(text: str) -> str:
    return " ".join(text.split()).lower()


def _claude_text(entry: JsonObject) -> str:
    if entry.get("isMeta") or entry.get("isCompactSummary") or entry.get("origin"):
        return ""
    message = entry.get("message")
    content = message.get("content") if isinstance(message, dict) else None
    if isinstance(content, list):
        if any(isinstance(b, dict) and b.get("type") == "tool_result" for b in content):
            return ""
        content = " ".join(
            str(b.get("text", ""))
            for b in content
            if isinstance(b, dict) and b.get("type") == "text"
        )
    text = content if isinstance(content, str) else ""
    return "" if text.lstrip().startswith("<") else text


def _codex_text(entry: JsonObject) -> str:
    payload = entry.get("payload")
    item = payload.get("item") if isinstance(payload, dict) else None
    if not isinstance(item, dict) or item.get("type") != "UserMessage":
        return ""
    blocks = item.get("content")
    return " ".join(
        str(b.get("text", ""))
        for b in (blocks if isinstance(blocks, list) else [])
        if isinstance(b, dict) and b.get("type") == "text"
    )


def transcript(payload: JsonObject) -> bytes | None:
    """The bytes of the transcript that the hook names, or None when it names none that can be read."""
    path = payload.get("transcript_path")
    if not isinstance(path, str) or not path:
        return None
    try:
        return Path(path).read_bytes()
    except OSError:
        return None


def merge_refused(data: bytes) -> bool:
    """True when a tool result shows that Hard Eng refused a merge of the agent: the merge guard's PreToolUse refusal in Claude Code, or the Codex rule that forbids the merge command."""
    for mark, shape, after in REFUSALS:
        at = data.find(mark)
        while at != -1:
            end = at + len(mark)
            if (
                shape.match(data, end, end + 60)
                if after
                else shape.search(data, max(0, at - 120), at)
            ):
                return True
            at = data.find(mark, end)
    return False


def person_in(payload: JsonObject) -> str | None:
    """The folded words of the person in the transcript that the hook names, or None when it names none that can be read."""
    data = transcript(payload)
    return None if data is None else person_words(data)


def cited_words(payload: JsonObject, session: str) -> str | None:
    """The folded words of the person in the cited session's transcript on this machine, or None when none is found: any project folder beside the hook's own transcript first, then every Claude Code config folder and the Codex sessions folder."""
    if len(session) != 36 or not session.replace("-", "").isalnum():
        return None
    own = payload.get("transcript_path")
    here = Path(own).parent.parent if isinstance(own, str) and own else None
    home = Path.home()
    codex = Path(os.environ.get("CODEX_HOME") or home / ".codex") / "sessions"
    for place in (
        *((here.glob(f"*/*{session}.jsonl"),) if here else ()),
        home.glob(f".claude*/projects/*/{session}.jsonl"),
        codex.rglob(f"*{session}.jsonl"),
    ):
        for found in place:
            try:
                return person_words(found.read_bytes())
            except OSError:
                continue
    return None


def refused_in(payload: JsonObject) -> bool:
    """True when the transcript that the hook names shows that Hard Eng refused a merge of the agent."""
    data = transcript(payload)
    return data is not None and merge_refused(data)


def person_words(data: bytes) -> str:
    """The folded text of the person's messages."""
    found: list[str] = []
    end = 0
    for match in PERSON_LINE.finditer(data):
        if match.start() < end or TOOL_RESULT(data, match.end(), match.end() + 500):
            continue
        start = data.rfind(b"\n", 0, match.start()) + 1
        end = data.find(b"\n", match.end())
        end = len(data) if end == -1 else end
        line = data[start:end]
        if TOOL_RESULT(line):
            continue
        try:
            entry = json.loads(line.decode(errors="replace"))
        except ValueError:
            continue
        if not isinstance(entry, dict):
            continue
        if entry.get("type") == "user":
            found.append(_claude_text(entry))
        elif entry.get("type") == "event_msg":
            found.append(_codex_text(entry))
    return folded(" ".join(found))
