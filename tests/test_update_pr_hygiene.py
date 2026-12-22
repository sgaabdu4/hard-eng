"""The update PR holds only the update: project commits under the update commit are refused and named, and the update's own pre-push code judges its push."""

import json
import os
import re
import shlex
import shutil
import subprocess
import sys
from collections.abc import Callable, Iterator
from pathlib import Path
from typing import NamedTuple
from unittest.mock import DEFAULT, Mock

import pytest
import source_trees
import update
import update_notices
import update_pr
import update_runner
from conftest import add_origin, commit, default_policy, git, init
from hook_chain import SETUP_COMMAND, restore_note
from hook_launchers import LAUNCHERS, SHELL_LAUNCHER
from test_husky_setup import husky_project
from test_update_pr import (
    BRANCH,
    PULL,
    FakeGh,
    fix_update_branch,
    newer_release,
    other_checkout,
    publish,
    use_fake_gh,
)
from test_updates import fixed_revision, select_release

FAILING = [{"name": "hard-eng", "status": "COMPLETED", "conclusion": "FAILURE"}]
NEW_PUSH_CHECK = "pre-push of the new release"
OLD_REFUSAL = "invalid hard-eng.gates.json: shipping policy has unknown or missing keys"
PUSH_CODE = "HARD_ENG_TEST_PUSH_CODE"
STEP = re.compile(r"(?m)^\d+\. [^`\n]*`([^`]+)`")


@pytest.fixture
def gh(monkeypatch: pytest.MonkeyPatch) -> FakeGh:
    return use_fake_gh(monkeypatch)


class World(NamedTuple):
    source: Path
    target: Path
    remote: Path
    revision: str


def stub_pre_push(checkout: Path, line: str, code: str) -> None:
    """A pre-push of this checkout's own Hard Eng that prints one line and exits with the code expression, so a test sees which code judged a push."""
    entry = checkout / ".hooks/hard-eng.py"
    text = entry.read_text()
    stub = f'import os\nif sys.argv[1:2] == ["pre-push"]:\n    print({line!r}, "with refs", sys.stdin.read(), flush=True)\n    sys.exit({code})\n'
    entry.write_text(text.replace("import sys\n", f"import sys\n{stub}", 1))


@pytest.fixture(scope="module")
def world(
    tmp_path_factory: pytest.TempPathFactory, release_template: tuple[Path, str]
) -> World:
    """One installed project on a work branch, with the first update built and a new release whose pre-push exits as the environment says, built once for the module; each test gets its own copy."""
    root = tmp_path_factory.mktemp("world")
    source, target = root / "source", root / "target"
    for name in ("source", "target"):
        shutil.copytree(release_template[0] / name, root / name, symlinks=True)
    with pytest.MonkeyPatch.context() as patch:
        patch.setenv("GIT_CONFIG_COUNT", "1")
        patch.setenv("GIT_CONFIG_KEY_0", f"url.{source.as_uri()}.insteadOf")
        patch.setenv("GIT_CONFIG_VALUE_0", f"https://github.com/{update.UPSTREAM}.git")
        patch.setattr(update_runner.signal, "signal", Mock())
        source_trees.forget_all()
        gates = target / "hard-eng.gates.json"
        shipped = {**json.loads(gates.read_text()), "shipping": default_policy()}
        gates.write_text(json.dumps(shipped))
        commit(target, "Add the shipping policy")
        remote = add_origin(target)
        git(target, "switch", "-qc", "feature/work")
        stub_pre_push(
            source, NEW_PUSH_CHECK, f'int(os.environ.get("{PUSH_CODE}", "0"))'
        )
        revision = newer_release(source, patch, "first update")
        assert update_runner.apply_update(target) == 0
        source_trees.forget_all()
    return World(source, target, remote, revision)


