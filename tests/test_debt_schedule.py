"""Old findings recorded at install or update, then cut by a tenth of each schedule in each PR."""

import json
import subprocess
from argparse import Namespace
from collections import Counter
from pathlib import Path

import debt
import debt_rules
import pytest
from comments import validate_suppressions
from conftest import commit, git
from deliver import deliver
from gate_config import SOURCE_FILE, Gate, Group
from whole_project import validate_whole_project

OLD = "a" * 40
NEW = "b" * 40
MARKER = "HE-COMMENT-LINES"
WAITING = "marked hard-eng.debt.json as waiting; run `python3 .hooks/hard-eng.py adopt`"


def install(root: Path, revision: str = OLD) -> None:
    (root / ".hooks").mkdir(exist_ok=True)
    (root / SOURCE_FILE).write_text(json.dumps({"revision": revision}))


def marked(root: Path, name: str, count: int) -> None:
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join(f"value{n} = {n}  # TODO fix\n" for n in range(count)))


def scheduled(root: Path, lines: int, schedules: list[tuple[int, int]]) -> None:
    rules = {MARKER: {f"src/fN.py:N holds a TODO marker #{n}": 1 for n in range(lines)}}
    plans = [{"total": total, "prs": prs} for total, prs in schedules]
    (root / debt.DEBT_FILE).write_text(
        json.dumps({"version": 1, "schedules": plans, "gates": {}, "rules": rules})
    )


def recorded(root: Path, lines: int, total: int, prs: int) -> None:
    scheduled(root, lines, [(total, prs)])


def schedules(root: Path) -> list[tuple[int, int]]:
    return debt.parse(json.loads((root / debt.DEBT_FILE).read_text())).schedules


@pytest.fixture
def project(repository: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    install(repository)
    marked(repository, "app/blog/[slug]/page2.py", 2)
    commit(repository, "install")
    git(repository, "branch", "-M", "main")
    return repository


def updated(root: Path, revision: str = NEW) -> dict[str, str]:
    changes = {SOURCE_FILE: json.dumps({"revision": revision})}
    debt.updated_debt(root, changes)
    (root / debt.DEBT_FILE).write_text(changes[debt.DEBT_FILE])
    install(root, revision)
    return changes


def adopted(root: Path) -> None:
    updated(root)
    assert debt.record(root, [], set(), {}) == 0


def test_an_update_marks_the_record_pending_and_scans_nothing(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import whole_project

    def scan(*_: object) -> list[tuple[str, list[str]]]:
        raise AssertionError("the update scanned the project")

    base = git(project, "rev-parse", "HEAD")
    same = {SOURCE_FILE: json.dumps({"revision": OLD})}
    debt.updated_debt(project, same)
    assert debt.DEBT_FILE not in same
    with monkeypatch.context() as patched:
        patched.setattr(whole_project, "whole_kinds", scan)
        updated(project)
    record = debt.parse(json.loads((project / debt.DEBT_FILE).read_text()))
    assert (record.pending, record.rules, record.gates) == (True, {}, {})
    assert record.schedules == []
    commit(project, "Update Hard Eng")
    debt.require_shrink(project, base)
    validate_whole_project(project)
    assert debt.record(project, [], set(), {}) == 0
    record = debt.parse(json.loads((project / debt.DEBT_FILE).read_text()))
    assert record.rules == {
        MARKER: {"app/blog/[slug]/pageN.py:N holds a TODO marker": 2}
    }
    assert (record.pending, record.schedules) == (False, [(2, 0)])


def test_the_pr_that_records_a_waiting_mark_owes_nothing(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    updated(project)
    update = commit(project, "Update Hard Eng")
    debt.require_shrink(project, update)
    git(project, "switch", "-qc", "work")
    (project / "notes.txt").write_text("one line\n")
    commit(project, "one line")
    for full in (False, True):
        with pytest.raises(ValueError, match=WAITING):
            debt.require_shrink(project, update, full=full)
    monkeypatch.setenv("CI", "true")
    validate_suppressions(project, update, full=True)
    page = project / "app/blog/[slug]/page2.py"
    page.write_text(page.read_text() + "value9 = 9  # TODO fix\n")
    assert "page2.py:3 holds a TODO marker" in refusal(project, update)
    marked(project, "app/blog/[slug]/page2.py", 2)
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 0)]
    commit(project, "record the old findings")
    for full in (False, True):
        debt.require_shrink(project, update, full=full)
    validate_suppressions(project, update, full=True)
    page.write_text(page.read_text() + "value9 = 9  # TODO fix\n")
    assert "page2.py:3 holds a TODO marker" in refusal(project, update)


@pytest.mark.parametrize("where", ["checkout", "sandbox", "hook"])
def test_the_recording_pr_records_no_finding_it_caused(
    project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    where: str,
) -> None:
    (project / "guide").mkdir()
    (project / "guide/guide.md").write_text("# Guide\n")
    (project / "README.md").write_text("See guide.md.\n")
    commit(project, "guide")
    updated(project)
    commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "work")
    (project / "README.md").write_text("No links.\n")
    commit(project, "drop the link")
    (project / "notes.txt").write_text("staged\n")
    git(project, "add", "notes.txt")
    staged = git(project, "ls-files", "--stage")
    worktrees = project / ".git/worktrees"
    if where == "sandbox":
        worktrees.mkdir(mode=0o500)
    command = Namespace(command="adopt", update=False)
    try:
        with monkeypatch.context() as hook:
            if where == "hook":
                hook.setenv("GIT_DIR", str(project / ".git"))
                hook.setenv("GIT_INDEX_FILE", str(project / ".git/index"))
            recorded = deliver(
                project, command, lambda _: debt.record(project, [], set(), {})
            )
        assert recorded == 0
    finally:
        if where == "sandbox":
            worktrees.chmod(0o700)
    assert not worktrees.exists() or not any(worktrees.iterdir())
    assert git(project, "config", "--get", "core.bare").strip() == "false"
    assert git(project, "ls-files", "--stage") == staged
    record = debt.load_record(project)
    assert record is not None
    assert record.lines() == 2
    assert "Did not record 1 new findings" in capsys.readouterr().out


