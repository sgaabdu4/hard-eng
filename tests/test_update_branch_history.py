"""The order of two releases stays right after a person rewrote the update branch: an older release never goes out, a newer one does, and the session note says ready only where `update-pr` publishes."""

import json
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from typing import NamedTuple
from unittest.mock import Mock

import pytest
import update
import update_checkout
import update_pr
import update_runner
from conftest import commit, git
from test_update_base import update_result
from test_update_pr import (
    BRANCH,
    fix_update_branch,
    land,
    newer_release,
    use_fake_gh,
)
from test_update_release_order import (
    MARKER,
    NO_ANSWER,
    NO_INSTALL,
    OLDER_NOTE,
    READY,
    REASON_ABOVE,
    SAME_NOTE,
    UNFINISHED,
    UNREADABLE_NOTE,
    base_steps,
    fixed_and_overtaken,
    in_repair,
    on_origin,
    update_pr_says,
    updater_commit,
)
from test_update_release_order import Row as RepairRow

ALREADY = "is already on origin/main; this checkout does not hold it yet."
ON_DEFAULT = (
    "is already on the default branch of origin; this checkout does not hold it yet. "
    "On that branch: `git pull`. On another branch: `git rebase origin/HEAD`."
)
DEFAULT = "refs/remotes/origin/HEAD"
NEUTRAL = (
    "hard-eng/update holds Hard Eng update {held}. This note cannot tell if it can be "
    "published: run `python3 .hooks/hard-eng.py update`, which names the next step if "
    "there is one."
)


class Cell(NamedTuple):
    """What the branch holds, what the base did after it was built, how a person rewrote it, and the answer of both commands."""

    branch: str
    base: str
    history: str
    says: str
    asked: int = 0
    pushed: bool = False


STATES = {
    "1-3": ("first", "second"),
    "2-4": ("first", "landed second"),
    "5-7": ("first", "first"),
    "6-8": ("first", "landed"),
    "9-11": ("first", ""),
    "9x-11x": ("second", "first"),
    "10-12": ("first", "landed reverted"),
    "10x-12x": ("second", "landed reverted first"),
    "13-15": ("none", ""),
    "14-16": ("none", "landed"),
    "17-19": ("first", "gone"),
    "18-20": ("first", "landed gone"),
    "17d-19d": ("first", "damaged"),
    "18d-20d": ("first", "landed damaged"),
    "21-23": ("first", "second offline"),
    "22-24": ("first", "landed second offline"),
    "repair": ("repair", ""),
    "reverted repair": ("reverted repair", ""),
}
OLD_KEPT = {
    "1-3": (OLDER_NOTE, 1, False),
    "2-4": (OLDER_NOTE, 1, False),
    "5-7": (SAME_NOTE, 0, False),
    "6-8": (SAME_NOTE, 0, False),
    "9-11": (UNFINISHED, 0, True),
    "9x-11x": (UNFINISHED, 1, True),
    "10-12": (UNFINISHED, 0, True),
    "10x-12x": (UNFINISHED, 1, True),
    "13-15": (UNREADABLE_NOTE, 0, False),
    "14-16": (UNREADABLE_NOTE, 0, False),
    "17-19": (NO_INSTALL, 0, False),
    "18-20": (NO_INSTALL, 0, False),
    "17d-19d": (NO_INSTALL, 0, True),
    "18d-20d": (NO_INSTALL, 0, True),
    "21-23": (NO_ANSWER, 1, False),
    "22-24": (NO_ANSWER, 1, False),
    "repair": (UNFINISHED, 0, True),
    "reverted repair": (UNFINISHED, 0, True),
}
NEW_KEPT = {
    "1-3": SAME_NOTE,
    "2-4": SAME_NOTE,
    "9x-11x": SAME_NOTE,
    "10x-12x": SAME_NOTE,
    "17-19": NO_INSTALL,
    "18-20": NO_INSTALL,
    "17d-19d": NO_INSTALL,
    "18d-20d": NO_INSTALL,
    "21-23": SAME_NOTE,
    "22-24": SAME_NOTE,
}
CELLS = {
    **{
        f"{name}, old marker": Cell(*STATES[name], "rebased old", *row)
        for name, row in OLD_KEPT.items()
    },
    **{
        f"{name}, new marker": Cell(*STATES[name], "rebased new", says)
        for name, says in NEW_KEPT.items()
    },
    "1-3, typed by hand": Cell("first", "second", "typed", OLDER_NOTE, 1),
    "1-3, merged by hand": Cell("first", "second", "merged", OLDER_NOTE, 1),
    "9x-11x, typed by hand": Cell("second", "first", "typed", UNFINISHED, 1, True),
    "9x-11x, merged by hand": Cell("second", "first", "merged", UNFINISHED, 1, True),
    "repair, then a release": Cell("repair", "second", "", OLDER_NOTE, 1),
    "repair, then a release, old marker": Cell(
        "repair", "second", "rebased old", OLDER_NOTE, 1
    ),
    "9-11, typed by hand": Cell("first", "", "typed", UNFINISHED, 1, True),
    "9-11, merged by hand": Cell("first", "", "merged", UNFINISHED, 0, True),
    "9-11, another clone": Cell("first", "", "cloned", UNFINISHED, 0, True),
    "9-11, amended by update-pr": Cell("first", "", "amended", UNFINISHED, 0, True),
    "9-11, an older Hard Eng": Cell("first", "", "unsaid", UNFINISHED, 0, True),
    "9-11, an older Hard Eng, another clone": Cell(
        "first", "", "unsaid cloned", UNFINISHED, 1, True
    ),
}


