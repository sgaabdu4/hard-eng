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
from test_debt_fix_place import (
    ADOPT,
    COUNTED,
    FAULTS,
    HEAD,
    JOIN_PLACE,
    JOINED,
    OLD_AGAIN,
    ON_BASE,
    RECORD_AGAIN,
    UPDATED,
    WAITS,
)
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


CAN_NEVER = "that hard-eng.debt.json can never record"
OLDER_FIX = "fix them on this branch"
OLDER_REFUSED = f"{HEAD}./tests changed in this release and fails in a way hard-eng.debt.json cannot record; fix it on this branch"
LACKING = "hard-eng.debt.json lacks 1 finding that the merged tree still fails with"


def update_branch(root: Path, base_holds: str) -> str:
    """An update commit that carries the record, on a base that holds the named files; the base."""
    init(root)
    (root / "a.py").write_text("a = 1\n")
    (root / "hard-eng.gates.json").write_text('{"packages": [], "shared": []}')
    (root / ".hooks").mkdir()
    pins = "TOOL_VERSIONS: dict[str, str] = {}\n"
    (root / ".hooks/tool_setup.py").write_text(pins)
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
        ("install", ON_BASE),
        ("install and record", COUNTED),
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
        place = JOIN_PLACE if base_holds == "install" else ""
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
    step = f"fix the reported project files {place}" if place else OLDER_FIX
    expected = [
        OLDER_REFUSED
        if change == "join"
        else f"{HEAD}the check ./tests changed in this Hard Eng release, and hard-eng.debt.json cannot record its failure; {step}",
        f"{HEAD}./lint has 1 finding {CAN_NEVER}; {step}",
        f"{HEAD}rule HE-ENV-CONFIG has 2 findings {CAN_NEVER}; {step}",
        f"{HEAD}rule HE-NO-SWITCH-OFF has 1 finding {CAN_NEVER}; {step}",
    ]
    if change == "join":
        step = f"do not edit that file, {step}" if place else step
        expected.append(f"{HEAD}{LACKING}; {step}")
    assert str(refused.value).splitlines() == expected


UPDATE_ROWS = {held for held, _ in UPDATED.values()}
UPDATE_STATES = {
    f"{c}, {held}" for c in ("update", "update request") for held in UPDATE_ROWS
}
JOIN_STATES = {
    f"{c}, {held}" for c in ("join", "open join") for held in JOINED.values()
}
LANDED = "landed join, a share"
DIRECT = {"direct join, no record", "direct join, a share"}
# The rows with new words are the rows of the tests in test_debt_fix_place that follow them.
NEW_WORDS = {
    "a check that no record holds": UPDATE_STATES,
    "a finding that no record holds": UPDATE_STATES | JOIN_STATES | DIRECT | {LANDED},
    "a finding that the record lacks": JOIN_STATES | {LANDED},
    "a recorded line that is fixed": {"join, a share"},
    "a changed record": {"update request, no record", "update request, a share"},
}
CHANGES = (
    "update",
    "update request",
    "join",
    "open join",
    "direct join",
    "landed join",
)
HOLDS = ("no record", "a mark", "a share", "no share", "a waiting record")
EVERY_STATE = ["", *(f"{change}, {held}" for change in CHANGES for held in HOLDS)]


def printed(
    root: Path, monkeypatch: pytest.MonkeyPatch, text: str, state: str
) -> list[str]:
    """The lines of the judge for one text in one state of the change."""
    judged = mock.Mock(return_value=state)
    monkeypatch.setattr(debt_update, "judged_state", judged)
    if text == "a changed record":
        return [
            line
            for fault in FAULTS
            for line in debt_update.changed_record(
                root, "main", fault, on="" if fault == WAITS else " on this branch"
            )
        ]
    more = Record({}, {"HE-COMMENT-LINES": LINE + LINE}, [(1, 0)])
    none = Record({}, {}, [(1, 0)])
    lacks = {
        "a finding that the record lacks": more,
        "a recorded line that is fixed": none,
    }
    found = lacks.get(text, OLD_RECORD)
    refused = ["./tests"] if text == "a check that no record holds" else []
    never = ["rule HE-NO-SWITCH-OFF"] * (text == "a finding that no record holds")
    derived = mock.Mock(return_value=(found, refused, Counter(), Counter(never), []))
    monkeypatch.setattr(debt, "derived", derived)
    monkeypatch.setattr(debt, "require_shrink", mock.Mock())
    monkeypatch.setattr(debt_change, "join_base", mock.Mock(return_value=OLD_RECORD))
    monkeypatch.setattr(debt_change, "direct_join", mock.Mock(return_value=False))
    with pytest.raises(ValueError) as refusal:
        debt_update.judge_update(root, "main", ([], []), (set(), {}))
    return str(refusal.value).splitlines()


@pytest.mark.parametrize("text", NEW_WORDS)
def test_each_state_prints_the_followed_words_or_the_older_ones(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, text: str
) -> None:
    """The older words are the bytes that the release before this change printed."""
    root = tmp_path / "project"
    update_branch(root, "install and record")
    again = [
        f"{HEAD}{f}; {OLD_AGAIN}{' on this branch' * (f != WAITS)}" for f in FAULTS
    ]
    older = {
        "a check that no record holds": [OLDER_REFUSED],
        "a finding that no record holds": [
            f"{HEAD}rule HE-NO-SWITCH-OFF has 1 finding {CAN_NEVER}; {OLDER_FIX}"
        ],
        "a finding that the record lacks": [f"{HEAD}{LACKING}; {OLDER_FIX}"],
        "a recorded line that is fixed": [
            f"{HEAD}hard-eng.debt.json holds 1 recorded line already fixed on this branch; {ADOPT}"
        ],
        "a changed record": again,
    }
    shown = {s: printed(root, monkeypatch, text, s) for s in EVERY_STATE}
    assert {s for s, lines in shown.items() if lines != older[text]} == NEW_WORDS[text]
    if text == "a changed record":
        new = [f"{HEAD}{fault}; {RECORD_AGAIN}" for fault in FAULTS]
        assert all(shown[state] == new for state in NEW_WORDS[text])
