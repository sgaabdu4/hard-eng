"""#992: a command in another worktree of the session's repository meets that worktree's own guard after the session checkout's guard."""

import json
import os
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

import pytest
from agent_hooks import POLL_COMMAND
from conftest import SOURCE, default_policy
from test_pr_create_check import PASSING

import hook_work

RULE = "worktree-rule"
GUARD = """
import os
import sys

def decision(payload):
    command = payload["tool_input"]["command"]
    cwd = payload.get("cwd") or ""
    reason = ""
    if {word!r} in command:
        reason = "{name} refused in " + cwd + ": " + command
    elif "--body-file body.md" in command and os.path.isfile(os.path.join(cwd, "body.md")):
        reason = "{name} read body.md in " + cwd
    if not reason:
        return None
    return {{"hookSpecificOutput": {{"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason}}}}
"""
SPY = "import pathlib\npathlib.Path({marker!r}).write_text('ran')\n"


def git(folder: Path, *words: str) -> str:
    return subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@example.com", *words],
        cwd=folder,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()


@pytest.fixture(scope="module")
def session(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """The session checkout, on a task branch, with the guard under test as its own `.hooks`."""
    root = tmp_path_factory.mktemp("guards") / "session"
    root.mkdir()
    git(root, "init", "-q", "-b", "main")
    (root / "README.md").write_text("session\n")
    git(root, "add", "README.md")
    git(root, "commit", "-q", "-m", "start")
    git(root, "checkout", "-q", "-b", "task")
    shutil.copytree(
        SOURCE / ".hooks",
        root / ".hooks",
        ignore=shutil.ignore_patterns("__pycache__"),
    )
    return root


def worktree(session: Path, name: str, guard: str | None = None) -> Path:
    folder = session.parent / name
    if not folder.exists():
        git(session, "worktree", "add", "-q", "-b", name, str(folder))
    if guard is not None:
        (folder / ".hooks").mkdir(exist_ok=True)
        (folder / ".hooks/polling.py").write_text(guard)
    return folder


def run_guard(
    session: Path, command: str, cwd: Path, before: str = ""
) -> subprocess.CompletedProcess[str]:
    """The managed guard command as the host runs it, with `before` run first in the guard's own process when given."""
    payload = {"tool_name": "Bash", "tool_input": {"command": command}, "cwd": str(cwd)}
    shell = POLL_COMMAND
    if before:
        script = session / ".hooks/polling.py"
        wrapper = (
            "import sys\nsys.path[0] = sys.argv[1].rpartition('/')[0]\n"
            + before
            + "exec(compile(open(sys.argv[1]).read(), sys.argv[1], 'exec'), "
            "{'__name__': '__main__', '__file__': sys.argv[1]})\n"
        )
        shell = f"{sys.executable} -c {shlex.quote(wrapper)} {script} || true"
    return subprocess.run(
        ["/bin/sh", "-c", shell],
        input=json.dumps(payload),
        capture_output=True,
        text=True,
        env={**os.environ, "CLAUDE_PROJECT_DIR": str(session)},
        check=True,
    )


def reason(done: subprocess.CompletedProcess[str]) -> str:
    if not done.stdout.strip():
        return ""
    said = json.loads(done.stdout)
    return str(said["hookSpecificOutput"]["permissionDecisionReason"])


def test_a_sibling_command_does_not_load_its_hook(session: Path) -> None:
    sibling = worktree(session, "sibling", "def decision(payload):\n    return None\n")
    intercept = (
        "import runpy\n"
        "def _record_load(*args, **kwargs):\n"
        "    sys.stderr.write('loaded sibling hook')\n"
        "    return {'decision': lambda payload: None}\n"
        "runpy.run_path = _record_load\n"
    )
    done = run_guard(session, "git log -1", sibling, intercept)
    assert reason(done) == ""
    assert done.stderr == ""


def test_a_sibling_pr_is_checked_against_its_own_project_files(session: Path) -> None:
    sibling = worktree(session, "sibling-pr")
    (sibling / "hard-eng.gates.json").write_text(
        json.dumps(
            {"shipping": {**default_policy(), "base": "main", "ui_paths": ["src/**"]}}
        )
    )
    (sibling / "src").mkdir()
    (sibling / "src/App.ts").write_text("export const visible = true;\n")
    (sibling / "body.md").write_text(PASSING)
    command = "gh pr create --base main --head sibling-pr --body-file body.md"

    assert reason(run_guard(session, command, sibling)).startswith(
        "PR text refused: UI changes require distinct Before and After"
    )


@pytest.mark.parametrize(
    ("form", "tail", "at_session"),
    [
        ("{folder}", f"echo {RULE}", False),
        ("{folder}", "notes --body-file body.md", False),
        ("cd {folder} && ", f"echo {RULE}", True),
        ('cd "{folder}" && ', f"echo {RULE}", True),
        ("cd -P {folder} && ", f"echo {RULE}", True),
        ("cd {folder}; ", f"echo {RULE}", True),
        ("cd {folder}&& ", f"echo {RULE}", True),
        ("cd {folder}\n", f"echo {RULE}", True),
        ("cd {folder} # from the task worktree\n", f"echo {RULE}", True),
        ("cd {folder} && ", "notes --body-file body.md", True),
    ],
)
def test_an_old_session_meets_a_newer_worktree_s_guard(
    session: Path, form: str, tail: str, at_session: bool
) -> None:
    newer = worktree(session, "newer", GUARD.format(word=RULE, name="newer"))
    (newer / "body.md").write_text("hello\n")
    command = form.format(folder=newer) + tail if at_session else tail
    said = reason(run_guard(session, command, session if at_session else newer))
    assert said.startswith("newer "), command
    assert str(newer) in said
    if RULE in tail:
        assert said.endswith(": " + tail)


def test_a_cd_is_judged_where_the_rest_runs(session: Path) -> None:
    newer = worktree(session, "newer", GUARD.format(word=RULE, name="newer"))
    (newer / "sub").mkdir(exist_ok=True)
    link = session / "link"
    if not link.is_symlink():
        link.symlink_to(newer / "sub")
    runs_in_newer = (
        (f"cd {session}/missing ; echo {RULE}", newer),
        (f"cd -P {link}/.. && echo {RULE}", session),
    )
    for command, cwd in runs_in_newer:
        assert reason(run_guard(session, command, cwd)).startswith("newer"), command
    for command, cwd in (
        (f"cd {newer}/missing && echo {RULE}", session),
        (f"cd {link}/.. && echo {RULE}", session),
        (f"cd {newer}", session),
    ):
        assert reason(run_guard(session, command, cwd)) == "", command


def test_two_worktrees_each_give_their_own_answer(session: Path) -> None:
    first = worktree(session, "first", GUARD.format(word="rule-x", name="first"))
    second = worktree(session, "second", GUARD.format(word="rule-y", name="second"))
    command = "echo rule-x rule-y"
    assert reason(run_guard(session, command, first)).startswith("first refused")
    assert reason(run_guard(session, command, second)).startswith("second refused")


def test_a_command_in_the_session_checkout_loads_no_hand_over(session: Path) -> None:
    report = (
        "import atexit\natexit.register(lambda: sys.stderr.write("
        "'loaded' if 'worktree_guard' in sys.modules else 'none'))\n"
    )
    done = run_guard(session, f"echo {RULE}", session, report)
    assert reason(done) == ""
    assert done.stderr.endswith("none")
    (session / "sub").mkdir(exist_ok=True)
    assert reason(run_guard(session, f"echo {RULE}", session / "sub")) == ""


def test_a_new_session_keeps_its_refusals_in_an_old_worktree(session: Path) -> None:
    older = worktree(session, "older", "def decision(payload):\n    return None\n")
    (older / "body.md").write_text("hello\n")
    for command, cwd, refusal in (
        ("git push --no-verify", older, "Hook skip refused"),
        (f"cd {older} && git push --no-verify", session, "Hook skip refused"),
        (f"cd {older} && gh pr create --body-file body.md", session, "PR text refused"),
    ):
        assert reason(run_guard(session, command, cwd)).startswith(refusal), command


def test_a_folder_outside_the_repository_s_worktrees_runs_no_code(
    session: Path, tmp_path: Path
) -> None:
    marker = tmp_path / "ran"
    spy = SPY.format(marker=str(marker)) + GUARD.format(word=RULE, name="spy")
    other = tmp_path / "other"
    other.mkdir()
    git(other, "init", "-q")
    (other / ".hooks").mkdir()
    (other / ".hooks/polling.py").write_text(spy)
    outside = tmp_path / "outside"
    outside.mkdir()
    (outside / "polling.py").write_text(spy)
    linked = worktree(session, "linked")
    if (linked / ".hooks").exists():
        shutil.rmtree(linked / ".hooks")
    (linked / ".hooks").symlink_to(outside)
    posing = tmp_path / "posing"
    posing.mkdir()
    named = worktree(session, "named")
    (posing / ".git").write_text((named / ".git").read_text())
    (posing / ".hooks").mkdir()
    (posing / ".hooks/polling.py").write_text(spy)
    pointers = []
    for name, target in (("to-file", named / ".git"), ("to-common", session / ".git")):
        pointer = tmp_path / name
        (pointer / ".hooks").mkdir(parents=True)
        (pointer / ".hooks/polling.py").write_text(spy)
        (pointer / ".git").symlink_to(target)
        pointers.append(pointer)
    for folder in (other, linked, posing, *pointers):
        assert reason(run_guard(session, f"echo {RULE}", folder)) == "", folder
        assert not marker.exists(), folder


def test_the_session_s_modules_are_restored_after_the_worktree_guard(
    session: Path,
) -> None:
    passing = worktree(
        session,
        "passing",
        "from command_guard import decision\n",
    )
    (passing / ".hooks/command_guard.py").write_text(
        GUARD.format(word=RULE, name="passing")
    )
    failing = worktree(session, "failing", "from command_guard import decision\n")
    (failing / ".hooks/command_guard.py").write_text(
        "def decision(payload):\n    raise RuntimeError('broken rule')\n"
    )
    check = (
        "import atexit\nimport command_guard as _own\n_path = list(sys.path)\n"
        "def _report():\n"
        "    same = sys.modules.get('command_guard') is _own and sys.path == _path\n"
        "    sys.stderr.write('restored' if same else 'changed')\n"
        "atexit.register(_report)\n"
    )
    for folder in (passing, failing):
        done = run_guard(session, f"echo {RULE}", folder, check)
        assert reason(done).startswith(("passing", "Worktree guard")), folder
        assert done.stderr.endswith("restored"), folder


@pytest.mark.parametrize(
    ("script", "fault"),
    [
        ("<<<<<<< HEAD\ndef decision(payload):\n", "SyntaxError"),
        (
            "def decision(payload):\n    raise KeyError('missing rule')\n",
            "missing rule",
        ),
        (
            (
                "class Odd(Exception):\n    pass\n\n"
                "def decision(payload):\n    raise Odd('odd rule')\n"
            ),
            "odd rule",
        ),
        ("def decision(payload):\n    raise SystemExit('exit rule')\n", "exit rule"),
    ],
)
def test_a_broken_worktree_guard_refuses(
    session: Path, script: str, fault: str
) -> None:
    broken = worktree(session, "broken", script)
    said = reason(run_guard(session, "echo hello", broken))
    assert said.startswith("Worktree guard"), said
    assert str(broken) in said
    assert fault in said


def test_the_known_misses_keep_the_session_s_answer(session: Path) -> None:
    newer = worktree(session, "newer", GUARD.format(word=RULE, name="newer"))
    for command in (
        f"(cd {newer} && echo {RULE})",
        f"pushd {newer} && echo {RULE}",
        f"X=1 cd {newer} && echo {RULE}",
        f"true && cd {newer} && echo {RULE}",
        f"git -C {newer} log --grep {RULE}",
    ):
        done = run_guard(session, command, session)
        assert reason(done) == "", command


def test_hook_work_tells_a_guard_refusal_from_an_allow() -> None:
    refused = json.dumps({"hookSpecificOutput": {"permissionDecision": "deny"}})
    assert hook_work.outcome_of(0, refused, "") == "0 deny"
    assert hook_work.outcome_of(0, "", "") == "0"
