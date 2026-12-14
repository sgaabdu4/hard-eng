"""A follow-up push on a companion-env update branch: the debt rule judges it from the branch point, the changed-line rules keep the push base, and a failed release check is reported with the other refusals."""

from pathlib import Path
from unittest import mock

import comments
import debt
import debt_change
import debt_update
import push_text
import pytest
from conftest import commit, copy_product_docs
from test_debt_hop import _existing_debt_env_update
from test_debt_schedule import project

__all__ = ["project"]


def follow_up(project: Path) -> str:
    _, _, recorded_tip, clean_prod, _ = _existing_debt_env_update(project)
    (project / "environments/production.json").write_text(
        clean_prod.replace("42", "99")
    )
    commit(project, "Follow-up clean env edit")
    return recorded_tip


def test_follow_up_rules_keep_the_push_base_while_debt_is_judged_from_the_branch_point(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tip = follow_up(project)
    seen: list[str | None] = []

    def rules(_root: Path, base: str | None, *_args: object, **_kw: object) -> set[str]:
        seen.append(base)
        return set()

    monkeypatch.setattr(comments, "validate_rules", rules)
    for quick in (True, False):
        assert debt.checked_rules(project, tip, False, quick, None)[1] == []
    assert seen == [tip, tip]


def test_a_failed_release_check_on_a_follow_up_is_reported_with_the_rules(
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    tip = follow_up(project)
    failed = mock.Mock(side_effect=ValueError("release check failed"))
    monkeypatch.setattr(debt_change, "update_base_point", failed)
    rules = mock.Mock(return_value=set())
    monkeypatch.setattr(comments, "validate_rules", rules)
    assert (
        "release check failed"
        in debt.checked_rules(project, tip, False, False, None)[1]
    )
    assert rules.call_count == 1
    with pytest.raises(ValueError, match="release check failed"):
        debt.checked_rules(project, tip, False, True, None)
    monkeypatch.setattr(push_text, "waiting", mock.Mock(return_value=True))
    capsys.readouterr()
    assert push_text.push_text_checks(project, tip) == 1
    assert rules.call_count == 2
    shown = capsys.readouterr()
    assert "release check failed" in shown.out + shown.err


def test_a_companion_env_fix_that_clears_a_recorded_gate_line_passes_the_gate_and_the_judge(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gate_config import load_groups
    from project_files import KEPT, keeping
    from test_update_pr_refusal import ENV_LINT

    main, _, _, _, lint_ten = _existing_debt_env_update(project)
    copy_product_docs(project)
    gate = ENV_LINT["checks"][0]
    nine = "".join(lint_ten.splitlines(keepends=True)[1:])

    def gate_fails(named: tuple[Path, str], output: str) -> bool:
        with keeping("references"):
            KEPT["references"][("freshness base",)] = named
            return debt.judge(project, ENV_LINT, gate, True, output)

    for named in ((project, main), (project, "")):
        assert gate_fails(named, nine) is False
        assert gate_fails(named, nine + "b.py:1:1: F1 bad\n") is True
    ran = debt_update.update_run(project, load_groups(project), main)
    assert "./lint" not in debt.gate_keys(ran)
    found: tuple[set[str], dict[str, str]] = (set(), {})
    assert debt_update.judge_update(project, main, ([ENV_LINT], ran), found) == 0
    with monkeypatch.context() as patched:
        patched.setattr(debt_update, "update_run", mock.Mock(return_value=[ENV_LINT]))
        assert gate_fails((project, main), nine) is True
    (project / "src.py").write_text("x = 1\n")
    commit(project, "Mixed update with a source edit")
    assert gate_fails((project, main), nine) is True


def test_a_failed_release_check_leaves_fixed_rule_lines_refused(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    failed = mock.Mock(side_effect=ValueError("release check failed"))
    monkeypatch.setattr(debt_change, "resolved_update_base", failed)
    assert debt_change.keeps_fixed_rules(project, "HEAD") is False
