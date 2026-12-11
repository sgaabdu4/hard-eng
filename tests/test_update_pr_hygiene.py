"""The update PR holds only the update: project commits under the update commit are refused and named, and the update's own pre-push code judges its push."""

import json
import os
import re
import shlex
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from unittest.mock import DEFAULT, Mock

import pytest
import update
import update_pr
import update_runner
from conftest import add_origin, commit, default_policy, git
from test_husky_setup import husky_project
from test_update_pr import (
    BRANCH,
    PULL,
    FakeGh,
    apply_first_update,
    fix_update_branch,
    newer_release,
    other_checkout,
    publish,
    use_fake_gh,
)
from test_updates import select_release

FAILING = [{"status": "COMPLETED", "conclusion": "FAILURE"}]
NEW_PUSH_CHECK = "pre-push of the new release"
OLD_REFUSAL = "invalid hard-eng.gates.json: shipping policy has unknown or missing keys"
STEP = re.compile(r"(?m)^\d+\. [^`\n]*`([^`]+)`")


@pytest.fixture
def gh(monkeypatch: pytest.MonkeyPatch) -> FakeGh:
    return use_fake_gh(monkeypatch)


def commit_notes_and_login(target: Path) -> list[str]:
    """Two project commits on the work branch, each as `short subject`, newest first."""
    named = []
    for name, subject in (("notes", "Add the notes page"), ("login", "Fix the login")):
        (target / f"{name}.txt").write_text(f"{name}\n")
        commit(target, subject)
        named.append(f"{git(target, 'rev-parse', '--short', 'HEAD')} {subject}")
    return named[::-1]


def build_on_the_feature_tip(
    source: Path, target: Path, monkeypatch: pytest.MonkeyPatch, note: str
) -> None:
    """The update built on the work branch's tip, as when the build took that branch for the base."""
    newer_release(source, monkeypatch, note)
    real = update_runner.fetch_base

    def feature_tip(root: Path, base: str) -> str:
        real(root, base)
        return git(root, "rev-parse", "feature/work")

    with monkeypatch.context() as build:
        build.setattr(update_runner, "fetch_base", feature_tip)
        assert update_runner.apply_update(target) == 0


def feature_based_update(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, list[str]]:
    """The update commit built on two feature commits, as when the build took the feature branch's tip for the base; each project commit as `short subject`."""
    source, target, _ = feature
    named = commit_notes_and_login(target)
    build_on_the_feature_tip(source, target, monkeypatch, "first update")
    return target, named


def remote_branch(remote: Path) -> str:
    return git(remote, "for-each-ref", "--format=%(objectname)", f"refs/heads/{BRANCH}")


