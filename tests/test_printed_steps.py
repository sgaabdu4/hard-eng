"""The steps that a failed update push prints for the project's own checks: a test does the named steps and nothing else, and the next update push then passes the check that refused the first one."""

import json
import os
import re
import shutil
import subprocess
from pathlib import Path
from unittest import mock

import debt
import forge
import gitlab_tools
import pytest
import update
import update_pr
import update_runner
from conftest import commit, git
from gate_config import BASE_FIRST
from hook_chain import SETUP_COMMAND
from test_debt_fix_place import (
    ADOPT,
    FAULTS,
    change_the_record,
)
from test_debt_hop import rule_blocks, todos
from test_update_pr import BRANCH, PULL, FakeGh
from test_update_pr_hygiene import (
    FAILING,
    NEW_PUSH_CHECK,
    PUSH_CODE,
    built,
    gh,
    remote_branch,
    world,
)

__all__ = ["built", "gh", "world"]

AGAIN = f"After it merges, run `{update_runner.UPDATE_COMMAND}` again."
NO_RECORD = (
    "main holds no hard-eng.debt.json yet, so the first record refuses most fixes "
    "beside the update (only `environments/*.json` fixes for HE-ENV-CONFIG and their "
    f"plan may be committed on {BRANCH}): fix other checks on main, in a separate pull "
    f"request. {BASE_FIRST} {AGAIN}"
)
MARKED = f"Fix its checks on main, in a separate pull request. {BASE_FIRST} {AGAIN}"
COUNTED = (
    f"Fix its checks on branch {BRANCH} only with clean non-schema "
    "`environments/*.json` fixes for HE-ENV-CONFIG and their plan, which stay uncounted "
    "in hard-eng.debt.json: commit them {where}, then run "
    f"`{update_runner.UPDATE_COMMAND}` from that worktree to push them. Fix other checks "
    f"on main first, in a separate pull request. In that pull request, also {ADOPT} and "
    "commit its changes. If HE-DEBT-SHRINK-ONLY still refuses that pull request, do the step "
    "that the refusal names. After the pull request merges, run "
    f"`{update_runner.UPDATE_COMMAND}` again."
)
REPAIR = (
    f"{BRANCH} holds a repair of the Hard Eng install. Do not commit the fix there: make "
    "a new branch from main and fix the failing checks on it. {adopt}Open a {request} into "
    "main. {refused}After that {request} merges, {rename}run setup again in the root folder "
    f'of this project: `{SETUP_COMMAND}`. If setup prints "ready on {BRANCH}", run '
    f"`{update_runner.UPDATE_COMMAND}` again. If setup prints "
    '"Installed files are not committed", this project refused the commit of the repair: '
    "remove the cause that the brackets name, with a {request} into main when a tracked "
    "file holds it. Do not commit the files yourself: the repair is not in this folder. Then run setup again. If setup prints "
    f'"{update_runner.NO_NEWER}" and not "Installed files are not committed", no repair is '
    f"needed: close the {{request}} of {BRANCH} if one is open. In each other case, do the "
    "step that setup names, then run setup again."
)
REPAIR_ADOPT = f"Then {ADOPT} on that branch and commit what it changes. "
REPAIR_REFUSED = "If HE-DEBT-SHRINK-ONLY fails on that {request}, do the step that its message names. "
REPAIR_RENAME = (
    f"rename {BRANCH}, because it also holds commits that are not part of the repair; "
    f"they stay on the new name: `git branch -m {BRANCH} <name>`. Then "
)
FIX_ROWS = {
    "no record": NO_RECORD,
    "a mark": MARKED,
    "a share": COUNTED,
    "no share": COUNTED,
    "a waiting record": COUNTED,
}


def own_worktree(target: Path) -> str:
    folder = target.parent / f"{target.name}-hard-eng-update"
    return f"in its own worktree (`git worktree add {folder} {BRANCH}`)"


def on_base(target: Path, name: str) -> Path:
    """A worktree on a new branch from the base branch."""
    git(target, "fetch", "-q", "origin")
    place = target.parent / name
    git(target, "worktree", "add", "-q", "-b", name, str(place), "origin/main")
    return place


def merged(checkout: Path) -> None:
    git(checkout, "push", "-q", "--no-verify", "origin", "HEAD:main")
    git(checkout, "fetch", "-q", "origin")


