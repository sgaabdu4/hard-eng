"""Old findings recorded at install or update, then cut by a tenth of the total in each PR."""

import json
from pathlib import Path

import debt
import pytest
from comments import validate_suppressions
from conftest import commit, git
from gate_config import SOURCE_FILE, Gate, Group
from whole_project import validate_whole_project

OLD = "a" * 40
NEW = "b" * 40
MARKER = "HE-COMMENT-LINES"


def install(root: Path, revision: str = OLD) -> None:
    (root / ".hooks").mkdir(exist_ok=True)
    (root / SOURCE_FILE).write_text(json.dumps({"revision": revision}))


def marked(root: Path, name: str, count: int) -> None:
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join(f"value{n} = {n}  # TODO fix\n" for n in range(count)))


def recorded(root: Path, lines: int, total: int, prs: int) -> None:
    rules = {MARKER: {f"src/fN.py:N holds a TODO marker #{n}": 1 for n in range(lines)}}
    (root / debt.DEBT_FILE).write_text(
        json.dumps(
            {"version": 1, "total": total, "prs": prs, "gates": {}, "rules": rules}
        )
    )


@pytest.fixture
def project(repository: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    install(repository)
    marked(repository, "app/blog/[slug]/page2.py", 2)
    commit(repository, "install")
    git(repository, "branch", "-M", "main")
    return repository


def updated(root: Path) -> dict[str, str]:
    changes = {SOURCE_FILE: json.dumps({"revision": NEW})}
    assert debt.updated_debt(root, changes) == []
    (root / debt.DEBT_FILE).write_text(changes.get(debt.DEBT_FILE, ""))
    install(root, NEW)
    return changes


def test_an_update_records_the_rule_findings_of_the_code_it_updates(
    project: Path,
) -> None:
    base = git(project, "rev-parse", "HEAD")
    same = {SOURCE_FILE: json.dumps({"revision": OLD})}
    assert debt.updated_debt(project, same) == []
    assert debt.DEBT_FILE not in same
    updated(project)
    record = debt.parse(json.loads((project / debt.DEBT_FILE).read_text()))
    assert record.rules == {
        MARKER: {"app/blog/[slug]/pageN.py:N holds a TODO marker": 2}
    }
    assert (record.total, record.prs, record.gates) == (2, 0, {})
    commit(project, "Update Hard Eng")
    debt.require_shrink(project, base)
    validate_whole_project(project)


def test_an_ordinary_change_cannot_add_the_debt_file(project: Path) -> None:
    base = git(project, "rev-parse", "HEAD")
    recorded(project, 2, 2, 0)
    with pytest.raises(ValueError, match="only the change that installs or updates"):
        debt.require_shrink(project, base)


@pytest.mark.parametrize(
    ("before", "after", "problem"),
    [
        ((10, 10, 0), (9, 10, 0), "does not count this PR"),
        ((10, 10, 0), (10, 10, 0), "PR 1 of 10 .* Fix 1 more"),
        (
            (10, 10, 0),
            (10, 10, 1),
            "PR 1 of 10 must bring .* at most 9 of its 10 lines; it holds 10. Fix 1 more",
        ),
        ((10, 10, 0), (9, 10, 1), None),
        ((10, 10, 0), (9, 11, 1), "does not count this PR"),
        ((10, 10, 0), (5, 10, 1), None),
        ((5, 10, 1), (5, 10, 2), None),
        ((1, 10, 9), (1, 10, 10), "PR 10 of 10 must bring .* at most 0"),
        ((8, 10, 2), (5, 10, 5), None),
        ((8, 10, 2), (6, 10, 5), "PR 5 of 10 .* Fix 1 more"),
    ],
)
def test_each_pr_cuts_a_tenth_of_the_total(
    project: Path,
    before: tuple[int, int, int],
    after: tuple[int, int, int],
    problem: str | None,
) -> None:
    recorded(project, *before)
    base = commit(project, "record")
    recorded(project, *after)
    (project / "work.txt").write_text("other work\n")
    commit(project, "fix")
    debt.require_shrink(project, base, full=False)
    if problem is None:
        debt.require_shrink(project, base)
    else:
        with pytest.raises(ValueError, match=problem):
            debt.require_shrink(project, base)


def test_the_tenth_pr_removes_the_file(project: Path) -> None:
    recorded(project, 1, 10, 9)
    base = commit(project, "record")
    (project / debt.DEBT_FILE).unlink()
    debt.require_shrink(project, base)


def test_an_update_during_the_schedule_adds_its_lines_to_the_total(
    project: Path,
) -> None:
    recorded(project, 7, 10, 3)
    base = commit(project, "record")
    updated(project)
    record = debt.parse(json.loads((project / debt.DEBT_FILE).read_text()))
    assert (record.total, record.prs, record.lines()) == (12, 3, 2)
    debt.require_shrink(project, base)
    (project / debt.DEBT_FILE).write_text(
        (project / debt.DEBT_FILE).read_text().replace('"prs": 3', '"prs": 4')
    )
    with pytest.raises(ValueError, match="update keeps prs at 3"):
        debt.require_shrink(project, base)


def test_adopt_drops_fixed_rule_lines_and_counts_the_pr(project: Path) -> None:
    updated(project)
    commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "work")
    marked(project, "app/blog/[slug]/page2.py", 1)
    assert debt.record(project, [], set(), {}) == 0
    record = debt.parse(json.loads((project / debt.DEBT_FILE).read_text()))
    assert (record.total, record.prs, record.lines()) == (2, 0, 1)
    commit(project, "fix one")
    assert debt.record(project, [], set(), {}) == 0
    record = debt.parse(json.loads((project / debt.DEBT_FILE).read_text()))
    assert (record.total, record.prs, record.lines()) == (2, 1, 1)
    commit(project, "count the PR")
    debt.require_shrink(project, "main")
    marked(project, "app/blog/[slug]/page2.py", 0)
    assert debt.record(project, [], set(), {}) == 0
    assert not (project / debt.DEBT_FILE).exists()
    debt.require_shrink(project, "main")


