"""The reviewer sessions of `look`: the command for each other agent, the first one that runs, and the proof that it opened its images."""

import json
import os
import shutil
import subprocess
import time
from pathlib import Path

from challenge import (
    agy_settings,
    common_dir,
    host_for,
    reviewers_for,
    without_host_markers,
)
from models import RoleConfig, cli_flags, reviewer_setup, role_config, trusted_base_ref
from process_group import run_in_group

TIMEOUT_SECONDS = 1800
LOOK_REVIEWERS = ("claude", "codex", "agy")
DELAY_FILE = "reviewer-delays.json"
DELAY_SECONDS = {"quota": 600, "auth": 600, "connection": 120, "timeout": 300}
FAILURE_WORDS = (
    ("quota", ("usage limit", "quota", "rate limit", "limit reached")),
    (
        "auth",
        ("not signed in", "not logged in", "unauthorized", "authentication", "log in"),
    ),
    ("connection", ("connection", "network", "unreachable", "could not resolve")),
)


def failure_kind(outcome: str, reviewer: str) -> str | None:
    """The kind of a confirmed quota, sign-in, connection or timeout failure; any other failure delays nothing."""
    text = outcome.lower()
    if text.startswith(f"not done: {reviewer} timed out"):
        return "timeout"
    if not text.startswith(f"not done: {reviewer} exited "):
        return None
    return next(
        (kind for kind, words in FAILURE_WORDS if any(word in text for word in words)),
        None,
    )


def program_identity(reviewer: str) -> str | None:
    found = shutil.which(reviewer)
    if found is None:
        return None
    program = Path(found).resolve()
    status = program.stat()
    return f"{program}:{status.st_size}:{status.st_mtime_ns}"


def delay_path(root: Path) -> Path:
    return common_dir(root) / "hard-eng" / DELAY_FILE


def note_reviewer_failure(root: Path, reviewer: str, outcome: str) -> None:
    """Record a confirmed failure of a reviewer for a short time; the record only moves the reviewer later in the order and never grants a review."""
    kind = failure_kind(outcome, reviewer)
    program = program_identity(reviewer)
    if kind is None or program is None:
        return
    profile = role_config(
        reviewer, "reasoning", root, trusted_ref=trusted_base_ref(root)
    )
    path = delay_path(root)
    try:
        saved = json.loads(path.read_text()) if path.is_file() else {}
        saved = saved if isinstance(saved, dict) else {}
        saved[reviewer] = {
            "kind": kind,
            "time": time.time(),
            "program": program,
            "profile": dict(profile),
        }
        path.parent.mkdir(parents=True, exist_ok=True)
        temporary = path.with_name(f"{DELAY_FILE}.tmp")
        temporary.write_text(json.dumps(saved))
        temporary.replace(path)
    except (OSError, ValueError):
        return


def delayed_reviewers(
    root: Path, names: tuple[str, ...], profiles: dict[str, RoleConfig]
) -> set[str]:
    """The reviewers that a live record still delays: same failure window, same program and same profile."""
    try:
        saved = json.loads(delay_path(root).read_text())
    except (OSError, ValueError):
        return set()
    if not isinstance(saved, dict):
        return set()
    now = time.time()
    delayed = set()
    for name in names:
        held = saved.get(name)
        if not isinstance(held, dict) or held.get("kind") not in DELAY_SECONDS:
            continue
        age = now - held["time"] if isinstance(held.get("time"), float) else -1
        if (
            0 <= age <= DELAY_SECONDS[held["kind"]]
            and held.get("program") == program_identity(name)
            and held.get("profile") == profiles[name]
        ):
            delayed.add(name)
    return delayed


def ordered_reviewers(host: str, root: Path | None = None) -> tuple[str, ...]:
    """The challenge order of a host with the reviewers that a live failure record delays moved after the rest; a delayed reviewer is still tried when the others fail."""
    order, profiles = reviewer_setup(host, root, trusted_ref=trusted_base_ref(root))
    if root is None:
        return order
    delayed = delayed_reviewers(root, order, profiles)
    return (
        *(name for name in order if name not in delayed),
        *(name for name in order if name in delayed),
    )


