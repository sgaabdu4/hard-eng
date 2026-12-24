"""The update PR records the old findings that the new release finds before its push, in the update commit itself."""

import json
import re
import sys
from collections import Counter
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import change_size
import debt
import debt_update
import gate_schedule
import gate_times
import pytest
import update
import update_gates
import update_pr
from conftest import SOURCE, commit, git
from debt import Record, conflicted
from gate_config import DEBT_FILE, SOURCE_FILE, WAITING_HEAD, Gate, Group
from test_basic_mode import no_provisioning
from test_debt import adoptable
from test_debt_schedule import made_up_release
from test_debt_time_limit import STOPS, one_second
from test_updates import select_release
from update_runner import UPDATE_BRANCH

NO_GATE_LINES: dict[str, dict[str, int]] = {}
RECORDED = {
    "version": 1,
    "schedules": [{"total": 1, "prs": 0}],
    "gates": NO_GATE_LINES,
    "rules": {"HE-COMMENT-LINES": {"a.py:N holds a TODO marker": 1}},
}
RECORDS = (
    "import json, pathlib, sys\n"
    "assert sys.argv[1:] == ['adopt', '--update'], sys.argv\n"
    f"pathlib.Path({DEBT_FILE!r}).write_text(json.dumps({RECORDED!r}))\n"
)
CLEAN = f"import pathlib\npathlib.Path({DEBT_FILE!r}).unlink()\n"
FAILS = "import sys\nsys.exit(3)\n"
BRANCH = f"refs/heads/{UPDATE_BRANCH}"


@pytest.fixture(autouse=True)
def made_up(monkeypatch: pytest.MonkeyPatch) -> None:
    made_up_release(monkeypatch)


def answers(value: bool) -> Callable[..., bool]:
    def answer(*_: object, **__: object) -> bool:
        return value

    return answer


def marked_tip(_root: Path, _base: str) -> tuple[str | None, str | None, bool]:
    return None, None, False


def update_branch(root: Path, scan: str, marked_base: bool = False) -> str:
    git(root, "branch", "-M", "main")
    (root / ".hooks").mkdir()
    (root / ".hooks/hard-eng.py").write_text(scan)
    (root / DEBT_FILE).write_text(Record({}, {}, [], "main").text())
    if marked_base:
        commit(root, "the one-time hop left the mark on the base")
    git(root, "switch", "-qc", UPDATE_BRANCH)
    (root / SOURCE_FILE).write_text(json.dumps({"revision": "b" * 40}))
    tip = commit(root, "Update Hard Eng to bbbbbbbbbbbb")
    git(root, "switch", "-q", "main")
    return tip


def worktree_count(root: Path) -> int:
    return git(root, "worktree", "list", "--porcelain").count("worktree ")


def test_the_waiting_mark_starts_with_the_fixed_head_that_pre_push_reads() -> None:
    rules = {"HE-COMMENT-LINES": Counter({"a.py:N holds a TODO marker": 1})}
    assert Record({}, rules, [(1, 0)], "main").text().startswith(WAITING_HEAD)
    assert not Record({}, rules, [(1, 0)]).text().startswith(WAITING_HEAD)


def test_update_pr_folds_the_new_release_scan_into_the_update_commit(
    repository: Path,
) -> None:
    tip = update_branch(repository, RECORDS)
    assert update_pr.record_waiting(repository)
    folded = git(repository, "rev-parse", BRANCH)
    assert folded != tip
    assert git(repository, "rev-list", "--count", f"main..{BRANCH}") == "1"
    assert git(repository, "log", "-1", "--format=%s", BRANCH) == (
        "Update Hard Eng to bbbbbbbbbbbb"
    )
    assert json.loads(git(repository, "show", f"{BRANCH}:{DEBT_FILE}")) == RECORDED
    assert worktree_count(repository) == 1
    assert git(repository, "status", "--porcelain") == ""
    assert update_pr.record_waiting(repository)
    assert git(repository, "rev-parse", BRANCH) == folded


def test_a_marked_base_and_a_clean_project_still_fold_into_the_one_update_commit(
    repository: Path,
) -> None:
    update_branch(repository, CLEAN, marked_base=True)
    assert update_pr.record_waiting(repository)
    assert git(repository, "rev-list", "--count", f"main..{BRANCH}") == "1"
    names = git(repository, "show", "--name-status", "--format=", BRANCH)
    assert names.splitlines() == [f"A\t{SOURCE_FILE}", f"D\t{DEBT_FILE}"]
    assert git(repository, "status", "--porcelain") == ""


