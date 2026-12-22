"""Each sentence that says nothing is to do prints only where each of its words is true: the states come from the base, the update branch, the other branches and the releases."""

import re
from pathlib import Path
from unittest.mock import Mock

import pytest
import update
import update_pr
import update_runner
from conftest import commit, git
from hook_chain import SETUP_COMMAND
from test_update_base import left_over_branch, update_result
from test_update_pr import (
    BRANCH,
    fix_update_branch,
    newer_release,
    other_checkout,
    plan_a_backend,
    publish,
    use_fake_gh,
)
from test_update_pr_rerun import move_the_base

CURRENT = "Nothing to publish: Hard Eng is current on main. Last update result: "
HELD_TWICE = "Nothing was published: Hard Eng is current on main. hard-eng/update holds commits that main lacks, and another branch holds them too.\n"
LEFT_OVER = "Nothing was published. Hard Eng update branch hard-eng/update holds commits that the base branch lacks, on top of a release that the base branch already holds. First rename that branch, "
OLD_REPAIR = f"Nothing was published. hard-eng/update holds a repair for an older main, and no pull request is open for it. Run setup again in the root folder of this project: `{SETUP_COMMAND}`. If it prints that an update is ready, run `python3 .hooks/hard-eng.py update-pr` again. If not, no repair is needed.\n"
PUBLISHED = "Hard Eng update PR "
REFUSED = "origin/hard-eng/update holds 1 commit that sits on no other branch: "

STATES = [
    ("no branch", CURRENT, PUBLISHED),
    ("merged", CURRENT, PUBLISHED),
    ("a commit that no other branch holds", LEFT_OVER, LEFT_OVER),
    ("a commit that another branch here holds", HELD_TWICE, PUBLISHED),
    ("a commit that another branch on origin holds", HELD_TWICE, PUBLISHED),
    ("an old repair", OLD_REPAIR, PUBLISHED),
    ("an old repair with a commit on it", LEFT_OVER, LEFT_OVER),
]


def branch_in_state(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    state: str,
    on_origin: bool,
) -> None:
    """The update branch with the release of the base, in the named state."""
    source, target, _ = feature
    if "repair" in state:
        plan_a_backend(target, monkeypatch)
        update_runner.locked_update(target, repair=True)
        if "commit" in state:
            fix_update_branch(target)
            git(target, "worktree", "remove", str(target.parent / "fixing"))
        move_the_base(target)
    elif "a commit" in state:
        left_over_branch(feature, monkeypatch, "")
    elif state != "no branch":
        newer_release(source, monkeypatch, "first update")
        assert update_runner.apply_update(target) == 0
        git(target, "push", "-q", "--no-verify", "origin", f"{BRANCH}:main")
        if "later" in state:
            other = other_checkout(target, feature[2])
            (other / ".agents/skills/he/SKILL.md").write_text("changed later\n")
            commit(other, "Change an installed file")
            git(other, "push", "-q", "--no-verify", "origin", "main")
    if "another branch" in state:
        git(target, "branch", "mine", BRANCH)
    if "branch on origin" in state:
        git(target, "push", "-q", "--no-verify", "origin", "mine")
        git(target, "branch", "-qD", "mine")
    if on_origin and state != "no branch":
        git(target, "push", "-q", "--no-verify", "origin", BRANCH)


@pytest.mark.parametrize("on_origin", [False, True], ids=["local", "on-origin"])
@pytest.mark.parametrize("newer", [False, True], ids=["no-newer", "newer"])
@pytest.mark.parametrize(
    ("state", "without", "with_newer"), STATES, ids=[row[0] for row in STATES]
)
def test_update_pr_says_nothing_is_to_do_only_where_it_is_true(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    state: str,
    without: str,
    with_newer: str,
    newer: bool,
    on_origin: bool,
) -> None:
    source, target, remote = feature
    use_fake_gh(monkeypatch)
    branch_in_state(feature, monkeypatch, state, on_origin)
    monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    release = newer_release(source, monkeypatch, "newer") if newer else ""
    if not newer:
        monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    expected = with_newer if newer else without
    if newer and on_origin and "another branch here" in state:
        expected = REFUSED
    capsys.readouterr()
    assert publish(target, monkeypatch) == (expected == REFUSED)
    printed = capsys.readouterr().out
    sentences = {CURRENT, HELD_TWICE, LEFT_OVER, OLD_REPAIR, PUBLISHED, REFUSED}
    assert {text for text in sentences if text in printed} == {expected}, printed
    if expected == PUBLISHED:
        assert release in git(remote, "show", f"{BRANCH}:{update.SOURCE_FILE}")