def test_a_recording_pr_cannot_grow_the_gate_lines(project: Path) -> None:
    updated(project)
    update = commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "work")
    assert debt.record(project, [], set(), {}) == 0
    path = project / debt.DEBT_FILE
    grown = json.loads(path.read_text())
    grown["gates"] = {"./lint": {"a.py:N bad": 1}}
    grown["schedules"] = [{"total": 3, "prs": 0}]
    path.write_text(json.dumps(grown))
    with pytest.raises(ValueError, match="keeps each schedule"):
        debt.require_shrink(project, update)


def test_a_release_pr_that_carries_only_the_update_and_its_recording_passes(
    project: Path,
) -> None:
    recorded(project, 10, 10, 0)
    main = commit(project, "record")
    git(project, "switch", "-qc", "integration")
    install(project, NEW)
    path = project / debt.DEBT_FILE
    path.write_text(
        path.read_text().replace('{"version": 1', '{"version": 1, "pending": true')
    )
    commit(project, "update")
    scheduled(project, 15, [(10, 0), (5, 0)])
    commit(project, "record")
    debt.require_shrink(project, main)
    worked(project, 16, [(10, 0), (5, 0)], "too-many")
    with pytest.raises(ValueError, match="HE-DEBT-SHRINK-ONLY"):
        debt.require_shrink(project, main)


def test_after_the_recording_pr_each_pr_owes_a_tenth(project: Path) -> None:
    updated(project)
    update = commit(project, "Update Hard Eng")
    for late in ("late", "merged"):
        git(project, "switch", "-qc", late, update)
        (project / f"{late}.txt").write_text("late work\n")
        commit(project, "late work")
    git(project, "switch", "-qc", "first", update)
    (project / "notes.txt").write_text("one line\n")
    assert debt.record(project, [], set(), {}) == 0
    commit(project, "record the old findings")
    git(project, "switch", "-q", "main")
    git(project, "merge", "-q", "--ff-only", "first")
    for branch in ("next", "late", "merged"):
        if branch == "next":
            git(project, "switch", "-qc", "next", "main")
            (project / "next.txt").write_text("next work\n")
            commit(project, "next work")
        else:
            git(project, "switch", "-q", branch)
            meet = (
                ["rebase", "-q"] if branch == "late" else ["merge", "-q", "--no-edit"]
            )
            git(project, *meet, "main")
        with pytest.raises(ValueError, match="at most 1 lines"):
            debt.require_shrink(project, "main")
        assert debt.record(project, [], set(), {}) == 0
        assert schedules(project) == [(2, 1)]
        with pytest.raises(ValueError, match="at most 1 lines.* Fix 1 more"):
            debt.require_shrink(project, "main")
        marked(project, "app/blog/[slug]/page2.py", 1)
        assert debt.record(project, [], set(), {}) == 0
        debt.require_shrink(project, "main")
        commit(project, f"fix one in {branch}")


def test_an_update_with_no_new_findings_starts_no_schedule_and_counts_no_pr(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    adopted(project)
    main = commit(project, "Update Hard Eng")
    updated(project, "c" * 40)
    update = commit(project, "Update Hard Eng again")
    debt.require_shrink(project, main)
    monkeypatch.setenv("CI", "true")
    validate_suppressions(project, main, full=True)
    git(project, "switch", "-qc", "work")
    (project / "notes.txt").write_text("one line\n")
    commit(project, "one line")
    with pytest.raises(ValueError, match=WAITING):
        debt.require_shrink(project, update, full=False)
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 0)]
    commit(project, "record the old findings")
    debt.require_shrink(project, update)
    validate_suppressions(project, update, full=True)


