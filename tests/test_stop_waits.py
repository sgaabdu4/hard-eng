"""A Stop judges a plan that waits on an outside fix, or that the branch took unchanged from its start, at that plan's own stage, and passes while a check newer than the last edit holds the lock."""

import os
from collections.abc import Mapping, Sequence
from pathlib import Path
from types import ModuleType

import agent_hooks
import pytest
from conftest import add_origin, commit, draft_plan, git, plan_document
from gate_config import JsonObject
from test_plans import install_native_hooks

REQUIRES_COMPLETE = "plan is Ready; this check requires Complete"
WAITING = "- [ ] Ship once the outside fix lands → N/A — waits on #12."
UNNAMED = "- [ ] Ship once the outside fix lands → N/A — waits on a fix."


def ready(lines: str = "") -> str:
    plan = plan_document().replace("Status: Complete", "Status: Ready")
    return plan.replace("## Baseline + execution", f"{lines}## Baseline + execution")


def stop(
    repository: Path,
    plan: str,
    *,
    branch: str,
    edit_plan: bool = False,
    gate: str = "",
    own_plan: str = "",
) -> JsonObject:
    """A branch adds the plan; then a helper made from it, the branch made again from its pushed copy, or the branch itself changes 200 code lines."""
    install_native_hooks(repository, gate)
    gates = repository / "hard-eng.gates.json"
    gates.write_text(gates.read_text().replace('"name"', '"role": "lint", "name"'))
    (repository / ".git/info/exclude").write_text(".hard-eng/\n__pycache__/\n")
    (repository / "a.py").write_text("value = 0\n")
    commit(repository, "the base")
    add_origin(repository)
    git(repository, "fetch", "-q", "origin")
    git(repository, "switch", "-qc", "parent")
    (repository / "PLAN.md").write_text(plan)
    commit(repository, "the parent plan")
    if branch == "helper":
        git(repository, "switch", "-qc", "helper")
    if branch == "again":
        git(repository, "push", "-q", "origin", "parent")
        git(repository, "switch", "-q", "--detach")
        git(repository, "branch", "-qD", "parent")
        git(repository, "switch", "-qc", "parent", "origin/parent")
    payload: JsonObject = {"session_id": branch}
    assert agent_hooks.record_session(repository, payload)
    (repository / "b.py").write_text("".join(f"value_{n} = {n}\n" for n in range(200)))
    if edit_plan:
        (repository / "PLAN.md").write_text(plan + "\nA helper note.\n")
    if own_plan:
        (repository / "features/own").mkdir(parents=True)
        (repository / "features/own/PLAN.md").write_text(own_plan)
    return agent_hooks.completion(repository, payload, "claude")


@pytest.mark.parametrize(
    ("lines", "passes"),
    [
        (f"{WAITING}\n", True),
        (f"{UNNAMED}\n", False),
        (f"{WAITING}\n{UNNAMED}\n", False),
    ],
    ids=["names-an-issue", "names-none", "one-line-names-none"],
)
def test_a_ready_plan_that_waits_on_an_outside_issue_counts_as_mid_build_at_stop(
    repository: Path, lines: str, passes: bool
) -> None:
    response = stop(repository, ready(lines), branch="parent")
    assert ("decision" not in response) is passes, response
    assert (REQUIRES_COMPLETE in str(response)) is not passes, response
    if passes:
        assert "build in progress" in str(response), response


@pytest.mark.parametrize(
    ("branch", "edit_plan", "passes"),
    [
        ("helper", False, True),
        ("parent", False, False),
        ("again", False, False),
        ("helper", True, False),
    ],
    ids=["inherited", "own-branch", "own-branch-made-again", "helper-changed-it"],
)
def test_a_ready_plan_inherited_from_the_fork_point_counts_as_mid_build_at_stop(
    repository: Path, branch: str, edit_plan: bool, passes: bool
) -> None:
    response = stop(repository, ready(), branch=branch, edit_plan=edit_plan)
    assert ("decision" not in response) is passes, response
    assert (REQUIRES_COMPLETE in str(response)) is not passes, response


def test_an_inherited_plan_does_not_lower_the_stage_for_the_branch_own_plan(
    repository: Path,
) -> None:
    own = ready(f"{UNNAMED}\n").replace("# Fixture command", "# Own command")
    response = stop(repository, ready(), branch="helper", own_plan=own)
    assert response["decision"] == "block", response
    assert REQUIRES_COMPLETE in str(response["reason"]), response


@pytest.mark.parametrize(
    ("branch", "handoff", "passes"),
    [
        ("helper", "Clarification", True),
        ("helper", "Approval", True),
        ("parent", "Clarification", False),
        ("again", "Clarification", False),
    ],
    ids=["inherited", "inherited-approval", "own", "own-made-again"],
)
def test_a_draft_plan_inherited_from_the_fork_point_is_judged_at_draft_at_stop(
    repository: Path, branch: str, handoff: str, passes: bool
) -> None:
    blockers = "Who signs off the export?" if handoff == "Clarification" else "None"
    plan = draft_plan(plan_document(), handoff, blockers).replace(
        "Result: Passed\nEvidence: Controlled", "Result: Pending\nEvidence: Controlled"
    )
    response = stop(repository, plan, branch=branch)
    assert ("decision" not in response) is passes, response
    assert ("plan is Draft" in str(response)) is not passes, response