def test_a_scan_that_fails_or_runs_too_long_leaves_the_update_branch_unpushed(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    tip = update_branch(repository, FAILS)

    def no_lease(*_: object) -> tuple[str | None, bool]:
        raise AssertionError("the update branch was leased for a push")

    monkeypatch.setattr(update_pr, "tip_refusal", marked_tip)
    monkeypatch.setattr(update_pr, "replaceable_remote", no_lease)
    assert update_pr.push_lease(repository, "main", True) == (None, False)
    assert git(repository, "rev-parse", BRANCH) == tip
    assert f"{UPDATE_BRANCH} was not pushed" in capsys.readouterr().out
    assert worktree_count(repository) == 1


def test_the_scan_runs_in_the_update_branch_worktree_and_leaves_it_clean(
    repository: Path, tmp_path: Path
) -> None:
    update_branch(repository, RECORDS)
    other = tmp_path / "update"
    git(repository, "worktree", "add", "-q", str(other), UPDATE_BRANCH)
    assert update_pr.record_waiting(repository)
    assert json.loads((other / DEBT_FILE).read_text()) == RECORDED
    assert git(other, "status", "--porcelain") == ""
    assert git(repository, "rev-list", "--count", f"main..{BRANCH}") == "1"


def test_a_dirty_update_branch_worktree_is_not_scanned(
    repository: Path, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    tip = update_branch(repository, RECORDS)
    other = tmp_path / "update"
    git(repository, "worktree", "add", "-q", str(other), UPDATE_BRANCH)
    (other / "notes.txt").write_text("work in progress\n")
    assert not update_pr.record_waiting(repository)
    assert git(repository, "rev-parse", BRANCH) == tip
    assert str(other) in capsys.readouterr().out
    assert Path(other / DEBT_FILE).read_text().startswith(WAITING_HEAD)


def gate_setup(
    root: Path, ruff: str, rules: str, tests: list[str], actionlint: str = "1.0.0"
) -> None:
    config = {
        "version": 1,
        "shared": [
            {
                "name": "security",
                "command": ["uvx", "semgrep@latest", "scan", "--config=.agents/r.yaml"],
            },
            {"name": "secrets", "command": ["gitleaks", "dir", "."]},
            {"name": "actions", "command": ["node", "run.mjs", "actionlint"]},
        ],
        "packages": [
            {
                "path": "app",
                "checks": [
                    {"name": "lint", "command": ["uvx", "ruff@latest", "check", "."]},
                    {"name": "tests", "command": tests},
                ],
            },
            {"path": "web", "checks": [{"name": "lint", "command": ["biome", "ci"]}]},
        ],
    }
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    (root / ".hooks").mkdir(exist_ok=True)
    pins = {
        "ruff": ruff,
        "biome": "2.0.0",
        "gitleaks": "8.0.0",
        "actionlint": actionlint,
    }
    (root / ".hooks/tool_setup.py").write_text(
        f"TOOL_VERSIONS: dict[str, str] = {pins!r}\n"
    )
    (root / ".agents").mkdir(exist_ok=True)
    (root / ".agents/r.yaml").write_text(rules)


def test_only_gates_whose_entry_tool_pin_or_named_config_changed_are_changed(
    repository: Path,
) -> None:
    gate_setup(repository, "0.1.0", "rules: []\n", ["pytest"])
    base = commit(repository, "gates")
    gate_setup(repository, "0.2.0", "rules: [one]\n", ["pytest", "-q"], "1.1.0")
    commit(repository, "release")
    assert update_gates.changed_gate_keys(repository, base) == {
        "./actions",
        "./security",
        "app/lint",
        "app/tests",
    }


def security_changed_by(
    repository: Path, name: str, before: str, after: str
) -> set[str]:
    """The gates that a release changing only one Hard Eng file counts as changed, in a project from the Python template."""
    template = SOURCE / ".agents/skills/he/templates/hard-eng.python.json"
    (repository / "hard-eng.gates.json").write_text(template.read_text())
    (repository / ".hooks").mkdir()
    (repository / ".hooks/tool_setup.py").write_text(
        "TOOL_VERSIONS: dict[str, str] = {}\n"
    )
    changed = repository / name
    changed.parent.mkdir(parents=True, exist_ok=True)
    changed.write_text(before)
    base = commit(repository, "gates")
    changed.write_text(after)
    commit(repository, "release")
    return update_gates.changed_gate_keys(repository, base)


@pytest.mark.parametrize("name", ["performance.yaml", "python.yaml"])
def test_a_release_that_changes_only_hard_engs_semgrep_rules_changes_each_security_gate(
    repository: Path, name: str
) -> None:
    rules = f".agents/skills/he/semgrep/{name}"
    assert security_changed_by(repository, rules, "rules: []\n", "rules: [one]\n") == {
        "./security"
    }


@pytest.mark.parametrize("name", ["semgrep_report.py", "scan_findings.py"])
def test_a_release_that_changes_only_the_semgrep_verdict_code_changes_each_security_gate(
    repository: Path, name: str
) -> None:
    assert security_changed_by(repository, f".hooks/{name}", "A = 1\n", "A = 2\n") == {
        "./security"
    }


def recorded_update(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, record: str
) -> tuple[Path, str]:
    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    update.update(target)
    (target / DEBT_FILE).write_text(record)
    git(target, "add", DEBT_FILE)
    git(target, "commit", "-q", "--amend", "--no-edit")
    monkeypatch.setattr(update, "verified_revision", answers(True))
    return target, base


NO_GATES: tuple[list[Group], list[Group]] = ([], [])


def test_ci_refuses_an_update_record_that_holds_a_line_a_fresh_scan_does_not_find(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    padded = json.dumps(RECORDED)
    target, base = recorded_update(release, monkeypatch, padded)
    names = set(git(target, "diff", "--name-only", base).splitlines())
    assert DEBT_FILE in names
    assert update.check_scaffold_update(target, base)
    assert change_size.update_only(target, base, names)
    with pytest.raises(ValueError, match="holds 1 line a fresh scan does not find"):
        debt_update.judge_update(target, base, NO_GATES, (set(), {}))


def test_ci_accepts_an_update_record_equal_to_a_fresh_scan_and_a_mark_equal_to_the_base(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    waiting = Record({}, {}, [], "main").text()
    target, base = recorded_update(release, monkeypatch, waiting)
    assert debt_update.update_run(target, [], base) == []
    assert debt_update.judge_update(target, base, NO_GATES, (set(), {})) == 0
    (target / DEBT_FILE).unlink()
    commit(target, "a fresh scan found nothing")
    assert debt_update.judge_update(target, base, NO_GATES, (set(), {})) == 0


def test_pre_push_finds_the_mark_from_the_file_head_without_parsing_the_record(
    repository: Path,
) -> None:
    import push_text

    assert not push_text.waiting(repository)
    (repository / DEBT_FILE).write_text(WAITING_HEAD + " not json past the head")
    assert push_text.waiting(repository)
    (repository / DEBT_FILE).write_text(json.dumps(RECORDED))
    assert not push_text.waiting(repository)


def judged_project(root: Path, record: str, command: str = "print('clean')") -> str:
    adoptable(root, command, installed=True)
    (root / SOURCE_FILE).write_text(json.dumps({"revision": "a" * 40}))
    (root / ".hooks/tool_setup.py").write_text("TOOL_VERSIONS: dict[str, str] = {}\n")
    base = commit(root, "pins")
    git(root, "branch", "-f", "main", "HEAD")
    git(root, "switch", "-qc", UPDATE_BRANCH)
    (root / SOURCE_FILE).write_text(json.dumps({"revision": "b" * 40}))
    (root / DEBT_FILE).write_text(record)
    commit(root, "Update Hard Eng")
    return base


def ci_update(root: Path, monkeypatch: pytest.MonkeyPatch, scaffold: bool) -> str:
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    base = judged_project(root, json.dumps(RECORDED))
    monkeypatch.setattr(update, "check_scaffold_update", answers(scaffold))
    return base


def test_the_scaffold_only_check_judges_the_update_record_through_adopt(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = ci_update(tmp_path, monkeypatch, True)
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    with pytest.raises(ValueError, match="holds 1 line a fresh scan does not find"):
        runner.proven_elsewhere(base)
    assert runner.proven_elsewhere(base, quick=True) is True
    (tmp_path / DEBT_FILE).unlink()
    commit(tmp_path, "a fresh scan found nothing")
    assert runner.proven_elsewhere(base) is True


@pytest.mark.parametrize("merge", ["--no-ff", "--ff-only"])
def test_the_default_branch_at_an_update_merge_with_no_debt_file_passes_the_scaffold_only_check(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, merge: str
) -> None:
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    base = judged_project(tmp_path, "")
    git(tmp_path, "rm", "-q", DEBT_FILE)
    git(tmp_path, "commit", "-q", "--amend", "--no-edit")
    git(tmp_path, "switch", "-q", "main")
    git(tmp_path, "merge", "-q", merge, "--no-edit", UPDATE_BRANCH)
    monkeypatch.setattr(update, "check_scaffold_update", answers(True))
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    assert runner.proven_elsewhere(base) is True
    assert not (tmp_path / DEBT_FILE).exists()


def gate_update(
    runner: ModuleType,
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    gate: str,
    changed: list[str] | None,
) -> str:
    base = judged_project(root, Record({}, {}, [], "main").text(), gate)
    if changed is not None:
        config = json.loads((root / "hard-eng.gates.json").read_text())
        config["shared"][0]["command"] = changed
        (root / "hard-eng.gates.json").write_text(json.dumps(config))
        git(root, "commit", "-qam", "Update Hard Eng to b", "--amend")
        made_up_release(monkeypatch, frozenset({"hard-eng.gates.json"}))
    monkeypatch.setattr(update, "verified_revision", answers(True))
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    return base


@pytest.mark.parametrize("moved", [False, True])
def test_adopt_update_runs_only_a_gate_that_its_own_marked_update_commit_changed(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, moved: bool
) -> None:
    ran = tmp_path / "ran.txt"
    gate = f"import pathlib; pathlib.Path({str(ran)!r}).write_text('x')"
    changed = [sys.executable, "-c", gate, "moved"] if moved else None
    gate_update(runner, tmp_path, monkeypatch, gate, changed)
    assert runner.adopt(update=True) == 0
    assert ran.exists() is moved
    assert not (tmp_path / DEBT_FILE).exists()


def test_adopt_update_writes_nothing_when_a_changed_gate_stops_at_its_limit(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    changed = [sys.executable, "-c", STOPS]
    gate_update(runner, tmp_path, monkeypatch, "print('clean')", changed)
    monkeypatch.setattr(gate_times, "STOPPED_AT_LIMIT", set())
    monkeypatch.setattr(gate_times, "gate_budget", one_second)
    before = (tmp_path / DEBT_FILE).read_bytes()
    assert runner.adopt(update=True) == 1
    assert (tmp_path / DEBT_FILE).read_bytes() == before
    assert "must pass before adoption; fix them first: ./" in capsys.readouterr().out


def test_ci_refuses_a_waiting_mark_of_an_update_that_changed_a_gate_until_adopt_update_records_it(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    found = "print('a.py:1:1: F1 bad'); raise SystemExit(1)"
    changed = [sys.executable, "-c", found]
    base = gate_update(runner, tmp_path, monkeypatch, "print('clean')", changed)
    assert debt_update.judge_update(tmp_path, base, NO_GATES, (set(), {})) == 0
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    with pytest.raises(ValueError) as refused:
        debt_update.judge_update(tmp_path, base, NO_GATES, (set(), {}))
    steps = str(refused.value)
    assert "no old finding of ./lint" in steps
    assert (
        f"`git fetch origin +{UPDATE_BRANCH}:refs/remotes/origin/{UPDATE_BRANCH}`, then `git switch --detach origin/{UPDATE_BRANCH}`, then `python3 .hooks/hard-eng.py update-pr`"
        in steps
    )
    assert "in the worktree of" not in steps
    monkeypatch.delenv("GITHUB_ACTIONS")
    assert runner.adopt(update=True) == 0
    record = debt.load_record(tmp_path)
    assert record is not None
    assert "./lint" in record.gates
    git(tmp_path, "add", "-A", "--", DEBT_FILE)
    git(tmp_path, "commit", "-q", "--amend", "--no-edit", "--only", "--", DEBT_FILE)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert runner.adopt(judged=base) == 0


def test_adopt_update_rebuilds_a_debt_file_with_merge_conflict_marks(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    conflict = "<<<<<<< ours\n{}\n=======\n{}\n>>>>>>> theirs\n"
    judged_project(tmp_path, json.dumps(RECORDED))
    (tmp_path / DEBT_FILE).write_text(conflict)
    monkeypatch.setattr(update, "verified_revision", answers(True))
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    assert runner.adopt(update=True) == 0
    assert not conflicted(tmp_path)


def test_a_local_scan_and_a_ci_scan_derive_the_same_rule_lines(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import debt_rules

    (repository / "README.md").write_text("See [the guide](guide.md).\n")
    base = commit(repository, "a doc with a dead link")
    (repository / "notes.txt").write_text("one line\n")
    commit(repository, "an unrelated change")
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    local = debt_rules.rule_lines(repository, base)
    monkeypatch.setenv("CI", "true")
    assert debt_rules.rule_lines(repository, base) == local
    assert any("guide.md" in line for found in local.values() for line in found)


def test_an_update_that_also_changes_a_rule_file_is_still_judged(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = ci_update(tmp_path, monkeypatch, False)
    monkeypatch.setattr(update, "verified_revision", answers(True))
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    assert runner.proven_elsewhere(base) is False
    with pytest.raises(ValueError, match="holds 1 line a fresh scan does not find"):
        runner.check(base=base, verify_plan=False)


def test_ci_impact_leaves_the_judge_to_the_check_step_of_the_checks_job(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    def no_judge(*_: object, **__: object) -> int:
        raise AssertionError("the impact step ran the judge before any tool")

    base = ci_update(tmp_path, monkeypatch, True)
    monkeypatch.setattr(runner, "adopt", no_judge)
    runner.impact(base)
    assert "proven=true" not in capsys.readouterr().out
    runner.impact(base, shard="3")
    assert "proven=true" in capsys.readouterr().out
    runner.impact(base, shard="rest")
    assert "proven=true" not in capsys.readouterr().out


def pinned_release(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    moves: dict[str, str],
) -> tuple[Path, str]:
    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    pins = source / ".hooks/tool_setup.py"
    text = pins.read_text()
    for tool, version in moves.items():
        text, found = re.subn(f'"{tool}": "[0-9][^"]*"', f'"{tool}": "{version}"', text)
        assert found == 1, tool
    pins.write_text(text)
    select_release(source, monkeypatch)
    update.update(target)
    (target / DEBT_FILE).unlink(missing_ok=True)
    git(target, "add", "-A")
    git(target, "commit", "-q", "--amend", "--no-edit")
    monkeypatch.setattr(update, "verified_revision", answers(True))
    return target, base


def scanned(root: Path, base: str, groups: list[Group] | None = None) -> set[str]:
    from gate_config import load_groups

    run = debt_update.update_run(
        root, load_groups(root) if groups is None else groups, base
    )
    return {
        f"{group['path']}/{gate['name']}" for group in run for gate in group["checks"]
    }


def test_an_update_scan_runs_a_changed_coverage_reader_after_the_tests_gate_that_writes_its_coverage(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target, base = pinned_release(release, monkeypatch, {"fallow": "0.0.1"})
    assert scanned(target, base) == {"./lockfile", "./tests", "./dead-code-duplicates"}


def test_an_update_scan_leaves_out_freshness_as_the_update_pr_check_does(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target, base = pinned_release(release, monkeypatch, {"bun": "0.0.1"})
    found = scanned(target, base)
    assert "./freshness" not in found
    assert {"./lockfile", "./tests", "./performance"} <= found


def test_a_changed_gate_with_no_needs_runs_alone_with_its_package_lockfile_gate(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target, base = pinned_release(release, monkeypatch, {"osv-scanner": "0.0.1"})
    assert scanned(target, base) == {"./lockfile", "./vulnerabilities"}


def dart_packages(root: Path, decimate: str) -> list[Group]:
    install: Gate = {
        "name": "lockfile",
        "role": "lockfiles",
        "command": ["dart", "pub", "get"],
    }
    tests: Gate = {"name": "tests", "role": "tests", "command": ["dart", "test"]}
    reader: Gate = {
        "name": "dead-code",
        "role": "dead-code-duplicates",
        "command": ["dart-decimate", "check", "."],
        "report": {"type": "dart-decimate"},
    }
    packages: list[Group] = [
        {
            "path": "app",
            "language": "dart",
            "depends_on": ["core"],
            "checks": [install, reader],
        },
        {"path": "core", "language": "dart", "checks": [install, tests]},
        {"path": "tool", "language": "dart", "checks": [install, tests]},
    ]
    shared: list[Gate] = []
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"version": 1, "shared": shared, "packages": packages})
    )
    (root / ".hooks").mkdir(exist_ok=True)
    (root / ".hooks/tool_setup.py").write_text(
        f"TOOL_VERSIONS: dict[str, str] = { ({'dart-decimate': decimate})!r}\n"
    )
    return [{"path": ".", "checks": shared}, *packages]


def test_an_update_scan_runs_the_tests_gate_of_a_reached_package_for_a_coverage_reader(
    repository: Path,
) -> None:
    dart_packages(repository, "1.0.0")
    base = commit(repository, "gates")
    groups = dart_packages(repository, "1.1.0")
    commit(repository, "release")
    assert scanned(repository, base, groups) == {
        "app/lockfile",
        "app/dead-code",
        "core/lockfile",
        "core/tests",
    }


def test_update_run_prepends_lockfiles_then_generated_without_duplicates(
    repository: Path,
) -> None:
    generated: Gate = {
        "name": "generate-code",
        "role": "generated",
        "command": ["./generate-code"],
    }
    install: Gate = {
        "name": "lockfile",
        "role": "lockfiles",
        "command": ["flutter", "pub", "get"],
    }
    tests: Gate = {"name": "tests", "role": "tests", "command": ["flutter", "test"]}
    reader: Gate = {
        "name": "dead-code",
        "role": "dead-code-duplicates",
        "command": ["dart-decimate", "check", "."],
        "report": {"type": "dart-decimate"},
    }

    def write_gates(decimate: str, gen_cmd: list[str]) -> list[Group]:
        app_gen: Gate = {**generated, "command": gen_cmd}
        packages: list[Group] = [
            {
                "path": "app",
                "language": "dart",
                "checks": [app_gen, install, tests, reader],
            },
            {
                "path": "other",
                "language": "dart",
                "checks": [install, generated, tests],
            },
        ]
        (repository / "hard-eng.gates.json").write_text(
            json.dumps({"version": 1, "shared": [], "packages": packages})
        )
        (repository / ".hooks").mkdir(exist_ok=True)
        (repository / ".hooks/tool_setup.py").write_text(
            f"TOOL_VERSIONS: dict[str, str] = { ({'dart-decimate': decimate})!r}\n"
        )
        return [{"path": ".", "checks": []}, *packages]

    write_gates("1.0.0", ["./generate-code"])
    base = commit(repository, "gates")
    groups = write_gates("1.1.0", ["./generate-code"])
    commit(repository, "bump decimate")
    run = debt_update.update_run(repository, groups, base)
    assert [group["path"] for group in run] == ["app"]
    expected = ["lockfile", "generate-code", "tests", "dead-code"]
    assert [gate["name"] for gate in run[0]["checks"]] == expected
    ordered = gate_schedule.gate_order(
        [(group, gate) for group in run for gate in group["checks"]]
    )
    assert [gate["name"] for _, gate in ordered] == expected
    groups = write_gates("1.1.0", ["./generate-code", "--strict"])
    commit(repository, "also change generated gate")
    deduped = debt_update.update_run(repository, groups, base)
    assert [gate["name"] for gate in deduped[0]["checks"]] == expected
    _assert_workspace_update_run(repository, install, generated, tests, reader)
    _assert_workspace_unrun_and_nested_roles(repository, install, tests, reader)


def _assert_workspace_update_run(
    repository: Path, install: Gate, generated: Gate, tests: Gate, reader: Gate
) -> None:
    shared_lint: Gate = {"name": "lint", "role": "lint", "command": ["dart", "analyze"]}
    schema: Gate = {"name": "schema", "role": "build", "command": ["./schema"]}
    ws_groups: list[Group] = [
        {
            "path": "mobile/app",
            "language": "dart",
            "depends_on": ["mobile/shared"],
            "checks": [tests, reader],
        },
        {
            "path": "mobile/other",
            "language": "dart",
            "depends_on": [],
            "checks": [generated, tests],
        },
        {
            "path": "mobile/shared",
            "language": "javascript",
            "depends_on": ["mobile"],
            "checks": [shared_lint],
        },
        {
            "path": "mobile",
            "language": "javascript",
            "depends_on": [],
            "checks": [install, schema, generated],
        },
    ]
    (repository / "hard-eng.gates.json").write_text(
        json.dumps({"version": 1, "shared": [], "packages": ws_groups})
    )
    (repository / ".hooks/tool_setup.py").write_text(
        "TOOL_VERSIONS: dict[str, str] = {'dart-decimate': '1.0.0'}\n"
    )
    ws_base = commit(repository, "workspace gates")
    (repository / ".hooks/tool_setup.py").write_text(
        "TOOL_VERSIONS: dict[str, str] = {'dart-decimate': '1.2.0'}\n"
    )
    commit(repository, "bump workspace decimate")
    from ci_jobs import LanguageFilter, language_groups
    from gate_config import selected_services
    from gate_schedule import gate_order, make_plan
    from process_group import select_gate

    def planned(gs: list[Group]) -> list[str]:
        checks = [(g, c) for g in gs for c in g["checks"]]
        return [
            f"{g['path']}/{c['name']}"
            for g, c in make_plan(checks, ws_groups, None).ordered
        ]

    dart_only = LanguageFilter(("dart",), ())
    ws_run = debt_update.update_run(repository, ws_groups, ws_base, dart_only)
    expected_ws = [
        "mobile/lockfile",
        "mobile/generate-code",
        "mobile/app/tests",
        "mobile/app/dead-code",
    ]
    assert [
        f"{g['path']}/{c['name']}"
        for g, c in gate_order([(g, c) for g in ws_run for c in g["checks"]])
    ] == expected_ws
    raw_order = planned(ws_groups)
    assert (
        raw_order.index("mobile/schema")
        < raw_order.index("mobile/generate-code")
        < raw_order.index("mobile/app/tests")
    )
    narrowed = language_groups(
        selected_services(repository, ws_groups, {"mobile/app"}), dart_only, ws_groups
    )
    assert planned(narrowed) == expected_ws
    named = select_gate(
        language_groups(ws_groups, dart_only, ws_groups),
        "mobile/app/tests",
        None,
        ws_groups,
    )
    assert planned(named) == [
        "mobile/lockfile",
        "mobile/generate-code",
        "mobile/app/tests",
    ]
    root_ws: list[Group] = [
        {"path": "app", "language": "dart", "depends_on": ["."], "checks": [tests]},
        {
            "path": ".",
            "language": "javascript",
            "depends_on": [],
            "checks": [install, generated],
        },
        {
            "path": ".",
            "checks": [
                {"name": "docs-gen", "role": "generated", "command": ["./docs"]}
            ],
        },
    ]
    assert [
        c["name"]
        for g in language_groups(root_ws, dart_only, root_ws)
        for c in g["checks"]
    ] == ["tests", "lockfile", "generate-code"]
    assert (
        debt_update.judge_update(
            repository, ws_base, (ws_groups, ws_run), (set(), {}), dart_only
        )
        == 0
    )


def _assert_workspace_unrun_and_nested_roles(
    repository: Path, install: Gate, tests: Gate, reader: Gate
) -> None:
    lock_only: list[Group] = [
        {"path": "mobile", "language": "dart", "checks": [install]},
        {"path": "mobile/app", "language": "dart", "checks": [tests, reader]},
    ]
    debt.AFTER_RUN.append(True)
    try:
        debt.RAN.clear()
        kept = debt_update.unrun(lock_only)
        assert [f"{g['path']}/{c['name']}" for g in kept for c in g["checks"]] == [
            "mobile/lockfile",
            "mobile/app/tests",
            "mobile/app/dead-code",
        ]
        debt.RAN.update({"mobile/app/tests": False, "mobile/app/dead-code": False})
        assert debt_update.unrun(lock_only) == []
    finally:
        debt.AFTER_RUN.clear()
        debt.RAN.clear()
    fmt: Gate = {"name": "format", "role": "format", "command": ["dart", "format", "."]}
    nested_groups: list[Group] = [
        {"path": ".", "language": "dart", "checks": [fmt]},
        {"path": "packages/app", "language": "dart", "checks": [install, tests]},
    ]
    (repository / "hard-eng.gates.json").write_text(
        json.dumps({"version": 1, "shared": [], "packages": nested_groups})
    )
    fmt_base = commit(repository, "nested dart format gate")
    fmt_changed: Gate = {
        "name": "format",
        "role": "format",
        "command": ["dart", "format", "--output=none", "."],
    }
    nested_changed: list[Group] = [
        {"path": ".", "language": "dart", "checks": [fmt_changed]},
        {"path": "packages/app", "language": "dart", "checks": [install, tests]},
    ]
    (repository / "hard-eng.gates.json").write_text(
        json.dumps({"version": 1, "shared": [], "packages": nested_changed})
    )
    commit(repository, "change root format gate")
    fmt_run = debt_update.update_run(repository, nested_changed, fmt_base)
    assert [f"{g['path']}/{c['name']}" for g in fmt_run for c in g["checks"]] == [
        "./format"
    ]


def test_changed_analysis_options_matches_only_in_scope_dart_analyze_gates(
    repository: Path,
) -> None:
    def g(name: str, role: str, command: list[str]) -> dict[str, object]:
        return {"name": name, "role": role, "command": command}

    config = {
        "version": 1,
        "shared": [g("ruff", "lint", ["ruff", "check", "."])],
        "packages": [
            {
                "path": ".",
                "language": "dart",
                "checks": [
                    g(
                        "analyze-lib",
                        "types",
                        ["dart", "analyze", "--fatal-infos", "lib"],
                    ),
                    g(
                        "analyze-it",
                        "types-lint",
                        ["dart", "analyze", "--fatal-infos", "integration_test"],
                    ),
                    g("flutter-analyze", "lint", ["flutter", "analyze"]),
                    g(
                        "shell-analyze",
                        "types",
                        ["sh", "-c", "cd . && dart analyze --fatal-infos lib"],
                    ),
                    g(
                        "multiline-analyze",
                        "types",
                        [
                            "sh",
                            "-c",
                            'echo "line 1\n# line 2"\ndart analyze --fatal-infos lib',
                        ],
                    ),
                    g("fvm-analyze", "types", ["fvm", "dart", "analyze", "."]),
                    g("docs-grep", "lint", ["rg", "-q", "dart analyze", "README.md"]),
                    g(
                        "shell-grep",
                        "lint",
                        ["sh", "-c", "rg -q 'dart analyze' README.md"],
                    ),
                    g(
                        "multiline-usage",
                        "lint",
                        [
                            "sh",
                            "-c",
                            "printf 'usage:\ndart analyze --fatal-infos lib\ndone'",
                        ],
                    ),
                    g(
                        "multiline-double-usage",
                        "lint",
                        [
                            "sh",
                            "-c",
                            'printf "usage:\ndart analyze --fatal-infos lib\ndone"',
                        ],
                    ),
                    g(
                        "ansi-usage",
                        "lint",
                        [
                            "bash",
                            "-c",
                            "printf $'Don\\'t run directly:\ndart analyze --fatal-infos lib\n# Use the wrapper instead.'",
                        ],
                    ),
                    g(
                        "heredoc-docs",
                        "lint",
                        [
                            "sh",
                            "-c",
                            "diff -u README.md - <<'EOF'\ndart analyze --fatal-infos lib\nEOF",
                        ],
                    ),
                    g("asset-lint", "lint", ["dart", "run", "tool/check_assets.dart"]),
                    g("format", "format", ["dart", "format", "--output=none", "."]),
                    g("tests", "tests", ["flutter", "test"]),
                ],
            },
            {
                "path": "packages/a",
                "language": "dart",
                "checks": [
                    g(
                        "analyze/lib",
                        "types",
                        ["dart", "analyze", "--fatal-infos", "lib"],
                    ),
                    g("custom-lint", "lint", ["dart", "run", "custom_lint"]),
                    g("tests", "tests", ["dart", "test"]),
                ],
            },
            {
                "path": "packages/a/sub",
                "language": "dart",
                "checks": [g("analyze", "types", ["dart", "analyze", "."])],
            },
            {
                "path": "packages/b",
                "language": "dart",
                "checks": [g("analyze", "types", ["dart", "analyze", "."])],
            },
            {
                "path": "web",
                "language": "javascript",
                "checks": [g("types", "types", ["tsc", "--noEmit"])],
            },
        ],
    }
    (repository / "hard-eng.gates.json").write_text(json.dumps(config))
    (repository / ".hooks").mkdir(exist_ok=True)
    (repository / ".hooks/tool_setup.py").write_text(
        "TOOL_VERSIONS: dict[str, str] = {}\n"
    )
    for rel in (
        "analysis_options.yaml",
        "packages/a/analysis_options.yaml",
        "packages/a/analyze/analysis_options.yaml",
        "packages/b/analysis_options.yaml",
    ):
        path = repository / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("plugins:\n  flutter_skill_lints: ^1.0.0\n")
    base = commit(repository, "dart gates")
    (repository / "analysis_options.yaml").write_text(
        "plugins:\n  flutter_skill_lints: ^2.0.0\n"
    )
    base2 = commit(repository, "bump root analysis options")
    assert update_gates.changed_gate_keys(repository, base) == {
        "./analyze-lib",
        "./analyze-it",
        "./flutter-analyze",
        "./shell-analyze",
        "./multiline-analyze",
        "./fvm-analyze",
        "packages/a/analyze/lib",
        "packages/a/custom-lint",
        "packages/a/sub/analyze",
        "packages/b/analyze",
    }
    (repository / "packages/a/analysis_options.yaml").write_text(
        "plugins:\n  flutter_skill_lints: ^2.0.0\n"
    )
    base3 = commit(repository, "bump package a analysis options")
    assert update_gates.changed_gate_keys(repository, base2) == {
        "packages/a/analyze/lib",
        "packages/a/custom-lint",
        "packages/a/sub/analyze",
    }
    (repository / "packages/a/analyze/analysis_options.yaml").write_text(
        "plugins:\n  flutter_skill_lints: ^2.0.0\n"
    )
    commit(repository, "bump nested path matching gate name prefix")
    assert update_gates.changed_gate_keys(repository, base3) == set()
    from unittest import mock

    with mock.patch.object(
        update_gates, "_dart_analyze", side_effect=AssertionError("parsed shell gate")
    ):
        assert not update_gates.changed(
            {"name": "sh", "role": "lint", "command": ["sh", "-c", "dart analyze ."]},
            set(),
            {"README.md"},
            ".",
        )