def give_the_base(target: Path, held: str) -> None:
    base = on_base(target, "base-work")
    todos(base, 4 if held == "no share" else 30)
    commit(base, "Old findings")
    with mock.patch("plans.default_branch_point", return_value=None):
        assert debt.record(base, [], set(), {}, update=True) == 0
    path = base / debt.DEBT_FILE
    record = json.loads(path.read_text())
    if held in {"a mark", "a waiting record"}:
        branch = "develop" if held == "a mark" else "main"
        record = {"version": 1, "pending": branch, **record}
    if held == "no share":
        record["schedules"] = [{"total": 30, "prs": 0}]
    path.write_text(json.dumps(record, indent=2) + "\n")
    commit(base, "The record")
    merged(base)


def test_the_fix_steps_ask_for_no_fix_of_a_recorded_line_that_is_gone(
    built: tuple[Path, Path, Path],
) -> None:
    """The base fixed every recorded line and its record still holds them, so `adopt` alone passes the debt rule."""
    _, target, _ = built
    give_the_base(target, "a share")
    cleared = on_base(target, "cleared")
    (cleared / "src/many.py").write_text("good = 1\n")
    commit(cleared, "No old finding is left")
    merged(cleared)
    steps = update_pr.fix_steps(target, repair=False)
    assert not re.search(r"\b\d+ (of|more|lines|recorded|findings)\b", steps)

    fix = on_base(target, "fix")
    (fix / "fixed.txt").write_text("the fault is gone\n")
    assert debt.record(fix, [], set(), {}) == 0
    commit(fix, "Fix the check")
    debt.require_shrink(fix, "origin/main", full=True)


@pytest.mark.parametrize("pushed", [False, True], ids=["refused push", "failing PR"])
@pytest.mark.parametrize("held", FIX_ROWS)
def test_the_printed_fix_on_the_base_lets_the_next_update_publish(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    held: str,
    pushed: bool,
) -> None:
    _, target, remote = built
    if held != "no record":
        give_the_base(target, held)
    if pushed:
        assert update_pr.publish(target) == 0
        gh.pulls[0]["statusCheckRollup"] = FAILING
    else:
        monkeypatch.setenv(PUSH_CODE, "1")
    capsys.readouterr()
    assert update_pr.publish(target) == 1
    steps = FIX_ROWS[held].replace("{where}", own_worktree(target))
    assert steps in capsys.readouterr().out
    refused = remote_branch(remote)
    assert bool(refused) is pushed

    monkeypatch.delenv(PUSH_CODE, raising=False)
    gh.pulls = [{**pull, "statusCheckRollup": list[object]()} for pull in gh.pulls]
    publishes_with(fix_the_base(target, held), target, remote, refused)


def publishes_with(fixed: str, target: Path, remote: Path, refused: str) -> None:
    """The branch goes out on a base that holds the fix, in place of the refused one."""
    assert update_pr.publish(target) == 0
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH) != refused
    assert fixed in git(remote, "rev-list", BRANCH).split()


def fix_the_base(target: Path, held: str) -> str:
    """The printed steps for a fix on the base: `adopt` where a record counts it, then the step of the refusal; the debt rule accepts the fix, and the base takes it."""
    fix = on_base(target, "fix")
    (fix / "fixed.txt").write_text("the fault is gone\n")
    commit(fix, "Fix the check")
    if held not in {"no record", "a mark"}:
        assert debt.record(fix, [], set(), {}) == 0
        commit(fix, "The record")
    if held == "a share":
        with pytest.raises(ValueError, match="Fix 3 more recorded findings, then run"):
            debt.require_shrink(fix, "origin/main", full=True)
        todos(fix, 27)
        assert debt.record(fix, [], set(), {}) == 0
        commit(fix, "The step of the refusal")
    debt.require_shrink(fix, "origin/main", full=True)
    assert rule_blocks(fix, "origin/main") == []
    merged(fix)
    return git(fix, "rev-parse", "HEAD")


def repair_words(
    held: str, request: str = "pull request", *, alone: bool = False
) -> str:
    counted = held not in {"no record", "a mark"}
    return REPAIR.format(
        adopt=REPAIR_ADOPT if counted else "",
        refused=REPAIR_REFUSED.format(request=request) if counted else "",
        rename=REPAIR_RENAME if alone else "",
        request=request,
    )


VERIFIED_IS_HEAD = """


def latest_verified(previous: str) -> str | None:
    here = str(Path(__file__).resolve().parents[1])
    found = subprocess.check_output(["git", "-C", here, "rev-parse", "HEAD"], text=True)
    return None if found.strip() == previous else found.strip()
"""


