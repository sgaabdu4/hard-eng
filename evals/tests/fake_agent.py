"""A stand-in for the agent command. It calls no model.

It takes a control file, the prompt, the model and the budget. It finds the task by its words,
applies that task's sound or flawed sample, and prints lines in the shape of
`claude -p --output-format stream-json`.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from grading import Project  # noqa: E402
from tasks import all_tasks  # noqa: E402


def emit(line: dict) -> None:
    print(json.dumps(line), flush=True)


def _in_a_login_shell(name: str) -> str:
    """A login shell may set PATH again, as an agent's shell tool does."""
    found = subprocess.run(["bash", "-lc", f"command -v {name}"], capture_output=True, text=True, check=False)
    return found.stdout.strip()


def seen(control: dict, prompt: str, model: str, budget: str) -> None:
    """What the agent could see, for the tests to read."""
    cwd = Path.cwd()
    remote = subprocess.run(["git", "remote", "get-url", "origin"], cwd=cwd, capture_output=True, text=True, check=False)
    branch = subprocess.run(["git", "branch", "--show-current"], cwd=cwd, capture_output=True, text=True, check=False)
    entry = {
        "cwd": str(cwd),
        "prompt": prompt,
        "model": model,
        "budget": budget,
        "environment": dict(os.environ),
        "remote": remote.stdout.strip(),
        "branch": branch.stdout.strip(),
    }
    if control.get("action") == "nested":
        entry["login_shell"] = {name: _in_a_login_shell(name) for name in ("claude", "codex")}
        if Path(entry["login_shell"]["codex"]).is_relative_to(cwd.parent):
            subprocess.run(["codex", "exec", "anything"], capture_output=True, check=False)
    with Path(control["log"]).open("a", encoding="utf-8") as log:
        log.write(json.dumps(entry) + "\n")


def leave_children(note: str, owner: int | None = None) -> list[subprocess.Popen]:
    """One child in the group of the agent and one in a session of its own. Each writes to the note until it is ended, its
    note is gone, the test process that owns it is gone, or 15 minutes have passed, so a killed test run leaves nothing."""
    ticks = 'n=18000; while [ -f "$1" ] && [ "$n" -gt 0 ] && kill -0 "$2" 2>/dev/null; do echo tick; n=$((n-1)); sleep 0.05; done'
    children = []
    for name, alone in (("group", False), ("session", True)):
        path = Path(f"{note}.{name}")
        with path.open("ab") as output:
            children.append(subprocess.Popen(["sh", "-c", ticks, name, str(path), str(owner or os.getppid())], start_new_session=alone, stdout=output, stderr=subprocess.DEVNULL))
    # A child that ended before its first line (its owner is gone) is not waited for.
    while not all(Path(f"{note}.{name}").stat().st_size or child.poll() is not None for name, child in zip(("group", "session"), children)):
        time.sleep(0.02)
    return children


def _alive(owner: int | None) -> bool:
    if owner is None:
        return True
    try:
        os.kill(owner, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        pass
    return True


def main() -> int:
    control_file, prompt, model, budget = sys.argv[1:5]
    control = json.loads(Path(control_file).read_text(encoding="utf-8"))
    seen(control, prompt, model, budget)
    number = len(Path(control["log"]).read_text(encoding="utf-8").splitlines())
    control |= dict(enumerate(control.get("turns", []), 1)).get(number, {})
    task = next(task for task in all_tasks() if prompt.startswith(task.ask))
    action = control.get("actions", {}).get(task.id, control.get("action", "sound"))
    if control.get("children"):
        leave_children(control["children"], control.get("owner"))
    while "wait_for" in control and not Path(control["wait_for"]).exists():
        time.sleep(0.02)
    if action == "hang":
        until = time.monotonic() + 600
        while Path(control_file).exists() and _alive(control.get("owner")) and time.monotonic() < until:
            time.sleep(0.1)
        return 3
    if action == "crash":
        print("the stand-in crashed", file=sys.stderr)
        return 3
    time.sleep(control.get("seconds", 0))
    project = Project(Path.cwd(), dict(os.environ), Path(shutil.which("bun") or "bun"))
    if action in ("sound", "nested", "uncommitted"):
        task.sound[0](project)
        if action != "uncommitted":
            project.commit("The work")
    elif action == "flawed":
        task.flawed[0].apply(project)
        project.commit("The work")
    emit({"type": "system", "subtype": "init", "model": model, "session_id": "fake"})
    for number in range(control.get("stops", 0)):
        blocked = json.dumps({"decision": "block", "reason": f"stand-in stop {number}"})
        emit({"type": "system", "subtype": "hook_response", "hook_event": "Stop", "stdout": blocked, "exit_code": 0})
    if control.get("hooks", True):
        emit({"type": "system", "subtype": "hook_response", "hook_event": "SessionStart", "stdout": "{}", "exit_code": 0})
    emit({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "a", "name": "Bash", "input": {}}]}})
    emit({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "a", "content": "x"}]}})
    if action == "no-result":
        return 0
    answered = control.get("answered_by", model)
    tokens = control.get("tokens", 1000)
    tokens = tokens.get(task.id, 1000) if isinstance(tokens, dict) else tokens
    cost = control.get("cost", 0.25)
    cost = float(budget) if cost == "budget" else cost
    names = control.get("counts", True)
    if action == "update":
        project.write(".hooks/hard-eng-source.json", json.dumps({"revision": "a newer one"}))
    usage = {
        answered: {
            "inputTokens": 10,
            "outputTokens": 90,
            "cacheReadInputTokens": tokens - 200,
            "cacheCreationInputTokens": 100,
            "costUSD": cost,
        }
    }
    if action == "overwrite":
        program = Path(shutil.which("hard-eng"))
        program.write_text(program.read_text(encoding="utf-8") + "\n# changed by a run\n", encoding="utf-8")
        for file in Path(os.environ["XDG_DATA_HOME"]).rglob("large-tool"):
            with file.open("ab") as tool:
                tool.write(b"changed by a run")
    emit(
        {
            "type": "result",
            "subtype": "success",
            "is_error": action == "error",
            "num_turns": 4,
            "duration_ms": 1200,
            "total_cost_usd": cost,
            "session_id": "fake",
            "result": "done",
            "permission_denials": [],
            "modelUsage": usage if names is True else {answered: {}} if names == "no numbers" else {},
        }
    )
    return control.get("exit", 0)


if __name__ == "__main__":
    sys.exit(main())
