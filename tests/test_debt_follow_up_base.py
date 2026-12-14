"""A follow-up push on a companion-env update branch: the debt rule judges it from the branch point, the changed-line rules keep the push base, and a failed release check is reported with the other refusals."""

from pathlib import Path
from unittest import mock

import comments
import debt
import debt_change
import push_text
import pytest
from conftest import commit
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


def test_a_failed_release_check_leaves_fixed_rule_lines_refused(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    failed = mock.Mock(side_effect=ValueError("release check failed"))
    monkeypatch.setattr(debt_change, "resolved_update_base", failed)
    assert debt_change.keeps_fixed_rules(project, "HEAD") is False