@pytest.fixture
def repairable(
    built: tuple[Path, Path, Path], tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, Path]:
    """A project whose base holds the newest release and no debt record; the published setup command runs here and finds that release."""
    world_source, target, remote = built
    source = tmp_path / "source"
    shutil.copytree(world_source, source, symlinks=True)
    module = source / ".hooks/update.py"
    module.write_text(module.read_text() + VERIFIED_IS_HEAD)
    revision = commit(source, "The newest release")
    git(source, "branch", "-M", "main")
    monkeypatch.setenv("GIT_CONFIG_KEY_0", f"url.{source.as_uri()}.insteadOf")
    monkeypatch.setattr(update, "latest_verified", mock.Mock(return_value=revision))
    assert update_runner.apply_update(target) == 0
    landing = target.parent / "landing"
    git(target, "worktree", "add", "-q", "--detach", str(landing), BRANCH)
    git(landing, "rm", "-q", "--ignore-unmatch", debt.DEBT_FILE)
    (landing / "appwrite.config.json").write_text("{}\n")
    commit(landing, "Take the update and add a backend")
    merged(landing)
    git(target, "branch", "-D", BRANCH)
    git(target, "merge", "-q", "--ff-only", "origin/main")
    monkeypatch.setattr(update, "latest_verified", mock.Mock(return_value=None))
    tools = tmp_path / "bin"
    tools.mkdir()
    curl = tools / "curl"
    curl.write_text(f"#!/bin/sh\ncat {source}/setup.sh\n")
    curl.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tools}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.setenv("UV_OFFLINE", "1")
    return target, remote


def run_the_printed_setup(target: Path, printed: str) -> str:
    (command,) = re.findall(r"`(curl [^`]+)`", printed)
    done = subprocess.run(
        ["bash", "-c", command], cwd=target, capture_output=True, text=True, check=False
    )
    assert done.returncode == 0, done.stderr
    return done.stdout


class Host:
    """The pull request or merge request of the update branch, and the state of its checks."""

    def __init__(self, gh: FakeGh, name: str, monkeypatch: pytest.MonkeyPatch) -> None:
        self.gh = gh
        self.gitlab = name == "gitlab"
        self.state = "pending"
        self.opened = 0
        if self.gitlab:
            for owner, call, answer in (
                (forge, "detect_forge", mock.Mock(return_value="gitlab")),
                (gitlab_tools, "gitlab_open_mr", self.request),
                (gitlab_tools, "gitlab_create_or_update_mr", self.create),
                (gitlab_tools, "gitlab_mr_check_state", self.check_state),
            ):
                monkeypatch.setattr(owner, call, answer)

    def request(self, *_: object) -> dict[str, object] | None:
        return {"web_url": PULL} if self.opened else None

    def check_state(self, *_: object) -> str:
        return self.state

    def create(self, root: Path, *_: str) -> tuple[str, dict[str, object]]:
        self.opened += 1
        return PULL, {"web_url": PULL, "sha": git(root, "rev-parse", BRANCH)}

    def checks(self, state: str) -> None:
        self.state = state
        rows = FAILING if state == "failing" else list[object]()
        self.gh.pulls = [{**pull, "statusCheckRollup": rows} for pull in self.gh.pulls]


REPAIRS = [
    ("no record", False, "github"),
    ("a mark", True, "gitlab"),
    ("a share", True, "github"),
    ("no share", False, "gitlab"),
    ("a waiting record", False, "github"),
]