def test_only_packages_whose_gate_lines_changed_are_affected(project: Path) -> None:
    gates = {"apps/web/lint": {"a.ts:N bad": 2}, "./tests": {"b.py:N bad": 1}}
    rules: dict[str, dict[str, int]] = {}
    record = {"version": 1, "gates": gates, "rules": rules}
    (project / debt.DEBT_FILE).write_text(json.dumps(record))
    base = commit(project, "record")
    assert debt.changed_gate_paths(project, base) == set()
    gates["apps/web/lint"] = {"a.ts:N bad": 1}
    (project / debt.DEBT_FILE).write_text(json.dumps(record))
    assert debt.changed_gate_paths(project, base) == {"apps/web"}
    (project / debt.DEBT_FILE).write_text("<<<<<<< ours\n")
    assert debt.changed_gate_paths(project, base) is None


def test_a_pending_mark_outside_an_update_is_refused(project: Path) -> None:
    recorded(project, 2, 2, 0)
    base = commit(project, "record")
    path = project / debt.DEBT_FILE
    path.write_text(
        path.read_text().replace('{"version": 1', '{"version": 1, "pending": true')
    )
    (project / "work.txt").write_text("other work\n")
    commit(project, "mark")
    for full in (False, True):
        with pytest.raises(ValueError, match="only a Hard Eng update marks"):
            debt.require_shrink(project, base, full=full)


def test_an_ordinary_change_cannot_add_the_debt_file(project: Path) -> None:
    base = git(project, "rev-parse", "HEAD")
    recorded(project, 2, 2, 0)
    with pytest.raises(ValueError, match="only the change that installs or updates"):
        debt.require_shrink(project, base)


@pytest.mark.parametrize(
    ("before", "after", "problem"),
    [
        ((10, 10, 0), (9, 10, 0), "does not count this PR"),
        ((10, 10, 0), (10, 10, 0), "at most 9 lines.* Fix 1 more"),
        ((10, 10, 0), (10, 10, 1), "at most 9 lines.*it holds 10. Fix 1 more"),
        ((10, 10, 0), (9, 10, 1), None),
        ((10, 10, 0), (9, 11, 1), "does not count this PR"),
        ((10, 10, 0), (5, 10, 1), None),
        ((5, 10, 1), (5, 10, 2), None),
        ((1, 10, 9), (1, 10, 10), "at most 0 lines"),
        ((8, 10, 2), (5, 10, 5), None),
        ((8, 10, 2), (6, 10, 5), "at most 5 lines.* Fix 1 more"),
    ],
)
def test_each_pr_cuts_a_tenth_of_the_schedule(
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


def test_a_dependency_bump_keeps_each_schedule_and_owes_no_tenth(project: Path) -> None:
    manifest = project / "package.json"
    manifest.write_text('{"dependencies": {"left-pad": "1.0.0"}}\n')
    adopted(project)
    main = commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "bump")
    manifest.write_text('{"dependencies": {"left-pad": "1.0.1"}}\n')
    commit(project, "bump left-pad")
    debt.require_shrink(project, main)
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 0)]
    debt.require_shrink(project, main)
    kept = (project / debt.DEBT_FILE).read_text()
    grown = json.loads(kept)
    grown["rules"][MARKER]["ghost.py:N holds a TODO marker"] = 1
    (project / debt.DEBT_FILE).write_text(json.dumps(grown))
    with pytest.raises(ValueError, match="grew for rule HE-COMMENT-LINES"):
        debt.require_shrink(project, main)
    (project / debt.DEBT_FILE).write_text(kept)
    manifest.write_text(
        '{"scripts": {"x": "y"}, "dependencies": {"left-pad": "1.0.1"}}\n'
    )
    commit(project, "a script beside the bump")
    with pytest.raises(ValueError, match="at most 1 lines"):
        debt.require_shrink(project, main)


def test_a_mixed_update_counts_in_adopt_and_in_the_check(project: Path) -> None:
    recorded(project, 10, 10, 0)
    main = commit(project, "record")
    git(project, "switch", "-qc", "work")
    install(project, NEW)
    (project / "work.txt").write_text("other work\n")
    commit(project, "an update beside other work")
    debt.require_shrink(project, main, full=False)
    with pytest.raises(ValueError, match="at most 9 lines"):
        debt.require_shrink(project, main)
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project)[0] == (10, 1)
    debt.require_shrink(project, main)


