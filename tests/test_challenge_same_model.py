"""A review by a fresh session of the same agent says so with its model, and on a big change it counts for its own run only."""

from pathlib import Path

import challenge
import challenge_carry
import challenge_host
import models
import pytest
from conftest import fake_cli, git
from test_challenge import big, record_of, small
from test_challenge_carry import on_main

LIMITS = "usage limit"


def same_model_review(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> str:
    fake_cli(tmp_path / "bin", "codex", "", 1, LIMITS)
    fake_cli(tmp_path / "bin", "agy", "", 1, "quota reached")
    fake_cli(tmp_path / "bin", "claude", "Looks solid.\nVERDICT: clean")
    monkeypatch.setenv("CLAUDECODE", "1")
    assert challenge.challenge(branch, None, None) == 0
    return git(branch, "rev-parse", "HEAD")


def rebased_over_unrelated_base(branch: Path) -> str:
    on_main(branch, {"src/unrelated.py": "x = 1\n"}, "unrelated")
    git(branch, "rebase", "-q", "main")
    return git(branch, "rev-parse", "HEAD")


def test_a_same_model_result_names_its_model_in_the_challenge_and_ship_lines(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    big(branch)
    head = same_model_review(branch, tmp_path, monkeypatch)
    model = models.role_config("claude", "reasoning", branch)["model"]
    label = challenge.same_model_text(record_of(branch))
    assert model in label
    assert label in capsys.readouterr().out
    assert label in (challenge.shipping_note(branch, head) or "")


def test_a_same_model_result_on_a_big_change_does_not_carry_over_a_rebase(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    same_model_review(branch, tmp_path, monkeypatch)
    assert challenge_carry.carried(branch, rebased_over_unrelated_base(branch)) == {}


def test_a_same_model_result_on_a_small_change_still_carries_with_its_label(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    small(branch)
    old = same_model_review(branch, tmp_path, monkeypatch)
    new = rebased_over_unrelated_base(branch)
    record = challenge_carry.carried(branch, new)
    assert record["carried_from"] == old
    assert challenge.same_model_text(record) in (
        challenge.shipping_note(branch, new, verdict=(False, "big")) or ""
    )


def test_a_same_model_result_on_a_big_change_is_not_shown_again_for_the_same_head(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    head = same_model_review(branch, tmp_path, monkeypatch)
    assert challenge_host.finished(branch, head) == {}


def test_a_same_model_result_on_a_small_change_is_shown_again_for_the_same_head(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    small(branch)
    head = same_model_review(branch, tmp_path, monkeypatch)
    assert challenge_host.finished(branch, head)["reviewer"] == "claude"


def test_a_later_run_tries_the_other_agents_first_and_their_result_replaces_the_same_model_one(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    head = same_model_review(branch, tmp_path, monkeypatch)
    assert challenge.reviewers_for("claude", branch) == ("codex", "agy")
    fake_cli(tmp_path / "bin", "codex", "Fine.\nVERDICT: clean")
    assert challenge.challenge(branch, None, None) == 0
    record = challenge_host.finished(branch, head)
    assert (record["reviewer"], "fresh" in record) == ("codex", False)