@pytest.mark.parametrize("status", ["Draft", "Ready"])
def test_an_inherited_plan_still_runs_the_code_checks_at_stop(
    repository: Path, status: str
) -> None:
    plan = (
        draft_plan(plan_document(), "Clarification", "Who signs off the export?")
        if status == "Draft"
        else ready()
    )
    response = stop(repository, plan, branch="helper", gate="raise SystemExit(1)")
    assert response["decision"] == "block", response
    assert "fixture-check" in str(response["reason"]), response
    assert f"plan is {status}" not in str(response["reason"]), response


def test_a_stop_that_passes_reads_no_branch_history(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plan_waits
    from test_stop_checks import small_edit_after_plan

    def unread(*_: object) -> set[Path]:
        raise AssertionError("the branch history was read")

    monkeypatch.setattr(plan_waits, "inherited", unread)
    response = small_edit_after_plan(repository, ready(), own_plan=False)
    assert "decision" not in response, response
    assert "quick checks passed" in str(response), response


@pytest.mark.parametrize(
    ("line", "named"),
    [
        ("waits on #12", True),
        ("waits on https://gitlab.com/group/project/-/issues/12", True),
        ("waits on https://github.com/owner/repo/pull/7", True),
        ("waits on `https://github.com/owner/repo/issues/123`", True),
        ("update https://github.com/o/r/blob/main/fixtures/issues/123.json", False),
        ("update https://github.com/o/r/tree/main/fixtures/issues/123", False),
        ("update https://docs.gitlab.com/user/project/issues/", False),
        ("use the colour #fff", False),
        (
            "document `GET /issues/123` from [the guide](https://docs.gitlab.com/api/issues/)",
            False,
        ),
    ],
)
def test_an_open_line_names_an_outside_issue_only_with_its_number(
    line: str, named: bool
) -> None:
    import plan_parent

    assert plan_parent.names_outside(line) is named


def test_a_draft_parent_whose_steps_go_on_reads_no_branch_history(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plan_waits
    from plans import planning_feedback
    from test_plan_parent import design_wait

    def unread(*_: object) -> set[Path]:
        raise AssertionError("the branch history was read")

    monkeypatch.setattr(plan_waits, "inherited", unread)
    design_wait(repository, plan_document())
    notice, unfinished = planning_feedback(repository, set())
    assert not unfinished and "its steps that show no screen go on" in notice


def held_stop(
    repository: Path, *, check_first: bool, deleted: bool = False, queued: bool = False
) -> list[JsonObject]:
    import fcntl

    import process_group

    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    work, lock = repository / "src/work.py", repository / ".git/hard-eng-check.lock"
    work.parent.mkdir()
    (work.parent / "keep.py").write_text("kept = 1\n")
    if deleted:
        work.write_text("value = 0\n")
    commit(repository, "the base")
    payload: JsonObject = {"session_id": "busy"}
    assert agent_hooks.record_session(repository, payload)
    if deleted:
        work.unlink()
    else:
        work.write_text("value = 1\n")
    with lock.open("w") as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        edited = (work.parent if deleted else work).stat().st_ctime_ns
        moment = edited + (-1 if check_first else 1) * 10**9
        os.utime(lock, ns=(moment, moment))
        if queued:
            with process_group.check_lock_file(repository) as (_, busy):
                assert busy
        return [agent_hooks.completion(repository, payload) for _ in range(2)]


@pytest.mark.parametrize(
    ("check_first", "deleted", "queued"),
    [
        (False, False, False),
        (True, False, False),
        (False, True, False),
        (True, True, False),
        (True, False, True),
    ],
    ids=[
        "after-edit",
        "before-edit",
        "after-delete",
        "before-delete",
        "before-edit-with-a-newer-check-queued",
    ],
)
def test_a_stop_passes_while_a_check_that_started_after_the_last_edit_holds_the_lock(
    repository: Path, check_first: bool, deleted: bool, queued: bool
) -> None:
    responses = held_stop(
        repository, check_first=check_first, deleted=deleted, queued=queued
    )
    for response in responses:
        assert ("decision" in response) is check_first, response
        if not check_first:
            assert "started after your last edit" in str(response["systemMessage"])


@pytest.mark.parametrize(
    "check_first", [True, False], ids=["before-edit", "after-edit"]
)
def test_a_held_lock_stop_loads_no_plan_waits(
    repository: Path, monkeypatch: pytest.MonkeyPatch, check_first: bool
) -> None:
    import sys

    monkeypatch.delitem(sys.modules, "plan_waits", raising=False)
    responses = held_stop(repository, check_first=check_first)
    assert ("decision" in responses[0]) is check_first, responses[0]
    assert "plan_waits" not in sys.modules


@pytest.mark.parametrize(
    "check_first", [True, False], ids=["before-edit", "after-edit"]
)
def test_a_held_lock_stop_imports_nothing_new_after_it_finds_the_lock_held(
    repository: Path, monkeypatch: pytest.MonkeyPatch, check_first: bool
) -> None:
    import builtins

    import process_group

    seen: list[list[str]] = [[]]
    real_import, real_lock = builtins.__import__, process_group.lock_and_pass

    def counted(
        name: str,
        names: Mapping[str, object] | None = None,
        local: Mapping[str, object] | None = None,
        wanted: Sequence[str] = (),
        level: int = 0,
    ) -> ModuleType:
        seen[-1].append(name)
        return real_import(name, names, local, wanted, level)

    def found(root: Path) -> tuple[bool, tuple[str, str, int] | None, str]:
        seen.append([])
        return real_lock(root)

    monkeypatch.setattr(builtins, "__import__", counted)
    monkeypatch.setattr(process_group, "lock_and_pass", found)
    held_stop(repository, check_first=check_first)
    before, *after = seen
    assert {name for names in after for name in names} <= set(before)