def add_a_fix(work: Path) -> None:
    (work / "fix.txt").write_text("fix\n")
    commit(work, "Fix the update")


def run_git(work: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", "-c", "core.editor=true", *args],
        cwd=work,
        capture_output=True,
        text=True,
        check=False,
    )


def keep_the_marker(work: Path, side: str) -> None:
    """A person settles the conflict of the release marker with one side."""
    held = run_git(work, "show", f"{side}:{MARKER}")
    if held.returncode:
        git(work, "rm", "-q", "--ignore-unmatch", MARKER)
    else:
        (work / MARKER).write_text(held.stdout)
        git(work, "add", MARKER)


def rebase(work: Path, side: str) -> None:
    done = run_git(work, "rebase", "--reapply-cherry-picks", "origin/main")
    for _ in range(3):
        if done.returncode == 0:
            break
        keep_the_marker(work, side)
        done = run_git(work, "rebase", "--continue")
    assert done.returncode == 0, done.stderr


def merge(work: Path) -> None:
    """The branch starts again at the base and takes the old commits with a merge."""
    old = git(work, "rev-parse", "HEAD")
    git(work, "reset", "-q", "--hard", "origin/main")
    run_git(work, "merge", "--no-ff", "--no-commit", old)
    keep_the_marker(work, "MERGE_HEAD")
    git(work, "commit", "-q", "-m", "Merge the update")


def type_the_release(work: Path) -> None:
    """The branch starts again at the base, and a person commits the marker of the old commits."""
    old = git(work, "rev-parse", "HEAD")
    git(work, "reset", "-q", "--hard", "origin/main")
    git(work, "checkout", "-q", old, "--", MARKER)
    git(work, "commit", "-q", "-m", "Take the update by hand")
    add_a_fix(work)


def amend(work: Path) -> None:
    """`update-pr` puts the debt record into the update commit; the fix comes after it."""
    fix = git(work, "rev-parse", "HEAD")
    git(work, "reset", "-q", "--hard", "HEAD~1")
    record = '{"version": 1, "gates": {}, "rules": {}}'
    (work / update_pr.DEBT_FILE).write_text(record)
    git(work, "add", update_pr.DEBT_FILE)
    git(work, "commit", "-q", "--amend", "--no-edit")
    git(work, "cherry-pick", fix)


def leave_unsaid(target: Path) -> None:
    """The update commit as an older Hard Eng wrote it: one line, and the record of the updater in this clone."""
    fix = git(target, "rev-parse", BRANCH)
    work = target.parent / "older"
    git(target, "worktree", "add", "-q", "--detach", str(work), f"{BRANCH}~1")
    subject = git(work, "log", "-1", "--format=%s")
    git(work, "commit", "-q", "--amend", "-m", subject)
    update_checkout.set_update_branch(
        target, git(work, "rev-parse", "HEAD"), fix, update_checkout.PREPARED_UPDATE
    )
    git(work, "switch", "-q", BRANCH)
    git(work, "cherry-pick", fix)
    git(target, "worktree", "remove", "--force", str(work))