def refusal(root: Path, base: str) -> str:
    with pytest.raises(ValueError) as refused:
        validate_suppressions(root, base, full=True)
    return str(refused.value)


def test_recorded_rule_hits_pass_and_new_or_edited_ones_fail(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    updated(project)
    base = commit(project, "Update Hard Eng")
    validate_suppressions(project, base, full=True)
    page = project / "app/blog/[slug]/page2.py"
    page.write_text(page.read_text() + "value9 = 9  # TODO fix\n")
    assert "app/blog/[slug]/page2.py:3 holds a TODO marker" in refusal(project, base)
    marked(project, "app/blog/[slug]/page2.py", 2)
    page.write_text(page.read_text().replace("value0 = 0", "value0 = 10"))
    found = refusal(project, base)
    assert "page2.py:1 holds a TODO marker" in found
    assert "page2.py:2" not in found
    marked(project, "app/blog/[slug]/page2.py", 1)
    validate_suppressions(project, base, full=True)
    monkeypatch.setenv("CI", "true")
    assert "1 recorded rule lines are fixed" in refusal(project, base)


def test_secret_and_switch_off_rules_are_never_recorded(project: Path) -> None:
    (project / "src").mkdir()
    (project / "src/off.py").write_text("import os  # noqa: F401\n")
    updated(project)
    record = debt.parse(json.loads((project / debt.DEBT_FILE).read_text()))
    assert set(record.rules) == {MARKER}
    rules = json.loads((project / debt.DEBT_FILE).read_text())
    rules["rules"]["HE-NO-SWITCH-OFF"] = {"src/off.py:N holds a noqa": 1}
    (project / debt.DEBT_FILE).write_text(json.dumps(rules))
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        validate_whole_project(project)


def test_a_failing_test_gate_is_never_recorded(project: Path) -> None:
    tests: Gate = {"name": "tests", "role": "tests", "command": ["pytest"]}
    group: Group = {"path": ".", "checks": [tests]}
    output = {"./tests": "FAILED test_a.py::test_one\n"}
    assert debt.record(project, [group], {"./tests"}, output) == 1
    assert not (project / debt.DEBT_FILE).exists()
