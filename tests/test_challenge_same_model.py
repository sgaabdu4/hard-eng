"""A review by a fresh session of the same agent says so with its model, and on a big change it counts for its own run only."""

import subprocess
import sys
from pathlib import Path
from typing import Any

import challenge
import challenge_carry
import challenge_host
import challenge_label
import change_size
import models
import pytest
from conftest import SOURCE, commit, fake_cli, git
from test_challenge import big, record_of, small
from test_challenge_carry import on_main
from test_quick_dart_analysis import write_parts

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
    label = challenge_label.same_model_text(record_of(branch))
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
    assert challenge_label.same_model_text(record) in (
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


FINDINGS = "src/a.py:3 empty read\nVERDICT: findings"


def same_model_findings(branch: Path) -> tuple[str, str]:
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(
        branch, (head, point), "claude", ("findings", FINDINGS), "codex exited 1: quota"
    )
    return head, point


def test_a_same_model_review_of_a_big_change_is_not_an_earlier_review_for_the_next_run(
    branch: Path,
) -> None:
    big(branch)
    first = same_model_findings(branch)[0]
    (branch / "extra.py").write_text("value = 5\n")
    second = commit(branch, "fix")
    assert challenge.earlier_reviews(branch, second) == []
    assert challenge.closing_points(challenge.earlier_reviews(branch, second)) == []
    assert challenge.covered_point(branch, first, second) == (first, None)


def test_the_size_of_the_change_is_measured_once_however_many_same_model_reviews_there_are(
    branch: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    same_model_findings(branch)
    for value in range(3):
        (branch / "extra.py").write_text(f"value = {value + 5}\n")
        commit(branch, f"fix {value}")
        same_model_findings(branch)
    (branch / "extra.py").write_text("value = 9\n")
    head = commit(branch, "last")
    measured: list[Path] = []
    real = challenge_label.size_verdict

    def counted(root: Path) -> tuple[bool, str]:
        measured.append(root)
        return real(root)

    monkeypatch.setattr(challenge_label, "size_verdict", counted)
    assert challenge.earlier_reviews(branch, head) == []
    assert len(measured) == 1


def test_a_whole_run_measures_the_size_of_the_change_once_beside_an_earlier_same_model_review(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    same_model_review(branch, tmp_path, monkeypatch)
    (branch / "extra.py").write_text("value = 7\n")
    commit(branch, "fix")
    measured: list[Path] = []
    real = change_size._resolve_change

    def counted(*args: Any, **kwargs: Any) -> Any:
        measured.append(branch)
        return real(*args, **kwargs)

    monkeypatch.setattr(change_size, "_resolve_change", counted)
    same_model_review(branch, tmp_path, monkeypatch)
    assert len(measured) == 1


def test_a_review_by_another_agent_of_a_big_change_is_still_an_earlier_review(
    branch: Path,
) -> None:
    big(branch)
    first = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (first, point), "codex", ("findings", FINDINGS))
    (branch / "extra.py").write_text("value = 5\n")
    second = commit(branch, "fix")
    assert [found[0] for found in challenge.earlier_reviews(branch, second)] == [first]
    assert challenge.covered_point(branch, first, second) == (first, point)


def test_a_settled_same_model_result_keeps_its_model(branch: Path) -> None:
    small(branch)
    first = same_model_findings(branch)[0]
    write_parts(
        branch,
        {
            "features/x/PLAN.md": (
                "# Plan\n\n- Review declined: src/a.py:3 empty read :: caller checks\n"
            )
        },
    )
    head = commit(branch, "decline")
    settled = challenge_carry.carried(branch, head)
    assert settled["settled_from"] == first
    assert (
        settled["model"] == models.role_config("claude", "reasoning", branch)["model"]
    )


def test_importing_challenge_loads_neither_the_label_nor_the_quiet_module() -> None:
    code = (
        "import sys\n"
        f"sys.path.insert(0, {str(SOURCE / '.hooks')!r})\n"
        "import challenge\n"
        "print(*sys.modules)\n"
    )
    result = subprocess.run(
        [sys.executable, "-I", "-c", code], capture_output=True, text=True, check=True
    )
    loaded = result.stdout.split()
    assert "challenge" in loaded
    assert "challenge_label" not in loaded
    assert "challenge_quiet" not in loaded
