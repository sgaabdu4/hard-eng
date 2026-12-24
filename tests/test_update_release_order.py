"""An update branch goes out only when it holds the release of the base or a newer one and changes a file there: `update` and `update-pr` answer the same in each state, and each step that they print works."""

import json
import re
from collections.abc import Callable
from functools import partial
from pathlib import Path
from typing import NamedTuple
from unittest.mock import Mock

import pytest
import update
import update_pr
import update_runner
from conftest import commit, git
from test_update_base import ships_to_main, update_result
from test_update_pr import (
    BRANCH,
    fix_update_branch,
    land,
    newer_release,
    other_checkout,
    plan_a_backend,
    publish,
    use_fake_gh,
)
from test_update_pr_rerun import cancel_the_repair

MARKER = update.SOURCE_FILE
UPDATE = "python3 .hooks/hard-eng.py update"
ORIGIN_STEPS = (
    " origin/hard-eng/update holds commits too. Keep them on a new branch in this clone: "
    "`git fetch origin`, then `git branch <name>-origin origin/hard-eng/update`. Then delete "
    "hard-eng/update on origin, which closes its open pull request: `git push "
    "--force-with-lease=hard-eng/update:<name>-origin origin --delete hard-eng/update`."
)
KEPT = (
    "Hard Eng update branch hard-eng/update holds commits that the base branch lacks, "
    "{state}. First rename that branch, which keeps its commits: `git branch -m "
    "hard-eng/update <name>`.{origin} Then run `python3 .hooks/hard-eng.py update`: it "
    "prepares the next release when one is available. Your commits stay in this clone, on "
    "each branch that you named."
)
OLDER = "on top of an older release than the base branch holds"
UNREADABLE = "and no release can be read from hard-eng/update"
OLDER_NOTE = f"No update was prepared. {KEPT.format(state=OLDER, origin='')}"
UNREADABLE_NOTE = f"No update was prepared. {KEPT.format(state=UNREADABLE, origin='')}"
SAME_NOTE = "on top of a release that the base branch already holds. First rename"
UNFINISHED = (
    "holds unfinished work; finish it with `python3 .hooks/hard-eng.py update-pr`"
)
READY = "ready on hard-eng/update"
NO_NEWER = (
    "No newer CI-verified Hard Eng revision is available. The installed release was "
    "read from origin/main."
)
NO_INSTALL = "Hard Eng updates start after the Hard Eng install is on the base branch of a remote."
REASON_ABOVE = "Nothing was published: the lines above give the reason."
CURRENT = "Nothing to publish: Hard Eng is current on main."
NO_ANSWER = (
    f"Hard Eng could not read from {update.REPOSITORY} which release is newer, the one "
    "on hard-eng/update or the one on the base branch. hard-eng/update stays as it is. "
    "When that repository answers, run `python3 .hooks/hard-eng.py update`"
)


class Row(NamedTuple):
    """The release of the branch, what the base did after the branch was built, and what the two commands then say."""

    branch: str
    base: str
    person: bool
    says: str
    then: str = REASON_ABOVE
    asked: int = 0
    pushed: bool = False


