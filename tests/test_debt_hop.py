"""The one-time hop: CI judges a change whose first update commit left the waiting mark by its rule lines, and later updates by their own gates."""

import json
from pathlib import Path

import debt
import debt_update
import pytest
import update
from conftest import commit, git
from gate_config import Gate, Group
from test_debt_schedule import install, project, recorded, worked
from test_debt_update import answers
from update_pr import RECORD_SUBJECT

__all__ = ["project"]

RUFF: Gate = {"name": "ruff", "role": "lint", "command": ["ruff", "check"]}
PYREFLY: Gate = {"name": "pyrefly", "role": "lint", "command": ["pyrefly", "check"]}
GROUPS: list[Group] = [{"path": ".", "checks": [RUFF, PYREFLY]}]
FINDING = "a.py:1:1: F1 bad\n"
FOUND = ({"./ruff", "./pyrefly"}, {"./ruff": FINDING, "./pyrefly": FINDING})
LINE = {"a.py:N:N: FN bad": 1}


def pins(root: Path, ruff: str, pyrefly: str) -> None:
    (root / ".hooks/tool_setup.py").write_text(
        f"TOOL_VERSIONS: dict[str, str] = { ({'ruff': ruff, 'pyrefly': pyrefly})!r}\n"
    )


def gated(root: Path, monkeypatch: pytest.MonkeyPatch) -> str:
    monkeypatch.setattr(update, "verified_revision", answers(True))
    packages: list[Group] = []
    gates = {"version": 1, "shared": [RUFF, PYREFLY], "packages": packages}
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    pins(root, "1.0", "1.0")
    return commit(root, "gates")


def hop(root: Path) -> None:
    changes = {debt.SOURCE_FILE: json.dumps({"revision": "b" * 40})}
    debt.updated_debt(root, changes)
    (root / debt.DEBT_FILE).write_text(changes[debt.DEBT_FILE])
    install(root, "b" * 40)
    pins(root, "2.0", "1.0")
    commit(root, "Update Hard Eng")
    assert debt.record(root, GROUPS, set(), {}) == 0
    commit(root, "Record the old findings")


def judged(root: Path, base: str) -> int:
    run = debt_update.update_run(root, GROUPS, base)
    return debt_update.judge_update(root, base, (GROUPS, run), FOUND)


def test_ci_judges_the_hop_by_its_rule_lines_and_accepts_no_gate_line(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main = gated(project, monkeypatch)
    hop(project)
    assert debt_update.update_run(project, GROUPS, main) == []
    assert judged(project, main) == 0
    record = json.loads((project / debt.DEBT_FILE).read_text())
    record["gates"] = {"./ruff": LINE}
    (project / debt.DEBT_FILE).write_text(json.dumps(record))
    commit(project, "a gate line")
    with pytest.raises(ValueError, match="holds 1 line a fresh scan does not find"):
        judged(project, main)


def test_a_mark_outside_the_update_commit_keeps_the_full_judge(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main = gated(project, monkeypatch)
    (project / debt.DEBT_FILE).write_text(debt.Record({}, {}, [], True).text())
    commit(project, "a mark by hand")
    install(project, "b" * 40)
    pins(project, "2.0", "1.0")
    (project / debt.DEBT_FILE).unlink()
    assert debt.record(project, GROUPS, set(), {}) == 0
    commit(project, "Update Hard Eng")
    with pytest.raises(ValueError, match="lacks [0-9]+ it finds"):
        judged(project, main)


def test_a_later_update_in_the_hop_range_is_judged_by_the_gates_it_changed(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main = gated(project, monkeypatch)
    hop(project)
    install(project, "c" * 40)
    pins(project, "2.0", "2.0")
    record = json.loads((project / debt.DEBT_FILE).read_text())
    record["gates"] = {"./pyrefly": LINE}
    record["schedules"].append({"total": 1, "prs": 0})
    (project / debt.DEBT_FILE).write_text(json.dumps(record))
    commit(project, "Update Hard Eng again")
    run = debt_update.update_run(project, GROUPS, main)
    assert [gate["name"] for group in run for gate in group["checks"]] == ["pyrefly"]
    assert judged(project, main) == 0


def test_a_release_pr_that_carries_the_hop_and_counted_prs_owes_no_second_tenth(
    project: Path,
) -> None:
    recorded(project, 10, 10, 0)
    main = commit(project, "record")
    git(project, "switch", "-qc", "integration")
    changes = {debt.SOURCE_FILE: json.dumps({"revision": "b" * 40})}
    debt.updated_debt(project, changes)
    (project / debt.DEBT_FILE).write_text(changes[debt.DEBT_FILE])
    install(project, "b" * 40)
    commit(project, "Update Hard Eng")
    worked(project, 14, [(10, 0), (4, 0)], "record the old findings")
    worked(project, 12, [(10, 1), (4, 1)], "pr1")
    debt.require_shrink(project, main)
    worked(project, 13, [(10, 1), (4, 1)], "too-many")
    with pytest.raises(ValueError, match="at most 12 lines"):
        debt.require_shrink(project, main)


def test_an_empty_pr_on_top_of_an_update_owes_nothing_and_the_next_pr_owes_its_tenth(
    project: Path,
) -> None:
    recorded(project, 10, 10, 0)
    head = commit(project, "record")
    debt.require_shrink(project, head)
    worked(project, 10, [(10, 1)], "pr")
    with pytest.raises(ValueError, match="at most 9 lines"):
        debt.require_shrink(project, head)


def test_a_hop_whose_record_drops_a_gate_line_the_new_release_no_longer_finds_is_accepted(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    gated(project, monkeypatch)
    held: dict[str, object] = {
        "version": 1,
        "schedules": [{"total": 1, "prs": 0}],
        "gates": {"./ruff": LINE},
        "rules": {},
    }
    (project / debt.DEBT_FILE).write_text(json.dumps(held))
    main = commit(project, "a recorded gate line")
    hop(project)
    assert json.loads((project / debt.DEBT_FILE).read_text())["gates"] == {}
    assert judged(project, main) == 0


@pytest.mark.parametrize("subject", [RECORD_SUBJECT, "Record the update scan by hand"])
def test_an_update_whose_scan_is_recorded_in_its_own_commit_is_judged_as_an_update(
    project: Path, monkeypatch: pytest.MonkeyPatch, subject: str
) -> None:
    main = gated(project, monkeypatch)
    changes = {debt.SOURCE_FILE: json.dumps({"revision": "b" * 40})}
    debt.updated_debt(project, changes)
    (project / debt.DEBT_FILE).write_text(changes[debt.DEBT_FILE])
    install(project, "b" * 40)
    pins(project, "2.0", "1.0")
    commit(project, "Update Hard Eng")
    (project / "notes.txt").write_text("a fix to the checks\n")
    commit(project, "Fix the checks on the update branch")
    scanned: dict[str, object] = {
        "version": 1,
        "schedules": [{"total": 1, "prs": 0}],
        "gates": {"./ruff": LINE},
        "rules": {},
    }
    (project / debt.DEBT_FILE).write_text(json.dumps(scanned))
    commit(project, subject)
    assert debt_update.marked_update(project, main) is None
    run = debt_update.update_run(project, GROUPS, main)
    assert [gate["name"] for group in run for gate in group["checks"]] == ["ruff"]
    assert judged(project, main) == 0
