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


def fixed_after_review(branch: Path) -> str:
    """A saved review of a branch that adds `src/a.py`, then a commit that changes it; the reviewed head."""
    (branch / "src").mkdir()
    (branch / "src/a.py").write_text(FIVE)
    last = reviewed(branch)
    changed(branch / "src/a.py", "hunk")
    commit(branch, "the fix")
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
    "starts": ("- **must fix** the cache is never cleared", True),
    "plus-bold": ("+ **must fix** The required table is missing.", True),
    "underscore": ("- __must fix__ The required table is missing.", True),
    "bare-start": ("must fix The plan lacks a step", True),
    "numbered": ("1. must fix the cache is never cleared", True),
    "quoted": ("> must fix the cache is never cleared", True),
    "colon-fault": ("must fix: the reader lacks a guard", True),
    "colon-no-word": ("must fix: No migration creates the required table.", True),
    "bold-colon-fault": ("**Must fix:** the cache is never cleared", True),
    "none-of": ("Must fix: none of the callers checks the result", True),
    "none-sentence": ("**Must fix:** none in this round", True),
    "marker-before-place": ("must fix src/a.py:9 is never read", True),
    "continuation-marker": ("  must fix the reader also needs a guard", True),
    "colon-heading": ("Must fix:", False),
    "heading": ("## Must fix", False),
    "paren-count": ("## Must fix (1)", False),
    "paren-colon": ("Must fix (2):", False),
    "none-heading": ("**Must fix:** none", False),
    "no-issues": ("Must fix: no issues", False),
    "count-label": ("Must fix count: 2", False),
    "colon-digit": ("Must fix: 2", False),
    "findings-label": ("Must fix findings: 2", False),
    "items-label": ("Must fix items:", False),
    "joined-word": ("mustfixes are listed below", False),
    "mentions": ("Two must fix findings are listed above.", False),
    "sentence-blocker": ("The plan lacks a test, so this is a must fix.", False),
    "continuation": ("  so the reader also needs a must fix guard", False),
    "none": ("", False),
}
CONTINUED = {"continuation", "continuation-marker"}
POINT_CASES = [
    (outcome, line, placed)
    for outcome, line, placed in itertools.product(
        ("clean", "findings"), LINES, (True, False)
    )
    if placed or line not in CONTINUED
]
WORTH = "src/a.py:3 `worth fixing` a fallback\n"


def with_line(point: str, line: str, verdict: str) -> str:
    text = LINES[line][0]
    return point + (f"{text}\n" if text else "") + verdict


def saved(outcome: str, line: str, placed: bool) -> str:
    point = (
        f"{challenge.NOT_BLOCKING}\n{WORTH}"
        if outcome == "clean"
        else "src/a.py:3 `must fix` the list is read while it is empty\n"
    )
    return with_line(point if placed else "", line, f"VERDICT: {outcome}\n")


def findings_uses(branch: Path, line: str, placed: bool, text: str) -> tuple[str, bool]:
    """The outcome a raw findings review with a placed `worth fixing` point gets, and whether the settle rule keeps a placeless point."""
    raw = with_line(WORTH if placed else "", line, "VERDICT: findings\n")
    output = branch / ".git/review.txt"
    output.write_text(text)
    record = {"output": str(output), "outcome": "findings"}
    head = git(branch, "rev-parse", "HEAD")
    settle = challenge.unanswered_findings(branch, record, head)
    return challenge_bundle.blocking(raw)[1], challenge.UNPLACED_MUST_FIX in settle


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
    last = fixed_after_review(branch)
    text = saved(outcome, line, placed)
    unplaced = outcome == "findings" and LINES[line][1]
    no_place = outcome == "findings" and not placed
    assert challenge.unplaced_must_fix(text) == unplaced
    assert round_kind(branch, last, text) == (
        "open" if unplaced or no_place else "delta"
    )


FINDINGS_CASES = [
    (line, placed) for outcome, line, placed in POINT_CASES if outcome == "findings"
]


@pytest.mark.parametrize(
    ("line", "placed"),
    FINDINGS_CASES,
    ids=[
        f"{line}-{'placed' if placed else 'no-placed'}"
        for line, placed in FINDINGS_CASES
    ],
)
def test_the_outcome_and_the_settle_rule_read_a_placeless_point_as_the_round_kind_does(
    branch: Path, line: str, placed: bool
) -> None:
    text = saved("findings", line, placed)
    unplaced = LINES[line][1]
    assert findings_uses(branch, line, placed, text) == (
        "findings" if unplaced or not placed else "clean",
        unplaced,
    )


STALE_URL = "must fix The response contains a stale URL."


