"""The update base and the debt mark come from the default branch's committed shipping policy, never from the working tree of the checkout that runs the update."""

import json
import re
import subprocess
import sys
from pathlib import Path
from unittest.mock import Mock

import pytest
import update
import update_checkout
import update_notices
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
    ("develop", "develop", True, 0),
    ("main develop", "develop", True, 0),
    ("main", "develop", True, 1),
    ("", "develop", False, 1),
    ("", "main", False, 0),
    ("develop", "main", False, 0),
]


@pytest.mark.parametrize(("on", "base", "answer", "_fetches"), LANDED)
def test_landed_reads_the_shipping_base_and_the_default_branch(
    tmp_path: Path, on: str, base: str, answer: bool, _fetches: int
) -> None:
    root = update_that_landed_on(tmp_path, on, base)
    tip = update_runner.fetch_base(root, base)
    for compared in (tip, f"origin/{base}"):
        assert update_runner.landed(root, compared, update_runner.UPDATE_REF) is answer


def test_an_unreadable_default_branch_never_counts_as_landed(tmp_path: Path) -> None:
    root = update_that_landed_on(tmp_path, "main", "develop")
    git(root, "fetch", "-q", "origin")
    git(tmp_path / "origin.git", "update-ref", "-d", "refs/heads/main")
    tip = update_runner.fetch_base(root, "develop")
    assert not update_runner.landed(root, tip, update_runner.UPDATE_REF)


@pytest.mark.parametrize(("on", "base", "_answer", "fetches"), LANDED)
def test_landed_fetches_the_default_branch_only_when_the_base_differs(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    on: str,
    base: str,
    _answer: bool,
    fetches: int,
) -> None:
    root = update_that_landed_on(tmp_path, on, base)
    tip = update_runner.fetch_base(root, base)
    spy = Mock(side_effect=subprocess.run)
    monkeypatch.setattr(subprocess, "run", spy)
    update_runner.landed(root, tip, update_runner.UPDATE_REF)
    commands = [call.args[0] for call in spy.call_args_list]
    assert sum("fetch" in command for command in commands) == fetches


def left_over_branch(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch, pushed: str
) -> tuple[str, str]:
    """An update branch with a commit that the base changed later, in a project whose hook judges each push; its tip here and on origin."""
    source, target, remote = feature
    use_fake_gh(monkeypatch)
    gates = target / "hard-eng.gates.json"
    shipped = {**json.loads(gates.read_text()), "shipping": default_policy()}
    gates.write_text(json.dumps(shipped))
    commit(target, "Ship to main")
    git(target, "push", "-q", "--no-verify", "origin", "HEAD:main")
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
    ("on_base", "on_branch", "subjects", "left_over"),
    [
        ("a", "a", ["Fix the update"], True),
        ("a", "a", ["Fix the update", update_runner.REPAIR_SUBJECT], False),
        ("a", "b", ["Fix the update"], False),
        (None, None, ["Fix the update"], False),
    ],
)
def test_the_refusal_of_an_update_branch_follows_the_release_on_the_base(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    on_base: str | None,
    on_branch: str | None,
    subjects: list[str],
    left_over: bool,
) -> None:
    held = {"tip": on_base, update_runner.UPDATE_REF: on_branch}

    def revision(_root: Path, ref: str) -> str | None:
        return held[ref]

    monkeypatch.setattr(update_checkout, "revision_at", revision)
    note = update_checkout.unfinished_note(tmp_path, "tip", subjects)
    assert ("`python3 .hooks/hard-eng.py update-pr`" not in note) is left_over
    assert ("holds unfinished work" not in note) is left_over


def two_shipping_bases(tmp_path: Path, default: str | None, current: str) -> Path:
    """A clone on a work branch whose committed gates file names `current` as its shipping base, or no policy when empty, while origin's main names `default`."""

    def write(name: str | None) -> None:
        bare = json.dumps({"packages": [], "shared": []})
        gates.write_text(gates_naming(name) if name else bare)
        note.write_text(f"{name}\n")

    root = tmp_path / "project"
    init(root)
    gates, note = root / "hard-eng.gates.json", root / "note.txt"
    note.write_text("no Hard Eng yet\n")
    commit(root, "The project before Hard Eng")
    (root / update.SOURCE_FILE).parent.mkdir(parents=True)
    (root / update.SOURCE_FILE).write_text(json.dumps({"revision": "a" * 40}))
    write(default)
    commit(root, "The default branch")
    add_origin(root)
    git(root, "fetch", "-q", "origin")
    set_origin_head(root)
    git(root, "switch", "-qc", "work")
    write(current)
    (root / "work.txt").write_text("work\n")
    commit(root, "The work branch")
    return root


