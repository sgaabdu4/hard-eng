"""A review by a fresh session of the same agent says so with its model, and on a big change it counts for its own run only."""

import subprocess
import sys
from pathlib import Path
from unittest.mock import Mock

import challenge
import challenge_bundle
import challenge_carry
import challenge_host
import challenge_label
import challenge_tree
import change_size
import models
import push_text
import pytest
import ship_actions
import update
from conftest import SOURCE, commit, fake_cli, git, record_challenge
from test_challenge import big, record_of, small
from test_challenge_carry import SOURCE as HARD_ENG_SOURCE
from test_challenge_carry import (
    installs_all_but_the_project_skill,
    moved,
    on_main,
    release,
)
from test_pre_push_challenge_and_speed import _complete_branch
from test_push_check import push_input, stub_snapshot, update_line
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


@pytest.mark.parametrize("once", [True, False])
def test_a_same_model_review_does_not_carry_across_a_hard_eng_update(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, once: bool
) -> None:
    on_main(branch, {HARD_ENG_SOURCE: release("a")}, "install")
    git(branch, "rebase", "-q", "main")
    big(branch)
    old = same_model_review(branch, tmp_path, monkeypatch)
    if not once:
        point = git(branch, "merge-base", "HEAD", "main")
        challenge.save(
            branch, (old, point), "codex", ("clean", "VERDICT: clean"), closing=[]
        )
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    monkeypatch.setattr(update, "release_installed", installs_all_but_the_project_skill)
    moved(branch, {".hooks/tool.py": "x = 1\n"})
    found = challenge_carry.carried(branch, git(branch, "rev-parse", "HEAD"))
    assert (found.get("carried_reason") == "hard-eng-update") is not once


def plan_edit(branch: Path, text: str) -> str:
    write_parts(branch, {"features/x/PLAN.md": f"# Plan\n\n{text}\n"})
    return commit(branch, "Plan: evidence")


def no_reviewer_runs(branch: Path, tmp_path: Path) -> None:
    for name in ("codex", "agy", "claude"):
        (tmp_path / "bin" / f"{name}.json").unlink(missing_ok=True)
    assert challenge_host.host_review(branch, None, None, (True, "", "")) == 0
    assert not list((tmp_path / "bin").glob("*.json"))


