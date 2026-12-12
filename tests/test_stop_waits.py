"""A Stop judges a plan that waits on an outside fix, or that the branch took unchanged from its start, at that plan's own stage, and passes while a check newer than the last edit holds the lock."""

import os
from pathlib import Path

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
    repository: Path, plan: str, *, helper: bool, edit_plan: bool = False
) -> JsonObject:
    """A branch adds the plan; a helper branch made from it, or the branch itself, then changes 200 code lines."""
    install_native_hooks(repository, "")
    (repository / ".git/info/exclude").write_text(".hard-eng/\n__pycache__/\n")
    (repository / "a.py").write_text("value = 0\n")
    commit(repository, "the base")
    add_origin(repository)
    git(repository, "fetch", "-q", "origin")
    git(repository, "switch", "-qc", "parent")
    (repository / "PLAN.md").write_text(plan)
    commit(repository, "the parent plan")
    if helper:
        git(repository, "switch", "-qc", "helper")
    payload: JsonObject = {"session_id": "helper" if helper else "parent"}
    assert agent_hooks.record_session(repository, payload)
    (repository / "b.py").write_text("".join(f"value_{n} = {n}\n" for n in range(200)))
    if edit_plan:
        (repository / "PLAN.md").write_text(plan + "\nA helper note.\n")
    return agent_hooks.completion(repository, payload, "claude")


@pytest.mark.parametrize(
    ("lines", "passes"),
    [(f"{WAITING}\n", True), (f"{UNNAMED}\n", False), (f"{WAITING}\n{UNNAMED}\n", False)],
    ids=["names-an-issue", "names-none", "one-line-names-none"],
)
def test_a_ready_plan_that_waits_on_an_outside_issue_counts_as_mid_build_at_stop(
    repository: Path, lines: str, passes: bool
) -> None:
    response = stop(repository, ready(lines), helper=False)
    assert ("decision" not in response) is passes, response
    assert (REQUIRES_COMPLETE in str(response)) is not passes, response
    if passes:
        assert "build in progress" in str(response), response


@pytest.mark.parametrize(
    ("helper", "edit_plan", "passes"),
    [(True, False, True), (False, False, False), (True, True, False)],
    ids=["inherited", "own-branch", "helper-changed-it"],
)
def test_a_ready_plan_inherited_from_the_fork_point_counts_as_mid_build_at_stop(
    repository: Path, helper: bool, edit_plan: bool, passes: bool
) -> None:
    response = stop(repository, ready(), helper=helper, edit_plan=edit_plan)
    assert ("decision" not in response) is passes, response
    assert (REQUIRES_COMPLETE in str(response)) is not passes, response


@pytest.mark.parametrize(
    ("helper", "passes"), [(True, True), (False, False)], ids=["inherited", "own"]
)
def test_a_draft_plan_inherited_from_the_fork_point_is_judged_at_draft_at_stop(
    repository: Path, helper: bool, passes: bool
) -> None:
    plan = draft_plan(plan_document(), "Clarification", "Who signs off the export?")
    response = stop(repository, plan, helper=helper)
    assert ("decision" not in response) is passes, response
    assert ("plan is Draft" in str(response)) is not passes, response


def test_a_stop_whose_plans_are_mid_build_reads_no_reflog(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import challenge
    import plan_waits

    def unread(*_: object) -> list[tuple[str, bool]]:
        raise AssertionError("the reflog was read")

    monkeypatch.setattr(challenge, "branch_reflog", unread)
    pending = ready().replace(
        "## Verification\nResult: Passed", "## Verification\nResult: Pending"
    )
    (repository / "PLAN.md").write_text(pending)
    assert plan_waits.stop_stage(repository, set()) == "Ready"


def held_stop(repository: Path, *, check_first: bool) -> list[JsonObject]:
    import fcntl

    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    payload: JsonObject = {"session_id": "busy"}
    assert agent_hooks.record_session(repository, payload)
    work, lock = repository / "work.py", repository / ".git/hard-eng-check.lock"
    work.write_text("value = 1\n")
    with lock.open("w") as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        edited = work.stat().st_mtime_ns
        moment = edited + (-1 if check_first else 1) * 10**9
        os.utime(lock, ns=(moment, moment))
        return [agent_hooks.completion(repository, payload) for _ in range(2)]


@pytest.mark.parametrize("check_first", [False, True], ids=["after-edit", "before-edit"])
def test_a_stop_passes_while_a_check_that_started_after_the_last_edit_holds_the_lock(
    repository: Path, check_first: bool
) -> None:
    for response in held_stop(repository, check_first=check_first):
        assert ("decision" in response) is check_first, response
        if not check_first:
            assert "started after your last edit" in str(response["systemMessage"])