def command(reviewer: str, folder: Path, root: Path | None = None) -> list[str]:
    """The reviewer command; the prompt goes on stdin, since one argument holds at most 131,072 bytes on Linux."""
    flags = cli_flags(reviewer, "reasoning", root, trusted_ref=trusted_base_ref(root))
    if reviewer == "agy":
        return [
            "agy",
            *flags,
            "--sandbox",
            "--disable-slash-commands",
            "--settings",
            agy_settings([folder]),
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
        ]
    if reviewer == "codex":
        return [
            "codex",
            "exec",
            *flags,
            "--json",
            "--sandbox",
            "read-only",
            "-c",
            "features.plugins=false",
            "--skip-git-repo-check",
            "--cd",
            str(folder),
            "-",
        ]
    return [
        "claude",
        "--print",
        *flags,
        "--safe-mode",
        "--tools",
        "Read",
        "--allowedTools",
        "Read",
        "--permission-mode",
        "dontAsk",
        "--no-session-persistence",
        "--output-format",
        "stream-json",
        "--verbose",
    ]


def rows(text: str) -> list[dict[str, object]]:
    found: list[dict[str, object]] = []
    for line in text.splitlines():
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if isinstance(row, dict):
            found.append(row)
    return found


def content(row: dict[str, object]) -> list[dict[str, object]]:
    message = row.get("message")
    parts = message.get("content") if isinstance(message, dict) else None
    return (
        [part for part in parts if isinstance(part, dict)]
        if isinstance(parts, list)
        else []
    )


def claude_proof(stream: str) -> tuple[dict[str, str], str, str]:
    """The image paths that a Read call opened with an image result, with the read time, the session id and the final text."""
    asked: dict[object, object] = {}
    opened: dict[str, str] = {}
    session, answer = "", ""
    for row in rows(stream):
        session = str(row.get("session_id") or session)
        if row.get("type") == "result" and row.get("is_error") is not True:
            answer = str(row.get("result") or "")
        for part in content(row):
            if part.get("type") == "tool_use" and part.get("name") == "Read":
                arguments = part.get("input")
                asked[part.get("id")] = (
                    arguments.get("file_path") if isinstance(arguments, dict) else None
                )
            inner = part.get("content")
            seen = isinstance(inner, list) and any(
                isinstance(item, dict) and item.get("type") == "image" for item in inner
            )
            if (
                part.get("type") == "tool_result"
                and seen
                and part.get("is_error") is not True
            ):
                path = asked.get(part.get("tool_use_id"))
                if isinstance(path, str):
                    opened[path] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    return opened, session, answer


def codex_session_file(thread: str) -> Path | None:
    home = Path(os.environ.get("CODEX_HOME") or Path.home() / ".codex")
    found = sorted((home / "sessions").glob(f"**/rollout-*-{thread}.jsonl"))
    return found[-1] if found else None


def codex_proof(stream: str) -> tuple[dict[str, str], str, str]:
    """The image paths in the thread's session file as ImageView items, with their times, the thread id and the final text."""
    thread, answer = "", ""
    for row in rows(stream):
        thread = str(row.get("thread_id") or thread)
        item = row.get("item")
        if (
            row.get("type") == "item.completed"
            and isinstance(item, dict)
            and item.get("type") == "agent_message"
        ):
            answer = str(item.get("text") or "")
    opened: dict[str, str] = {}
    session = codex_session_file(thread) if thread else None
    for row in rows(session.read_text(errors="replace")) if session else []:
        payload = row.get("payload")
        item = payload.get("item") if isinstance(payload, dict) else None
        if isinstance(item, dict) and item.get("type") == "ImageView":
            opened[str(item.get("path", "")).removeprefix("file://")] = str(
                row.get("timestamp")
            )
    return opened, thread, answer


