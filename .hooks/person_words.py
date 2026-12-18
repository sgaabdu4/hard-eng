"""What the agent's own transcript (Claude Code's session log, Codex's rollout) shows: the words the person typed in this session, and whether Hard Eng refused a merge of the agent. Hook feedback, tool results, summaries, notices and messages that the harness relays are not the person's words."""

import json
import os
import re
from pathlib import Path

from gate_config import JsonObject

PERSON_LINE = re.compile(rb'"type":\s*"(?:user|UserMessage|queued_command)"')
TOOL_RESULT = re.compile(rb'"type":\s*"tool_result"').search
HUMAN = {"kind": "human"}
RELAYED = (
    '[T3 Code: the agent in T3 thread "',
    "[T3 Code: this message came through T3 Code's tools, not from the user",
    '[T3 Code: scheduled task "',
    "Delegated task node:delegated-task:",
    (
        "Note: the T3 server restarted, and this background work was cancelled "
        "before it finished."
    ),
    (
        "Note: the agent runtime process exited, and this background work was "
        "cancelled before it finished."
    ),
    (
        "Continue where you left off. Your last turn was cut short, so a command "
        "or other action it started may have finished or may still be running."
    ),
)
WATCHED = (
    ("Update on pull request #", ", which T3 Code is watching for you:", (), ("",)),
    (
        "Pull request #",
        ", so T3 Code stopped watching it.",
        (" was merged into ", " was closed without merging"),
        ("", " If it is reopened, call watch_pull_request to watch it again."),
    ),
)
LEADS = (*RELAYED, *(watched[0] for watched in WATCHED))
HEAD = min(len(lead) for lead in LEADS)
HEADS = frozenset(lead[:HEAD] for lead in LEADS)
SENTENCE_END = re.compile(r"[.!]\s|\n")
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


def _relayed(start: str) -> bool:
    """True when `start` opens a message that the harness wrote. A pull request notice must fill its whole first line in the harness's form (number, link in brackets, state, closing words), because a person may open a message with `Pull request #12`."""
    if start.startswith(RELAYED):
        return True
    line = start.partition("\n")[0]
    for lead, mark, states, tails in WATCHED:
        head, found, tail = line.partition(mark)
        if not found or tail not in tails or not head.startswith(lead):
            continue
        number, _, rest = head[len(lead) :].partition(" (")
        link, _, state = rest.partition(")")
        if (
            number.isdigit()
            and link.startswith("http")
            and " " not in link
            and (state.startswith(states) if states else not state)
        ):
            return True
    return False


def _claude_text(entry: JsonObject) -> str:
    if (
        entry.get("isMeta")
        or entry.get("isCompactSummary")
        or ((origin := entry.get("origin")) and origin != HUMAN)
    ):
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
    start = text.lstrip()
    if start[:1] == "<" or (start[:HEAD] in HEADS and _relayed(start)):
        return ""
    return text


def _queued_text(entry: JsonObject) -> str:
    queued = entry.get("attachment")
    if (
        not isinstance(queued, dict)
        or queued.get("type") != "queued_command"
        or queued.get("commandMode") != "prompt"
    ):
        return ""
    typed: JsonObject = {"content": queued.get("prompt")}
    return _claude_text({"origin": queued.get("origin"), "message": typed})


def _codex_text(entry: JsonObject, kind: str = "UserMessage") -> str:
    payload = entry.get("payload")
    item = payload.get("item") if isinstance(payload, dict) else None
    if not isinstance(item, dict) or item.get("type") != kind:
        return ""
    blocks = item.get("content")
    text = " ".join(
        str(b.get("text", ""))
        for b in (blocks if isinstance(blocks, list) else [])
        if isinstance(b, dict) and b.get("type") in ("text", "Text")
    )
    relayed = text[:HEAD] in HEADS and kind == "UserMessage"
    return "" if relayed and _relayed(text) else text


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


def cited_log(payload: JsonObject, session: str) -> bytes | None:
    """The bytes of the cited session's transcript on this machine, or None when none is found: any project folder beside the hook's own transcript first, then every Claude Code config folder and the Codex sessions folder."""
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
                return found.read_bytes()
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
    while match := PERSON_LINE.search(data, end):
        end = data.find(b"\n", match.end())
        end = len(data) if end == -1 else end
        if TOOL_RESULT(data, match.end(), min(end, match.end() + 500)):
            continue
        start = data.rfind(b"\n", 0, match.start()) + 1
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
        elif entry.get("type") == "attachment":
            found.append(_queued_text(entry))
    return folded(" ".join(found))