def fetch_again(target: Path) -> None:
    """The branch as another clone holds it: the same commits, and no record of who wrote them."""
    tip = git(target, "rev-parse", BRANCH)
    git(target, "branch", "-D", BRANCH)
    git(target, "branch", BRANCH, tip)


def rewrite(target: Path, history: str) -> None:
    acts: dict[str, Callable[[Path], None]] = {
        "rebased old": lambda work: rebase(work, "REBASE_HEAD"),
        "rebased new": lambda work: rebase(work, "HEAD"),
        "merged": merge,
        "typed": type_the_release,
        "amended": amend,
    }
    if "unsaid" in history:
        leave_unsaid(target)
    if "cloned" in history:
        fetch_again(target)
    if history in acts:
        work = target.parent / "rewriting"
        git(target, "worktree", "add", "-q", str(work), BRANCH)
        acts[history](work)
        git(target, "worktree", "remove", "--force", str(work))


def build_the_branch(target: Path, cell: Cell, revision: str) -> str:
    work = target.parent / "work"
    git(target, "worktree", "add", "-q", "-b", BRANCH, str(work), "origin/main")
    built = updater_commit(work, revision)
    if cell.branch == "none":
        (work / MARKER).write_text("{")
        commit(work, "Damage the release marker")
    add_a_fix(work)
    git(target, "worktree", "remove", "--force", str(work))
    return built


def in_cell(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch, cell: Cell
) -> Mock:
    """The state of the cell, with a fix of a person on the branch; the count of the order questions."""
    source, target, _ = feature
    use_fake_gh(monkeypatch)
    asked = Mock(side_effect=update_pr.revision_follows)
    monkeypatch.setattr(update_pr, "revision_follows", asked)
    git(target, "fetch", "-q", "origin")
    first, second = (newer_release(source, monkeypatch, n) for n in ("one", "two"))
    releases = {"first": first, "second": second, "none": first}
    built = ""
    if "repair" in cell.branch:
        in_repair(target, RepairRow(cell.branch, "", False, READY), monkeypatch)
        fix_update_branch(target)
        git(target, "worktree", "remove", "--force", str(target.parent / "fixing"))
    else:
        built = build_the_branch(target, cell, releases[cell.branch])
    steps = base_steps(built, releases)
    monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))

    def move_the_base(landing: Path) -> None:
        for step in cell.base.split():
            steps[step](landing)
        (landing / "later.txt").write_text("later\n")
        commit(landing, "Other work")

    land(target, move_the_base)
    rewrite(target, cell.history)
    if "offline" in cell.base:
        monkeypatch.setenv("GIT_CONFIG_KEY_0", "url.file:///no-such-source.insteadOf")
    return asked


@pytest.mark.parametrize("cell", CELLS.values(), ids=CELLS)
def test_the_history_table_gives_each_cell_its_result(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    cell: Cell,
) -> None:
    """The columns for a branch that nobody rewrote are the rows of `test_update_release_order.py`."""
    _, target, remote = feature
    asked = in_cell(feature, monkeypatch, cell)
    kept = git(target, "rev-parse", BRANCH)
    assert update_runner.apply_update(target) == 0
    said = update_result(target)
    assert cell.says in said
    assert READY not in said
    assert asked.call_count == cell.asked
    code, printed = update_pr_says(target, monkeypatch, capsys)
    assert bool(on_origin(remote)) is cell.pushed, printed
    assert asked.call_count == 2 * cell.asked
    assert code == (cell.says == NO_ANSWER)
    if not cell.pushed:
        assert cell.says in printed
    assert git(target, "rev-parse", BRANCH) == kept


