"""The update base and the debt mark come from the default branch's committed shipping policy, never from the working tree of the checkout that runs the update."""

import json
import re
from pathlib import Path
from unittest.mock import Mock

import pytest
import update
import update_checkout
import update_runner
from conftest import add_origin, commit, default_policy, git, init
from debt_change import marked_branch
from test_update_pr import (
    BRANCH,
    FakeGh,
    land,
    newer_release,
    other_checkout,
    publish,
    push_a_fixed_update,
    squash_merge,
    use_fake_gh,
)


def gates_naming(base: str) -> str:
    return json.dumps(
        {
            "packages": [],
            "shared": [],
            "shipping": {**default_policy(), "base": base},
        }
    )


def set_origin_head(root: Path) -> None:
    git(root, "remote", "set-head", "origin", "main")


@pytest.fixture
def self_based_clone(tmp_path: Path) -> Path:
    """A clone whose default branch ships to main, on a work branch whose own gates name itself as its shipping base."""
    root = tmp_path / "project"
    init(root)
    (root / "hard-eng.gates.json").write_text(gates_naming("main"))
    commit(root, "Ship to main")
    add_origin(root)
    git(root, "fetch", "-q", "origin")
    set_origin_head(root)
    git(root, "switch", "-qc", "feature/work")
    (root / "hard-eng.gates.json").write_text(gates_naming("feature/work"))
    commit(root, "The work branch ships to itself")
    return root


def test_the_update_base_and_the_debt_mark_come_from_the_default_branchs_committed_policy(
    self_based_clone: Path,
) -> None:
    assert update_runner.update_base(self_based_clone) == "main"
    assert marked_branch(self_based_clone) == "main"


def ship_default_to_develop(root: Path) -> None:
    """The default branch's pushed policy now ships to develop; the work branch is checked out again."""
    git(root, "switch", "-q", "main")
    (root / "hard-eng.gates.json").write_text(gates_naming("develop"))
    commit(root, "Ship to develop")
    git(root, "push", "-q", "--no-verify", "origin", "main")
    git(root, "fetch", "-q", "origin")
    git(root, "switch", "-q", "feature/work")


def test_the_update_base_follows_a_default_branch_whose_policy_ships_elsewhere(
    self_based_clone: Path,
) -> None:
    ship_default_to_develop(self_based_clone)
    assert update_runner.update_base(self_based_clone) == "develop"
    assert marked_branch(self_based_clone) == "develop"


def test_without_a_committed_policy_the_fallback_base_is_todays(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "readme.txt").write_text("no policy\n")
    commit(root, "No policy yet")
    add_origin(root)
    git(root, "fetch", "-q", "origin")
    set_origin_head(root)
    git(root, "switch", "-qc", "feature/work")
    (root / "hard-eng.gates.json").write_text(gates_naming("feature/work"))
    commit(root, "The work branch ships to itself")
    assert update_runner.update_base(root) == "main"
    assert marked_branch(root) == "main"


def test_a_clone_with_no_origin_head_falls_back_to_the_remote_default(
    self_based_clone: Path,
) -> None:
    git(self_based_clone, "remote", "set-head", "origin", "--delete")
    assert update_runner.update_base(self_based_clone) == "main"
    assert marked_branch(self_based_clone) == "main"


def test_an_update_in_a_clone_with_no_origin_head_marks_the_committed_base(
    self_based_clone: Path,
) -> None:
    ship_default_to_develop(self_based_clone)
    git(self_based_clone, "remote", "set-head", "origin", "--delete")
    assert update_runner.update_base(self_based_clone) == "develop"
    assert marked_branch(self_based_clone) == "develop"