def test_update_pr_refuses_an_update_branch_with_project_commits_under_its_update_commit(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    target, named = feature_based_update(feature, monkeypatch)
    capsys.readouterr()
    assert publish(target, monkeypatch) == 1
    printed = capsys.readouterr().out
    assert f"{BRANCH} holds commits under its update commit" in printed
    for line in named:
        assert f"\n  {line}\n" in printed
    assert STEP.findall(printed)[-1] == update_runner.UPDATE_COMMAND
    assert remote_branch(feature[2]) == ""
    assert gh.calls == []


def test_update_pr_refuses_an_update_branch_built_on_a_feature_branch_that_took_its_own_update(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    source, target, remote = feature
    gates = target / "hard-eng.gates.json"
    gates.write_text(
        json.dumps({**json.loads(gates.read_text()), "shipping": default_policy()})
    )
    commit(target, "Add the shipping policy")
    git(target, "push", "-q", "--no-verify", "origin", "HEAD:main")
    git(target, "fetch", "-q", "origin")
    apply_first_update(feature, monkeypatch)
    git(target, "merge", "-q", "--ff-only", BRANCH)
    git(target, "branch", "-D", BRANCH)
    named = commit_notes_and_login(target)
    git(target, "push", "-q", "--no-verify", "origin", "feature/work")
    build_on_the_feature_tip(source, target, monkeypatch, "second update")
    git(target, "branch", "-f", "main", "origin/main")
    based_on_main = target.parent / "main-checkout"
    git(target, "worktree", "add", "-q", str(based_on_main), "main")
    capsys.readouterr()
    assert publish(based_on_main, monkeypatch) == 1
    printed = capsys.readouterr().out
    assert f"{BRANCH} holds commits under its update commit" in printed
    for line in named:
        assert f"\n  {line}\n" in printed
    assert remote_branch(remote) == ""
    assert gh.calls == []


def test_update_pr_no_merge_from_a_detached_base_checkout_names_the_project_commits_on_origin(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    target, named = feature_based_update(feature, monkeypatch)
    git(target, "push", "-q", "--no-verify", "origin", BRANCH)
    pushed = remote_branch(feature[2])
    git(target, "switch", "-q", "--detach", "origin/main")
    git(target, "branch", "-D", BRANCH)
    capsys.readouterr()
    assert publish(target, monkeypatch, merge=False) == 1
    printed = capsys.readouterr().out
    assert f"origin/{BRANCH} holds commits under its update commit" in printed
    for line in named:
        assert f"\n  {line}\n" in printed
    *commands, last = STEP.findall(printed)
    assert last == update_runner.UPDATE_COMMAND
    assert commands[-1] == f"git push origin --delete {BRANCH}"
    assert remote_branch(feature[2]) == pushed
    assert gh.calls == []


def fix_on_a_moved_base(target: Path, remote: Path) -> None:
    fix_update_branch(target)
    other = other_checkout(target, remote)
    (other / "later.txt").write_text("later\n")
    commit(other, "A later base commit")
    git(other, "push", "-q", "--no-verify", "origin", "main")


def merge_the_moved_base(target: Path, remote: Path) -> None:
    fix_on_a_moved_base(target, remote)
    git(target, "fetch", "-q", "origin", "main")
    git(target.parent / "fixing", "merge", "-q", "--no-edit", "origin/main")


CHANGES: list[Callable[[Path, Path], object]] = [
    lambda target, remote: None,
    lambda target, remote: fix_update_branch(target),
    fix_on_a_moved_base,
    merge_the_moved_base,
]


@pytest.mark.parametrize(
    "change", CHANGES, ids=["pure", "fix", "fix-on-moved-base", "base-merged"]
)
def test_update_pr_still_publishes_an_update_branch_with_only_generated_commits_under_its_fixes(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    change: Callable[[Path, Path], object],
) -> None:
    target = apply_first_update(feature, monkeypatch)
    change(target, feature[2])
    assert publish(target, monkeypatch) == 0
    assert remote_branch(feature[2]) == git(target, "rev-parse", BRANCH)


def test_the_printed_steps_turn_a_pushed_bad_update_branch_into_a_published_pure_update(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    remote = feature[2]
    gates = feature[1] / "hard-eng.gates.json"
    shipped = {**json.loads(gates.read_text()), "shipping": default_policy()}
    gates.write_text(json.dumps(shipped))
    commit(feature[1], "Add the shipping policy")
    git(feature[1], "push", "-q", "--no-verify", "origin", "HEAD:main")
    target, named = feature_based_update(feature, monkeypatch)
    fixing = target.parent / "fix ing"
    git(target, "worktree", "add", "-q", str(fixing), BRANCH)
    (fixing / "fix.txt").write_text("fix\n")
    fixes = [commit(fixing, "fix the update")]
    git(target, "push", "-q", "--no-verify", "origin", BRANCH)
    other = other_checkout(target, remote)
    git(other, "switch", "-q", BRANCH)
    (other / "origin.txt").write_text("origin\n")
    fixes.append(commit(other, "fix that only origin holds"))
    git(other, "push", "-q", "--no-verify", "origin", BRANCH)
    (fixing / "local.txt").write_text("local\n")
    fixes.append(commit(fixing, "fix that only this checkout holds"))
    gh.pulls = [
        {
            "url": PULL,
            "title": "Update Hard Eng",
            "statusCheckRollup": FAILING,
            "isCrossRepository": False,
        }
    ]
    capsys.readouterr()
    assert publish(target, monkeypatch) == 1
    printed = capsys.readouterr().out
    for fix in fixes[::2]:
        assert f"\n  {git(target, 'log', '-1', '--format=%h %s', fix)}\n" in printed
    *commands, last = STEP.findall(printed)
    assert last == update_runner.UPDATE_COMMAND
    assert os.access(target / ".git/hooks/pre-push", os.X_OK)
    for command in commands:
        subprocess.run(shlex.split(command), cwd=target, check=True)
        if "--delete" in command:
            gh.pulls = []
    assert publish(target, monkeypatch) == 0
    base = git(target, "rev-parse", "origin/main")
    assert git(target, "rev-list", "--count", f"{base}..{BRANCH}") == "1"
    assert git(target, "rev-parse", f"{BRANCH}^") == base
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH)
    for kept in [*fixes, *(line.split()[0] for line in named)]:
        assert git(target, "branch", "--contains", kept, "--list", "hard-eng-update-*")


@pytest.mark.parametrize("forge", ["github", "gitlab"])
@pytest.mark.parametrize("bad", [True, False], ids=["project-commits", "pure"])
def test_a_failing_update_pr_with_project_commits_names_them_as_the_cause(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    forge: str,
    bad: bool,
) -> None:
    import forge as forges
    import gitlab_tools

    named: list[str] = []
    if bad:
        target, named = feature_based_update(feature, monkeypatch)
    else:
        target = apply_first_update(feature, monkeypatch)
    git(target, "push", "-q", "--no-verify", "origin", BRANCH)
    gh.pulls = [{"url": PULL, "statusCheckRollup": FAILING, "isCrossRepository": False}]
    if forge == "gitlab":
        monkeypatch.setattr(forges, "detect_forge", Mock(return_value="gitlab"))
        monkeypatch.setattr(
            gitlab_tools, "gitlab_open_mr", Mock(return_value={"web_url": PULL})
        )
        monkeypatch.setattr(
            gitlab_tools, "gitlab_mr_check_state", Mock(return_value="failing")
        )
    step = update_pr.next_step(target)
    assert f"The Hard Eng update PR {PULL} is failing" in step
    for line in named:
        assert f"\n  {line}\n" in step
    assert ("Fix its checks" in step) is not bad


def stub_pre_push(checkout: Path, line: str, code: int) -> None:
    """A pre-push of this checkout's own Hard Eng that prints one line and exits with the code, so a test sees which code judged a push."""
    entry = checkout / ".hooks/hard-eng.py"
    text = entry.read_text()
    stub = f'if sys.argv[1:2] == ["pre-push"]:\n    print({line!r}, flush=True)\n    sys.exit({code})\n'
    entry.write_text(text.replace("import sys\n", f"import sys\n{stub}", 1))


def new_release_with_its_push_check(
    source: Path, target: Path, monkeypatch: pytest.MonkeyPatch, code: int
) -> None:
    stub_pre_push(source, NEW_PUSH_CHECK, code)
    newer_release(source, monkeypatch, "a release with its own push check")
    monkeypatch.setattr(update_runner.signal, "signal", Mock())
    assert update_runner.apply_update(target) == 0


def test_the_update_push_runs_the_updates_own_pre_push_check(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    source, target, remote = feature
    new_release_with_its_push_check(source, target, monkeypatch, 1)
    capsys.readouterr()
    assert update_pr.publish(target) == 1
    assert NEW_PUSH_CHECK in capsys.readouterr().out
    assert remote_branch(remote) == ""


def test_a_caller_whose_old_shipping_code_refuses_new_keys_still_pushes_the_update(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    source, target, remote = feature
    stub_pre_push(target, OLD_REFUSAL, 1)
    commit(target, "Older hooks on the work branch")
    new_release_with_its_push_check(source, target, monkeypatch, 0)
    capsys.readouterr()
    assert update_pr.publish(target) == 0
    printed = capsys.readouterr().out
    assert NEW_PUSH_CHECK in printed
    assert OLD_REFUSAL not in printed
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH)


def logged_hook(target: Path, name: str, log: Path) -> None:
    hook = target / ".git/hooks" / name
    real = hook.rename(hook.with_name(f"{name}.real"))
    place = f"pwd -P >> {shlex.quote(str(log))}"
    hook.write_text(f'#!/bin/sh\n{place}\nexec {shlex.quote(str(real))} "$@"\n')
    hook.chmod(0o755)


def test_the_update_push_worktree_is_prepared_once_with_no_post_checkout_run(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    source, target, remote = feature
    new_release_with_its_push_check(source, target, monkeypatch, 0)
    checkouts, pushes = target.parent / "checkouts.log", target.parent / "pushes.log"
    logged_hook(target, "post-checkout", checkouts)
    logged_hook(target, "pre-push", pushes)
    checkouts.touch()
    assert update_pr.publish(target) == 0
    [pushed] = pushes.read_text().splitlines()
    assert pushed not in checkouts.read_text().splitlines()
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH)


@pytest.mark.parametrize(
    "relative", [False, True], ids=["absolute", "relative-untracked"]
)
def test_a_hook_that_only_the_caller_finds_judges_the_update_push_with_the_updates_own_code(
    feature: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    relative: bool,
) -> None:
    source, target, remote = feature
    stub_pre_push(target, OLD_REFUSAL, 1)
    commit(target, "Older hooks on the work branch")
    new_release_with_its_push_check(source, target, monkeypatch, 0)
    git(target, "config", "extensions.worktreeConfig", "true")
    linked = target.parent / "linked"
    git(target, "worktree", "add", "-q", "--detach", str(linked), "HEAD")
    own = linked / ".own-hooks"
    own.mkdir()
    python = shlex.quote(sys.executable)
    (own / "pre-push").write_text(
        f'#!/bin/sh\nexec {python} .hooks/hard-eng.py pre-push "$@"\n'
    )
    (own / "pre-push").chmod(0o755)
    path = ".own-hooks" if relative else str(own)
    git(linked, "config", "--worktree", "core.hooksPath", path)
    (target / ".git/hooks/pre-push").unlink()
    capsys.readouterr()
    assert update_pr.publish(linked) == 0
    printed = capsys.readouterr().out
    assert NEW_PUSH_CHECK in printed
    assert OLD_REFUSAL not in printed
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH)


def test_a_husky_projects_update_push_from_a_fresh_worktree_runs_the_hook(
    release: tuple[Path, Path, str],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    source, target, _ = release
    shim, _ = husky_project(target)
    shim.chmod(0o755)
    select_release(source, monkeypatch)
    update.update(target)
    if git(target, "status", "--porcelain"):
        commit(target, "Husky launcher")
    assert (target / ".husky/pre-push").is_file()
    remote = add_origin(target)
    git(target, "switch", "-qc", "feature/work")
    new_release_with_its_push_check(source, target, monkeypatch, 1)
    capsys.readouterr()
    assert update_pr.publish(target) == 1
    assert NEW_PUSH_CHECK in capsys.readouterr().out
    assert remote_branch(remote) == ""


def test_the_update_is_built_on_the_base_tip_when_another_fetch_runs_in_the_checkout(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, remote = feature
    (target / "notes.txt").write_text("notes\n")
    commit(target, "Add the notes page")
    git(target, "push", "-q", "--no-verify", "-u", "origin", "feature/work")
    newer_release(source, monkeypatch, "first update")
    real = subprocess.run

    def another_fetch_after_the_base_fetch(
        command: list[str], *_: object, **options: object
    ) -> object:
        if command[:2] != ["git", "fetch"] or not command[-1].endswith("main"):
            return DEFAULT
        place = str(options["cwd"])
        done = real(command, cwd=place, check=True)
        real(["git", "fetch", "--quiet", "origin"], cwd=place, check=True)
        return done

    monkeypatch.setattr(
        subprocess,
        "run",
        Mock(wraps=real, side_effect=another_fetch_after_the_base_fetch),
    )
    base = git(remote, "rev-parse", "main")
    assert update_runner.fetch_base(target, "main") == base
    assert update_runner.apply_update(target) == 0
    assert git(target, "rev-parse", f"{BRANCH}^") == base