def test_an_update_that_the_base_changed_later_holds_no_commit_of_a_person(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    use_fake_gh(monkeypatch)
    branch_in_state(
        feature, monkeypatch, "an update that the base changed later", False
    )
    monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    capsys.readouterr()
    assert publish(feature[1], monkeypatch) == 0
    assert CURRENT in capsys.readouterr().out


def test_the_steps_for_an_old_repair_publish_it_on_the_present_base(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    gh = use_fake_gh(monkeypatch)
    _, target, _ = feature
    branch_in_state(feature, monkeypatch, "an old repair", False)
    assert publish(target, monkeypatch) == 0
    assert gh.pulls == []
    assert "ready on hard-eng/update" in update_runner.locked_update(
        target, repair=True
    )
    assert publish(target, monkeypatch) == 0
    assert [pull["title"] for pull in gh.pulls] == [update_pr.REPAIR_TITLE]


@pytest.mark.parametrize("opened", [False, True], ids=["no-pr", "open-pr"])
def test_update_names_update_pr_for_a_fixed_old_repair_only_while_its_pr_is_open(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch, opened: bool
) -> None:
    use_fake_gh(monkeypatch)
    _, target, remote = feature
    plan_a_backend(target, monkeypatch)
    update_runner.locked_update(target, repair=True)
    if opened:
        assert publish(target, monkeypatch) == 0
    fix_update_branch(target)
    git(target, "worktree", "remove", str(target.parent / "fixing"))
    move_the_base(target)
    assert update_runner.apply_update(target) == 0
    shown = update_result(target)
    assert ("finish it with `python3 .hooks/hard-eng.py update-pr`" in shown) is opened
    assert (LEFT_OVER.partition(". ")[2] in shown) is not opened
    assert publish(target, monkeypatch) == 0
    tip = f"{git(target, 'rev-parse', BRANCH)}\trefs/heads/{BRANCH}"
    assert (tip in git(target, "ls-remote", str(remote))) is opened


@pytest.mark.parametrize(
    "outcome",
    [
        update_runner.NOT_PUBLISHED,
        "Installed from an uncommitted copy; publish a verified revision to enable auto-updates.",
        f"{BRANCH} changed while the update was prepared, so it was kept; rerun `python3 .hooks/hard-eng.py update` once that work is finished.",
    ],
)
def test_an_update_that_did_not_run_gives_the_reason_and_not_that_all_is_current(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    outcome: str,
) -> None:
    monkeypatch.setattr(update_pr, "locked_update", Mock(return_value=outcome))
    capsys.readouterr()
    assert update_pr.publish(feature[1]) == 0
    assert capsys.readouterr().out == (
        f"{outcome}\nNothing was published: the lines above give the reason.\n"
    )


def test_an_update_branch_with_an_older_release_than_the_base_is_not_called_unfinished(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    """`update-pr` cannot finish it, since the base went on to the next release."""
    source, target, remote = feature
    kept, _ = left_over_branch(feature, monkeypatch, "")
    newer_release(source, monkeypatch, "second update")
    other = target.parent / "third"
    git(target.parent, "clone", "-q", str(remote), str(other))
    git(other, "config", "user.name", "Fixture")
    git(other, "config", "user.email", "fixture@example.invalid")
    assert update_runner.apply_update(other) == 0
    git(other, "push", "-q", "--no-verify", "origin", f"{BRANCH}:main")
    monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    assert update_runner.apply_update(target) == 0
    shown = update_result(target)
    assert (
        "No update was prepared. Hard Eng update branch hard-eng/update holds commits "
        "that the base branch lacks, on top of an older release than the base branch holds."
    ) in shown
    [rename] = re.findall(r"`(git [^`]+)`", shown)
    git(target, *rename.replace("<name>", "kept").split()[1:])
    assert update_runner.apply_update(target) == 0
    assert update_runner.NO_NEWER in update_result(target)
    assert git(target, "rev-parse", "kept") == kept