ROWS = {
    "1": Row("first", "second", False, NO_NEWER, CURRENT),
    "2": Row("first", "landed second", False, NO_NEWER, CURRENT),
    "3": Row("first", "second", True, OLDER_NOTE, asked=1),
    "4": Row("first", "landed second", True, OLDER_NOTE, asked=1),
    "5": Row("first", "first", False, NO_NEWER, CURRENT),
    "6": Row("first", "landed", False, NO_NEWER, CURRENT),
    "7": Row("first", "first", True, SAME_NOTE, SAME_NOTE),
    "8": Row("first", "landed", True, SAME_NOTE, SAME_NOTE),
    "9": Row("first", "", False, READY, "", pushed=True),
    "10": Row("first", "landed reverted", False, READY, "", pushed=True),
    "11": Row("first", "", True, UNFINISHED, "", pushed=True),
    "11x": Row("second", "first", True, UNFINISHED, "", 1, pushed=True),
    "12": Row("first", "landed reverted", True, UNFINISHED, "", pushed=True),
    "12x": Row("second", "landed reverted first", True, UNFINISHED, "", 1, pushed=True),
    "13": Row("none", "", False, NO_NEWER, CURRENT),
    "14": Row("none", "landed", False, NO_NEWER, CURRENT),
    "15": Row("none", "", True, UNREADABLE_NOTE),
    "16": Row("none", "landed", True, UNREADABLE_NOTE),
    "17": Row("first", "gone", False, NO_INSTALL),
    "18": Row("first", "landed gone", False, NO_INSTALL),
    "19": Row("first", "gone", True, NO_INSTALL),
    "20": Row("first", "landed gone", True, NO_INSTALL),
    "17d": Row("first", "damaged", False, NO_INSTALL),
    "18d": Row("first", "landed damaged", False, NO_INSTALL),
    "19d": Row("first", "damaged", True, NO_INSTALL, "", pushed=True),
    "20d": Row("first", "landed damaged", True, NO_INSTALL),
    "21": Row("first", "second offline", False, NO_NEWER, CURRENT),
    "22": Row("first", "landed second offline", False, NO_NEWER, CURRENT),
    "23": Row("first", "second offline", True, NO_ANSWER, NO_ANSWER, asked=1),
    "24": Row("first", "landed second offline", True, NO_ANSWER, NO_ANSWER, asked=1),
    "repair": Row("repair", "", False, READY, "", pushed=True),
    "reverted repair": Row("reverted repair", "", False, NO_NEWER, CURRENT),
}


def set_marker(checkout: Path, revision: str, subject: str) -> str:
    path = checkout / MARKER
    path.write_text(json.dumps({**json.loads(path.read_text()), "revision": revision}))
    return commit(checkout, subject)


def hold_release(checkout: Path, revision: str) -> str:
    return set_marker(checkout, revision, f"{update_pr.UPDATE_SUBJECT}{revision}")


def updater_commit(work: Path, revision: str) -> str:
    """The commit of the updater itself, so it says what the updater says."""
    marker = json.loads((work / MARKER).read_text())
    changes: dict[str, str | None] = {
        MARKER: json.dumps({**marker, "revision": revision}),
        ".hooks/note.md": f"{revision}\n",
    }
    update_runner.commit_update(work, changes, {}, revision)
    return git(work, "rev-parse", "HEAD")


def build_the_branch(target: Path, row: Row, revision: str) -> str:
    """The update commit of the row, below the commit of a person; its place."""
    git(target, "fetch", "-q", "origin")
    work = target.parent / "work"
    git(target, "worktree", "add", "-q", "-b", BRANCH, str(work), "origin/main")
    built = updater_commit(work, revision)
    if row.branch == "none":
        (work / MARKER).write_text("{")
        commit(work, "Damage the release marker")
    if row.person:
        (work / "fix.txt").write_text("fix\n")
        commit(work, "Fix the update")
    git(target, "worktree", "remove", "--force", str(work))
    return built


def take_the_update(landing: Path, built: str) -> None:
    git(landing, "cherry-pick", built)
    git(landing, "commit", "-q", "--amend", "-m", "Update Hard Eng (#1)")


def drop_the_install(landing: Path) -> None:
    git(landing, "rm", "-q", MARKER)
    commit(landing, "Remove the install")


def damage_the_install(landing: Path) -> None:
    (landing / MARKER).write_text('{"revision": 5}')
    commit(landing, "Damage the source file")


def base_steps(
    built: str, releases: dict[str, str]
) -> dict[str, Callable[[Path], object]]:
    return {
        "landed": partial(take_the_update, built=built),
        "reverted": lambda landing: git(landing, "revert", "--no-edit", "HEAD"),
        "first": partial(hold_release, revision=releases["first"]),
        "second": partial(hold_release, revision=releases["second"]),
        "gone": drop_the_install,
        "damaged": damage_the_install,
        "offline": lambda _landing: None,
    }


def in_repair(target: Path, row: Row, monkeypatch: pytest.MonkeyPatch) -> None:
    plan_a_backend(target, monkeypatch)
    assert READY in update_runner.locked_update(target, repair=True)
    if "reverted" in row.branch:
        cancel_the_repair(target)