def test_an_older_update_that_a_person_rebased_is_not_published(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """The steps of the report, with releases that the updater itself builds."""
    _, target, remote = feature
    gh = use_fake_gh(monkeypatch)
    fixed_and_overtaken(feature, monkeypatch)
    git(target, "fetch", "-q", "origin")
    work = target.parent / "rewriting"
    git(target, "worktree", "add", "-q", str(work), BRANCH)
    git(work, "rebase", "-q", "-X", "theirs", "origin/main")
    git(target, "worktree", "remove", "--force", str(work))
    code, printed = update_pr_says(target, monkeypatch, capsys)
    assert on_origin(remote) == "", printed
    assert (code, gh.calls) == (0, [])
    assert f"{OLDER_NOTE}\n{REASON_ABOVE}" in printed


class Held(NamedTuple):
    """The base after the branch was built, how a person rewrote the branch, and the note."""

    base: str
    note: str
    history: str = ""


NOTES = {
    "the base kept its release": Held("same", "ready"),
    "the same, rebased by hand": Held("same", "ready", "rebased old"),
    "landed and reverted": Held("next old", "ready"),
    "the base has the release": Held("next", "already"),
    "the base has another release": Held("other", "neutral"),
    "the same, the old marker kept": Held("other", "neutral", "rebased old"),
    "the same, the new marker kept": Held("other", "already other", "rebased new"),
    "the same, typed by hand": Held("other", "neutral", "typed"),
    "no source file on the base": Held("gone", "neutral"),
    "a damaged source file on the base": Held("damaged", "neutral"),
    "merged by hand, the base kept its release": Held("same", "ready", "merged"),
    "typed by hand, the base kept its release": Held("same", "neutral", "typed"),
}
OLD, NEXT, OTHER = "a" * 40, "b" * 40, "c" * 40


def move_origin(root: Path, base: str) -> None:
    git(root, "switch", "-q", "--detach", "origin/main")
    marks = {"next": NEXT, "other": OTHER, "old": OLD}
    for step in base.split():
        if step == "gone":
            git(root, "rm", "-q", MARKER)
        elif step == "damaged":
            (root / MARKER).write_text("{")
        elif step in marks:
            (root / MARKER).write_text(json.dumps({"revision": marks[step]}))
        (root / "later.txt").write_text(f"{step}\n")
        commit(root, "Other work")
    git(root, "update-ref", "refs/remotes/origin/main", "HEAD")


def hold_an_update(root: Path, held: Held, base: str = "main") -> None:
    """A checkout with the old release, the update branch with the next one and a fix, and what this clone knows of origin."""
    (root / MARKER).parent.mkdir()
    (root / MARKER).write_text(json.dumps({"revision": OLD}))
    commit(root, "installed")
    start = git(root, "branch", "--show-current")
    git(root, "update-ref", "refs/remotes/origin/main", "HEAD")
    git(root, "switch", "-qc", BRANCH)
    updater_commit(root, NEXT)
    add_a_fix(root)
    move_origin(root, held.base)
    git(root, "switch", "-q", start)
    rewrite(root, held.history)
    if base != "main":
        git(root, "update-ref", f"refs/remotes/origin/{base}", "origin/main")
        git(
            root,
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            f"refs/remotes/origin/{base}",
        )
        git(root, "update-ref", "-d", "refs/remotes/origin/main")


@pytest.mark.parametrize("held", NOTES.values(), ids=NOTES)
def test_the_note_says_ready_only_where_update_pr_publishes(
    repository: Path, held: Held
) -> None:
    hold_an_update(repository, held)
    words = {
        "ready": update_runner.ready_message(NEXT),
        "neutral": NEUTRAL.format(held=NEXT),
        "already": f"Hard Eng update {NEXT} {ALREADY}",
        "already other": f"Hard Eng update {OTHER} {ALREADY}",
    }
    assert update_runner.freshness_note(repository).startswith(words[held.note])


@pytest.mark.parametrize(
    ("base", "note"), [("same", "ready"), ("other", "neutral")], ids=["same", "other"]
)
def test_the_note_reads_the_default_branch_of_a_project_with_another_name(
    repository: Path, base: str, note: str
) -> None:
    hold_an_update(repository, Held(base, note), "trunk")
    words = {
        "ready": update_runner.ready_message(NEXT),
        "neutral": NEUTRAL.format(held=NEXT),
    }
    assert update_runner.freshness_note(repository) == words[note]


def test_the_note_reads_the_default_branch_before_a_left_over_main(
    repository: Path,
) -> None:
    """The project names no shipping base and origin has two branches that can be its base; when their releases differ, one of them is stale and the note cannot tell which."""
    hold_an_update(repository, Held("same", "ready"), "trunk")
    ready = update_runner.ready_message(NEXT)
    neutral = NEUTRAL.format(held=NEXT)
    already = f"Hard Eng update {NEXT} {ON_DEFAULT}"
    main, trunk = "refs/remotes/origin/main", "refs/remotes/origin/trunk"
    assert update_runner.freshness_note(repository) == ready
    git(repository, "update-ref", main, BRANCH)
    assert update_runner.freshness_note(repository) == neutral
    git(repository, "update-ref", main, trunk)
    assert update_runner.freshness_note(repository) == ready
    git(repository, "update-ref", trunk, BRANCH)
    assert update_runner.freshness_note(repository) == neutral
    git(repository, "update-ref", main, BRANCH)
    assert update_runner.freshness_note(repository) == already


def name_the_shipping_base(root: Path, base: str) -> None:
    settings = root / "hard-eng.gates.json"
    named = json.loads(settings.read_text()) if settings.exists() else {}
    named["shipping"] = {"base": base}
    settings.write_text(json.dumps(named))


@pytest.mark.parametrize("main", ["old", "next"])
@pytest.mark.parametrize("default", ["gone", "damaged"])
def test_the_note_is_neutral_when_the_default_branch_gives_no_release(
    repository: Path, default: str, main: str
) -> None:
    """Origin's default branch is here with no release to read, so a left over `main` cannot speak for it; with no default branch in this clone, `main` still does."""
    hold_an_update(repository, Held(default, "neutral"), "trunk")
    left = f"{BRANCH}~2" if main == "old" else BRANCH
    git(repository, "update-ref", "refs/remotes/origin/main", left)
    assert update_runner.freshness_note(repository) == NEUTRAL.format(held=NEXT)
    git(repository, "symbolic-ref", "-d", DEFAULT)
    words = {
        "old": update_runner.ready_message(NEXT),
        "next": f"Hard Eng update {NEXT} {ALREADY}",
    }
    assert update_runner.freshness_note(repository).startswith(words[main])


@pytest.mark.parametrize("develop", ["no branch", "no marker", "a damaged marker"])
def test_the_note_says_ready_only_from_the_named_shipping_base(
    repository: Path, develop: str
) -> None:
    """The project ships to develop, whose release cannot be read here, and origin's default branch keeps the old release."""
    hold_an_update(repository, Held("same", "ready"))
    git(repository, "symbolic-ref", DEFAULT, "refs/remotes/origin/main")
    if develop != "no branch":
        start = git(repository, "branch", "--show-current")
        git(repository, "switch", "-q", "--detach", "origin/main")
        if develop == "no marker":
            git(repository, "rm", "-q", MARKER)
        else:
            (repository / MARKER).write_text("{")
        (repository / "later.txt").write_text("develop\n")
        commit(repository, "Other work on develop")
        git(repository, "update-ref", "refs/remotes/origin/develop", "HEAD")
        git(repository, "switch", "-qf", start)
    name_the_shipping_base(repository, "develop")
    note = update_runner.freshness_note(repository)
    assert note == NEUTRAL.format(held=NEXT)


def test_the_note_names_no_rebase_onto_a_branch_that_is_not_the_shipping_base(
    repository: Path,
) -> None:
    """The project ships to develop, which this clone never fetched, and origin's default branch holds the update."""
    hold_an_update(repository, Held("same", "ready"), "trunk")
    git(repository, "update-ref", "refs/remotes/origin/trunk", BRANCH)
    name_the_shipping_base(repository, "develop")
    note = update_runner.freshness_note(repository)
    assert "git rebase" not in note and NEXT in note


COUNT = """
import sys
sys.path.insert(0, sys.argv[1])
import update_runner
from pathlib import Path
found = []
sys.addaudithook(lambda event, _: found.append(event))
update_runner.freshness_note(Path.cwd())
wanted = ("open", "subprocess.Popen", "import")
print(*(found.count(event) for event in wanted))
"""


@pytest.mark.parametrize(
    "name",
    [
        "the base kept its release",
        "the base has another release",
        "the base has the release",
    ],
)
def test_the_note_opens_and_starts_what_it_did_before(
    repository: Path, name: str
) -> None:
    """File opens, processes and imports of the note in a state where a branch waits, measured before the change."""
    hold_an_update(repository, NOTES[name])
    git(repository, "symbolic-ref", DEFAULT, "refs/remotes/origin/main")
    hooks = str(Path(update_runner.__file__).parent)
    ran = subprocess.run(
        [sys.executable, "-c", COUNT, hooks],
        cwd=repository,
        capture_output=True,
        text=True,
        check=True,
    )
    assert ran.stdout.split() == ["6", "2", "0"]
