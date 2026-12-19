"""The round kind after a finished review, one row per case: the name check of the changed files and a `must fix` point with no place (#1533)."""

import itertools
import json
from collections.abc import Callable
from pathlib import Path

import challenge
import challenge_bundle
import pytest
from conftest import commit, git

NAMES = {
    ("hunk", True): "src/mod.py",
    ("hunk", False): "src/my mod.py",
    ("mode", True): "scripts/build.sh",
    ("mode", False): "scripts/Build App.sh",
    ("binary", True): "assets/logo.bin",
    ("binary", False): "assets/my logo.bin",
}
FIVE = "".join(f"value_{number} = {number}\n" for number in range(1, 6))


def made(path: Path, kind: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if kind == "binary":
        path.write_bytes(b"\0\1 first")
    else:
        path.write_text(FIVE)


def changed(path: Path, kind: str, number: int = 2) -> None:
    if kind == "mode":
        path.chmod(0o755)
    elif kind == "binary":
        path.write_bytes(b"\0\1\2 changed")
    else:
        lines = path.read_text().splitlines(keepends=True)
        lines[number - 1] = f"value_{number} = {number}0\n"
        path.write_text("".join(lines))


def on_base(branch: Path, change: Callable[[], None]) -> None:
    git(branch, "checkout", "-q", "main")
    change()
    commit(branch, "the base changes")
    git(branch, "checkout", "-q", "feature")


def moved_base(branch: Path, path: Path, kind: str, also: bool) -> None:
    (branch / "base.py").write_text("base = 1\n")
    if also:
        changed(path, kind)


def round_kind(branch: Path, last: str, text: str) -> str:
    """The kind of the next round after a review of `last` that saved `text`."""
    head = git(branch, "rev-parse", "HEAD")
    cover = git(branch, "merge-base", "main", head)
    reviews = [(last, "codex", text)]
    places = challenge_bundle.closing_scope(branch, reviews, head, cover)[0]
    return "delta" if challenge_bundle.DELTA_ROUND in places else "open"


def reviewed(branch: Path) -> str:
    """Commit the branch and save a finished review of it; the reviewed head."""
    last = commit(branch, "the change")
    record = challenge.store(branch, last).with_suffix(".json")
    record.parent.mkdir(parents=True, exist_ok=True)
    cover = git(branch, "merge-base", "main", last)
    record.write_text(json.dumps({"covers": cover, "outcome": "clean"}))
    return last


NAME_CASES = [
    (moved, owner, since, kind, citable)
    for moved, owner, since, kind, citable in itertools.product(
        (False, True),
        ("branch", "base"),
        (False, True),
        ("hunk", "mode", "binary"),
        (True, False),
    )
    if moved or owner == "branch"
]


@pytest.mark.parametrize(
    ("moved", "owner", "since", "kind", "citable"),
    NAME_CASES,
    ids=[
        "-".join(
            (
                "moved" if moved else "same-start",
                owner,
                "changed-since" if since else "unchanged-since",
                kind,
                "citable" if citable else "uncitable",
            )
        )
        for moved, owner, since, kind, citable in NAME_CASES
    ],
)
def test_the_name_check_reads_only_branch_files_changed_since_the_review(
    branch: Path, moved: bool, owner: str, since: bool, kind: str, citable: bool
) -> None:
    path = branch / NAMES[kind, citable]
    if owner == "base":
        on_base(branch, lambda: made(path, kind))
        git(branch, "rebase", "-q", "main")
    (branch / "src").mkdir(exist_ok=True)
    (branch / "src/a.py").write_text(FIVE)
    if owner == "branch":
        made(path, kind)
    last = reviewed(branch)
    if moved:
        on_base(
            branch, lambda: moved_base(branch, path, kind, owner == "base" and since)
        )
        git(branch, "rebase", "-q", "main")
    else:
        changed(branch / "src/a.py", "hunk")
    if since and owner == "branch":
        changed(path, kind)
    if git(branch, "status", "--porcelain"):
        commit(branch, "the next change")
    expected = "open" if owner == "branch" and since and not citable else "delta"
    assert round_kind(branch, last, "VERDICT: clean") == expected


@pytest.mark.parametrize("citable", [True, False], ids=["citable", "uncitable"])
def test_a_branch_file_that_only_the_base_changed_since_the_review_is_checked(
    branch: Path, citable: bool
) -> None:
    path = branch / NAMES["hunk", citable]
    on_base(branch, lambda: made(path, "hunk"))
    git(branch, "rebase", "-q", "main")
    changed(path, "hunk", 1)
    last = reviewed(branch)
    on_base(branch, lambda: changed(path, "hunk", 4))
    git(branch, "rebase", "-q", "main")
    assert round_kind(branch, last, "VERDICT: clean") == (
        "delta" if citable else "open"
    )


LINES = {
    "starts": "- **must fix** The plan lacks a test.",
    "mentions": "Two must fix findings above.",
    "continuation": "  so the reader also needs a must fix guard",
    "none": "",
}
POINT_CASES = [
    (outcome, line, placed)
    for outcome, line, placed in itertools.product(
        ("clean", "findings"), LINES, (True, False)
    )
    if placed or line != "continuation"
]


def saved(outcome: str, line: str, placed: bool) -> str:
    point = (
        f"{challenge.NOT_BLOCKING}\nsrc/a.py:3 `worth fixing` a fallback\n"
        if outcome == "clean"
        else "src/a.py:3 `must fix` the list is read while it is empty\n"
    )
    body = (point if placed else "") + (f"{LINES[line]}\n" if LINES[line] else "")
    return f"{body}VERDICT: {outcome}\n"


@pytest.mark.parametrize(
    ("outcome", "line", "placed"),
    POINT_CASES,
    ids=[
        f"{outcome}-{line}-{'placed' if placed else 'no-placed'}"
        for outcome, line, placed in POINT_CASES
    ],
)
def test_only_a_findings_line_that_starts_with_must_fix_and_names_no_place_opens_the_round(
    branch: Path, outcome: str, line: str, placed: bool
) -> None:
    (branch / "src").mkdir()
    (branch / "src/a.py").write_text(FIVE)
    last = reviewed(branch)
    changed(branch / "src/a.py", "hunk")
    commit(branch, "the fix")
    text = saved(outcome, line, placed)
    unplaced = outcome == "findings" and line == "starts"
    no_place = outcome == "findings" and not placed
    assert challenge.unplaced_must_fix(text) == unplaced
    assert round_kind(branch, last, text) == (
        "open" if unplaced or no_place else "delta"
    )
