"""Ship refuses a review whose findings nothing answers."""

from pathlib import Path
from unittest.mock import Mock

import challenge
import pytest
import ship_actions
from conftest import commit, fake_cli, git
from test_challenge import big, record_of, shipment

TWO_FINDINGS = (
    "src/a.py:3 breaks when empty\n- `src/b.py:9` leaks a file\nVERDICT: findings"
)


def declined_plan(root: Path, *lines: str) -> None:
    (root / "features/x").mkdir(parents=True, exist_ok=True)
    (root / "features/x/PLAN.md").write_text(
        "# Plan\n\n" + "".join(f"- Review declined: {line}\n" for line in lines)
    )
    commit(root, "decide")


def review_with(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, output: str
) -> str:
    fake_cli(tmp_path / "bin", "codex", output)
    monkeypatch.setenv("CLAUDECODE", "1")
    assert challenge.challenge(branch, None, None) == 0
    return git(branch, "rev-parse", "HEAD")


@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_ship_refuses_a_review_with_findings_that_nothing_answers(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    stage: str,
) -> None:
    big(branch)
    review_with(branch, tmp_path, monkeypatch, TWO_FINDINGS)
    monkeypatch.setattr(ship_actions, "verify", Mock(return_value=shipment(branch)))
    monkeypatch.setattr(ship_actions, "gh", Mock(return_value=""))
    with pytest.raises(ValueError) as refusal:
        ship_actions.run(
            branch,
            "PLAN.md",
            "https://github.com/fixture/project/pull/1",
            stage,
            None,
            "rebase",
        )
    text = str(refusal.value)
    assert "src/a.py:3" in text
    assert "src/b.py:9" in text
    assert str(Path(record_of(branch)["output"])) in text
    assert "Review declined:" in text
    assert "hard-eng.py challenge" in text


def test_a_declined_finding_answers_only_that_finding(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    declined_plan(branch, "src/a.py:3 empty list :: the caller never passes one")
    head = review_with(branch, tmp_path, monkeypatch, TWO_FINDINGS)
    with pytest.raises(ValueError) as refusal:
        challenge.shipping_note(branch, head)
    assert "src/b.py:9" in str(refusal.value)
    assert "src/a.py:3" not in str(refusal.value).split("Reviewer output")[0]


def test_ship_passes_when_every_finding_is_declined_in_the_plan(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    declined_plan(
        branch,
        "src/a.py:3 empty list :: the caller never passes one",
        "src/b.py:9 leak :: the file is closed by the caller",
    )
    head = review_with(branch, tmp_path, monkeypatch, TWO_FINDINGS)
    assert (
        challenge.shipping_note(branch, head) == "Independent review by codex: findings"
    )


def test_findings_without_a_file_and_line_need_a_declined_line_in_the_plan(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    head = review_with(
        branch, tmp_path, monkeypatch, "The change is wrong.\nVERDICT: findings"
    )
    with pytest.raises(ValueError, match="Review declined:"):
        challenge.shipping_note(branch, head)
    declined_plan(branch, "the change is wrong :: it is right")
    head = review_with(
        branch, tmp_path, monkeypatch, "The change is wrong.\nVERDICT: findings"
    )
    assert challenge.shipping_note(branch, head) is not None


def test_a_review_fix_after_findings_needs_a_new_review_of_the_head(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    review_with(branch, tmp_path, monkeypatch, TWO_FINDINGS)
    (branch / "extra.py").write_text("value = 4\n")
    head = commit(branch, "repair")
    with pytest.raises(ValueError, match=head):
        challenge.shipping_note(branch, head)
    head = review_with(branch, tmp_path, monkeypatch, "VERDICT: clean")
    assert challenge.shipping_note(branch, head) == "Independent review by codex: clean"