def test_an_update_recorded_before_other_work_counts_in_the_check(
    project: Path,
) -> None:
    adopted(project)
    main = commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project, "c" * 40)
    commit(project, "Update Hard Eng again")
    lint: Gate = {"name": "lint", "role": "lint", "command": ["ruff"]}
    group: Group = {"path": ".", "checks": [lint]}
    assert (
        debt.record(project, [group], {"./lint"}, {"./lint": "a.py:1:1: F1 bad\n"}) == 0
    )
    assert schedules(project) == [(2, 0), (1, 0)]
    commit(project, "Record the old findings")
    (project / "notes.txt").write_text("project work\n")
    commit(project, "project work")
    with pytest.raises(ValueError, match="Fix 1 more"):
        debt.require_shrink(project, main)


def test_an_update_during_the_schedule_starts_a_schedule_for_its_lines(
    project: Path,
) -> None:
    recorded(project, 7, 10, 3)
    base = commit(project, "record")
    changes = updated(project)
    again = {SOURCE_FILE: json.dumps({"revision": "c" * 40})}
    debt.updated_debt(project, again)
    assert again[debt.DEBT_FILE] == changes[debt.DEBT_FILE]
    record = debt.parse(json.loads(changes[debt.DEBT_FILE]))
    assert (record.pending, record.schedules, record.lines()) == (True, [(10, 3)], 7)
    debt.require_shrink(project, base)
    path = project / debt.DEBT_FILE
    path.write_text(changes[debt.DEBT_FILE].replace('"prs": 3', '"prs": 4'))
    with pytest.raises(ValueError, match="keeps each schedule and starts one"):
        debt.require_shrink(project, base)
    path.write_text(changes[debt.DEBT_FILE])
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(10, 3), (2, 0)]
    debt.require_shrink(project, base)


def test_adopt_drops_fixed_rule_lines_and_counts_the_pr(project: Path) -> None:
    adopted(project)
    commit(project, "Update Hard Eng")
    (project / "build.log").write_text("left by a tool\n")
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 0)]
    (project / "build.log").unlink()
    git(project, "switch", "-qc", "work")
    marked(project, "app/blog/[slug]/page2.py", 1)
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 1)]
    commit(project, "fix one")
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 1)]
    assert not git(project, "status", "--porcelain")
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
    adopted(project)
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
    assert "1 recorded rule lines are fixed" in refusal(project, base)
    monkeypatch.setenv("CI", "true")
    assert "1 recorded rule lines are fixed" in refusal(project, base)


def test_a_local_check_names_no_fixed_line_in_a_file_it_did_not_change(
    project: Path,
) -> None:
    marked(project, "app/blog/[slug]/page1.py", 2)
    commit(project, "a look-alike file")
    adopted(project)
    base = commit(project, "Update Hard Eng")
    (project / "app/blog/[slug]/page1.py").write_text("value0 = 0\n")
    git(project, "update-index", "--assume-unchanged", "app/blog/[slug]/page1.py")
    page = project / "app/blog/[slug]/page2.py"
    page.write_text(page.read_text() + "value3 = 3\n")
    validate_suppressions(project, base, full=True)


