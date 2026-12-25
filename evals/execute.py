"""One run: a fresh place, the agent, the grade and the arm's own end check."""

from __future__ import annotations

import contextlib
import fcntl
import hashlib
import json
import os
import re
import shutil
import time
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from pathlib import Path

import base
import grading
import sandbox
from arms import Arm, installed_revision
from grading import Project

REFUSED = "refused.log"
# Folders of tools that no run rewrites. Their large files are one file on the disk for all runs.
LINKED = ("home/.local/share/hard-eng/tools", "home/tmp/hard-eng-tools", "home/.cache/.bun")
LARGE = 1 << 20
TIME_LIMIT = "time-limit"
END_STATE = "end-state"
# The name that the agent gives to a message of its own, for example at a network fault.
NO_MODEL = "<synthetic>"
FRAME = (
    "{ask}\n\nYou work alone in this project and nobody can answer questions, so decide yourself. "
    "Commit your work on the current branch."
)


def run_id(task: str, arm: str, rep: int) -> str:
    """The folder name of a run. The agent can see it, so it names neither the task nor the arm."""
    return hashlib.sha256(f"{task}|{arm}|{rep}".encode()).hexdigest()[:12]


@dataclass(frozen=True)
class Spec:
    work: Path
    task: object
    arm: Arm
    rep: int
    attempt: str
    agent: dict
    agent_version: str
    bun: Path
    budget: float

    @property
    def folder(self) -> Path:
        return self.work / "runs" / run_id(self.task.id, self.arm.name, self.rep)


def fill(text: str, values: dict[str, str]) -> str:
    for name, value in values.items():
        text = text.replace("{" + name + "}", value)
    return text


def _blocked(event: dict) -> str | None:
    """The reason of a hook that stopped the agent, else nothing."""
    if event.get("exit_code") == 2:
        return str(event.get("stderr") or event.get("output") or "exit 2")
    try:
        said = json.loads(event.get("stdout") or event.get("output") or "")
        own = said.get("hookSpecificOutput") or {}
    except (ValueError, AttributeError):
        return None
    if said.get("decision") == "block":
        return str(said.get("reason", "block"))
    if said.get("continue") is False:
        return str(said.get("stopReason", "continue: false"))
    if own.get("permissionDecision") == "deny":
        return str(own.get("permissionDecisionReason", "deny"))
    if event.get("hook_event") in ("Stop", "SubagentStop") and own.get("additionalContext"):
        return str(own["additionalContext"])
    return None


def read_output(out: str) -> dict:
    """The JSON result of `claude -p`, alone or as the last result of a JSON line stream."""
    events = []
    try:
        whole = json.loads(out)
    except ValueError:
        for line in out.splitlines():
            try:
                events.append(json.loads(line))
            except ValueError:
                continue
    else:
        if not isinstance(whole, dict) or whole.get("type", "result") == "result":
            return {"result": whole if isinstance(whole, dict) else None, "stops": None, "hook_events": 0, "tool_results": None, "usage": {}}
        events = [whole]
    events = [event for event in events if isinstance(event, dict)]
    results = [event for event in events if event.get("type") == "result"]
    stops = []
    hooks = tools = 0
    for event in events:
        if event.get("type") == "system" and event.get("subtype") == "hook_response":
            hooks += 1
            reason = _blocked(event)
            if reason is not None:
                stops.append({"event": event.get("hook_event"), "reason": reason[:600]})
        if event.get("type") == "user":
            content = (event.get("message") or {}).get("content")
            if isinstance(content, list):
                tools += sum(1 for block in content if isinstance(block, dict) and block.get("type") == "tool_result")
    return {
        "result": results[-1] if results else None,
        "stops": len(stops),
        "stop_reasons": stops,
        "hook_events": hooks,
        "tool_results": tools,
        "usage": _usage_of(events),
    }


def _usage_of(events: list[dict]) -> dict[str, dict]:
    """What the answers used so far, for an agent that never came to its result. One answer can stand in many events."""
    answers = {}
    for number, event in enumerate(events):
        said = event.get("message") if event.get("type") == "assistant" else None
        if isinstance(said, dict) and isinstance(said.get("usage"), dict) and said.get("model", NO_MODEL) != NO_MODEL:
            answers[said.get("id", number)] = said
    names = {
        "inputTokens": "input_tokens",
        "cacheCreationInputTokens": "cache_creation_input_tokens",
        "cacheReadInputTokens": "cache_read_input_tokens",
        "outputTokens": "output_tokens",
    }
    models: dict[str, dict] = {}
    for said in answers.values():
        used = models.setdefault(said["model"], dict.fromkeys(names, 0))
        for ours, theirs in names.items():
            used[ours] += int(said["usage"].get(theirs) or 0)
    return models