def test_an_update_built_in_a_self_based_feature_checkout_is_built_on_the_base_tip(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, remote = feature
    gates = target / "hard-eng.gates.json"
    shipped = json.loads(gates.read_text())
    shipped["shipping"] = default_policy()
    gates.write_text(json.dumps(shipped))
    commit(target, "Ship to main")
    git(target, "push", "-q", "--no-verify", "origin", "HEAD:main")
    git(target, "fetch", "-q", "origin")
    set_origin_head(target)
    shipped["shipping"] = {**default_policy(), "base": "feature/work"}
    gates.write_text(json.dumps(shipped))
    (target / "notes.txt").write_text("notes\n")
    commit(target, "The work branch ships to itself")
    git(target, "push", "-q", "--no-verify", "origin", "feature/work")
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    base = git(remote, "rev-parse", "main")
    assert git(target, "rev-parse", f"{BRANCH}^") == base
    record = json.loads(git(target, "show", f"{BRANCH}:hard-eng.debt.json"))
    assert record["pending"] == "main"


def ship_checkout_to_develop(checkout: Path) -> None:
    gates = checkout / "hard-eng.gates.json"
    shipped = json.loads(gates.read_text())
    shipped["shipping"] = {**default_policy(), "base": "develop"}
    gates.write_text(json.dumps(shipped))
    commit(checkout, "Ship to develop")


def ships_to_develop(target: Path) -> None:
    """The project's default branch is main, and its work ships to develop."""
    ship_checkout_to_develop(target)
    git(target, "push", "-q", "--no-verify", "origin", "HEAD:main", "HEAD:develop")
    git(target, "fetch", "-q", "origin")
    set_origin_head(target)


def fixed_update_on_main_alone(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> str:
    """An update with a fix commit is squashed into main and not into develop, and a newer release is out; the newer revision."""
    source, target, _ = feature
    ships_to_develop(target)
    push_a_fixed_update(source, target, monkeypatch)
    land(target, squash_merge)
    return newer_release(source, monkeypatch, "second update")


def update_result(target: Path) -> str:
    return (target / update_runner.RESULT_FILE).read_text()


def test_an_update_squashed_into_the_default_branch_alone_lets_the_next_update_build(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    _, target, remote = feature
    second = fixed_update_on_main_alone(feature, monkeypatch)
    assert update_runner.apply_update(target) == 0
    assert "unfinished work" not in update_result(target)
    assert second in git(target, "show", f"{BRANCH}:{update.SOURCE_FILE}")
    assert git(target, "rev-parse", f"{BRANCH}^") == git(remote, "rev-parse", "develop")


def test_update_pr_publishes_the_next_update_after_a_squash_into_the_default_branch(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    _, target, remote = feature
    gh: FakeGh = use_fake_gh(monkeypatch)
    second = fixed_update_on_main_alone(feature, monkeypatch)
    assert update_runner.apply_update(target) == 0
    assert publish(target, monkeypatch) == 0
    assert second in git(remote, "show", f"{BRANCH}:{update.SOURCE_FILE}")
    create = next(call for call in gh.calls if call[:2] == ("pr", "create"))
    assert create[create.index("--base") + 1] == "develop"


@pytest.mark.parametrize("opened", [False, True], ids=["first", "open"])
def test_a_repair_that_the_default_branch_alone_holds_is_still_published_into_the_base(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    opened: bool,
) -> None:
    _, target, remote = feature
    gh: FakeGh = use_fake_gh(monkeypatch)
    (target / "appwrite.config.json").write_text("{}\n")
    ships_to_develop(target)
    monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    assert "hard-eng.py update-pr" in update_runner.locked_update(target, repair=True)
    if opened:
        assert publish(target, monkeypatch) == 0
    land(target, squash_merge)
    if opened:
        moving = target.parent / "moving"
        git(target, "worktree", "add", "-q", "--detach", str(moving), "origin/develop")
        (moving / "later.txt").write_text("later\n")
        commit(moving, "A later change on develop")
        git(moving, "push", "-q", "--no-verify", "origin", "HEAD:develop")
    before = len(gh.calls)
    capsys.readouterr()
    assert publish(target, monkeypatch) == 0
    assert "Nothing to publish" not in capsys.readouterr().out
    assert len(gh.calls) > before
    create = next(call for call in gh.calls if call[:2] == ("pr", "create"))
    assert create[create.index("--base") + 1] == "develop"
    assert git(remote, "rev-parse", BRANCH) == git(target, "rev-parse", BRANCH)


def update_that_landed_on(tmp_path: Path, landed: str, default_ships_to: str) -> Path:
    """A clone whose update branch changes one file, squashed into the branches that `landed` names; this clone fetched nothing since."""
    root = tmp_path / "project"
    init(root)
    (root / "hard-eng.gates.json").write_text(gates_naming(default_ships_to))
    commit(root, "The shipping policy")
    remote = add_origin(root)
    git(root, "push", "-q", "origin", "main:develop")
    git(root, "fetch", "-q", "origin")
    set_origin_head(root)
    git(root, "switch", "-qc", BRANCH)
    (root / "tool.txt").write_text("the new release\n")
    commit(root, "Update the tool")
    other = tmp_path / "other"
    git(tmp_path, "clone", "-q", str(remote), str(other))
    git(other, "config", "user.name", "Fixture")
    git(other, "config", "user.email", "fixture@example.invalid")
    for branch in landed.split():
        git(other, "switch", "-q", branch)
        (other / "tool.txt").write_text("the new release\n")
        (other / f"{branch}.txt").write_text("other work\n")
        commit(other, "Squash of the update beside other work")
        git(other, "push", "-q", "origin", branch)
    return root


LANDED = [
    ("develop", "develop", True, False),
    ("main develop", "develop", True, True),
    ("main", "develop", False, True),
    ("", "develop", False, False),
    ("", "main", False, False),
    ("develop", "main", False, False),
]


@pytest.mark.parametrize(("on", "base", "there", "on_default"), LANDED)
def test_landed_reads_the_shipping_base_and_only_a_refusal_asks_the_default_branch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    on: str,
    base: str,
    there: bool,
    on_default: bool,
) -> None:
    root = update_that_landed_on(tmp_path, on, base)
    tip = update_runner.fetch_base(root, base)
    _, default = update_runner.update_bases(root)
    assert default == ("main" if base == "develop" else "")
    fetched = Mock(side_effect=update_runner.fetch_base)
    monkeypatch.setattr(update_checkout, "fetch_base", fetched)
    for compared in (tip, f"origin/{base}"):
        assert update_runner.landed(root, compared, update_runner.UPDATE_REF) is there
    assert fetched.call_count == 0
    assert update_checkout.landed_on_default(root, default) is on_default
    assert fetched.call_count == bool(default)


def test_an_unreadable_default_branch_never_counts_as_landed(tmp_path: Path) -> None:
    root = update_that_landed_on(tmp_path, "main", "develop")
    git(root, "fetch", "-q", "origin")
    git(tmp_path / "origin.git", "update-ref", "-d", "refs/heads/main")
    assert not update_checkout.landed_on_default(root, "main")


def ships_to_main(target: Path) -> None:
    """The pre-push hook of the project judges each push by this policy; without one it refuses them all."""
    gates = target / "hard-eng.gates.json"
    shipped = {**json.loads(gates.read_text()), "shipping": default_policy()}
    gates.write_text(json.dumps(shipped))
    commit(target, "Ship to main")
    git(target, "push", "-q", "--no-verify", "origin", "HEAD:main")


def left_over_branch(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch, pushed: str
) -> tuple[str, str]:
    """An update branch with a commit that the base changed later, in a project whose hook judges each push; its tip here and on origin."""
    source, target, remote = feature
    use_fake_gh(monkeypatch)
    ships_to_main(target)
    push_a_fixed_update(source, target, monkeypatch)
    if not pushed:
        git(target, "push", "-q", "--no-verify", "origin", "--delete", BRANCH)

    def squash_and_move_on(landing: Path) -> None:
        squash_merge(landing)
        (landing / "fix.txt").write_text("a later change of the merged file\n")
        commit(landing, "Change the fix")

    land(target, squash_and_move_on)
    kept = late = git(target, "rev-parse", BRANCH)
    if pushed == "gone":
        git(remote, "update-ref", "-d", f"refs/heads/{BRANCH}")
    if pushed == "ahead":
        other = other_checkout(target, remote)
        git(other, "switch", "-q", BRANCH)
        (other / "late.txt").write_text("late\n")
        late = commit(other, "A fix that only origin holds")
        git(other, "push", "-q", "--no-verify", "origin", BRANCH)
    return kept, late


@pytest.mark.parametrize(
    "pushed", ["", "gone", "same", "ahead"], ids=["local", "gone", "same", "ahead"]
)
@pytest.mark.parametrize("newer", [False, True], ids=["no-newer", "newer"])
def test_a_refusal_for_a_release_that_the_base_holds_names_only_the_step_that_works(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    newer: bool,
    pushed: str,
) -> None:
    source, target, remote = feature
    kept, late = left_over_branch(feature, monkeypatch, pushed)
    on_origin = pushed in {"same", "ahead"}
    if newer:
        second = newer_release(source, monkeypatch, "second update")
    else:
        second = ""
        monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    capsys.readouterr()
    assert publish(target, monkeypatch) == 0
    delete = (
        " origin/hard-eng/update holds commits too. Keep them on a new branch in this "
        "clone: `git fetch origin`, then `git branch <name>-origin "
        "origin/hard-eng/update`. Then delete hard-eng/update on origin, which closes its "
        "open pull request: `git push --force-with-lease=hard-eng/update:<name>-origin origin --delete "
        "hard-eng/update`."
    )
    left_over = (
        "Hard Eng update branch hard-eng/update holds commits that the base branch "
        "lacks, on top of a release that the base branch already holds. First rename "
        "that branch, which keeps its commits: `git branch -m hard-eng/update <name>`."
        f"{delete if on_origin else ''} Then run `python3 .hooks/hard-eng.py update`: it prepares the next release when "
        "one is available. Your commits stay in this clone, on each branch that you named."
    )
    assert f"Nothing was published. {left_over}\n" in capsys.readouterr().out
    assert update_runner.apply_update(target) == 0
    shown = update_result(target).partition(": ")[2].strip()
    assert shown == f"No update was prepared. {left_over}"
    steps = re.findall(r"`(git [^`]+)`", shown)
    assert len(steps) == (4 if on_origin else 1)
    for step in steps:
        git(target, *step.replace("<name>", "kept").split()[1:])
    for _ in range(2):
        assert update_runner.apply_update(target) == 0
        assert ("No newer" in update_result(target)) is not newer
        assert "holds commits" not in update_result(target)
    assert git(target, "rev-parse", "kept") == kept
    if on_origin:
        assert git(target, "rev-parse", "kept-origin") == late
    capsys.readouterr()
    assert publish(target, monkeypatch) == 0
    if newer:
        assert second in git(remote, "show", f"{BRANCH}:{update.SOURCE_FILE}")
    else:
        assert "Nothing to publish" in capsys.readouterr().out


@pytest.mark.parametrize(
    ("same", "subjects", "left_over"),
    [
        (True, ["Fix the update"], True),
        (True, ["Fix the update", update_runner.REPAIR_SUBJECT], False),
        (False, ["Fix the update"], False),
    ],
)
def test_the_refusal_of_an_update_branch_follows_the_release_on_the_base(
    tmp_path: Path, same: bool, subjects: list[str], left_over: bool
) -> None:
    note = update_checkout.unfinished_note(tmp_path, "tip", subjects, same)
    assert ("`python3 .hooks/hard-eng.py update-pr`" not in note) is left_over
    assert ("holds unfinished work" not in note) is left_over


def test_update_pr_after_a_fix_on_the_base_builds_the_update_on_that_fix(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, remote = feature
    use_fake_gh(monkeypatch)
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    assert publish(target, monkeypatch) == 0

    def fix(landing: Path) -> None:
        (landing / "fixed.txt").write_text("fixed\n")
        commit(landing, "Fix the reported files")

    land(target, fix)
    assert publish(target, monkeypatch) == 0
    base = git(remote, "rev-parse", "main")
    assert git(remote, "rev-parse", f"{BRANCH}^") == base


@pytest.mark.parametrize("repair", [False, True], ids=["update", "setup rerun"])
def test_the_no_newer_release_line_names_the_branch_that_it_compared(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch, repair: bool
) -> None:
    _, target, _ = feature
    ships_to_develop(target)
    monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    outcome = update_runner.locked_update(target, repair=repair)
    assert (
        "No newer CI-verified Hard Eng revision is available. The installed release was "
        "read from origin/develop."
    ) in outcome