def test_secret_env_config_findings_are_never_recorded(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import env_config_dotenv
    import env_config_parity
    import env_config_values
    import whole_project
    from env_config import ENV_CONFIG_HEADER

    def found(data: dict[str, object]) -> list[str]:
        leaves = env_config_values.flatten_json(data)
        return env_config_parity.value_findings(
            "production", "environments/production.json", leaves
        )

    (project / ".env").write_text("SECRET=1\n")
    secret = found({"apiSecret": "sk_" + "live_" + "51HabcdefGHIJKLmnopQRSTuvwxYZ0123"})
    secret += env_config_dotenv.dotenv_findings(project, [".env"], [], {".env"})[:1]
    plain = found({"emptyStr": ""})
    assert len(secret) == 3 and len(plain) == 1
    kinds = [(ENV_CONFIG_HEADER, secret + plain)]

    def found_kinds(*_: object) -> list[tuple[str, list[str]]]:
        return kinds

    monkeypatch.setattr(whole_project, "whole_kinds", found_kinds)
    assert debt_rules.rule_lines(project, None) == {
        "HE-ENV-CONFIG": Counter([debt.DIGIT_RUN.sub("N", plain[0])])
    }
    updated(project)
    assert debt_rules.recorded_rules(project, kinds, {}, None, None) == [
        (ENV_CONFIG_HEADER, secret)
    ]


def test_secret_and_switch_off_rules_are_never_recorded(project: Path) -> None:
    (project / "src").mkdir()
    (project / "src/off.py").write_text("import os  # no" + "qa: F401\n")
    updated(project)
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        validate_whole_project(project)
    assert debt.record(project, [], set(), {}) == 0
    record = debt.parse(json.loads((project / debt.DEBT_FILE).read_text()))
    assert set(record.rules) == {MARKER}
    rules = json.loads((project / debt.DEBT_FILE).read_text())
    rules["rules"]["HE-NO-SWITCH-OFF"] = {"src/off.py:N holds a noqa": 1}
    (project / debt.DEBT_FILE).write_text(json.dumps(rules))
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        validate_whole_project(project)


def test_a_mise_step_with_no_token_is_recorded_as_old(project: Path) -> None:
    workflow = project / ".github/workflows/ci.yml"
    workflow.parent.mkdir(parents=True)
    workflow.write_text(
        "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n"
        "    steps:\n      - run: mise install\n"
    )
    commit(project, "old workflow")
    adopted(project)
    record = debt.parse(json.loads((project / debt.DEBT_FILE).read_text()))
    assert sum(record.rules["CI mise token"].values()) == 1
    commit(project, "Update Hard Eng")
    validate_whole_project(project)


def test_a_failing_test_gate_is_never_recorded(project: Path) -> None:
    tests: Gate = {"name": "tests", "role": "tests", "command": ["pytest"]}
    group: Group = {"path": ".", "checks": [tests]}
    output = {"./tests": "FAILED test_a.py::test_one\n"}
    assert debt.record(project, [group], {"./tests"}, output) == 1
    assert not (project / debt.DEBT_FILE).exists()


def test_adopt_in_a_first_update_records_gate_lines(project: Path) -> None:
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    lint: Gate = {"name": "lint", "role": "lint", "command": ["ruff"]}
    group: Group = {"path": ".", "checks": [lint]}
    output = {"./lint": "a.py:1:1: F1 bad\n"}
    assert debt.record(project, [group], {"./lint"}, output) == 0
    record = debt.parse(json.loads((project / debt.DEBT_FILE).read_text()))
    assert record.gates == {"./lint": {"a.py:N:N: FN bad": 1}}
    assert (record.schedules, record.lines()) == ([(3, 0)], 3)
    commit(project, "record the gate")
    debt.require_shrink(project, "main")
    (project / debt.DEBT_FILE).write_text(
        (project / debt.DEBT_FILE).read_text().replace('"total": 3,', '"total": 30,')
    )
    with pytest.raises(ValueError, match="starts with one schedule of its 3 lines"):
        debt.require_shrink(project, "main")


@pytest.mark.parametrize("mark", [False, True])
def test_a_new_record_beside_other_commits_is_refused(
    project: Path, capsys: pytest.CaptureFixture[str], mark: bool
) -> None:
    git(project, "switch", "-qc", "work")
    if mark:
        updated(project)
    else:
        install(project, NEW)
    commit(project, "Update Hard Eng")
    before = (project / debt.DEBT_FILE).read_text() if mark else None
    (project / "a.py").write_text("x = 1\n")
    commit(project, "a change with a new lint finding")
    lint: Gate = {"name": "lint", "role": "lint", "command": ["ruff"]}
    group: Group = {"path": ".", "checks": [lint]}
    output = {"./lint": "a.py:1:1: F1 bad\n"}
    assert debt.record(project, [group], {"./lint"}, output) == 1
    assert "holds the Hard Eng update alone" in capsys.readouterr().out
    path = project / debt.DEBT_FILE
    assert (path.read_text() if path.exists() else None) == before
    assert debt.record(project, [group], {"./lint"}, output, update=True) == 0
    assert debt.parse(json.loads(path.read_text())).gates == {
        "./lint": {"a.py:N:N: FN bad": 1}
    }


def test_an_update_on_a_counted_branch_starts_a_schedule_for_all_its_lines(
    project: Path,
) -> None:
    adopted(project)
    commit(project, "Update Hard Eng")
    marked(project, "src/later.py", 5)
    commit(project, "code a later release judges")
    git(project, "switch", "-qc", "work")
    marked(project, "app/blog/[slug]/page2.py", 1)
    commit(project, "fix one")
    assert debt.record(project, [], set(), {}) == 0
    commit(project, "count the PR")
    updated(project, "c" * 40)
    commit(project, "Update Hard Eng again")
    assert schedules(project) == [(2, 1)]
    lint: Gate = {"name": "lint", "role": "lint", "command": ["ruff"]}
    output = {"./lint": "a.py:1:1: F1 bad\n"}
    group: Group = {"path": ".", "checks": [lint]}
    assert debt.record(project, [group], {"./lint"}, output) == 0
    assert schedules(project) == [(2, 1), (6, 0)]
    commit(project, "record the gate")
    debt.require_shrink(project, "main")


@pytest.mark.parametrize("committed_work", [False, True], ids=["update", "with-work"])
def test_an_update_scan_whose_gate_rewrites_a_tracked_file_records_and_owes_nothing(
    project: Path, capsys: pytest.CaptureFixture[str], committed_work: bool
) -> None:
    (project / "generated.txt").write_text("made by the old tool\n")
    adopted(project)
    main = commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project, "c" * 40)
    commit(project, "Update Hard Eng again")
    if committed_work:
        (project / "notes.txt").write_text("project work\n")
        commit(project, "project work")
    (project / "generated.txt").write_text("made again by the lockfile gate\n")
    lint: Gate = {"name": "lint", "role": "lint", "command": ["ruff"]}
    group: Group = {"path": ".", "checks": [lint]}
    capsys.readouterr()
    assert (
        debt.record(project, [group], {"./lint"}, {"./lint": "a.py:1:1: F1 bad\n"}) == 0
    )
    record = debt.load_record(project)
    assert record is not None
    assert record.gates == {"./lint": {"a.py:N:N: FN bad": 1}}
    assert record.schedules == [(2, int(committed_work)), (1, 0)]
    assert ("Fix 1 more" in capsys.readouterr().out) is committed_work
    assert debt.judged_update(project, main) is not committed_work
    git(project, "add", debt.DEBT_FILE)
    git(project, "commit", "-qm", "Record the old findings")
    if committed_work:
        with pytest.raises(ValueError, match="Fix 1 more"):
            debt.require_shrink(project, main)
    else:
        debt.require_shrink(project, main)


