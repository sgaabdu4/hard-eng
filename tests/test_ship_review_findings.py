"""Ship refuses a review whose findings nothing answers."""

import json
from dataclasses import replace
from pathlib import Path
from unittest.mock import Mock

import challenge
import challenge_label
import pytest
import ship_actions
from conftest import commit, fake_cli, git
from ship_record import record_ship
from test_challenge import assert_review_code, big, record_of, repair, shipment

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
    assert_review_code(branch, challenge.challenge(branch, None, None))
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
    head = repair(branch)
    with pytest.raises(ValueError, match=head):
        challenge.shipping_note(branch, head)
    head = review_with(branch, tmp_path, monkeypatch, "VERDICT: clean")
    note = challenge.shipping_note(branch, head)
    assert note == "Independent review by codex: clean, closing round"


def test_a_decline_for_line_30_does_not_answer_a_finding_at_line_3(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    declined_plan(branch, "src/a.py:30 other :: fine")
    head = review_with(
        branch, tmp_path, monkeypatch, "src/a.py:3 breaks\nVERDICT: findings"
    )
    with pytest.raises(ValueError, match=r"answers: src/a\.py:3\. Reviewer output"):
        challenge.shipping_note(branch, head)


def test_a_finding_written_as_a_markdown_link_still_counts(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    declined_plan(branch, "src/b.py:9 leak :: closed by the caller")
    head = review_with(
        branch,
        tmp_path,
        monkeypatch,
        "- [src/a.py:3](src/a.py#L3) breaks\n- src/b.py:9 leak\nVERDICT: findings",
    )
    with pytest.raises(ValueError, match=r"answers: src/a\.py:3\. Reviewer output"):
        challenge.shipping_note(branch, head)


def test_a_finding_on_a_file_without_an_extension_counts(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    declined_plan(branch, "src/b.py:9 leak :: closed by the caller")
    head = review_with(
        branch,
        tmp_path,
        monkeypatch,
        "- [Dockerfile:12](Dockerfile#L12) runs as root\n- src/b.py:9 leak\nVERDICT: findings",
    )
    with pytest.raises(ValueError, match=r"answers: Dockerfile:12\. Reviewer output"):
        challenge.shipping_note(branch, head)


def run_ready(branch: Path) -> None:
    ship_actions.run(
        branch,
        "PLAN.md",
        "https://github.com/fixture/project/pull/1",
        "ready",
        None,
        "rebase",
    )


def test_ship_ready_writes_its_record_only_after_the_review_check_passes(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    review_with(branch, tmp_path, monkeypatch, "VERDICT: clean")
    monkeypatch.setattr(
        ship_actions,
        "verify",
        Mock(return_value=replace(shipment(branch), method="rebase")),
    )
    record = branch / ".git/hard-eng/ship/1.json"
    run_ready(branch)
    assert json.loads(record.read_text())["head"] == git(branch, "rev-parse", "HEAD")


@pytest.mark.parametrize("failure", [ValueError("no review"), KeyboardInterrupt()])
def test_a_refused_or_interrupted_review_check_leaves_no_ship_record(
    branch: Path, monkeypatch: pytest.MonkeyPatch, failure: BaseException
) -> None:
    big(branch)
    monkeypatch.setattr(
        ship_actions,
        "verify",
        Mock(return_value=replace(shipment(branch), method="rebase")),
    )
    monkeypatch.setattr(ship_actions, "shipping_note", Mock(side_effect=failure))
    record_ship(branch, 1, git(branch, "rev-parse", "HEAD"), "rebase")
    with pytest.raises(type(failure)):
        run_ready(branch)
    assert not (branch / ".git/hard-eng/ship/1.json").exists()


def test_a_decline_for_a_longer_path_does_not_answer_the_shorter_one(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    declined_plan(branch, "service/src/a.py:3 other :: fine")
    head = review_with(
        branch, tmp_path, monkeypatch, "src/a.py:3 breaks\nVERDICT: findings"
    )
    with pytest.raises(ValueError, match=r"answers: src/a\.py:3\. Reviewer output"):
        challenge.shipping_note(branch, head)


def test_a_decline_answers_every_file_and_line_it_cites_before_its_reason(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    declined_plan(
        branch, "src/b.py:9 and src/a.py:3 share one cause :: fixed by the caller"
    )
    head = review_with(branch, tmp_path, monkeypatch, TWO_FINDINGS)
    assert challenge.shipping_note(branch, head) is not None


def test_a_file_and_line_named_only_in_the_reason_answers_nothing(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    declined_plan(branch, "src/b.py:9 leak :: tracked separately at src/a.py:3")
    head = review_with(branch, tmp_path, monkeypatch, TWO_FINDINGS)
    with pytest.raises(ValueError, match=r"answers: src/a\.py:3\. Reviewer output"):
        challenge.shipping_note(branch, head)


def test_a_finding_in_a_dot_folder_is_answered_by_its_decline(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    declined_plan(branch, ".hooks/x.py:483 reason text :: the caller never passes one")
    head = review_with(
        branch,
        tmp_path,
        monkeypatch,
        "1. .hooks/x.py:483 reason text\nVERDICT: findings",
    )
    assert challenge.shipping_note(branch, head) is not None


@pytest.mark.parametrize("written", [".features/x/PLAN.md:3", "./features/x/PLAN.md:3"])
def test_a_stray_leading_dot_on_a_finding_path_still_meets_its_decline(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, written: str
) -> None:
    big(branch)
    declined_plan(branch, "features/x/PLAN.md:3 judge case :: no case reads it")
    head = review_with(
        branch, tmp_path, monkeypatch, f"{written} judge case\nVERDICT: findings"
    )
    assert challenge.shipping_note(branch, head) is not None


def test_a_dot_path_that_names_no_file_keeps_its_own_name(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    declined_plan(branch, "features/x/PLAN.md:3 judge case :: no case reads it")
    head = review_with(
        branch, tmp_path, monkeypatch, ".nowhere/a.py:3 broken\nVERDICT: findings"
    )
    with pytest.raises(
        ValueError, match=r"answers: \.nowhere/a\.py:3\. Reviewer output"
    ):
        challenge.shipping_note(branch, head)


def test_a_decline_may_describe_the_finding_before_citing_its_file_and_line(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    declined_plan(
        branch,
        "the first run skips the check at 12:30, see src/a.py:3 :: runs later",
        "a leak that remains open in src/b.py:9 :: closed by the caller",
    )
    head = review_with(branch, tmp_path, monkeypatch, TWO_FINDINGS)
    assert challenge.shipping_note(branch, head) is not None


def decision_plan(root: Path, *lines: str, section: str = "ux_reference") -> None:
    (root / "features/x").mkdir(parents=True, exist_ok=True)
    (root / "features/x/PLAN.md").write_text(
        f"# Plan\n\n## {section}\n\n" + "".join(f"Decision: {line}\n" for line in lines)
    )
    commit(root, "decide")


PLAN_LINE = "features/x/PLAN.md:5 the choice hides the second action\nVERDICT: findings"


def test_a_finding_on_the_decision_line_itself_is_answered_by_it(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    decision_plan(branch, "one primary action — maintainer: keep it (chat, 2026-12-01)")
    head = review_with(branch, tmp_path, monkeypatch, PLAN_LINE)
    assert challenge.shipping_note(branch, head) is not None


def test_a_decision_line_with_no_date_answers_nothing_as_in_look(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    decision_plan(branch, "one primary action — maintainer: keep it (chat)")
    head = review_with(branch, tmp_path, monkeypatch, PLAN_LINE)
    with pytest.raises(ValueError, match=r"answers: features/x/PLAN\.md:5\."):
        challenge.shipping_note(branch, head)


def test_a_decision_line_that_names_code_places_answers_no_finding_there(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    decision_plan(
        branch,
        "keep the empty read at src/a.py:3 and the leak at src/b.py:9 — maintainer: keep both (chat)",
    )
    head = review_with(branch, tmp_path, monkeypatch, TWO_FINDINGS)
    with pytest.raises(ValueError, match=r"answers: src/a\.py:3, src/b\.py:9\."):
        challenge.shipping_note(branch, head)


def refused_then_answers_nothing(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_cli(tmp_path / "bin", "codex", PLAN_LINE)
    monkeypatch.setenv("CLAUDECODE", "1")
    with pytest.raises(
        ValueError, match=r"features/x/PLAN\.md:5: this line has the wrong form"
    ):
        challenge.challenge(branch, None, None)
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (head, point), "codex", ("findings", PLAN_LINE), closing=[])
    with pytest.raises(ValueError, match=r"answers: features/x/PLAN\.md:5\."):
        challenge.shipping_note(branch, head)


def test_a_decision_line_without_the_owners_words_answers_nothing(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    decision_plan(branch, "one primary action —")
    refused_then_answers_nothing(branch, tmp_path, monkeypatch)


def test_a_decision_line_that_puts_the_approval_off_answers_nothing(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    decision_plan(branch, "one primary action — pending owner approval, 2026-12-01")
    refused_then_answers_nothing(branch, tmp_path, monkeypatch)


def test_a_decision_line_outside_the_ux_reference_answers_nothing(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    decision_plan(
        branch,
        "one primary action — maintainer: keep it (chat)",
        section="Risks + recovery",
    )
    head = review_with(branch, tmp_path, monkeypatch, PLAN_LINE)
    with pytest.raises(ValueError, match=r"answers: features/x/PLAN\.md:5\."):
        challenge.shipping_note(branch, head)


def test_a_decision_line_does_not_answer_findings_that_name_no_file_and_line(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    decision_plan(branch, "keep it — maintainer: keep it (chat)")
    head = review_with(
        branch, tmp_path, monkeypatch, "the change breaks a caller\nVERDICT: findings"
    )
    with pytest.raises(ValueError, match="name no file and line"):
        challenge.shipping_note(branch, head)


def test_the_review_prompt_holds_the_decision_lines_of_the_plans(
    branch: Path,
) -> None:
    big(branch)
    decision_plan(branch, "one primary action — maintainer: keep it (chat)")
    point = git(branch, "merge-base", "HEAD", "main")
    prompt = challenge.prompt_for(branch, point, git(branch, "rev-parse", "HEAD"))
    assert "features/x/PLAN.md:5 owner decision" in prompt
    assert "one primary action — maintainer: keep it (chat)" in prompt


def test_a_closing_round_gets_the_decision_lines_too(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    decision_plan(branch, "one primary action — maintainer: keep it (chat)")
    review_with(branch, tmp_path, monkeypatch, PLAN_LINE)
    (branch / "later.md").write_text("A later note.\n")
    head = commit(branch, "later")
    point = git(branch, "merge-base", "HEAD", "main")
    prompt = challenge.prompt_for(branch, point, head)
    assert "delta round" in prompt
    assert "features/x/PLAN.md:5 owner decision" in prompt


def test_the_author_guidance_names_the_decision_form_beside_the_decline_form(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    assert "`Decision: <choice> — " in challenge_label.FIX_RULES
    assert "Review declined:" in challenge_label.FIX_RULES
    big(branch)
    review_with(branch, tmp_path, monkeypatch, TWO_FINDINGS)
    with pytest.raises(ValueError) as refusal:
        challenge.shipping_note(branch, git(branch, "rev-parse", "HEAD"))
    assert "`Decision: <choice> — " in str(refusal.value)