def agy_read(step: object) -> str:
    """The path of a finished read_file step that gave the file itself; a read as text reports its line count in `output`."""
    info = step.get("tool_info") if isinstance(step, dict) else None
    if (
        not isinstance(step, dict)
        or not isinstance(info, dict)
        or (step.get("state"), step.get("tool_name")) != ("DONE", "read_file")
        or "output" in info
        or "error" in info
    ):
        return ""
    asked = info.get("parameters")
    return str(asked.get("Path") or "") if isinstance(asked, dict) else ""


def agy_proof(stream: str) -> tuple[dict[str, str], str, str]:
    """The image paths that a read_file step finished on, with the read time, the conversation id and the final text."""
    opened: dict[str, str] = {}
    session, answer = "", ""
    for row in rows(stream):
        if path := agy_read(row.get("step_update")):
            opened[path] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
        result = row.get("result")
        if isinstance(result, dict):
            session = str(result.get("conversation_id") or session)
            if result.get("status") == "SUCCESS":
                answer = str(result.get("response") or "")
    return opened, session, answer


PROOFS = {"claude": claude_proof, "codex": codex_proof, "agy": agy_proof}


def folder_proof(
    reviewer: str, stream: str, folder: Path
) -> tuple[dict[str, str], str, str]:
    """The image filenames inside `folder` that the reviewer opened, with read times, session id, and final answer."""
    opened, session, answer = PROOFS[reviewer](stream)
    times = {
        Path(path).name: when
        for path, when in opened.items()
        if Path(path).parent.resolve() == folder
    }
    return times, session, answer


def failure_message(stream: str) -> str:
    """The message of the last `error` object in a JSON stream; Codex writes its limit text there, not to stderr."""
    for row in reversed(rows(stream)):
        error = row.get("error")
        message = error.get("message") if isinstance(error, dict) else None
        if isinstance(message, str) and message:
            return message
    return ""


def run_reviewer(
    reviewer: str, folder: Path, prompt: str, root: Path | None = None
) -> tuple[subprocess.CompletedProcess[str] | None, str, bool]:
    try:
        result = run_in_group(
            command(reviewer, folder, root),
            cwd=folder,
            env=without_host_markers(),
            input=json.dumps({"event": "user", "message": {"content": prompt}}) + "\n"
            if reviewer == "agy"
            else prompt,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=TIMEOUT_SECONDS,
        )
    except FileNotFoundError:
        return None, f"not done: {reviewer} is not installed", True
    except subprocess.TimeoutExpired:
        return None, f"not done: {reviewer} timed out after {TIMEOUT_SECONDS}s", True
    if result.returncode:
        reason = failure_message(result.stdout) or (
            result.stderr.strip().rpartition("\n")[2] or "no error output"
        )
        return None, f"not done: {reviewer} exited {result.returncode}: {reason}", True
    return result, "", False


def reviewer_attempts(
    host: str | None, root: Path | None = None
) -> list[tuple[str, bool]]:
    """The installed supported other agents in challenge_order, then a fresh same-agent session when supported."""
    current = host_for(host)
    candidates = [
        name for name in reviewers_for(current, root) if name in LOOK_REVIEWERS
    ]
    attempts = [(name, False) for name in candidates if shutil.which(name)]
    if current in LOOK_REVIEWERS:
        attempts.append((current, True))
    return attempts or [(candidates[0], False)]


def run_first_reviewer(
    host: str | None, folder: Path, prompt: str, root: Path | None
) -> tuple[str, bool, subprocess.CompletedProcess[str] | None, str, list[str]]:
    """Move to the next reviewer only when one could not run its review: it exited non-zero, timed out or is missing; a review that ran is never retried."""
    skipped: list[str] = []
    attempts = reviewer_attempts(host, root)
    for reviewer, fresh in attempts[:-1]:
        result, problem, failed = run_reviewer(reviewer, folder, prompt, root)
        if not failed:
            return reviewer, fresh, result, problem, skipped
        if root is not None:
            note_reviewer_failure(root, reviewer, problem)
        skipped.append(problem)
    reviewer, fresh = attempts[-1]
    result, problem, _ = run_reviewer(reviewer, folder, prompt, root)
    return reviewer, fresh, result, problem, skipped
