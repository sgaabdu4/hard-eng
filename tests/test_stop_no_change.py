"""What the Stop hook says when the session changed no file in its own checkout."""

import json
import shutil
import subprocess
import sys
from pathlib import Path

import agent_hooks
import pytest
from conftest import SOURCE, commit, draft_plan, git

SESSION = {"session_id": "no-change", "hook_event_name": "Stop"}
QUESTION = "which of the two screens stays"


def waiting(repository: Path, name: str, plan: str) -> Path:
    path = repository / "features" / name / "PLAN.md"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(draft_plan(plan, "Clarification", QUESTION))
    return path


def hooked(repository: Path, plan: str) -> None:
    """A project with the hooks and two plans of other tasks that wait for an answer."""
    shutil.copytree(
        SOURCE / ".hooks",
        repository / ".hooks",
        ignore=shutil.ignore_patterns("__pycache__"),
    )
    (repository / ".gitignore").write_text(".hard-eng/\n__pycache__/\n")
    (repository / "app.py").write_text("print('app')\n")
    for name in ("first", "second"):
        waiting(repository, name, plan)


def started(repository: Path) -> None:
    state = agent_hooks.session_state(repository, dict(SESSION))
    assert state is not None
    state.parent.mkdir(parents=True)
    base = git(repository, "rev-parse", "HEAD")
    state.write_text(json.dumps({"base": base, "dirty": {}}))


def stop(repository: Path) -> dict[str, str]:
    result = subprocess.run(
        [
            sys.executable,
            "-B",
            str(repository / ".hooks/hard-eng.py"),
            "stop",
            "claude",
        ],
        cwd=repository,
        input=json.dumps(SESSION),
        text=True,
        capture_output=True,
        check=True,
    )
    return json.loads(result.stdout)


@pytest.mark.parametrize("recorded", [True, False])
def test_a_stop_with_no_changed_file_names_the_folder_and_no_planning(
    repository: Path, completed_plan: str, tmp_path: Path, recorded: bool
) -> None:
    hooked(repository, completed_plan)
    commit(repository, "hooks and plans of other tasks")
    if recorded:
        started(repository)
    clone = tmp_path / "second-clone"
    git(tmp_path, "clone", "-q", str(repository), str(clone))
    (clone / "app.py").write_text("print( 'edited in the clone' )\n")

    reply = stop(repository)

    shown = reply["systemMessage"]
    assert "decision" not in reply
    assert f"No changes since session base in {repository}" in shown
    assert "so no code checks run" in shown
    assert "Planning" not in shown
    assert QUESTION not in shown
    paths = "features/first/PLAN.md, features/second/PLAN.md"
    assert f"did not change: 2 ({paths})" in shown


def test_more_than_three_waiting_plans_give_the_count_and_three_paths(
    repository: Path, completed_plan: str
) -> None:
    from plans import planning_feedback

    for name in ("a", "b", "c", "d"):
        waiting(repository, name, completed_plan)

    notice, holds = planning_feedback(repository, set())

    shown = ", ".join(f"features/{name}/PLAN.md" for name in "abc")
    assert notice.endswith(f"did not change: 4 ({shown}, …)")
    assert not holds


def test_a_plan_that_the_session_changed_keeps_its_question(
    repository: Path, completed_plan: str
) -> None:
    hooked(repository, completed_plan)
    commit(repository, "hooks and plans of other tasks")
    started(repository)
    waiting(repository, "own", completed_plan)

    shown = stop(repository)["systemMessage"]

    assert f"features/own/PLAN.md: waiting for: {QUESTION}" in shown
    assert "Planning-only" in shown
    assert "features/first" not in shown