@pytest.fixture
def built(
    world: World, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Iterator[tuple[Path, Path, Path]]:
    """A copy of the world: the shared source, the work checkout with its update branch built, and its origin."""
    target, remote = tmp_path / "target", tmp_path / "origin.git"
    shutil.copytree(world.target, target, symlinks=True)
    shutil.copytree(world.remote, remote, symlinks=True)
    git(target, "remote", "set-url", "origin", str(remote))
    monkeypatch.setenv("GIT_CONFIG_COUNT", "1")
    monkeypatch.setenv("GIT_CONFIG_KEY_0", f"url.{world.source.as_uri()}.insteadOf")
    monkeypatch.setenv(
        "GIT_CONFIG_VALUE_0", f"https://github.com/{update.UPSTREAM}.git"
    )
    monkeypatch.setattr(update, "latest_verified", fixed_revision(world.revision))
    monkeypatch.setattr(update_runner.signal, "signal", Mock())
    source_trees.forget_all()
    yield world.source, target, remote
    source_trees.forget_all()


def commit_notes_and_login(target: Path) -> list[str]:
    """Two project commits on the work branch, each as `short subject`, newest first."""
    named = []
    for name, subject in (("notes", "Add the notes page"), ("login", "Fix the login")):
        (target / f"{name}.txt").write_text(f"{name}\n")
        commit(target, subject)
        named.append(f"{git(target, 'rev-parse', '--short', 'HEAD')} {subject}")
    return named[::-1]


def moved_onto_the_feature_tip(target: Path) -> list[str]:
    """The built update commit moved onto two new project commits of the work branch, the shape that a build on the work branch's tip gives; the project commits as `short subject`, newest first."""
    named = commit_notes_and_login(target)
    git(target, "switch", "-q", "--detach", "feature/work")
    git(target, "cherry-pick", BRANCH)
    git(target, "branch", "-f", BRANCH, "HEAD")
    git(target, "switch", "-q", "feature/work")
    return named


def remote_branch(remote: Path) -> str:
    return git(remote, "for-each-ref", "--format=%(objectname)", f"refs/heads/{BRANCH}")


def test_update_pr_refuses_an_update_branch_with_project_commits_under_its_update_commit(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _, target, remote = built
    named = moved_onto_the_feature_tip(target)
    capsys.readouterr()
    assert publish(target, monkeypatch) == 1
    printed = capsys.readouterr().out
    assert f"{BRANCH} holds commits under its update commit" in printed
    for line in named:
        assert f"\n  {line}\n" in printed
    assert STEP.findall(printed)[-1] == update_runner.UPDATE_COMMAND
    assert remote_branch(remote) == ""
    assert gh.calls == []


def test_update_pr_refuses_an_update_branch_built_on_a_feature_branch_that_took_its_own_update(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _, target, remote = built
    git(target, "merge", "-q", "--ff-only", BRANCH)
    git(target, "branch", "-D", BRANCH)
    named = commit_notes_and_login(target)
    git(target, "push", "-q", "--no-verify", "origin", "feature/work")
    git(target, "switch", "-qc", BRANCH)
    marker = target / update_runner.SOURCE_FILE
    marker.write_text(marker.read_text().replace('"revision": "', '"revision": "0', 1))
    commit(target, "Update Hard Eng again")
    git(target, "switch", "-q", "feature/work")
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
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _, target, remote = built
    named = moved_onto_the_feature_tip(target)
    git(target, "push", "-q", "--no-verify", "origin", BRANCH)
    pushed = remote_branch(remote)
    git(target, "switch", "-q", "--detach", "origin/main")
    git(target, "branch", "-D", BRANCH)
    capsys.readouterr()
    assert publish(target, monkeypatch, merge=False) == 1
    printed = capsys.readouterr().out
    shown = "; ".join(f"{line[:7]}{line[line.index(' ') :]}" for line in named)
    assert f"2 commits that sit on no other branch: {shown}." in printed
    assert f"`git branch <name> origin/{BRANCH}`" in printed
    assert remote_branch(remote) == pushed
    assert gh.calls == []


def fixes_on_origin(target: Path, remote: Path, count: int) -> tuple[Path, list[str]]:
    """The built update branch on origin with `count` fix commits that another clone pushed; that clone and the fixes, newest first."""
    git(target, "push", "-q", "--no-verify", "origin", BRANCH)
    other = other_checkout(target, remote)
    git(other, "switch", "-q", BRANCH)
    fixes = []
    for number in range(count):
        (other / f"fix-{number}.txt").write_text("fix\n")
        fixes.append(commit(other, f"Fix {number} on origin"))
    git(other, "push", "-q", "--no-verify", "origin", BRANCH)
    return other, fixes[::-1]


@pytest.mark.parametrize("elsewhere", [False, True], ids=["alone", "beside-a-branch"])
@pytest.mark.parametrize("count", [1, 4], ids=["one", "several"])
def test_the_steps_for_commits_that_origin_alone_holds_work_with_the_hook_on(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    capsys: pytest.CaptureFixture[str],
    count: int,
    elsewhere: bool,
) -> None:
    _, target, remote = built
    other, fixes = fixes_on_origin(target, remote, count)
    if elsewhere:
        git(other, "switch", "-qc", "feature/other", "origin/main")
        (other / "other.txt").write_text("other\n")
        commit(other, "Work that holds no fix")
        git(other, "push", "-q", "--no-verify", "origin", "feature/other")
    capsys.readouterr()
    assert update_pr.publish(target) == 1
    printed = capsys.readouterr().out
    assert remote_branch(remote) == fixes[0]
    assert os.access(target / ".git/hooks/pre-push", os.X_OK)
    for step in re.findall(r"`(git [^`]+)`", printed):
        git(target, *step.replace("<name>", "kept").split()[1:])
    assert git(target, "rev-list", f"--max-count={count}", "kept").split() == fixes
    assert update_pr.publish(target) == 0
    assert "The branch was not replaced" not in capsys.readouterr().out
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH)
    said = "1 commit that sits" if count == 1 else f"{count} commits that sit"
    shown = "; ".join(
        f"{fix[:7]} Fix {number} on origin"
        for number, fix in zip(range(count - 1, -1, -1), fixes[:3])
    )
    assert (
        f"origin/{BRANCH} holds {said} on no other branch: {shown}. The branch was not "
        "replaced, because commits that are not generated update commits sit on it. Keep "
        "them on their own branch in this clone: `git fetch origin`, then `git branch "
        f"<name> origin/{BRANCH}`. Then delete {BRANCH} on origin, which closes its open "
        f"pull request: `git push --force-with-lease={BRANCH}:<name> origin --delete {BRANCH}`. "
        f"Then run `{update_runner.UPDATE_COMMAND}` again.\n"
    ) in printed


def test_the_deletion_spares_a_commit_that_reached_origin_after_the_backup(
    built: tuple[Path, Path, Path], gh: FakeGh, capsys: pytest.CaptureFixture[str]
) -> None:
    _, target, remote = built
    other, _ = fixes_on_origin(target, remote, 1)
    capsys.readouterr()
    assert update_pr.publish(target) == 1
    steps = re.findall(r"`(git [^`]+)`", capsys.readouterr().out)
    *keep, delete = [step.replace("<name>", "kept").split() for step in steps]
    for step in keep:
        git(target, *step[1:])
    (other / "late.txt").write_text("late\n")
    late = commit(other, "A fix after the backup")
    git(other, "push", "-q", "--no-verify", "origin", BRANCH)
    git(target, "fetch", "-q", "origin")
    assert subprocess.run(
        delete, cwd=target, capture_output=True, check=False
    ).returncode
    assert remote_branch(remote) == late


def test_commits_that_a_branch_of_origin_holds_do_not_stop_the_update_before_a_fetch(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _, target, remote = built
    other, fixes = fixes_on_origin(target, remote, 2)
    git(other, "switch", "-qc", "feature/fixes")
    (other / "more.txt").write_text("more\n")
    holder = commit(other, "More work above the fixes")
    git(other, "push", "-q", "--no-verify", "origin", "feature/fixes")
    capsys.readouterr()
    assert update_pr.publish(target) == 0
    assert "on no other branch" not in capsys.readouterr().out
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH)
    assert git(remote, "rev-parse", "feature/fixes") == holder
    assert set(fixes) <= set(git(remote, "rev-list", "feature/fixes").split())


def test_the_deletion_that_a_repair_first_note_names_lets_the_next_update_publish(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _, target, remote = built
    _, [fix] = fixes_on_origin(target, remote, 1)
    git(target, "fetch", "-q", "origin")
    blocked = Mock(return_value=(PULL, "main", "base"))
    monkeypatch.setattr(update_notices, "_base_blocked_detail", blocked)
    note = update_notices.base_first_note(target, "a" * 40, PULL) or ""
    [save, _, delete] = re.findall(r"`(git (?:branch|push) [^`]+)`", note)
    git(target, *save.replace("<remote-backup>", "saved").split()[1:])
    git(target, "branch", "-D", BRANCH)
    assert update_runner.apply_update(target) == 0
    assert update_pr.publish(target) == 1
    assert remote_branch(remote) == fix
    command = delete.replace("<remote-backup>", "saved")
    subprocess.run(["bash", "-c", command], cwd=target, check=True)
    assert update_pr.publish(target) == 0
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH)
    assert git(target, "rev-parse", "saved") == fix


def test_a_fix_beside_the_update_goes_out_from_its_worktree_with_the_hook_on(
    built: tuple[Path, Path, Path], gh: FakeGh, capsys: pytest.CaptureFixture[str]
) -> None:
    _, target, remote = built
    fix = fix_update_branch(target)
    capsys.readouterr()
    assert update_pr.publish(target.parent / "fixing") == 0
    tip = git(target, "rev-parse", BRANCH)
    pushed = f"{NEW_PUSH_CHECK} with refs refs/heads/{BRANCH} {tip} refs/heads/{BRANCH}"
    assert pushed in capsys.readouterr().out
    assert remote_branch(remote) == tip
    assert fix in git(remote, "rev-list", BRANCH).split()


def test_the_note_names_each_commit_once_when_an_older_update_commit_sits_among_the_project_commits(
    tmp_path: Path,
) -> None:
    init(tmp_path / "project")
    listed = [
        ("-a1 First update", "First update", [update_runner.SOURCE_FILE]),
        ("-b2 Add the notes page", "Add the notes page", ["notes.txt"]),
        ("-c3 Fix the login", "Fix the login", ["login.txt"]),
        ("-d4 Second update", "Second update", [update_runner.SOURCE_FILE]),
        ("-e5 Fix the update", "Fix the update", ["fix.txt"]),
    ]
    note = update_pr.project_commit_note(tmp_path / "project", listed, BRANCH)
    assert note is not None
    for subject in ("Add the notes page", "Fix the login", "Fix the update"):
        assert note.count(subject) == 1


def bad_branch(root: Path) -> tuple[list[tuple[str, str, list[str]]], str, str]:
    """A local update branch with one project commit under its update commit: the `branch_commits` listing, then the two commits as short hashes."""
    init(root)
    (root / "notes.txt").write_text("notes\n")
    project = git(root, "rev-parse", "--short", commit(root, "Add the notes page"))
    git(root, "switch", "-qc", BRANCH)
    marker = root / update_runner.SOURCE_FILE
    marker.parent.mkdir()
    marker.write_text('{"revision": "x"}\n')
    generated = git(root, "rev-parse", "--short", commit(root, "Update Hard Eng"))
    git(root, "switch", "-q", "-")
    listed = [
        (f"-{project} Add the notes page", "Add the notes page", ["notes.txt"]),
        (
            f"-{generated} Update Hard Eng",
            "Update Hard Eng",
            [update_runner.SOURCE_FILE],
        ),
    ]
    return listed, project, generated


@pytest.mark.parametrize("held_at", ["none", "tip", "other"])
def test_the_backup_step_reuses_a_keep_branch_at_the_tip_and_numbers_one_that_points_elsewhere(
    tmp_path: Path, held_at: str
) -> None:
    keep = update_pr.KEEP_BRANCH
    listed, project, generated = bad_branch(tmp_path / "project")
    if held_at != "none":
        git(
            tmp_path / "project",
            "branch",
            keep,
            generated if held_at == "tip" else project,
        )
    note = update_pr.project_commit_note(tmp_path / "project", listed, BRANCH)
    assert note is not None
    taken = {"none": keep, "tip": None, "other": f"{keep}-2"}[held_at]
    if taken is None:
        assert f"git branch {keep}" not in note
    else:
        assert f"`git branch {taken} {generated}`" in note


def test_the_note_does_not_blame_the_checks_for_the_extra_commits(
    tmp_path: Path,
) -> None:
    listed, _, _ = bad_branch(tmp_path / "project")
    note = update_pr.project_commit_note(tmp_path / "project", listed, BRANCH)
    assert note is not None
    assert "checks fail" not in note
    assert "not a pure update" in note


def test_the_lease_and_the_note_fetch_the_update_branch_through_one_function(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "project"
    init(root)
    fetch = Mock(return_value=True)
    monkeypatch.setattr(update_pr, "fetch_update_branch", fetch)
    assert update_pr.replaceable_remote(root, "main") == ("", True)
    fetch.assert_called_once_with(root)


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
    lambda target, remote: fix_update_branch(target),
    fix_on_a_moved_base,
    merge_the_moved_base,
]


@pytest.mark.parametrize(
    "change", CHANGES, ids=["fix", "fix-on-moved-base", "base-merged"]
)
def test_update_pr_still_publishes_an_update_branch_with_only_generated_commits_under_its_fixes(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    change: Callable[[Path, Path], object],
) -> None:
    _, target, remote = built
    change(target, remote)
    assert publish(target, monkeypatch) == 0
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH)


def test_the_printed_steps_turn_a_pushed_bad_update_branch_into_a_published_pure_update(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _, target, remote = built
    named = moved_onto_the_feature_tip(target)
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


def test_the_printed_delete_refuses_a_remote_tip_that_moved_after_the_note(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _, target, remote = built
    moved_onto_the_feature_tip(target)
    git(target, "push", "-q", "--no-verify", "origin", BRANCH)
    gh.pulls = [{"url": PULL, "statusCheckRollup": FAILING, "isCrossRepository": False}]
    capsys.readouterr()
    assert publish(target, monkeypatch) == 1
    printed = capsys.readouterr().out
    delete = next(command for command in STEP.findall(printed) if "--delete" in command)
    other = other_checkout(target, remote)
    git(other, "switch", "-q", BRANCH)
    (other / "late.txt").write_text("late\n")
    late = commit(other, "fix pushed after the note")
    git(other, "push", "-q", "--no-verify", "origin", BRANCH)
    run = subprocess.run(
        shlex.split(delete), cwd=target, capture_output=True, text=True, check=False
    )
    assert run.returncode
    assert remote_branch(remote) == late


@pytest.mark.parametrize("forge", ["github", "gitlab"])
@pytest.mark.parametrize("bad", [True, False], ids=["project-commits", "pure"])
def test_a_failing_update_pr_with_project_commits_names_them_as_the_cause(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    forge: str,
    bad: bool,
) -> None:
    import forge as forges
    import gitlab_tools

    target = built[1]
    named = moved_onto_the_feature_tip(target) if bad else []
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
    assert (update_pr.fix_steps(target) in step) is not bad


@pytest.mark.parametrize("code", ["0", "1"], ids=["passes", "refuses"])
def test_a_caller_whose_old_shipping_code_refuses_new_keys_still_judges_the_push_with_the_updates_own_check(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    code: str,
) -> None:
    _, target, remote = built
    stub_pre_push(target, OLD_REFUSAL, "1")
    commit(target, "Older hooks on the work branch")
    monkeypatch.setenv(PUSH_CODE, code)
    capsys.readouterr()
    assert update_pr.publish(target) == int(code)
    printed = capsys.readouterr().out
    assert NEW_PUSH_CHECK in printed
    assert OLD_REFUSAL not in printed
    pushed = git(target, "rev-parse", BRANCH) if code == "0" else ""
    assert remote_branch(remote) == pushed


def logged_hook(target: Path, name: str, log: Path) -> None:
    hook = target / ".git/hooks" / name
    real = hook.rename(hook.with_name(f"{name}.real"))
    place = f"pwd -P >> {shlex.quote(str(log))}"
    hook.write_text(f'#!/bin/sh\n{place}\nexec {shlex.quote(str(real))} "$@"\n')
    hook.chmod(0o755)


def test_the_update_push_worktree_is_prepared_once_with_no_post_checkout_run(
    built: tuple[Path, Path, Path], gh: FakeGh
) -> None:
    _, target, remote = built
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
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    capsys: pytest.CaptureFixture[str],
    relative: bool,
) -> None:
    _, target, remote = built
    stub_pre_push(target, OLD_REFUSAL, "1")
    commit(target, "Older hooks on the work branch")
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


def test_a_linked_hook_that_only_the_caller_finds_judges_the_update_push(
    built: tuple[Path, Path, Path], gh: FakeGh, capsys: pytest.CaptureFixture[str]
) -> None:
    """Git gives a linked hook as the file behind the link, whose folder holds no hook of that name."""
    _, target, remote = built
    git(target, "config", "extensions.worktreeConfig", "true")
    linked = target.parent / "linked"
    git(target, "worktree", "add", "-q", "--detach", str(linked), "HEAD")
    own = linked / ".own-hooks"
    own.mkdir()
    judge = target.parent / "judge.sh"
    judge.write_text(f"#!/bin/sh\necho {shlex.quote(OLD_REFUSAL)}\nexit 1\n")
    judge.chmod(0o755)
    (own / "pre-push").symlink_to(judge)
    git(linked, "config", "--worktree", "core.hooksPath", ".own-hooks")
    (target / ".git/hooks/pre-push").unlink()
    capsys.readouterr()
    assert update_pr.publish(linked) == 1
    assert OLD_REFUSAL in capsys.readouterr().out
    assert remote_branch(remote) == ""


def linked_hook(target: Path, code: Path) -> Path:
    """The push hook of the first releases: a link to the `hard-eng.py` of a checkout."""
    if code != target:
        git(target, "worktree", "add", "-q", "--detach", str(code), "HEAD")
    hook = target / ".git/hooks/pre-push"
    hook.unlink()
    hook.symlink_to(code / ".hooks/hard-eng.py")
    return hook


def called_by_a_link(checkout: Path) -> None:
    """A stub check that also answers a call through a linked hook, as the real entry does."""
    entry = checkout / ".hooks/hard-eng.py"
    called = 'if "pre-push" in (sys.argv[0][-8:], *sys.argv[1:2]):'
    text = entry.read_text()
    entry.write_text(text.replace('if sys.argv[1:2] == ["pre-push"]:', called))


@pytest.mark.parametrize("kept", [False, True], ids=["alone", "project-hook"])
@pytest.mark.parametrize("linked", ["target", "older code"])
def test_a_refusal_by_a_hook_with_older_code_does_not_blame_the_project(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    capsys: pytest.CaptureFixture[str],
    linked: str,
    kept: bool,
) -> None:
    """The printed steps give a hook file that judges the push one time with the pushed code, and they keep the project's own hook."""
    _, target, remote = built
    old = json.loads((target / update.SOURCE_FILE).read_text())["revision"]
    new = update_runner.revision_at(target, update_runner.UPDATE_REF) or ""
    code, seen = target.parent / linked, target.parent / "seen.txt"
    hook = linked_hook(target, code)
    entry = code / ".hooks/hard-eng.py"
    installed = entry.read_text()
    stub_pre_push(code, OLD_REFUSAL, "1")
    called_by_a_link(code)
    if kept:
        own = hook.with_name("pre-push.project")
        own.write_text(f"#!/bin/sh\ncat >> {shlex.quote(str(seen))}\n")
        own.chmod(0o755)
    capsys.readouterr()
    assert update_pr.publish(target) == 1
    printed = capsys.readouterr().out
    assert OLD_REFUSAL in printed
    assert "a fault in this project" not in printed
    assert (
        f"The push of {BRANCH} failed. The pre-push hook {hook} is a link to the Hard "
        f"Eng code in {code}. That code is release {old[:12]}, and this push is release "
        f"{new[:12]}. So a failed check above is no result for the pushed release: do not "
        f"fix it yet. First delete the link: `rm {hook}`. Then run setup again in the "
        "root folder of this project, which installs the hook as a file: "
        f"`{SETUP_COMMAND}`. Then run `{update_runner.UPDATE_COMMAND}` again."
    ) in printed
    entry.write_text(installed)
    [delete] = re.findall(r"`(rm [^`]+)`", printed)
    subprocess.run(shlex.split(delete), cwd=target, check=True)
    assert "installed the missing pre-push hook" in update_runner.locked_update(
        target, repair=True
    )
    assert restore_note(target) == ""
    capsys.readouterr()
    assert update_pr.publish(target) == 0
    printed = capsys.readouterr().out
    tip = git(target, "rev-parse", BRANCH)
    pushed = f"refs/heads/{BRANCH} {tip} refs/heads/{BRANCH}"
    assert printed.count(f"{NEW_PUSH_CHECK} with refs {pushed}") == 1
    assert (seen.read_text().count(pushed) if kept else 1) == 1
    assert remote_branch(remote) == tip


@pytest.mark.parametrize(
    "spelling", ["linked parent", "absolute", "trailing slash", "relative", "worktree"]
)
def test_the_hook_of_another_release_is_named_in_each_spelling_of_its_folder(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    capsys: pytest.CaptureFixture[str],
    spelling: str,
) -> None:
    """Git names the folder of a hook in one form in the checkout and in another form in the temporary tree of the push."""
    _, target, _ = built
    code = target.parent / "older code"
    hook = linked_hook(target, code)
    stub_pre_push(code, OLD_REFUSAL, "1")
    called_by_a_link(code)
    root = target
    if spelling == "linked parent":
        (target.parent / "alias").symlink_to(target.parent)
        root = target.parent / "alias/target"
    elif spelling in {"absolute", "trailing slash"}:
        end = "/" if spelling == "trailing slash" else ""
        git(target, "config", "core.hooksPath", f"{hook.parent}{end}")
    elif spelling == "relative":
        git(target, "config", "core.hooksPath", "own-hooks")
        (target / "own-hooks").mkdir()
        hook = hook.rename(target / "own-hooks/pre-push")
    else:
        root = target.parent / "work"
        git(target, "worktree", "add", "-q", "--detach", str(root), "HEAD")
    capsys.readouterr()
    assert update_pr.publish(root) == 1
    printed = capsys.readouterr().out
    assert OLD_REFUSAL in printed
    [delete] = re.findall(r"`(rm [^`]+)`", printed)
    subprocess.run(shlex.split(delete), cwd=root, check=True)
    assert not hook.is_symlink()


@pytest.mark.parametrize(
    ("hook", "release", "named"),
    [
        ("link", "old", True),
        ("link", "new", False),
        ("link", "", False),
        ("#!/bin/sh\n# as {code} did\nnpm test\n", "old", False),
        (f"{SHELL_LAUNCHER}# was {{code}} pre-push\n", "old", False),
        ("#!/bin/sh\nexec python3 {code} pre-push\n", "old", False),
        *((launcher, "old", False) for launcher in sorted(LAUNCHERS)),
    ],
)
def test_only_a_hook_that_names_the_code_of_another_release_changes_the_push_text(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    hook: str,
    release: str,
    named: bool,
) -> None:
    code = tmp_path / "older/.hooks/hard-eng.py"
    code.parent.mkdir(parents=True)
    code.write_text("")
    if release:
        marker = tmp_path / "older" / update.SOURCE_FILE
        marker.write_text(json.dumps({"revision": release}))
    monkeypatch.setattr(update_notices, "revision_at", Mock(return_value="new"))
    path = tmp_path / "pre-push"
    if hook == "link":
        path.symlink_to(code)
    else:
        path.write_text(hook.replace("{code}", str(code)))
    assert bool(update_notices.other_code_note(tmp_path, path)) is named


def test_a_tracked_linked_hook_of_the_pushed_tree_is_not_named(
    built: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """The push runs the hook of the temporary tree, which is the pushed code and is gone when the text prints."""
    _, target, _ = built
    fixing = target.parent / "fixing"
    git(target, "worktree", "add", "-q", str(fixing), BRANCH)
    for checkout in (fixing, target):
        (checkout / ".githooks").mkdir()
        (checkout / ".githooks/pre-push").symlink_to("../.hooks/hard-eng.py")
        called_by_a_link(checkout)
        commit(checkout, "A tracked push hook")
    git(target, "config", "core.hooksPath", ".githooks")
    monkeypatch.setenv(PUSH_CODE, "1")
    capsys.readouterr()
    assert update_pr.push_lines(target, "--force") == (False, False, "")
    assert NEW_PUSH_CHECK in capsys.readouterr().out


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
    stub_pre_push(source, NEW_PUSH_CHECK, "1")
    newer_release(source, monkeypatch, "a release with its own push check")
    monkeypatch.setattr(update_runner.signal, "signal", Mock())
    assert update_runner.apply_update(target) == 0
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


@pytest.mark.parametrize("newer", [True, False], ids=["newer release", "same release"])
def test_an_update_branch_built_on_another_branchs_work_is_rebuilt_on_the_base(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch, newer: bool
) -> None:
    source, target, _ = feature
    first = newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    update_commit = git(target, "rev-parse", BRANCH)
    integration = target.parent / "integration"
    git(
        target,
        "worktree",
        "add",
        "-q",
        "-b",
        "develop",
        str(integration),
        "origin/main",
    )
    (integration / "work.txt").write_text("integration work\n")
    commit(integration, "integration work")
    git(integration, "switch", "-q", "-C", BRANCH)
    git(integration, "cherry-pick", update_commit)
    git(integration, "switch", "-q", "--detach")
    expected = newer_release(source, monkeypatch, "second update") if newer else first
    assert update_runner.apply_update(target) == 0
    assert "unfinished work" not in (target / update_runner.RESULT_FILE).read_text()
    assert git(target, "rev-parse", f"{BRANCH}^") == git(
        target, "rev-parse", "origin/main"
    )
    assert expected in git(target, "show", f"{BRANCH}:{update.SOURCE_FILE}")


def test_update_keeps_a_fix_on_the_update_branch_when_another_branch_holds_the_update_commit(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = feature
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    git(target, "branch", "keep", BRANCH)
    fixed = fix_update_branch(target)
    git(target.parent / "fixing", "switch", "-q", "--detach")
    second = newer_release(source, monkeypatch, "second update")
    assert update_runner.apply_update(target) == 0
    assert git(target, "rev-parse", BRANCH) == fixed
    result = (target / update_runner.RESULT_FILE).read_text()
    assert "unfinished work" in result
    step = f"git branch <name> {BRANCH}"
    assert (
        f"commit any edits in its worktree, keep it on its own branch with `{step}`, then run `python3 .hooks/hard-eng.py update`"
        in result
    )
    git(target, *step.replace("<name>", "kept-fix").split()[1:])
    assert update_runner.apply_update(target) == 0
    assert git(target, "rev-parse", "kept-fix") == fixed
    assert second in git(target, "show", f"{BRANCH}:{update.SOURCE_FILE}")
