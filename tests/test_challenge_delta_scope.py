"""A later round's scope and verdict: a must fix with no place always blocks, places count in every wrapper, and the changed lines do not depend on Git settings (#1533)."""

import json
from collections.abc import Callable
from pathlib import Path

import challenge
import pytest
from conftest import commit
from test_challenge_closing_scope import save_checked_review
from test_challenge_delta_round import counted, edit, reviewed, run
from test_challenge_worth_fixing import first
from test_join_review_workflow import find_join_error, refreshed_join

type Round = Callable[[Path, Path, pytest.MonkeyPatch, bool], tuple[Path, str]]
UNPLACED = "The cache is never cleared, so this is a `must fix`.\n"


def first_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, worth: bool
) -> tuple[Path, str]:
    output = UNPLACED + ("src/a.py:1 `worth fixing` a fallback\n" if worth else "")
    first(branch, tmp_path, monkeypatch, output + "VERDICT: findings")
    return branch, "src/a.py:1"


def delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, worth: bool
) -> tuple[Path, str]:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = 33\n")
    output = UNPLACED + ("src/a.py:3 `worth fixing` a fallback\n" if worth else "")
    run(branch, tmp_path, "fix", output + "VERDICT: findings")
    return branch, "src/a.py:3"


def join_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, worth: bool
) -> tuple[Path, str]:
    root, app = find_join_error(tmp_path)
    _, head = refreshed_join(root, app, None)
    _, scope = challenge.covered_point(root, None, head)
    output = UNPLACED + ("app.py:1 `worth fixing` a fallback\n" if worth else "")
    save_checked_review(root, (head, scope), output + "VERDICT: findings")
    return root, "app.py:1"


@pytest.mark.parametrize(
    "worth", [False, True], ids=["alone", "with-a-declined-worth-point"]
)
@pytest.mark.parametrize(
    "kind", [first_round, delta_round, join_round], ids=["first", "delta", "join"]
)
def test_a_must_fix_with_no_place_keeps_every_kind_of_round_at_findings(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    kind: Round,
    worth: bool,
) -> None:
    root, place = kind(branch, tmp_path, monkeypatch, worth)
    record = json.loads(
        challenge.store(root, challenge.git_text(root, "rev-parse", "HEAD"))
        .with_suffix(".json")
        .read_text()
    )
    assert record["outcome"] == "findings"
    plan = root / "features/decline/PLAN.md"
    plan.parent.mkdir(parents=True, exist_ok=True)
    plan.write_text(
        f"# Decline\n\n- Review declined: {place} a fallback :: not needed\n"
    )
    revision = commit(root, "decline the worth fixing point")
    assert challenge.unanswered_findings(root, record, revision) == [
        challenge.UNPLACED_MUST_FIX
    ]
