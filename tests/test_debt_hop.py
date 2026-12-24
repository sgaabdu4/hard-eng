"""The one-time hop: CI judges a change whose first update commit left the waiting mark by its rule lines, and later updates by their own gates."""

import json
import os
import subprocess
from pathlib import Path
from unittest import mock

import ci_setup
import debt
import debt_change
import debt_update
import plans
import pytest
import update
from conftest import commit, default_policy, git
from gate_config import SOURCE_FILE, Gate, Group
from test_debt_schedule import (
    install,
    project,
    recorded,
    schedules,
    updated,
    worked,
)
from test_debt_update import answers
from update_pr import RECORD_SUBJECT

__all__ = ["project"]

RUFF: Gate = {"name": "ruff", "role": "lint", "command": ["ruff", "check"]}
PYREFLY: Gate = {"name": "pyrefly", "role": "lint", "command": ["pyrefly", "check"]}
GROUPS: list[Group] = [{"path": ".", "checks": [RUFF, PYREFLY]}]
FINDING = "a.py:1:1: F1 bad\n"
FOUND = ({"./ruff", "./pyrefly"}, {"./ruff": FINDING, "./pyrefly": FINDING})
LINE = {"a.py:N:N: FN bad": 1}
GATES_FILE = "hard-eng.gates.json"
UPDATE_WROTE = update.update_wrote
FORGE_RUNS = {
    "github": {"GITHUB_ACTIONS": "true", "GITHUB_EVENT_NAME": "pull_request"},
    "gitlab": {"CI_MERGE_REQUEST_EVENT_TYPE": "merged_result"},
}


def pins(root: Path, ruff: str, pyrefly: str) -> None:
    (root / ".hooks/tool_setup.py").write_text(
        f"TOOL_VERSIONS: dict[str, str] = { ({'ruff': ruff, 'pyrefly': pyrefly})!r}\n"
    )


def gates_file(root: Path, shared: list[Gate]) -> None:
    packages: list[Group] = []
    gates = {"version": 1, "shared": shared, "packages": packages}
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))


def gated(root: Path, monkeypatch: pytest.MonkeyPatch) -> str:
    monkeypatch.setattr(update, "verified_revision", answers(True))
    gates_file(root, [RUFF, PYREFLY])
    pins(root, "1.0", "1.0")
    return commit(root, "gates")


def marked(root: Path) -> None:
    changes = {SOURCE_FILE: json.dumps({"revision": "b" * 40})}
    debt_update.updated_debt(root, changes)
    (root / debt.DEBT_FILE).write_text(changes[debt.DEBT_FILE])
    install(root, "b" * 40)
    pins(root, "2.0", "1.0")
    commit(root, "Update Hard Eng")


def hop(root: Path) -> None:
    marked(root)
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
    (project / debt.DEBT_FILE).write_text(debt.Record({}, {}, [], "main").text())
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
    changes = {SOURCE_FILE: json.dumps({"revision": "b" * 40})}
    debt_update.updated_debt(project, changes)
    (project / debt.DEBT_FILE).write_text(changes[debt.DEBT_FILE])
    install(project, "b" * 40)
    commit(project, "Update Hard Eng")
    worked(project, 14, [(10, 0), (4, 0)], "record the old findings")
    worked(project, 12, [(10, 1), (4, 1)], "pr1")
    debt.require_shrink(project, main)
    worked(project, 14, [(10, 1), (4, 1)], "too-many")
    with pytest.raises(ValueError, match="at most 13 lines"):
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


def todos(root: Path, count: int) -> None:
    (root / "src").mkdir(exist_ok=True)
    (root / "src/many.py").write_text(
        "".join(f"value{n} = {n}  # TODO fix\n" for n in range(count))
    )


def counted_record(root: Path) -> tuple[list[tuple[int, int]], int]:
    assert debt.record(root, [], set(), {}) == 0
    record = debt.load_record(root)
    assert record is not None
    return record.schedules, record.lines()


def integration_branch(root: Path) -> None:
    todos(root, 10)
    (root / ".hooks").mkdir(exist_ok=True)
    pins(root, "1.0", "1.0")
    commit(root, "old markers")
    git(root, "switch", "-qc", "integration")
    shipping = {**default_policy(), "base": "integration"}
    shared: list[Gate] = []
    packages: list[Group] = []
    gates = {"version": 1, "shared": shared, "packages": packages, "shipping": shipping}
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    todos(root, 8)
    commit(root, "fix two markers on the integration branch")
    git(root, "switch", "-q", "main")