def test_a_ci_scan_with_an_unrelated_change_keeps_the_record(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    adopted(project)
    base = commit(project, "Update Hard Eng")
    (project / "notes.txt").write_text("unrelated\n")
    monkeypatch.setenv("CI", "true")
    validate_suppressions(project, base, full=True)


@pytest.mark.parametrize(
    ("header", "hit"),
    [
        (
            "HE-UI-SOURCE: a screen",
            "app/[id]/page4.tsx:12: a colour typed in the file (#fff). Use a token.",
        ),
        (
            "Clock in tests: a test",
            "tests/test_day2.py:7 reads the real clock (datetime.now); use a fixed time",
        ),
    ],
)
def test_an_edited_ui_or_clock_hit_is_new_even_when_its_form_is_recorded(
    project: Path, header: str, hit: str
) -> None:
    key = header.split(":")[0]
    form = debt.DIGIT_RUN.sub("N", hit)
    (project / debt.DEBT_FILE).write_text(
        json.dumps({"version": 1, "gates": {}, "rules": {key: {form: 1}}})
    )
    place, number = hit.split(" ")[0].rstrip(":").split(":")
    kinds = [(header, [hit])]
    assert debt_rules.recorded_rules(project, kinds, {}, None, None) == [(header, [])]
    added = {place: [(int(number), "edited line")]}
    left = debt_rules.recorded_rules(project, kinds, added, None, None)
    assert left[0] == (header, [hit])


COPIES = "duplicate painted box definitions ({}) are copies; keep one box part in the library"
PARTS = "card: {} library parts ({}). Keep one part for this layout role"


@pytest.mark.parametrize(
    ("hit", "members"),
    [
        (
            COPIES.format("app/(shop)/a.tsx:3, b.tsx:4"),
            ["app/(shop)/a.tsx:3", "b.tsx:4"],
        ),
        (PARTS.format(2, "CardA, CardB"), ["CardA", "CardB"]),
        (
            "DESIGN.md has no `layout` group; add list (card or bare), form (beside, above)",
            [],
        ),
        (
            "src/a.tsx:12: a screen uses utility classes (flex, gap-2); compose parts",
            [],
        ),
        ("ci.yml job e2e: a job lacks a cleanup step (with `if: always()`)", []),
    ],
)
def test_only_a_hit_with_no_place_and_one_bracketed_list_has_members(
    hit: str, members: list[str]
) -> None:
    line, found = debt_rules.members(hit)
    assert found == members
    assert line == (hit.replace(", ".join(members), "...") if members else hit)


def test_a_hit_that_lists_its_members_keeps_its_key_when_one_is_renamed_or_fixed(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import whole_project

    for name in ("src/a.css", "src/b.css", "src/c.css"):
        (project / "src").mkdir(exist_ok=True)
        (project / name).write_text(
            "".join(f".box{n} {{ color: red; }}\n" for n in range(5))
        )
    commit(project, "three copies of one box")
    hits = [
        COPIES.format("src/a.css:3, src/b.css:4, src/c.css:5"),
        PARTS.format(2, "CardA, CardB"),
    ]

    def found(*_: object) -> list[tuple[str, list[str]]]:
        return [("HE-UI-SOURCE: screens compose library parts", hits)]

    monkeypatch.setattr(whole_project, "whole_kinds", found)
    adopted(project)
    record = debt.load_record(project)
    assert record is not None
    assert record.rules == {
        "HE-UI-SOURCE": {COPIES.format("..."): 3, PARTS.format("N", "..."): 2}
    }
    assert record.schedules == [(5, 0)]
    base = commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "work")
    git(project, "mv", "src/b.css", "src/d.css")
    commit(project, "rename one copy")
    hits[:] = [
        COPIES.format("src/a.css:3, src/d.css:4, src/c.css:5"),
        PARTS.format(2, "CardA, CardC"),
    ]
    validate_suppressions(project, base, full=True)
    hits[0] = COPIES.format("src/a.css:1, src/a.css:3, src/d.css:4, src/c.css:5")
    with monkeypatch.context() as ci:
        ci.setenv("CI", "true")
        found_more = refusal(project, base)
    assert hits[0] in found_more and "recorded rule lines are fixed" not in found_more
    hits[0] = COPIES.format("src/a.css:3, src/c.css:5")
    assert debt.record(project, [], set(), {}) == 0
    record = debt.load_record(project)
    assert record is not None
    assert (record.lines(), record.schedules) == (4, [(5, 1)])
    commit(project, "fix one copy of three")
    debt.require_shrink(project, base)
    validate_suppressions(project, base, full=True)
    (project / "src/e.css").write_text(".box { color: red; }\n")
    hits[0] = COPIES.format("src/a.css:3, src/c.css:5, src/e.css:1")
    assert "src/e.css:1" in refusal(project, base)


def worked(root: Path, lines: int, plans: list[tuple[int, int]], name: str) -> str:
    scheduled(root, lines, plans)
    (root / f"{name}.txt").write_text(f"{name}\n")
    return commit(root, name)


def test_a_release_pr_that_carries_an_update_and_counted_prs_passes(
    project: Path,
) -> None:
    recorded(project, 10, 10, 0)
    main = commit(project, "record")
    git(project, "switch", "-qc", "integration")
    worked(project, 9, [(10, 1)], "pr1")
    install(project, NEW)
    worked(project, 14, [(10, 1), (5, 0)], "update")
    worked(project, 12, [(10, 2), (5, 1)], "pr2")
    debt.require_shrink(project, main)
    worked(project, 13, [(10, 2), (5, 1)], "too-many")
    with pytest.raises(ValueError, match="at most 12 lines"):
        debt.require_shrink(project, main)


def test_a_release_pr_that_brings_the_first_record_to_main_passes(
    project: Path,
) -> None:
    main = git(project, "rev-parse", "HEAD")
    git(project, "switch", "-qc", "integration")
    install(project, NEW)
    worked(project, 10, [(10, 0)], "update")
    worked(project, 9, [(10, 1)], "pr1")
    debt.require_shrink(project, main)
    worked(project, 10, [(10, 1)], "too-many")
    with pytest.raises(ValueError, match="at most 9 lines; it holds 10"):
        debt.require_shrink(project, main)


def test_an_update_late_in_the_schedule_asks_a_tenth_of_its_own_lines(
    project: Path,
) -> None:
    scheduled(project, 80, [(100, 2)])
    base = commit(project, "record")
    install(project, NEW)
    scheduled(project, 1080, [(100, 2), (1000, 0)])
    update = commit(project, "Update Hard Eng")
    debt.require_shrink(project, base)
    worked(project, 1080, [(100, 3), (1000, 1)], "pr")
    with pytest.raises(ValueError, match="at most 970 lines.* Fix 110 more"):
        debt.require_shrink(project, update)
    worked(project, 970, [(100, 3), (1000, 1)], "fixed")
    debt.require_shrink(project, update)


def test_adopt_with_no_known_base_keeps_the_running_schedules(project: Path) -> None:
    git(project, "branch", "-M", "trunk")
    adopted(project)
    path = project / debt.DEBT_FILE
    path.write_text(path.read_text().replace('"prs": 0', '"prs": 3'))
    commit(project, "Update Hard Eng")
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 3)]