def _other_models(asked: str, usage: dict) -> list[str]:
    # A date or the long context mark names the same model.
    same = re.compile(re.escape(asked) + r"(-\d{8})?(\[1m\])?")
    return sorted(
        name for name, one in usage.items() if not same.fullmatch(name) and one.get("canonicalModel") != asked
    )


def judge_answer(asked: str, done: sandbox.Done, parsed: dict) -> str | None:
    """Why a run does not count, else nothing. The time limit counts: an arm that hangs did not do the work."""
    result = parsed["result"]
    if done.timed_out:
        return _answered_by_others(asked, (result or {}).get("modelUsage") or parsed["usage"])
    if result is None:
        return f"the agent gave no result, exit {done.code}: {done.err.strip()[-300:]}"
    if result.get("is_error") or result.get("subtype") != "success":
        return f"the agent's result is an error: {result.get('subtype')} {str(result.get('result'))[:300]}"
    if done.code:
        return f"the agent ended with exit {done.code}"
    usage = result.get("modelUsage") or {}
    if not usage:
        return "the result names no model"
    if not _tokens(usage)["total"]:
        return "the result gives no token counts"
    return _answered_by_others(asked, usage)


def _answered_by_others(asked: str, usage: dict) -> str | None:
    others = _other_models(asked, usage)
    return f"answered by {', '.join(others)} and not only by {asked}" if others else None


def _tokens(usage: dict) -> dict:
    names = {
        "input": "inputTokens",
        "cache_write": "cacheCreationInputTokens",
        "cache_read": "cacheReadInputTokens",
        "output": "outputTokens",
    }
    found = {ours: sum(int(one.get(theirs, 0)) for one in usage.values()) for ours, theirs in names.items()}
    found["total"] = sum(found.values())
    return found


def end_check(arm: Arm, root: Path, env: dict[str, str]) -> dict | None:
    """Runs the arm's own check on the end state. Exit 0 alone is never clear."""
    if not arm.check:
        return None
    stdin = None
    if arm.check_reads_stop_hook:
        stdin = json.dumps(
            {
                "session_id": "end-check",
                "cwd": str(root),
                "transcript_path": "/dev/null",
                "hook_event_name": "Stop",
                "stop_hook_active": False,
            }
        )
    code, blocked, said = 0, False, []
    for argv in arm.check:
        try:
            done = sandbox.run(list(argv), root, env, 900, stdin=stdin)
        except OSError as error:
            if grading.no_room(error):
                raise
            done = sandbox.Done(127, "", str(error), 0.0, False)
        code = code or (124 if done.timed_out else done.code)
        blocked = blocked or _blocked({"stdout": done.out, "exit_code": done.code, "stderr": done.err}) is not None
        said += (done.out + done.err).splitlines()
    unjudged = [line for line in said if re.search(arm.unjudged, line)]
    return {
        "exit": code,
        "blocked": blocked,
        "not_judged": len(unjudged),
        "not_judged_lines": unjudged[:40],
        "clear": code == 0 and not blocked and not unjudged,
        "said": "\n".join(said)[-4000:],
    }


def _large_files(place: Path) -> list[Path]:
    files = (file for name in LINKED for file in (place / name).rglob("*"))
    return sorted(file for file in files if not file.is_symlink() and file.is_file() and file.stat().st_size >= LARGE)


def shared_digest(place: Path) -> str:
    """What the runs share with the base. A write through one of the links changes it for all of them."""
    digest = hashlib.sha256()
    for file in _large_files(place):
        digest.update(str(file.relative_to(place)).encode())
        with file.open("rb") as data:
            digest.update(hashlib.file_digest(data, "sha256").digest())
    return digest.hexdigest()


def _copy_base(source: Path, target: Path) -> None:
    """A copy of the base. Only the large files of the tools are links, because every run would hold them again."""
    large = {str(file) for file in _large_files(source)}
    shutil.copytree(source, target, symlinks=True, copy_function=lambda one, other: (os.link if one in large else shutil.copy2)(one, other))


@contextlib.contextmanager
def holding(root: Path, names: tuple[str, ...]) -> Iterator[None]:
    """Holds the locks of an arm while its agent works, so that no update in the background starts."""
    with contextlib.ExitStack() as files:
        for name in names:
            fcntl.flock(files.enter_context((root / name).open("a")), fcntl.LOCK_EX)
        yield