@pytest.mark.parametrize("committed", [True, False])
def test_an_integration_branch_keeps_the_received_schedules(
    project: Path, committed: bool
) -> None:
    integration_branch(project)
    install(project, "b" * 40)
    assert counted_record(project) == ([(12, 0)], 12)
    commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "pr1")
    (project / "app/blog/[slug]/page2.py").write_text("value0 = 0  # TODO fix\n")
    commit(project, "fix one marker on main")
    assert counted_record(project) == ([(12, 1)], 11)
    commit(project, "count the PR")
    git(project, "switch", "-q", "main")
    git(project, "merge", "-q", "--ff-only", "pr1")
    git(project, "switch", "-qc", "sync", "integration")
    git(
        project,
        "merge",
        "-q",
        "--no-ff",
        *([] if committed else ["--no-commit"]),
        "main",
    )
    assert counted_record(project) == ([(12, 2)], 9)
    assert counted_record(project) == ([(12, 2)], 9)
    commit(project, "adopt after merging main")
    debt.require_shrink(project, "integration")
    merge_checked(project, "sync", "integration")
    git(project, "switch", "-q", "integration")
    git(project, "merge", "-q", "--ff-only", "sync")
    git(project, "switch", "-qc", "pr2")
    todos(project, 7)
    commit(project, "fix one more on the integration branch")
    assert counted_record(project) == ([(12, 3)], 8)
    commit(project, "count the integration PR")
    debt.require_shrink(project, "integration")
    git(project, "switch", "-q", "integration")
    git(project, "merge", "-q", "--ff-only", "pr2")
    debt.require_shrink(project, "main")


def test_a_sync_that_brings_only_the_update_and_its_record_counts_it_once(
    project: Path,
) -> None:
    integration_branch(project)
    install(project, "b" * 40)
    assert counted_record(project) == ([(12, 0)], 12)
    commit(project, "Update Hard Eng")
    merged_main(project, "sync", plain=False)
    assert counted_record(project) == ([(12, 1)], 10)
    commit(project, "adopt after merging main")
    debt.require_shrink(project, "integration")
    assert debt_change.judged_update(project, "integration")
    merge_checked(project, "sync", "integration")


WAITS = "waits for a PR into main"


def change_the_mark(root: Path, branch: str) -> None:
    git(root, "switch", "-qc", f"{branch}-changed", branch)
    record = json.loads((root / debt.DEBT_FILE).read_text())
    record["schedules"].append({"total": 5, "prs": 0})
    (root / debt.DEBT_FILE).write_text(json.dumps(record))
    commit(root, "change the mark")
    with pytest.raises(ValueError, match=WAITS):
        debt.require_shrink(root, "integration")
    git(root, "switch", "-q", branch)


@pytest.mark.parametrize(
    ("shape", "main_record", "synced"),
    [
        ("alone", ([(12, 0)], 12), ([(12, 1)], 7)),
        ("beside work", ([(11, 0)], 11), ([(11, 1)], 6)),
        ("recorded", ([(12, 0)], 12), ([(12, 1)], 7)),
    ],
)
def test_a_mark_for_main_on_the_integration_branch_is_kept_until_main_records_it(
    project: Path,
    capsys: pytest.CaptureFixture[str],
    shape: str,
    main_record: tuple[list[tuple[int, int]], int],
    synced: tuple[list[tuple[int, int]], int],
) -> None:
    integration_branch(project)
    if shape == "beside work":
        (project / "app/blog/[slug]/page2.py").write_text("value0 = 0  # TODO fix\n")
        commit(project, "work on main before its update")
    if shape == "recorded":
        install(project, "b" * 40)
        counted_record(project)
        commit(project, "Update Hard Eng and record")
    updated(project, "c" * 40)
    commit(project, "Update Hard Eng")
    merged_main(project, "sync", plain=False)
    mark = (project / debt.DEBT_FILE).read_text()
    capsys.readouterr()
    assert debt.record(project, [], set(), {}) == 0
    assert WAITS in capsys.readouterr().out
    assert (project / debt.DEBT_FILE).read_text() == mark
    merge_checked(project, "sync", "integration")
    merge_checked(project, "sync", "integration", forge="gitlab")
    git(project, "switch", "-q", "--detach", "sync")
    debt.require_shrink(project, "integration")
    landed(project, "sync", "integration")
    git(project, "switch", "-qc", "removal", "integration")
    todos(project, 5)
    commit(project, "remove three old markers")
    assert debt.record(project, [], set(), {}) == 0
    assert (project / debt.DEBT_FILE).read_text() == mark
    merge_checked(project, "removal", "integration")
    change_the_mark(project, "removal")
    landed(project, "removal", "integration")
    git(project, "switch", "-qc", "recording", "main")
    assert counted_record(project) == main_record
    commit(project, "record the old findings")
    merge_checked(project, "recording", "main")
    landed(project, "recording", "main")
    merged_main(project, "sync2", plain=False)
    assert counted_record(project) == synced
    commit(project, "adopt after merging main")
    merge_checked(project, "sync2", "integration")
    landed(project, "sync2", "integration")
    merge_checked(project, "integration", "main")