def test_two_prs_from_one_base_both_count_after_a_rebase(project: Path) -> None:
    for name in ("src/one.py", "src/two.py"):
        marked(project, name, 1)
    commit(project, "more old markers")
    git(project, "switch", "-qc", "update")
    adopted(project)
    commit(project, "Update Hard Eng")
    git(project, "switch", "-q", "main")
    git(project, "merge", "-q", "--ff-only", "update")
    for branch, name in (("first", "src/one.py"), ("second", "src/two.py")):
        git(project, "switch", "-qc", branch, "main")
        marked(project, name, 0)
        commit(project, f"fix {name}")
        assert debt.record(project, [], set(), {}) == 0
        commit(project, "count the PR")
    git(project, "switch", "-q", "main")
    git(project, "merge", "-q", "--ff-only", "first")
    git(project, "switch", "-q", "second")
    rebased = subprocess.run(
        ["git", "rebase", "-q", "main"],
        cwd=project,
        capture_output=True,
        text=True,
        check=False,
    )
    assert rebased.returncode != 0
    with pytest.raises(
        ValueError, match="merge conflict marks; run `python3 .hooks/hard-eng.py adopt`"
    ):
        debt.require_shrink(project, "main")
    assert debt.record(project, [], set(), {}) == 0
    git(project, "add", debt.DEBT_FILE)
    git(project, "-c", "core.editor=true", "rebase", "--continue")
    assert schedules(project) == [(4, 2)]
    record = debt.load_record(project)
    assert record is not None
    assert record.lines() == 2
    debt.require_shrink(project, "main")