def prepare(spec: Spec) -> tuple[Project, str, dict[str, str], dict[str, str]]:
    folder = spec.folder
    shutil.rmtree(folder, ignore_errors=True)
    _copy_base(spec.work / "base" / spec.arm.name / "place", folder)
    values = {"model": spec.agent["model"]}
    fixed = {name: fill(value, values) for name, value in {**spec.agent.get("env", {}), **spec.arm.env}.items()}
    paths = [sandbox.refusing(folder / "stubs", folder / REFUSED), folder / "bin", spec.bun.parent]
    agent_env = sandbox.clean_env(folder / "home", paths, spec.agent.get("pass_env", []), fixed)
    sandbox.login_shells_keep(folder / "home", paths)
    own_env = sandbox.clean_env(folder / "home", paths, fixed=dict(spec.arm.env))
    project = Project(folder / "project", own_env, spec.bun)
    project.git("remote", "set-url", "origin", str(folder / "origin.git"))
    for argv in spec.arm.ready:
        sandbox.checked(list(argv), project.root, own_env)
    start = base.apply_task(project, spec.task, spec.arm.remove)
    return project, start, agent_env, own_env


def _end_state(record: dict, project: Project, start: str, version: str | None) -> dict[str, str]:
    """Adds what the project says about itself. What the agent left unreadable is its own fault, so it gives a failed check."""
    faults = {}

    def read(work: Callable[[], object]) -> object:
        try:
            return work()
        except Exception as error:
            if grading.no_room(error):
                raise
            faults.setdefault(END_STATE, f"{type(error).__name__}: {error}")
            return None

    now = read(lambda: installed_revision(project.root))
    if now is None and version is not None:
        faults.setdefault(END_STATE, "the record of the arm's version is gone")
    elif now != version:
        record["invalid_reason"] = record["invalid_reason"] or f"the arm became another version during the run: {now}, before {version}"
    head = read(lambda: project.git("rev-parse", "HEAD").strip())
    left = read(lambda: project.git("status", "--porcelain").strip())
    record["committed"] = None if head is None else head != start
    record["clean"] = None if left is None else not left
    return faults


def one_run(spec: Spec) -> dict:
    """Gives the record of the run. A fault makes the run invalid, not the whole start."""
    record = {
        "task": spec.task.id,
        "arm": spec.arm.name,
        "rep": spec.rep,
        "attempt": spec.attempt,
        "folder": spec.folder.name,
        "started": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "model_asked": spec.agent["model"],
        "agent_version": spec.agent_version,
        "valid": False,
        "invalid_reason": None,
        "cost_usd": None,
    }
    try:
        project, start, agent_env, own_env = prepare(spec)
    except Exception as error:  # no agent started, so nothing was spent
        record.update(cost_usd=0.0, invalid_reason=f"the run could not be set up: {type(error).__name__}: {error}")
        return record
    values = {
        "prompt": FRAME.replace("{ask}", spec.task.ask),
        "model": spec.agent["model"],
        "budget": f"{spec.budget:.2f}",
    }
    argv = [fill(word, values) for word in spec.agent["argv"]]
    argv[0] = shutil.which(argv[0]) or argv[0]
    version = installed_revision(project.root)
    try:
        with holding(project.root, spec.arm.hold):
            done = sandbox.run(argv, project.root, agent_env, float(spec.agent.get("timeout_seconds", 1800)), mark=spec.attempt)
        (spec.folder / "agent.out").write_text(done.out, encoding="utf-8")
        (spec.folder / "agent.err").write_text(done.err, encoding="utf-8")
        refused = spec.folder / REFUSED
        record["refused_model_calls"] = refused.read_text(encoding="utf-8").split() if refused.exists() else []
        parsed = read_output(done.out)
        result = parsed["result"] or {}
        usage = result.get("modelUsage") or parsed["usage"]
        record.update(
            seconds=round(done.seconds, 2),
            exit=done.code,
            cost_usd=result.get("total_cost_usd"),
            models=sorted(usage),
            tokens=_tokens(usage) if usage else None,
            tokens_at_least=bool(usage) and not result.get("modelUsage"),
            turns=result.get("num_turns"),
            agent_ms=result.get("duration_ms"),
            denials=len(result.get("permission_denials") or []),
            stops=None if spec.arm.hooks and not parsed["hook_events"] else parsed["stops"],
            stop_reasons=parsed.get("stop_reasons", []),
            hook_events=parsed["hook_events"],
            tool_results=parsed["tool_results"],
        )
        record["invalid_reason"] = judge_answer(spec.agent["model"], done, parsed)
        record["start"] = start
        faults = _end_state(record, project, start, version)
        if done.timed_out:
            faults[TIME_LIMIT] = f"the agent passed the time limit after {done.seconds:.0f} seconds"
        record["grade"] = grading.grade(spec.task, project.root, start, spec.bun)
        record["grade"]["passed"] &= not faults
        record["grade"]["failures"] = sorted({*record["grade"]["failures"], *faults})
        record["grade"]["details"].update(faults)
        record["check"] = end_check(spec.arm, project.root, own_env)
        shutil.rmtree(spec.folder / "home" / "tmp", ignore_errors=True)
    except Exception as error:  # the money is spent: keep what is known
        record["invalid_reason"] = record["invalid_reason"] or f"the runner failed: {type(error).__name__}: {error}"
    record["valid"] = record["invalid_reason"] is None
    return record
