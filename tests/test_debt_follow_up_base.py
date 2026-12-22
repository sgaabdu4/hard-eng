"""A follow-up push on a companion-env update branch: the debt rule judges it from the branch point, the changed-line rules keep the push base, and a failed release check is reported with the other refusals."""

import json
from collections import Counter
from pathlib import Path
from unittest import mock

import comments
import debt
import debt_change
import debt_update
import push_text
import pytest
from conftest import commit, copy_product_docs, git, init
from debt import Record
from gate_config import DEBT_FILE, SOURCE_FILE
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


LINE = Counter({"a.py:N holds a TODO marker": 1})
OLD_RECORD = Record({}, {"HE-COMMENT-LINES": LINE}, [(1, 0)])


def update_branch(root: Path, base_holds: str) -> str:
    """An update commit that carries the record, on a base that holds the named files; the base."""
    init(root)
    (root / "a.py").write_text("a = 1\n")
    (root / "hard-eng.gates.json").write_text('{"packages": [], "shared": []}')
    (root / ".hooks").mkdir()
    pins = "TOOL_VERSIONS: dict[str, str] = {}\n"
    (root / ".hooks/tool_setup.py").write_text(pins)
    if "install" in base_holds:
        (root / SOURCE_FILE).write_text(json.dumps({"revision": "a" * 40}))
    if "record" in base_holds:
        (root / DEBT_FILE).write_text(OLD_RECORD.text())
    base = commit(root, "The base")
    git(root, "switch", "-qc", "hard-eng/update")
    (root / SOURCE_FILE).write_text(json.dumps({"revision": "b" * 40}))
    (root / DEBT_FILE).write_text(OLD_RECORD.text())
    commit(root, "Update Hard Eng")
    return base


@pytest.mark.parametrize("change", ["update", "join"])
@pytest.mark.parametrize(
    ("base_holds", "place"),
    [
        ("install", "the base branch"),
        ("install and record", "the checked branch"),
        ("nothing", "the checked branch"),
    ],
)
def test_each_finding_line_names_the_one_place_of_its_fix(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    base_holds: str,
    place: str,
    change: str,
) -> None:
    root = tmp_path / "project"
    base = update_branch(root, base_holds)
    if change == "join":
        place = "the base branch, or on the default branch when only it holds them, in their own pull request; then join again"
    never = Counter({"rule HE-NO-SWITCH-OFF": 1, "rule HE-ENV-CONFIG": 2})
    found = OLD_RECORD
    if change == "join":
        found = Record({}, {"HE-COMMENT-LINES": LINE + LINE}, [(2, 0)])
        joined = mock.Mock(return_value=OLD_RECORD)
        monkeypatch.setattr(debt_change, "join_base", joined)
        monkeypatch.setattr(debt, "require_shrink", mock.Mock())
    derived = mock.Mock(
        return_value=(found, ["./tests"], Counter({"./lint": 1}), never, [])
    )
    monkeypatch.setattr(debt, "derived", derived)
    monkeypatch.setattr(
        debt_change, "first_record_kind", mock.Mock(return_value="sole")
    )
    with pytest.raises(ValueError) as refused:
        debt_update.judge_update(root, base, ([], []), (set(), {}))
    head = "HE-DEBT-SHRINK-ONLY: "
    can_never = (
        "that hard-eng.debt.json can never record; fix the reported project files on"
    )
    expected = [
        f"{head}the check ./tests changed in this release, and hard-eng.debt.json cannot record its failure; fix the reported project files on {place}",
        f"{head}./lint has 1 finding {can_never} {place}",
        f"{head}rule HE-ENV-CONFIG has 2 findings {can_never} {place}",
        f"{head}rule HE-NO-SWITCH-OFF has 1 finding {can_never} {place}",
    ]
    if change == "join":
        expected.append(
            f"{head}hard-eng.debt.json lacks 1 finding that the merged tree still fails with; do not edit that file, fix the reported project files on {place}"
        )
    assert str(refused.value).splitlines() == expected