def test_an_update_scan_keeps_the_base_lines_of_the_gates_it_did_not_run(
    project: Path,
) -> None:
    lint: Gate = {"name": "lint", "command": ["lint"]}
    groups: list[Group] = [{"path": ".", "checks": [lint]}]
    kept = {"./lint": Counter({"a.py:N: old finding": 1})}
    rules = {MARKER: Counter({"app/blog/[slug]/pageN.py:N holds a TODO marker": 2})}
    (project / debt.DEBT_FILE).write_text(debt.Record(kept, rules).text())
    commit(project, "record")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    assert debt.record(project, groups, set(), {}, []) == 0
    assert debt.parse(json.loads((project / debt.DEBT_FILE).read_text())).gates == kept


def test_the_full_check_names_adopt_before_the_rule_scan_and_any_gate(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import comments

    def scan(*_: object, **__: object) -> set[str]:
        raise AssertionError(
            "the rule scan ran before the waiting mark stopped the check"
        )

    updated(project)
    update = commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "work")
    (project / "notes.txt").write_text("one line\n")
    commit(project, "one line")
    monkeypatch.setattr(comments, "validate_rules", scan)
    with pytest.raises(ValueError, match=WAITING):
        debt.checked_rules(project, update, False, False, None)


@pytest.mark.parametrize(
    ("total", "allowed"),
    [(1, [0] * 10), (2, [1, 1, 1, 1, 1, 0, 0, 0, 0, 0])],
)
def test_a_schedule_under_ten_lines_rounds_each_quota_down(
    total: int, allowed: list[int]
) -> None:
    quotas = [debt.Record({}, {}, [(total, prs)]).allowed() for prs in range(1, 11)]
    assert quotas == allowed


def test_pre_push_passes_the_update_that_writes_the_mark_and_names_adopt_after_it(
    project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import push_text
    import update
    from gate_config import WAITING_ASK
    from test_debt_update import answers

    monkeypatch.setattr(update, "verified_revision", answers(False))
    base = git(project, "rev-parse", "HEAD")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    update = commit(project, "Update Hard Eng")
    push_text.push_text_checks(project, base)
    assert WAITING_ASK not in capsys.readouterr().out
    git(project, "switch", "-qc", "work")
    (project / "notes.txt").write_text("one line\n")
    commit(project, "one line")
    push_text.push_text_checks(project, update)
    assert WAITING_ASK in capsys.readouterr().out


def test_a_debt_only_change_is_judged_with_no_gate_selected(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gate_config import affected_groups

    secrets: Gate = {"name": "secrets", "role": "secrets-files", "command": ["x"]}
    lint: Gate = {"name": "lint", "role": "lint", "command": ["x"]}
    groups: list[Group] = [
        {"path": "app", "checks": [lint], "depends_on": []},
        {"path": ".", "checks": [secrets, lint]},
    ]
    adopted(project)
    base = commit(project, "record the old findings")
    git(project, "switch", "-qc", "work")
    record = json.loads((project / debt.DEBT_FILE).read_text())
    lines = record["rules"][MARKER]
    page = "app/blog/[slug]/pageN.py:N holds a TODO marker"
    for change, expected in (
        (
            {**lines, "ghost.py:N holds a TODO marker": 1},
            "grew for rule HE-COMMENT-LINES",
        ),
        ({page: lines[page] - 1}, "page2.py"),
    ):
        record["rules"][MARKER] = change
        (project / debt.DEBT_FILE).write_text(json.dumps(record))
        assert affected_groups(project, groups, base) == [
            {"path": ".", "checks": [secrets]}
        ]
        for ci in (False, True):
            if ci:
                monkeypatch.setenv("CI", "true")
            else:
                monkeypatch.delenv("CI", raising=False)
            refused = debt.checked_rules(project, base, False, False, None)[1]
            assert any(expected in message for message in refused), refused