@pytest.mark.parametrize(("held", "pushed", "host"), REPAIRS)
def test_the_printed_steps_of_a_failing_repair_let_it_publish(
    repairable: tuple[Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    held: str,
    pushed: bool,
    host: str,
) -> None:
    """A refused push or a failing request prints the steps; each one runs as printed, and the check accepts the fix and then the repair."""
    target, remote = repairable
    if held != "no record":
        give_the_base(target, held)
    forge_host = Host(gh, host, monkeypatch)
    assert "ready on" in update_runner.locked_update(target, repair=True)
    if pushed:
        assert update_pr.publish(target) == 0
        forge_host.checks("failing")
    else:
        monkeypatch.setenv(PUSH_CODE, "1")
    capsys.readouterr()
    assert update_pr.publish(target) == 1
    printed = capsys.readouterr().out
    request = "merge request" if host == "gitlab" else "pull request"
    assert repair_words(held, request) in printed
    refused = remote_branch(remote)
    assert bool(refused) is pushed

    monkeypatch.delenv(PUSH_CODE, raising=False)
    forge_host.checks("pending")
    fixed = fix_the_base(target, held)
    assert "ready on" in run_the_printed_setup(target, printed)
    publishes_with(fixed, target, remote, refused)
    repair = target.parent / "repair"
    git(target, "worktree", "add", "-q", "--detach", str(repair), BRANCH)
    monkeypatch.setattr(update, "verified_revision", mock.Mock(return_value=True))
    assert update.check_scaffold_update(repair, git(repair, "rev-parse", "HEAD^"))


def test_the_printed_steps_end_for_a_repair_that_the_base_no_longer_needs(
    repairable: tuple[Path, Path], gh: FakeGh, capsys: pytest.CaptureFixture[str]
) -> None:
    target, _ = repairable
    assert "ready on" in update_runner.locked_update(target, repair=True)
    assert update_pr.publish(target) == 0
    gh.pulls = [{**pull, "statusCheckRollup": FAILING} for pull in gh.pulls]
    capsys.readouterr()
    assert update_pr.publish(target) == 1
    printed = capsys.readouterr().out
    fix = on_base(target, "fix")
    git(fix, "rm", "-q", "appwrite.config.json")
    commit(fix, "Remove the backend")
    merged(fix)
    assert "ready on" not in run_the_printed_setup(target, printed)
    gh.pulls = []
    before = len(gh.verbs())
    assert update_pr.publish(target) == 0
    assert "pr create" not in gh.verbs()[before:]


@pytest.mark.parametrize("held", FIX_ROWS)
def test_the_fix_steps_of_a_repair_name_a_fix_on_the_base_alone(
    built: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch, held: str
) -> None:
    """A repair brings no other release, so the debt rule counts each fix beside it."""
    _, target, _ = built
    if held != "no record":
        give_the_base(target, held)
    git(target, "update-ref", f"refs/remotes/origin/{BRANCH}", "origin/main")
    assert update_pr.fix_steps(target) == repair_words(held)
    assert update_pr.fix_steps(target, repair=True) == repair_words(held)
    monkeypatch.setattr(forge, "detect_forge", mock.Mock(return_value="gitlab"))
    assert update_pr.fix_steps(target) == repair_words(held, "merge request")


@pytest.mark.parametrize("here", ["no branch", "the new release"])
def test_the_next_step_of_a_failing_repair_pull_request_names_a_fix_on_the_base(
    built: tuple[Path, Path, Path], gh: FakeGh, here: str
) -> None:
    """The pull request holds the branch on origin, and this clone has no update branch or another one."""
    _, target, _ = built
    git(
        target,
        "push",
        "-q",
        "--no-verify",
        "origin",
        f"+origin/main:refs/heads/{BRANCH}",
    )
    if here == "no branch":
        git(target, "branch", "-D", BRANCH)
    gh.shown_head = git(target, "rev-parse", "origin/main")
    pull = {"url": "https://example.com/pull/7", "title": update_pr.REPAIR_TITLE}
    gh.pulls = [{**pull, "statusCheckRollup": FAILING, "isCrossRepository": False}]
    assert repair_words("no record") in update_pr.next_step(target)


@pytest.mark.parametrize("held", ["no record", "a share"])
@pytest.mark.parametrize("fault", FAULTS)
def test_a_record_that_is_made_again_goes_out_with_update_pr(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    capsys: pytest.CaptureFixture[str],
    fault: str,
    held: str,
) -> None:
    """After `adopt --update` and its commit, `update-pr` pushes the record, and the hook runs the update's own check."""
    _, target, remote = built
    if held == "no record":
        base = on_base(target, "base-work")
        todos(base, 2)
        commit(base, "Old findings")
        merged(base)
    else:
        give_the_base(target, held)
    assert update_runner.apply_update(target) == 0
    assert update_pr.publish(target) == 0
    work = target.parent / "record"
    git(target, "worktree", "add", "-q", str(work), BRANCH)
    path = work / debt.DEBT_FILE
    kept = path.read_text()
    change_the_record(work, fault)
    commit(work, "A changed record")
    git(work, "push", "-q", "--no-verify", "origin", BRANCH)

    assert update_pr.scan_update(work, BRANCH)
    assert path.read_text() == kept
    tip = commit(work, "The record")
    capsys.readouterr()
    assert update_pr.publish(work) == 0
    assert f"{NEW_PUSH_CHECK} with refs" in capsys.readouterr().out
    assert remote_branch(remote) == tip