NOTE = (
    "`shipping.base` in hard-eng.gates.json is `{2}` on this branch, but on origin/main "
    "it is {0}. An update follows origin/main: it is built on `{1}`, and its pull "
    "request goes into `{1}`. If an update is ready, publish it now with `python3 "
    ".hooks/hard-eng.py update-pr`; it does not wait for the steps below. If `{1}` is "
    "the correct base, set `shipping.base` to `{1}` on this branch and commit the change."
)
INSTALLED = (
    " If `{2}` is the correct base, first get the setting `{2}` onto main with a release "
    "of this project, not of Hard Eng. Then run `git fetch origin` and `python3 "
    ".hooks/hard-eng.py update`. From then on, an update is built on `{2}`."
)
NO_INSTALL = (
    " If `{2}` is the correct base, first merge `{1}` into `{2}` on origin, or create `{2}` "
    "there from `{1}` when it does not exist, because origin/{2}, as this clone last "
    "fetched it, holds no Hard Eng install. Then run `git fetch "
    "origin` and `python3 .hooks/hard-eng.py update`, which prints the next step."
)
DEVELOP, UNSET = ("`develop`", "develop"), ("not set, which means `main`", "main")


@pytest.mark.parametrize("command", ["update", "setup rerun"])
@pytest.mark.parametrize(
    ("default", "current", "installed", "printed"),
    [
        ("develop", "work", False, (NOTE + NO_INSTALL).format(*DEVELOP, "work")),
        ("develop", "work", True, (NOTE + INSTALLED).format(*DEVELOP, "work")),
        ("develop", "main", False, (NOTE + INSTALLED).format(*DEVELOP, "main")),
        (None, "develop", False, (NOTE + NO_INSTALL).format(*UNSET, "develop")),
        (None, "develop", True, (NOTE + INSTALLED).format(*UNSET, "develop")),
        ("develop", "develop", True, ""),
        ("develop", "", True, ""),
        (None, "main", False, ""),
        (None, "", False, ""),
    ],
)
def test_update_prints_the_two_shipping_bases_and_the_step_that_makes_them_equal(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    default: str | None,
    current: str,
    installed: bool,
    printed: str,
    command: str,
) -> None:
    root = two_shipping_bases(tmp_path, default, current)
    if installed:
        named = f"origin/main:refs/heads/{current or 'develop'}"
        git(root, "push", "-q", "--no-verify", "origin", named)
        git(root, "fetch", "-q", "origin")
    base = update_runner.update_base(root)
    if command == "update":
        update_runner.record_result(root, "The outcome.")
        done = [sys.executable, "-c", "pass"]
        monkeypatch.setattr(update_runner, "update_command", Mock(return_value=done))
        monkeypatch.setattr(update_runner.signal, "signal", Mock())
        assert update_runner.run_update(root) == 0
        shown = capsys.readouterr().out.strip()
    else:
        outcome = Mock(return_value="The outcome.")
        monkeypatch.setattr(update_runner, "prepare_update", outcome)
        shown = update_runner.locked_update(root, repair=True)
    first, _, rest = shown.partition("\n")
    assert first.endswith("The outcome.")
    assert rest == printed
    assert update_result(root).strip().endswith("The outcome.")
    assert update_runner.update_base(root) == base == (default or "main")