def test_an_integration_branch_with_its_own_record_keeps_main_s_mark_until_main_records_it(
    project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    first_sync(project, plain=False)
    git(project, "switch", "-q", "main")
    updated(project, "c" * 40)
    commit(project, "Update Hard Eng")
    merged_main(project, "sync2", plain=False)
    main_file = git(project, "show", f"main:{debt.DEBT_FILE}")
    (project / debt.DEBT_FILE).write_text(main_file + "\n")
    commit(project, "take main's debt file whole")
    capsys.readouterr()
    assert debt.record(project, [], set(), {}) == 0
    assert WAITS in capsys.readouterr().out
    merge_checked(project, "sync2", "integration")
    landed(project, "sync2", "integration")
    git(project, "switch", "-qc", "recording", "main")
    counted_record(project)
    commit(project, "record the old findings")
    landed(project, "recording", "main")
    merged_main(project, "sync3", plain=False)
    counted_record(project)
    commit(project, "adopt after merging main")
    merge_checked(project, "sync3", "integration")
    landed(project, "sync3", "integration")
    merge_checked(project, "integration", "main")


def test_a_branch_behind_its_base_is_told_to_merge_it_and_adopt(project: Path) -> None:
    recorded(project, 8, 10, 1)
    start = commit(project, "record")
    for prs in (2, 3):
        recorded(project, 8, 10, prs)
        commit(project, f"a PR on main counts, {prs}")
    git(project, "switch", "-qc", "behind", start)
    recorded(project, 6, 10, 2)
    commit(project, "a PR counted against the older record")
    with pytest.raises(ValueError, match="does not count this PR") as refused:
        debt.require_shrink(project, "main")
    assert "merge main, run `python3 .hooks/hard-eng.py adopt`, commit" in str(
        refused.value
    )
    recorded(project, 6, 10, 3)
    with pytest.raises(ValueError, match="does not count this PR") as even:
        debt.require_shrink(project, "main")
    assert "merge main" not in str(even.value)


def test_a_mark_that_equals_the_base_record_beside_a_fix_is_recorded_by_adopt(
    project: Path,
) -> None:
    first_sync(project, plain=False)
    git(project, "switch", "-qc", "update2", "integration")
    updated(project, "c" * 40)
    commit(project, "Update Hard Eng again")
    todos(project, 7)
    commit(project, "Fix a marker on the update branch")
    with pytest.raises(ValueError) as refused:
        merge_checked(project, "update2", "integration")
    assert debt_change.UPDATE_ALONE not in str(refused.value)
    assert counted_record(project) == ([(12, 3)], 8)
    commit(project, "Record the update")
    merge_checked(project, "update2", "integration")


def test_a_branch_that_merges_its_marked_base_records_the_mark(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(
        debt_change, "default_branch", mock.Mock(return_value=("main", "integration"))
    )
    first_sync(project, plain=False)
    git(project, "switch", "-qc", "feature", "integration")
    todos(project, 7)
    commit(project, "work on the integration branch")
    git(project, "switch", "-qc", "update2", "integration")
    updated(project, "c" * 40)
    commit(project, "Update Hard Eng on the integration branch")
    landed(project, "update2", "integration")
    git(project, "switch", "-q", "feature")
    git(project, "merge", "-q", "--no-edit", "integration")
    assert counted_record(project) == ([(12, 2)], 8)
    commit(project, "Record the update")
    merge_checked(project, "feature", "integration")


def landed(root: Path, branch: str, target: str) -> None:
    git(root, "switch", "-q", target)
    git(root, "merge", "-q", "--ff-only", branch)
    git(root, "update-ref", f"refs/remotes/origin/{target}", target)


def second_update(root: Path) -> None:
    git(root, "switch", "-qc", "update1")
    marked(root)
    assert debt.record(root, GROUPS, *FOUND) == 0
    commit(root, "record the update scan")
    landed(root, "update1", "main")
    git(root, "switch", "-qc", "update2")
    install(root, "c" * 40)


def main_pr(root: Path, name: str, markers: int, page: str) -> None:
    git(root, "switch", "-qc", name, "main")
    todos(root, markers)
    (root / "app/blog/[slug]/page2.py").write_text(page)
    commit(root, f"fix markers on main in {name}")
    counted_record(root)
    commit(root, f"count {name}")
    landed(root, name, "main")


def merge_checked(root: Path, branch: str, base: str, forge: str = "github") -> None:
    git(root, "switch", "-q", "--detach", base)
    git(root, "merge", "-q", "--no-ff", "--no-edit", branch)
    run = FORGE_RUNS[forge]
    try:
        with mock.patch.dict(os.environ, run):
            debt.require_shrink(root, base)
            if debt_change.judged_update(root, base):
                assert debt_update.judge_update(root, base, ([], []), (set(), {})) == 0
    finally:
        git(root, "switch", "-q", branch)


def merged_main(root: Path, name: str, plain: bool, again: bool = False) -> None:
    git(root, "switch", "-q", *([name] if again else ["-c", name, "integration"]))
    if not plain:
        git(root, "merge", "-q", "-X", "theirs", "--no-edit", "main")
        return
    subprocess.run(["git", "merge", "-q", "--no-edit", "main"], cwd=root, check=False)
    for path in git(root, "diff", "--name-only", "--diff-filter=U").split():
        if path != debt.DEBT_FILE:
            (root / path).write_text(git(root, "show", f"MERGE_HEAD:{path}") + "\n")
            git(root, "add", path)


def first_sync(root: Path, plain: bool) -> None:
    integration_branch(root)
    install(root, "b" * 40)
    counted_record(root)
    commit(root, "Update Hard Eng")
    main_pr(root, "pr1", 10, "value0 = 0  # TODO fix\n")
    merged_main(root, "sync", plain)
    assert counted_record(root) == ([(12, 2)], 9)
    commit(root, "adopt on the sync")
    merge_checked(root, "sync", "integration")
    landed(root, "sync", "integration")


def test_a_sync_after_main_moved_counts_once_against_both_records(
    project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    first_sync(project, plain=False)
    main_pr(project, "pr2", 8, "value0 = 0  # TODO fix\n")
    main_pr(project, "pr3", 8, "value0 = 0\n")
    merged_main(project, "sync2", plain=False)
    capsys.readouterr()
    assert counted_record(project) == ([(12, 4)], 8)
    assert "Fix 1 more" not in capsys.readouterr().out
    todos(project, 7)
    assert counted_record(project) == ([(12, 4)], 7)


@pytest.mark.parametrize("plain", [False, True])
@pytest.mark.parametrize("integration_prs", [0, 2])
def test_merge_main_adopt_commit_is_enough_after_main_moved(
    project: Path, integration_prs: int, plain: bool
) -> None:
    first_sync(project, plain)
    for n in range(integration_prs):
        git(project, "switch", "-qc", f"ipr{n}", "integration")
        todos(project, 7 - n)
        commit(project, f"fix a marker on the integration branch in ipr{n}")
        counted_record(project)
        commit(project, f"count ipr{n}")
        landed(project, f"ipr{n}", "integration")
    main_pr(project, "pr2", 8, "value0 = 0  # TODO fix\n")
    main_pr(project, "pr3", 8, "value0 = 0\n")
    merged_main(project, "sync2", plain)
    counted_record(project)
    if not integration_prs:
        todos(project, 7)
        counted_record(project)
    commit(project, "adopt on the second sync")
    merge_checked(project, "sync2", "integration")
    landed(project, "sync2", "integration")
    merge_checked(project, "integration", "main")


PAGE = "value0 = 0  # TODO fix\nvalue1 = 1  # TODO fix\n"


def first_release_misses_the_page(root: Path, plain: bool) -> None:
    integration_branch(root)
    install(root, "b" * 40)
    counted_record(root)
    record = json.loads((root / debt.DEBT_FILE).read_text())
    for found in record["rules"].values():
        for line in [line for line in found if "blog" in line]:
            del found[line]
    record["schedules"] = [{"total": 10, "prs": 0}]
    (root / debt.DEBT_FILE).write_text(json.dumps(record))
    commit(root, "Update Hard Eng")
    merged_main(root, "sync", plain)
    assert counted_record(root) == ([(10, 1)], 8)
    commit(root, "adopt on the sync")
    landed(root, "sync", "integration")


def later_update(root: Path, start: str) -> None:
    git(root, "switch", "-qc", "update2", start)
    updated(root, "c" * 40)
    commit(root, "Update Hard Eng again")
    counted_record(root)
    commit(root, "record the update")
    landed(root, "update2", start)


@pytest.mark.parametrize("again", [False, True])
@pytest.mark.parametrize("plain", [False, True])
def test_a_sync_after_main_recorded_a_later_update_passes_into_main(
    project: Path, plain: bool, again: bool
) -> None:
    first_release_misses_the_page(project, plain)
    later_update(project, "main")
    assert schedules(project) == [(10, 0), (2, 0)]
    merged_main(project, "sync2", plain)
    assert counted_record(project) == ([(10, 2), (2, 1)], 10)
    todos(project, 7)
    assert counted_record(project) == ([(10, 2), (2, 1)], 9)
    commit(project, "adopt on the second sync")
    if again:
        main_pr(project, "pr1", 10, "value0 = 0  # TODO fix\n")
        merged_main(project, "sync2", plain, again=True)
        assert counted_record(project) == ([(10, 2), (2, 2)], 8)
        commit(project, "adopt after merging main again")
    merge_checked(project, "sync2", "integration")
    landed(project, "sync2", "integration")
    merge_checked(project, "integration", "main")


@pytest.mark.parametrize("plain", [False, True])
def test_a_sync_after_the_integration_branch_recorded_a_later_update_passes_into_main(
    project: Path, plain: bool
) -> None:
    first_release_misses_the_page(project, plain)
    later_update(project, "integration")
    assert schedules(project) == [(10, 1), (2, 0)]
    main_pr(project, "pr1", 10, "value0 = 0  # TODO fix\n")
    main_pr(project, "pr2", 10, "value0 = 0\n")
    merged_main(project, "sync2", plain)
    assert counted_record(project) == ([(10, 3), (2, 1)], 8)
    commit(project, "adopt on the second sync")
    merge_checked(project, "sync2", "integration")
    landed(project, "sync2", "integration")
    merge_checked(project, "integration", "main")


@pytest.mark.parametrize("subject", [RECORD_SUBJECT, "Record the update scan by hand"])
def test_an_update_whose_scan_is_recorded_in_its_own_commit_is_judged_as_an_update(
    project: Path, monkeypatch: pytest.MonkeyPatch, subject: str
) -> None:
    main = gated(project, monkeypatch)
    marked(project)
    (project / "notes.txt").write_text("a fix to the checks\n")
    commit(project, "Fix the checks on the update branch")
    assert debt.record(project, GROUPS, set(), {}) == 0
    scanned = json.loads((project / debt.DEBT_FILE).read_text())
    scanned["gates"] = {"./ruff": LINE}
    tables = [*scanned["gates"].values(), *scanned["rules"].values()]
    scanned["schedules"] = [{"total": sum(sum(t.values()) for t in tables), "prs": 0}]
    (project / debt.DEBT_FILE).write_text(json.dumps(scanned))
    commit(project, subject)
    assert debt_update.marked_update(project, main) is None
    run = debt_update.update_run(project, GROUPS, main)
    assert [gate["name"] for group in run for gate in group["checks"]] == ["ruff"]
    assert judged(project, main) == 0


def rule_blocks(root: Path, base: str) -> list[str]:
    from comments import diff_lines
    from whole_project import whole_blocks

    added, removed = diff_lines(root, base)
    return whole_blocks(root, added.keys() | removed.keys(), added, base)


def test_a_sync_keeps_main_s_record_of_lines_main_added_after_the_fork(
    project: Path,
) -> None:
    integration_branch(project)
    (project / "src/extra.py").write_text(
        "extra0 = 0  # TODO fix\nextra1 = 1  # TODO fix\n"
    )
    commit(project, "add a module on main after the integration branch forked")
    install(project, "b" * 40)
    assert counted_record(project) == ([(14, 0)], 14)
    commit(project, "Update Hard Eng")
    merged_main(project, "sync", plain=False)
    assert counted_record(project) == ([(14, 1)], 12)
    commit(project, "adopt after merging main")
    git(project, "switch", "-q", "--detach", "integration")
    git(project, "merge", "-q", "--no-ff", "--no-edit", "sync")
    with mock.patch.dict(os.environ, FORGE_RUNS["github"]):
        assert rule_blocks(project, "integration") == []
    git(project, "switch", "-q", "sync")
    merge_checked(project, "sync", "integration")
    landed(project, "sync", "integration")
    merge_checked(project, "integration", "main")


def test_a_pr_that_merges_an_unchecked_sibling_branch_still_reports_its_new_finding(
    project: Path,
) -> None:
    first_sync(project, plain=False)
    git(project, "switch", "-qc", "sibling", "integration")
    many = project / "src/many.py"
    many.write_text("late = 1  # TODO fix\n" + many.read_text())
    commit(project, "add a marker on a new first line on a sibling branch")
    git(project, "switch", "-qc", "feature", "integration")
    todos(project, 7)
    commit(project, "fix the last old marker")
    git(project, "merge", "-q", "--no-edit", "sibling")
    counted_record(project)
    commit(project, "adopt after merging the sibling")
    git(project, "switch", "-q", "--detach", "integration")
    git(project, "merge", "-q", "--no-ff", "--no-edit", "feature")
    with mock.patch.dict(os.environ, FORGE_RUNS["github"]):
        assert "src/many.py:1 holds a TODO marker" in "\n".join(
            rule_blocks(project, "integration")
        )


def test_an_ordinary_pr_s_rule_check_asks_nothing_about_merged_branches(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    first_sync(project, plain=False)
    git(project, "switch", "-qc", "feature", "integration")
    todos(project, 7)
    counted_record(project)
    commit(project, "fix a marker")
    asked = mock.Mock(side_effect=debt_change.received_record)
    monkeypatch.setattr(debt_change, "received_record", asked)
    assert rule_blocks(project, "integration") == []
    asked.assert_not_called()


@pytest.mark.parametrize(
    ("named", "edited", "committed"),
    [([], "pyproject.toml", True), (["src"], "src/b.py", True)]
    + [([], "pyproject.toml", False)],
    ids=["config", "named-folder", "uncommitted"],
)
def test_a_mixed_update_records_no_new_line_for_a_gate_the_release_left_alone(
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    named: list[str],
    edited: str,
    committed: bool,
) -> None:
    gated(project, monkeypatch)
    if named:
        ruff: Gate = {**RUFF, "command": [*RUFF["command"], *named]}
        gates_file(project, [ruff, PYREFLY])
        commit(project, "lint the named folder")
    second_update(project)
    pins(project, "2.0", "2.0")
    if not committed:
        commit(project, "Update Hard Eng")
    (project / edited).parent.mkdir(exist_ok=True)
    (project / edited).write_text('[tool.ruff.lint]\nselect = ["ALL"]\n')
    if committed:
        commit(project, "Update Hard Eng beside a new lint rule")
    outputs = {**FOUND[1], "./ruff": FINDING + "b.py:1:1: F2 new\n"}
    assert debt.record(project, GROUPS, FOUND[0], outputs) == 0
    record = debt.load_record(project)
    assert record is not None
    assert record.gates["./ruff"] == LINE
    grown = json.loads((project / debt.DEBT_FILE).read_text())
    grown["gates"]["./ruff"]["b.py:N:N: FN new"] = 1
    grown["schedules"].append({"total": 1, "prs": 0})
    del grown["gates"]["./pyrefly"]
    (project / debt.DEBT_FILE).write_text(json.dumps(grown))
    commit(project, "count the PR")
    with pytest.raises(ValueError, match="grew for ./ruff, which this Hard Eng update"):
        debt.require_shrink(project, "main")


def test_a_sole_update_that_changes_a_gate_entry_keeps_its_new_lines_for_ci(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    gated(project, monkeypatch)
    monkeypatch.setattr(update, "update_wrote", UPDATE_WROTE)
    monkeypatch.setattr(update, "release_installed", answers(True))

    def sources(*_: object) -> tuple[Path, Path]:
        return project, project

    def setup_wrote(_root: Path, _base: str, names: set[str], _: object) -> set[str]:
        return names & {GATES_FILE}

    monkeypatch.setattr(update, "shared_sources", sources)
    monkeypatch.setattr(ci_setup, "setup_written", setup_wrote)
    second_update(project)
    ruff: Gate = {**RUFF, "command": [*RUFF["command"], "--select", "ALL"]}
    groups: list[Group] = [{"path": ".", "checks": [ruff, PYREFLY]}]
    gates_file(project, [ruff, PYREFLY])
    commit(project, "Update Hard Eng to c")
    found = (FOUND[0], {**FOUND[1], "./ruff": FINDING + "b.py:1:1: F2 new\n"})
    assert debt.record(project, groups, *found) == 0
    record = debt.load_record(project)
    assert record is not None
    assert record.gates["./ruff"] == {**LINE, "b.py:N:N: FN new": 1}
    commit(project, "Record the old findings")
    run = debt_update.update_run(project, groups, "main")
    assert debt_update.judge_update(project, "main", (groups, run), found) == 0


def test_the_release_s_names_take_one_diff_of_the_committed_paths(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    gated(project, monkeypatch)
    second_update(project)
    pins(project, "2.0", "2.0")
    (project / "pyproject.toml").write_text('[tool.ruff.lint]\nselect = ["ALL"]\n')
    commit(project, "Update Hard Eng beside a new lint rule")
    diffs: list[tuple[str, ...]] = []
    real = plans._git_output

    def counted(root: Path, *args: str) -> str:
        if args[:2] == ("diff", "--name-only"):
            diffs.append(args)
        return real(root, *args)

    monkeypatch.setattr(plans, "_git_output", counted)
    written = debt_change.release_written(project, "main")
    assert ".hooks/tool_setup.py" in written
    assert "pyproject.toml" not in written
    assert len(diffs) == 1


def test_a_branch_that_installed_the_same_release_with_no_finding_takes_main_s_record(
    project: Path,
) -> None:
    integration_branch(project)
    git(project, "switch", "-q", "integration")
    todos(project, 0)
    (project / "app/blog/[slug]/page2.py").write_text("value0 = 0\n")
    install(project, "b" * 40)
    commit(
        project, "fix every marker and install the release on the integration branch"
    )
    git(project, "switch", "-q", "main")
    (project / "src/extra.py").write_text("extra0 = 0  # TODO fix\n")
    commit(project, "add a module on main")
    install(project, "b" * 40)
    assert counted_record(project) == ([(13, 0)], 13)
    commit(project, "Install the same release on main and record")
    merged_main(project, "sync", plain=False)
    assert counted_record(project) == ([(13, 1)], 1)
    commit(project, "adopt after merging main")
    merge_checked(project, "sync", "integration")


def _existing_debt_env_update(
    project: Path, *, with_base_env_debt: bool = False
) -> tuple[str, str, str, str, str]:
    from test_update_pr_refusal import (
        record_env_lint,
        setup_existing_debt_base,
        write_env_plan,
    )

    main = setup_existing_debt_base(project, with_base_env_debt=with_base_env_debt)
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    write_env_plan(project)
    prod_text = (project / "environments/production.json").read_text()
    env_tip = commit(project, "Add clean environment configs and plan")
    code, lint_ten = record_env_lint(project)
    assert code == 0
    git(project, "add", debt.DEBT_FILE)
    recorded_tip = commit(project, "Record existing-debt update with clean env configs")
    return main, env_tip, recorded_tip, prod_text, lint_ten


def _refuse_shrink(
    project: Path,
    main: str,
    match: str = "HE-DEBT-SHRINK-ONLY",
    fulls: tuple[bool, ...] = (True,),
) -> None:
    for full in fulls:
        with pytest.raises(ValueError, match=match):
            debt.require_shrink(project, main, full=full)


def _refuse_judge(project: Path, main: str) -> None:
    from test_update_pr_refusal import ENV_LINT as LINT

    with pytest.raises(ValueError, match="HE-DEBT-SHRINK-ONLY"):
        debt_update.judge_update(project, main, ([LINT], []), (set(), {}))


def _assert_existing_debt_env_refusals(
    project: Path,
    main: str,
    recorded_tip: str,
    saved: str,
    clean_prod: str,
    lint_ten: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import debt_rules
    import env_config
    from test_update_pr_refusal import ENV_LINT as LINT
    from test_update_pr_refusal import debt_json

    prod_file, local_file = (
        project / "environments/production.json",
        project / "environments/local.json",
    )
    prod_file.write_text('{"sentry": {"dsn": "", "environment": "production"}}\n')
    assert any(
        debt_rules.never_recorded("HE-ENV-CONFIG", h)
        for h in env_config.env_config_findings(project)
    )
    _refuse_shrink(project, main)
    prod_file.write_text(
        '{"sentry": {"dsn": "https://abc123@o1.ingest.sentry.io/42", "environment": "production"}, "flag": 1}\n'
    )
    local_file.write_text(
        '{"sentry": {"dsn": null, "environment": "local"}, "flag": "yes"}\n'
    )
    assert any(
        h.startswith("environments:") for h in env_config.env_config_findings(project)
    )
    assert (
        debt.record(project, [LINT], {"./lint"}, {"./lint": lint_ten}, update=True) == 0
    )
    _refuse_shrink(project, main, fulls=(False, True))
    _refuse_judge(project, main)
    local_file.write_text('{"sentry": {"dsn": null, "environment": "local"}}\n')
    prod_file.write_text(clean_prod)
    fab = debt_json(
        [(12, 0), (1, 0)], extra_rules={"HE-ENV-CONFIG": {".gitignore:N bad": 1}}
    )
    (project / debt.DEBT_FILE).write_text(fab)
    _refuse_shrink(project, main)
    _refuse_judge(project, main)
    (project / debt.DEBT_FILE).write_text(debt_json([(12, 0), (1, 0)], lint_count=11))
    _refuse_shrink(project, main, "did not change", (False, True))
    for sched in ([(100, 1)], [(12, 0), (50, 0)], [(12, 1)]):
        (project / debt.DEBT_FILE).write_text(debt_json(sched))
        _refuse_shrink(project, main, fulls=(False, True))
    prod_file.write_text(clean_prod.replace("42", "99"))
    (project / debt.DEBT_FILE).write_text(debt_json([(100, 1)]))
    commit(project, "Follow-up clean env edit with forged schedule")
    resolved = debt_change.update_base_point(project, recorded_tip)
    _refuse_shrink(project, resolved, fulls=(False, True))
    git(project, "reset", "--hard", "-q", recorded_tip)
    for raw in (
        debt_json([(12, 0)], pending="main"),
        debt_json([(12, 1)], 8, pending="main"),
    ):
        (project / debt.DEBT_FILE).write_text(raw)
        _refuse_shrink(project, main, fulls=(False, True))
    (project / debt.DEBT_FILE).write_text(debt_json([(12, 0)], pending="main"))
    _refuse_judge(project, main)
    (project / debt.DEBT_FILE).write_text(saved)
    with monkeypatch.context() as patched:
        patched.setattr(
            env_config,
            "companion_env_findings",
            mock.Mock(side_effect=AssertionError("quick check ran companion env scan")),
        )
        assert debt.checked_rules(project, main, False, True, None)[1] == []


def _assert_existing_debt_base_env_and_clear(project: Path) -> None:
    import debt_rules
    from test_update_pr_refusal import ENV_LINT as LINT
    from test_update_pr_refusal import debt_json, write_env_plan

    git(project, "switch", "-qf", "main")
    git(project, "branch", "-D", "hard-eng/update")
    main_base, _, _, _, _ = _existing_debt_env_update(project, with_base_env_debt=True)
    record = debt.load_record(project)
    assert record is not None and "HE-ENV-CONFIG" in record.rules
    assert not any(
        debt_rules.env_blocking_finding(hit) for hit in record.rules["HE-ENV-CONFIG"]
    )
    added_env = record.rules["HE-ENV-CONFIG"].total()
    assert record.schedules == [(12, 0), (added_env, 0)]
    for full in (False, True):
        debt.require_shrink(project, main_base, full=full)
    assert debt_change.judged_update(project, main_base) is True
    assert debt_update.judge_update(project, main_base, ([LINT], []), (set(), {})) == 0
    padded = json.loads((project / debt.DEBT_FILE).read_text())
    padded["rules"]["HE-ENV-CONFIG"][next(iter(padded["rules"]["HE-ENV-CONFIG"]))] += 1
    padded["schedules"] = [{"total": 12, "prs": 0}, {"total": added_env + 1, "prs": 0}]
    (project / debt.DEBT_FILE).write_text(json.dumps(padded))
    _refuse_shrink(project, main_base)
    git(project, "switch", "-qf", "main")
    git(project, "branch", "-D", "hard-eng/update")
    (project / ".gitignore").write_text(".env\n.env.*\n!.env.example\n")
    (project / "appwrite.config.json").unlink(missing_ok=True)
    (project / "app/blog/[slug]/page2.py").write_text("value0 = 0\n")
    env_hit = "environments/production.json:N is missing; create non-secret config"
    sole = debt_json([(1, 0)], 0, {"HE-ENV-CONFIG": {env_hit: 1}}, include_marker=False)
    (project / debt.DEBT_FILE).write_text(sole)
    clear_base = commit(project, "base holding only one env-config debt line")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    pushed_sole = commit(project, "Update Hard Eng before clearing last debt")
    write_env_plan(project)
    commit(project, "Fix sole env-config debt")
    assert debt.record(project, [LINT], set(), {}, update=True) == 0
    assert not (project / debt.DEBT_FILE).exists()
    git(project, "add", "-A", debt.DEBT_FILE)
    cleared_tip = commit(project, "Drop cleared debt file")
    for ref in (clear_base, pushed_sole):
        assert debt_change.judged_update(project, ref) is True
        debt.require_shrink(project, ref, full=True)
        assert debt_update.judge_update(project, ref, ([LINT], []), (set(), {})) == 0
    (project / "environments/production.json").write_text(
        '{"sentry": {"dsn": "https://abc123@o1.ingest.sentry.io/99", "environment": "production"}}\n'
    )
    commit(project, "Follow-up clean env edit after clearing debt")
    assert debt_change.judged_update(project, cleared_tip) is True
    assert (
        debt_update.judge_update(project, cleared_tip, ([LINT], []), (set(), {})) == 0
    )


def test_existing_debt_update_allows_only_clean_env_json_fixes(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_update_pr_refusal import ENV_LINT as LINT

    main, env_tip, recorded_tip, clean_prod, lint_ten = _existing_debt_env_update(
        project
    )
    assert schedules(project) == [(12, 0)]
    assert debt_change.judged_update(project, main) is True
    assert debt_change.first_record_kind(project, main) == "env"
    assert debt_update.judge_update(project, main, ([LINT], []), (set(), {})) == 0
    for full in (False, True):
        debt.require_shrink(project, main, full=full)
    assert debt.checked_rules(project, main, False, True, None)[1] == []
    saved = (project / debt.DEBT_FILE).read_text()
    _assert_existing_debt_env_refusals(
        project, main, recorded_tip, saved, clean_prod, lint_ten, monkeypatch
    )
    from test_env_config import assert_existing_debt_non_env_refused

    assert_existing_debt_non_env_refused(project, main, env_tip, recorded_tip)
    _assert_existing_debt_base_env_and_clear(project)