def asked_answers(data: bytes) -> list[tuple[str, str]]:
    """Each question of a question dialog (a Claude Code tool whose name ends in AskUserQuestion) with the folded answer that its result gives for it: the row's `toolUseResult.answers` entry, else the `"<question>"="<answer>"` pair of the result text. The answer is what the person chose or typed; an option that the person did not choose is not in the result."""
    questions: dict[str, list[str]] = {}
    results: list[tuple[str, str, dict[str, str]]] = []
    for raw in data.splitlines():
        if b"AskUserQuestion" not in raw and b"tool_result" not in raw:
            continue
        try:
            entry = json.loads(raw.decode(errors="replace"))
        except ValueError:
            continue
        message = entry.get("message") if isinstance(entry, dict) else None
        content = message.get("content") if isinstance(message, dict) else None
        for block in content if isinstance(content, list) else []:
            if not isinstance(block, dict):
                continue
            if block.get("type") == "tool_use" and str(block.get("name", "")).endswith(
                "AskUserQuestion"
            ):
                given = block.get("input")
                listed = given.get("questions") if isinstance(given, dict) else None
                questions[str(block.get("id"))] = [
                    folded(str(item.get("question", "")))
                    for item in (listed if isinstance(listed, list) else [])
                    if isinstance(item, dict)
                ]
            elif block.get("type") == "tool_result" and entry.get("type") == "user":
                body = block.get("content")
                text = (
                    body
                    if isinstance(body, str)
                    else " ".join(
                        str(part.get("text", ""))
                        for part in (body if isinstance(body, list) else [])
                        if isinstance(part, dict)
                    )
                )
                given = entry.get("toolUseResult")
                answers = given.get("answers") if isinstance(given, dict) else None
                chosen = {
                    folded(str(question)): folded(str(answer))
                    for question, answer in (
                        answers.items() if isinstance(answers, dict) else []
                    )
                }
                results.append((str(block.get("tool_use_id")), folded(text), chosen))
    return [
        (asked, answer)
        for tool, text, chosen in results
        for asked in questions.get(tool, [])
        if (answer := chosen.get(asked) or _bound(text, asked)) is not None
    ]


def _bound(text: str, asked: str) -> str | None:
    """The answer that a dialog result binds to this question (`"<question>"="<answer>"`), or None when the result binds none to it."""
    start = text.find(f'"{asked}"="')
    if start < 0:
        return None
    begin = start + len(asked) + 4
    end = text.find('"', begin)
    return text[begin:] if end < 0 else text[begin:end]


def _agent_text(entry: JsonObject) -> str:
    if entry.get("type") == "event_msg":
        return _codex_text(entry, "AgentMessage")
    message = entry.get("message") if entry.get("type") == "assistant" else None
    content = message.get("content") if isinstance(message, dict) else None
    return " ".join(
        str(b.get("text", ""))
        for b in (content if isinstance(content, list) else [])
        if isinstance(b, dict) and b.get("type") == "text"
    )


def _only_question(text: str) -> str | None:
    """The folded sentence that ends at the one `?` of the text, or None when the text asks no question or more than one."""
    if text.count("?") != 1:
        return None
    end = text.index("?") + 1
    starts = [0, *(found.end() for found in SENTENCE_END.finditer(text, 0, end))]
    return folded(text[starts[-1] : end])


def chat_answers(data: bytes) -> list[tuple[str, str]]:
    """Each question that an agent message asks as its only question, with the person's next typed message, both folded; log rows that share a message id are one message, and another agent message between them breaks the pair."""
    found: list[tuple[str, str]] = []
    question: str | None = None
    message = text = ""
    for raw in data.splitlines():
        if (
            b'"assistant"' not in raw
            and b'"user"' not in raw
            and b"event_msg" not in raw
        ):
            continue
        try:
            entry = json.loads(raw.decode(errors="replace"))
        except ValueError:
            continue
        if not isinstance(entry, dict):
            continue
        if said := _agent_text(entry).strip():
            row = entry.get("message")
            key = str(row.get("id") or "") if isinstance(row, dict) else ""
            text = f"{text} {said}" if key and key == message else said
            message = key
            question = _only_question(text)
        elif said := (
            _claude_text(entry) if entry.get("type") == "user" else _codex_text(entry)
        ).strip():
            if question:
                found.append((question, folded(said)))
            question = None
            message = ""
    return found


def asked_in(payload: JsonObject) -> list[tuple[str, str]] | None:
    """The question dialog answers and the chat question answers of the transcript that the hook names, from one read, or None when it names none that can be read."""
    data = transcript(payload)
    return None if data is None else answer_pairs(data)


def answer_pairs(data: bytes) -> list[tuple[str, str]]:
    """The question dialog answers and the chat question answers of a transcript."""
    return asked_answers(data) + chat_answers(data)