@pytest.mark.parametrize("keeps", [False, True], ids=["move", "keep"])
@pytest.mark.parametrize(
    ("default", "mine", "held"),
    [
        ("develop", "work", "no branch"),
        ("develop", "work", "no install"),
        ("develop", "work", "install"),
        ("develop", "main", "install"),
        (None, "develop", "no branch"),
        (None, "develop", "no install"),
        (None, "develop", "install"),
    ],
)
def test_the_printed_step_builds_the_update_on_the_base_that_the_branch_names(
    tmp_path: Path, default: str | None, mine: str, held: str, keeps: bool
) -> None:
    root = two_shipping_bases(tmp_path, default, mine)
    built, landing = default or "main", tmp_path / "landing"

    def push(source: str, branch: str) -> None:
        git(
            root, "push", "-q", "--no-verify", "origin", f"{source}:refs/heads/{branch}"
        )
        git(root, "fetch", "-q", "origin")

    if default:
        push("main", built)
    if mine != "main" and held != "no branch":
        push("main" if held == "install" else "main~1", mine)
    values = (f"`{default}`" if default else UNSET[0], built, mine)
    first = INSTALLED if held == "install" else NO_INSTALL
    assert update_notices.base_note(root) == (NOTE + first).format(*values)
    if keeps:
        (root / "hard-eng.gates.json").write_text(gates_naming(built))
        assert update_notices.base_note(root)
        commit(root, "Keep the shipping base")
        assert update_notices.base_note(root) == ""
        assert update_runner.update_base(root) == built
        return
    git(root, "worktree", "add", "-q", "--detach", str(landing), "origin/main")
    if held == "no branch":
        push(f"origin/{built}", mine)
    elif held == "no install":
        git(landing, "switch", "-q", "--detach", f"origin/{mine}")
        git(landing, "merge", "-q", "--no-edit", f"origin/{built}")
        push(git(landing, "rev-parse", "HEAD"), mine)
    assert update_notices.base_note(root) == (NOTE + INSTALLED).format(*values)
    git(landing, "switch", "-q", "--detach", "origin/main")
    (landing / "hard-eng.gates.json").write_text(gates_naming(mine))
    push(commit(landing, "Release the setting"), "main")
    assert update_notices.base_note(root) == ""
    assert update_runner.update_base(root) == mine


def test_an_update_that_prints_into_its_log_does_not_read_the_two_bases(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """Nobody reads the log of the detached update, so it starts no process for the note."""
    root = two_shipping_bases(tmp_path, "develop", "main")
    update_runner.record_result(root, "The outcome.")
    done = [sys.executable, "-c", "pass"]
    monkeypatch.setattr(update_runner, "update_command", Mock(return_value=done))
    monkeypatch.setattr(update_runner.signal, "signal", Mock())
    log = root / update_runner.LOG_FILE
    log.write_text("")
    monkeypatch.setattr(update_runner.os, "fstat", Mock(return_value=log.stat()))
    assert update_runner.run_update(root) == 0
    assert "shipping.base" not in capsys.readouterr().out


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


@pytest.mark.parametrize("published", [False, True], ids=["ready", "published"])
def test_an_update_after_the_printed_step_is_built_on_the_base_of_the_branch(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch, published: bool
) -> None:
    source, target, remote = feature
    git(target, "push", "-q", "--no-verify", "origin", "HEAD:main", "HEAD:develop")
    git(target, "fetch", "-q", "origin")
    set_origin_head(target)
    (target / "notes.txt").write_text("notes\n")
    ship_checkout_to_develop(target)
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    assert git(target, "rev-parse", f"{BRANCH}^") == git(remote, "rev-parse", "main")
    assert "it is built on `main`" in update_notices.base_note(target)
    gh: FakeGh = use_fake_gh(monkeypatch)
    assert publish(target, monkeypatch) == 0
    create = next(call for call in gh.calls if call[:2] == ("pr", "create"))
    assert create[create.index("--base") + 1] == "main"
    if published:
        git(target, "push", "-q", "--no-verify", "origin", f"{BRANCH}:main")
        git(target, "fetch", "-q", "origin")
    landing = target.parent / "landing"
    git(target, "worktree", "add", "-q", "--detach", str(landing), "origin/main")
    ship_checkout_to_develop(landing)
    git(landing, "push", "-q", "--no-verify", "origin", "HEAD:main")
    git(target, "fetch", "origin")
    assert update_runner.apply_update(target) == 0
    assert git(target, "rev-parse", f"{BRANCH}^") == git(remote, "rev-parse", "develop")
    assert update_notices.base_note(target) == ""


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