def in_row(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch, row: Row
) -> Mock:
    """The state of the row, made of commits that move the release marker; the count of the order questions."""
    source, target, _ = feature
    use_fake_gh(monkeypatch)
    asked = Mock(side_effect=update_pr.revision_follows)
    monkeypatch.setattr(update_pr, "revision_follows", asked)
    if "repair" in row.branch:
        in_repair(target, row, monkeypatch)
        return asked
    first, second = (newer_release(source, monkeypatch, n) for n in ("one", "two"))
    releases = {"first": first, "second": second, "none": first}
    built = build_the_branch(target, row, releases[row.branch])
    steps = base_steps(built, releases)

    def move_the_base(landing: Path) -> None:
        for step in row.base.split():
            steps[step](landing)
        (landing / "later.txt").write_text("later\n")
        commit(landing, "Other work")

    if row.base:
        land(target, move_the_base)
    newest = Mock(return_value=first if row.says == READY else None)
    monkeypatch.setattr(update, "latest_verified", newest)
    if "offline" in row.base:
        monkeypatch.setenv("GIT_CONFIG_KEY_0", "url.file:///no-such-source.insteadOf")
    return asked


def update_pr_says(
    target: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> tuple[int, str]:
    """The exit code and the lines of `update-pr`; the command prints an error and exits with 1."""
    capsys.readouterr()
    try:
        code = publish(target, monkeypatch)
    except ValueError as error:
        return 1, str(error)
    return code, capsys.readouterr().out


def on_origin(remote: Path) -> str:
    return git(remote, "for-each-ref", "--format=%(objectname)", f"refs/heads/{BRANCH}")


def steps_of(text: str) -> list[str]:
    return [
        step.replace("<name>", "kept") for step in re.findall(r"`(git [^`]+)`", text)
    ]


def do(target: Path, steps: list[str]) -> None:
    for step in steps:
        git(target, *step.split()[1:])


@pytest.mark.parametrize("row", ROWS.values(), ids=ROWS)
def test_the_release_table_gives_each_state_its_result(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    row: Row,
) -> None:
    """`update-pr` alone, as the first command in the state."""
    _, target, remote = feature
    asked = in_row(feature, monkeypatch, row)
    kept = git(target, "rev-parse", BRANCH)
    code, printed = update_pr_says(target, monkeypatch, capsys)
    assert row.then in printed
    if row.then == REASON_ABOVE:
        assert f"{row.says}\n{REASON_ABOVE}" in printed
    assert code == (row.then == NO_ANSWER)
    assert bool(on_origin(remote)) is row.pushed, printed
    assert asked.call_count == row.asked
    if row.says != READY:
        assert git(target, "rev-parse", BRANCH) == kept


@pytest.mark.parametrize("row", ROWS.values(), ids=ROWS)
def test_update_and_update_pr_agree_in_every_state(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    row: Row,
) -> None:
    """`update` names `update-pr` exactly where `update-pr` then publishes, except for a damaged source file on the base (row 19d), which stays as it was."""
    _, target, remote = feature
    asked = in_row(feature, monkeypatch, row)
    assert update_runner.apply_update(target) == 0
    said = update_result(target)
    assert row.says in said
    assert ("Hard Eng update failed: " in said) is (row.says == NO_ANSWER)
    assert asked.call_count == row.asked
    _, printed = update_pr_says(target, monkeypatch, capsys)
    named = update_runner.UPDATE_COMMAND in said
    assert bool(on_origin(remote)) is row.pushed, printed
    assert named is row.pushed or row is ROWS["19d"]


def test_an_older_update_with_a_commit_of_a_person_is_not_published(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _, target, remote = feature
    gh = use_fake_gh(monkeypatch)
    fixed_and_overtaken(feature, monkeypatch)
    _, printed = update_pr_says(target, monkeypatch, capsys)
    assert on_origin(remote) == "", printed
    assert gh.calls == []


def fixed_and_overtaken(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    """A person fixes the prepared update, and the base takes a newer release."""
    source, target, _ = feature
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    fix_update_branch(target)
    git(target, "worktree", "remove", "--force", str(target.parent / "fixing"))
    base_takes_the_next(feature, monkeypatch)


def base_takes_the_next(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    """Another clone builds the next release, and the base takes it."""
    source, target, remote = feature
    newer_release(source, monkeypatch, "second update")
    other = other_checkout(target, remote)
    assert update_runner.apply_update(other) == 0
    git(other, "push", "-q", "--no-verify", "origin", f"{BRANCH}:main")


@pytest.mark.parametrize(
    ("state", "pushed"),
    [
        (OLDER, ""),
        (OLDER, "same"),
        (OLDER, "ahead"),
        (UNREADABLE, ""),
        (UNREADABLE, "same"),
    ],
    ids=["older", "older-same", "older-ahead", "unreadable", "unreadable-same"],
)
@pytest.mark.parametrize("newer", [False, True], ids=["no-newer", "newer"])
def test_the_printed_steps_for_an_older_release_keep_the_commits_and_build_again(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    state: str,
    pushed: str,
    newer: bool,
) -> None:
    source, target, remote = feature
    use_fake_gh(monkeypatch)
    ships_to_main(target)
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    fixing = target.parent / "fixing"
    fix_update_branch(target)
    if state == UNREADABLE:
        git(fixing, "rm", "-q", MARKER)
        commit(fixing, "Drop the release marker")
    kept = late = git(fixing, "rev-parse", "HEAD")
    if pushed:
        git(fixing, "push", "-q", "--no-verify", "origin", BRANCH)
    if pushed == "ahead":
        (fixing / "late.txt").write_text("late\n")
        late = commit(fixing, "A fix that only origin holds")
        git(fixing, "push", "-q", "--no-verify", "origin", BRANCH)
        git(fixing, "reset", "-q", "--hard", kept)
    git(target, "worktree", "remove", "--force", str(fixing))
    if state == OLDER:
        base_takes_the_next(feature, monkeypatch)
    third = newer_release(source, monkeypatch, "third update") if newer else ""
    if not newer:
        monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))

    note = KEPT.format(state=state, origin=ORIGIN_STEPS if pushed else "")
    code, printed = update_pr_says(target, monkeypatch, capsys)
    assert (code, on_origin(remote)) == (0, late if pushed else "")
    assert printed.endswith(f"No update was prepared. {note}\n{REASON_ABOVE}\n")
    assert update_runner.apply_update(target) == 0
    said = update_result(target).partition(": ")[2].strip()
    assert said == f"No update was prepared. {note}"

    do(target, steps_of(said))
    assert update_runner.apply_update(target) == 0
    assert (READY if newer else NO_NEWER) in update_result(target)
    assert git(target, "rev-parse", "kept") == kept
    if pushed:
        assert git(target, "rev-parse", "kept-origin") == late
    code, printed = update_pr_says(target, monkeypatch, capsys)
    assert code == 0, printed
    if newer:
        assert third in git(remote, "show", f"{BRANCH}:{MARKER}")
    else:
        assert CURRENT in printed


@pytest.mark.parametrize("edited", [False, True], ids=["clean", "edited"])
@pytest.mark.parametrize("place", ["linked", "main"])
@pytest.mark.parametrize("state", ["older", "reverted repair"])
def test_the_steps_for_a_checkout_that_holds_the_update_branch_work(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    state: str,
    place: str,
    edited: bool,
) -> None:
    """Each refusal names a step; after the named steps `update` builds or finds no newer release, and no commit is lost."""
    _, target, remote = feature
    in_row(feature, monkeypatch, ROWS["3" if state == "older" else state])
    kept = git(target, "rev-parse", BRANCH)
    if place == "main":
        git(target, "switch", "-q", BRANCH)
        holder = target
    else:
        holder = target.parent / "linked"
        git(target, "worktree", "add", "-q", str(holder), BRANCH)
    if edited:
        (holder / "project.txt").write_text("an edit\n")

    code, printed = update_pr_says(target, monkeypatch, capsys)
    refused = edited or state == "older" or place == "main"
    assert code == refused, printed
    assert on_origin(remote) == ""
    if edited:
        assert f"The checkout {holder} has edits that are not committed." in printed
        assert "switch --detach`; the edits stay in" in printed
        git(holder, "stash", "push", "--include-untracked")
        code, printed = update_pr_says(target, monkeypatch, capsys)
        assert code == (state == "older" or place == "main"), printed
    if state == "older":
        preserve = f"{holder} holds unfinished work. Preserve its commits on another branch, then rerun `{UPDATE}`."
        assert printed == preserve
        git(target, "branch", "kept", BRANCH)
        code, printed = update_pr_says(target, monkeypatch, capsys)
        assert code == (place == "main"), printed
        assert git(target, "rev-parse", "kept") == kept
    if place == "main":
        switch = f"{BRANCH} is checked out in {holder}; switch the main checkout to another branch, then rerun `{UPDATE}`."
        assert printed == switch
        git(target, "switch", "-q", "feature/work")
    assert update_runner.apply_update(target) == 0
    assert NO_NEWER in update_result(target)


@pytest.mark.parametrize(
    ("name", "says"), [("3", OLDER_NOTE), ("11x", UNFINISHED)], ids=["older", "newer"]
)
def test_no_answer_about_the_order_stops_both_commands(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    name: str,
    says: str,
) -> None:
    """The commands change nothing, and only `update` calls its own step a second run; when the repository answers, the named command gives the answer of the table."""
    source, target, remote = feature
    in_row(feature, monkeypatch, ROWS[name])
    kept = git(target, "rev-parse", BRANCH)
    monkeypatch.setenv("GIT_CONFIG_KEY_0", "url.file:///no-such-source.insteadOf")
    assert update_pr_says(target, monkeypatch, capsys) == (1, f"{NO_ANSWER}.")
    assert update_runner.apply_update(target) == 0
    failed = update_result(target).partition(": ")[2].strip()
    assert failed == f"Hard Eng update failed: {NO_ANSWER} again."
    assert (git(target, "rev-parse", BRANCH), on_origin(remote)) == (kept, "")
    monkeypatch.setenv("GIT_CONFIG_KEY_0", f"url.{source.as_uri()}.insteadOf")
    assert update_runner.apply_update(target) == 0
    assert says in update_result(target)


def test_a_reverted_newer_update_is_published_with_the_commits_of_a_person(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _, target, remote = feature
    in_row(feature, monkeypatch, ROWS["12"])
    code, printed = update_pr_says(target, monkeypatch, capsys)
    assert code == 0, printed
    assert on_origin(remote) == git(target, "rev-parse", BRANCH)
    assert git(remote, "show", f"{BRANCH}:fix.txt") == "fix"


@pytest.mark.parametrize("state", ["19", "19d"], ids=["no file", "damaged file"])
def test_a_base_with_no_readable_release(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    state: str,
) -> None:
    """After the install is on the base, the held branch goes out."""
    _, target, remote = feature
    in_row(feature, monkeypatch, ROWS[state])
    code, printed = update_pr_says(target, monkeypatch, capsys)
    assert code == 0, printed
    assert bool(on_origin(remote)) is (state == "19d")

    def install_again(landing: Path) -> None:
        git(landing, "revert", "--no-edit", "HEAD~1")

    if state == "19":
        land(target, install_again)
        assert update_runner.apply_update(target) == 0
        assert UNFINISHED in update_result(target)
        code, printed = update_pr_says(target, monkeypatch, capsys)
        assert code == 0, printed
    assert on_origin(remote) == git(target, "rev-parse", BRANCH)


@pytest.mark.parametrize("name", ["1", "9", "10", "11", "12", "17", "19"])
def test_a_branch_built_from_the_release_of_the_base_asks_nothing(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    name: str,
) -> None:
    """The Hard Eng repository gives no answer, and each command says what it says with one."""
    row = ROWS[name]
    _, target, remote = feature
    in_row(feature, monkeypatch, row)
    asked = Mock(side_effect=AssertionError("the order was asked"))
    monkeypatch.setattr(update_pr, "revision_follows", asked)
    assert update_runner.apply_update(target) == 0
    assert row.says in update_result(target)
    code, printed = update_pr_says(target, monkeypatch, capsys)
    assert (code, bool(on_origin(remote))) == (0, row.pushed), printed


def test_an_update_branch_that_changes_nothing_is_not_ready(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _, target, remote = feature
    in_row(feature, monkeypatch, ROWS["reverted repair"])
    assert update_runner.apply_update(target) == 0
    said = update_result(target)
    assert READY not in said
    assert NO_NEWER in said
    code, printed = update_pr_says(target, monkeypatch, capsys)
    assert (code, on_origin(remote)) == (0, "")
    assert READY not in printed
    assert printed.startswith(f"{NO_NEWER}\n{CURRENT}")

    assert READY in update_runner.locked_update(target, repair=True)
    code, printed = update_pr_says(target, monkeypatch, capsys)
    assert code == 0, printed
    assert on_origin(remote) == git(target, "rev-parse", BRANCH)