def test_a_same_model_clean_review_of_a_big_change_carries_across_plan_only_commits(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    big(branch)
    old = same_model_review(branch, tmp_path, monkeypatch)
    first = plan_edit(branch, "First evidence.")
    capsys.readouterr()
    no_reviewer_runs(branch, tmp_path)
    assert (
        f"Carried from the clean review at {old}: only plan or docs files changed."
        in capsys.readouterr().out
    )
    assert f"carried from {old[:12]} across plan/docs-only commits" in (
        challenge.shipping_note(branch, first) or ""
    )
    point = git(branch, "merge-base", "HEAD", "main")
    assert push_text._has_clean_challenge(branch, first, point)
    second = plan_edit(branch, "Second evidence.")
    assert f"carried from {first[:12]} across plan/docs-only commits" in (
        challenge.shipping_note(branch, second) or ""
    )
    no_reviewer_runs(branch, tmp_path)


@pytest.mark.parametrize("later", ["code", "rebase"])
def test_a_carried_same_model_review_does_not_carry_over_a_code_commit_or_a_rebase(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, later: str
) -> None:
    big(branch)
    same_model_review(branch, tmp_path, monkeypatch)
    assert challenge_carry.carried(branch, plan_edit(branch, "Evidence."))["once"]
    if later == "code":
        (branch / "extra.py").write_text("value = 9\n")
        head = commit(branch, "fix")
    else:
        head = rebased_over_unrelated_base(branch)
    assert challenge_carry.carried(branch, head) == {}


@pytest.mark.parametrize(("rewrite", "carries"), [("amend", True), ("squash", False)])
def test_a_same_model_review_does_not_carry_to_a_rewritten_history_with_a_plan_edit(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    rewrite: str,
    carries: bool,
) -> None:
    big(branch)
    (branch / "second.py").write_text("value = 4\n")
    commit(branch, "second")
    old = same_model_review(branch, tmp_path, monkeypatch)
    write_parts(branch, {"features/x/PLAN.md": "# Plan\n\nEvidence.\n"})
    git(branch, "add", "features/x/PLAN.md")
    if rewrite == "squash":
        git(branch, "reset", "-q", "--soft", "HEAD~2")
        git(branch, "commit", "-q", "-m", "squashed")
    else:
        git(branch, "commit", "-q", "--amend", "--no-edit")
    found = challenge_carry.carried(branch, git(branch, "rev-parse", "HEAD"))
    assert (found.get("carried_from") == old) is carries


def test_a_same_model_review_with_findings_does_not_settle_on_a_plan_decline(
    branch: Path,
) -> None:
    big(branch)
    same_model_findings(branch)
    head = plan_edit(
        branch, "- Review declined: src/a.py:3 empty read :: caller checks"
    )
    assert challenge_carry.carried(branch, head) == {}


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


def test_a_same_model_result_on_a_big_change_is_used_up_for_the_local_path_only(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    head = same_model_review(branch, tmp_path, monkeypatch)
    assert (
        challenge_tree.review_at(branch, challenge.store(branch, head), None)[
            "reviewer"
        ]
        == "claude"
    )
    assert (
        challenge_tree.review_at(
            branch, challenge.store(branch, head), None, local=True
        )
        == {}
    )


def test_a_same_model_result_on_a_small_change_is_shown_again_for_the_same_head(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    small(branch)
    head = same_model_review(branch, tmp_path, monkeypatch)
    assert (
        challenge_tree.review_at(branch, challenge.store(branch, head), None)[
            "reviewer"
        ]
        == "claude"
    )


def test_a_later_run_tries_the_other_agents_first_and_their_result_replaces_the_same_model_one(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    head = same_model_review(branch, tmp_path, monkeypatch)
    assert challenge.reviewers_for("claude", branch) == ("codex", "agy")
    fake_cli(tmp_path / "bin", "codex", "Fine.\nVERDICT: clean")
    assert challenge.challenge(branch, None, None) == 0
    record = challenge_tree.review_at(branch, challenge.store(branch, head), None)
    assert (record["reviewer"], "fresh" in record) == ("codex", False)


FINDINGS = "src/a.py:3 empty read\nVERDICT: findings"


def same_model_findings(branch: Path) -> tuple[str, str]:
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(
        branch,
        (head, point),
        "claude",
        ("findings", FINDINGS),
        "codex exited 1: quota",
        closing=[],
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
    assert (
        challenge_bundle.closing_points(challenge.earlier_reviews(branch, second)) == []
    )
    assert challenge.covered_point(branch, first, second) == (first, None)


def test_a_whole_run_measures_the_size_of_the_change_once_beside_an_earlier_same_model_review(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    same_model_review(branch, tmp_path, monkeypatch)
    (branch / "extra.py").write_text("value = 7\n")
    commit(branch, "fix")
    measured = Mock(wraps=change_size._resolve_change)
    monkeypatch.setattr(change_size, "_resolve_change", measured)
    same_model_review(branch, tmp_path, monkeypatch)
    assert measured.call_count == 1


def test_a_review_by_another_agent_of_a_big_change_is_still_an_earlier_review(
    branch: Path,
) -> None:
    big(branch)
    first = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (first, point), "codex", ("findings", FINDINGS), closing=[])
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


def test_pre_push_of_a_big_change_with_answered_findings_loads_no_label_module(
    tmp_path: Path, completed_plan: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    plan_text = (
        completed_plan + "\n- Review declined: app.py:1 leak :: closed by caller\n"
    )
    root, base, revision = _complete_branch(
        tmp_path, completed_plan, plan_text=plan_text
    )
    record_challenge(
        root,
        revision,
        base,
        outcome="findings",
        output_text="app.py:1 leak\nVERDICT: findings\n",
    )
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    push_input(monkeypatch, update_line("feature", revision, base))
    monkeypatch.delitem(sys.modules, "challenge_label", raising=False)
    assert ship_actions.pre_push(root) == 0
    hard_eng.assert_called_once()
    assert "challenge_label" not in sys.modules