@pytest.mark.parametrize(
    ("line", "kind"),
    [(f"404:2 {STALE_URL}", "delta"), (STALE_URL, "open")],
    ids=["file-name-with-no-letter", "marker-first-with-no-place"],
)
def test_a_finding_line_whose_file_name_holds_no_letter_is_no_placeless_point(
    branch: Path, line: str, kind: str
) -> None:
    last = fixed_after_review(branch)
    text = f"{line}\nVERDICT: findings\n"
    assert challenge.unplaced_must_fix(text) == (kind == "open")
    assert round_kind(branch, last, text) == kind


@pytest.mark.parametrize(
    ("line", "unplaced", "outcome", "kind"),
    [
        ("src/my notes.py:1 must fix the import is missing", True, "findings", "open"),
        ("(app.py:3) must fix the guard is gone", True, "findings", "open"),
        (
            "**src/my notes.py:1** must fix the import is missing",
            True,
            "findings",
            "open",
        ),
        ("src/app.py:4 must fix the value is wrong", False, "findings", "delta"),
        (
            "I found two problems, one is must fix: see src/a.py:3",
            False,
            "clean",
            "open",
        ),
        ("Nothing in src/a.py:3 is a must fix.", False, "clean", "open"),
    ],
    ids=["spaced-name", "bracketed", "bold", "parsed", "prose", "marker-later"],
)
def test_a_must_fix_right_after_a_place_that_no_finding_line_reads_is_a_placeless_point(
    branch: Path, line: str, unplaced: bool, outcome: str, kind: str
) -> None:
    last = fixed_after_review(branch)
    text = f"{line}\nVERDICT: findings\n"
    beside = f"src/app.py:3 worth fixing extra line\n{text}"
    assert challenge.unplaced_must_fix(text) == unplaced
    assert challenge_bundle.blocking(beside)[1] == outcome
    assert round_kind(branch, last, text) == kind


ISSUE_1547 = {
    "spaced-name": "src/my notes.py:1 `must fix` the value is wrong\n",
    "bracketed": "(src/a.py:4) `must fix` the new call drops the result\n",
}
SECOND = "src/a.py:3 worth fixing redundant check\n"


@pytest.mark.parametrize("second", [False, True], ids=["alone", "beside-a-finding"])
@pytest.mark.parametrize("line", list(ISSUE_1547))
def test_a_must_fix_in_marks_right_after_a_place_keeps_a_review_with_findings(
    branch: Path, line: str, second: bool
) -> None:
    text = ISSUE_1547[line] + (SECOND if second else "") + "VERDICT: findings\n"
    output = branch / ".git/review.txt"
    output.write_text(text)
    record = {"output": str(output), "outcome": "findings"}
    settle = challenge.unanswered_findings(
        branch, record, git(branch, "rev-parse", "HEAD")
    )
    assert challenge_bundle.blocking(text)[1] == "findings"
    assert challenge.UNPLACED_MUST_FIX in settle


BARE_LINES = {
    "spaced-name": ("src/my notes.py:1 must fix the value is wrong", True),
    "bracketed": ("(src/a.py:4) must fix the new call drops the result", True),
    "bold-place": ("**src/my notes.py:1** must fix the import is missing", True),
    "line-start": ("must fix the plan lacks a step", True),
    "prose-after-place": ("Nothing in src/a.py:3 is a must fix.", False),
    "prose-mid-sentence": ("Two must fix findings are listed above.", False),
    "label-after-place": ("(src/a.py:4) must fix: 2", False),
    "not-counted": (
        f"{challenge.NOT_COUNTED}src/other.py:2 must fix an old read",
        False,
    ),
    "parsed": ("src/app.py:4 must fix the value is wrong", False),
    "prose-right-after-place": ("At src/a.py:4 must fix is only a label.", True),
    "sample-right-after-place": (
        "The prompt shows the sample (src/a.py:4) must fix the new call drops the result.",
        True,
    ),
    "time-right-after-place": ("At 10:30 must fix items were listed.", True),
    "fenced-sample": (
        "src/a.py:3 must fix the sample is wrong:\n```\nsrc/my notes.py:1 must fix the value is wrong\n```",
        True,
    ),
}
MARKS = ["`", "*", "**", "_", "__"]


@pytest.mark.parametrize("mark", MARKS)
@pytest.mark.parametrize("line", list(BARE_LINES))
def test_marks_around_the_weight_give_the_result_of_the_bare_line(
    line: str, mark: str
) -> None:
    bare, unplaced = BARE_LINES[line]
    marked = bare.replace("must fix", f"{mark}must fix{mark}")
    assert challenge.unplaced_must_fix(f"{bare}\nVERDICT: findings\n") == unplaced
    assert challenge.unplaced_must_fix(f"{marked}\nVERDICT: findings\n") == unplaced
