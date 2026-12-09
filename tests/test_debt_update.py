"""The update PR records the old findings that the new release finds before its push, in the update commit itself."""

import json
from collections import Counter
from pathlib import Path

import change_size
import debt_update
import pytest
import update
import update_pr
from conftest import commit, git
from debt import Record
from gate_config import DEBT_FILE, SOURCE_FILE, WAITING_ASK, WAITING_HEAD, Group
from test_updates import select_release
from update_runner import UPDATE_BRANCH

RECORDED = {
    "version": 1,
    "schedules": [{"total": 1, "prs": 0}],
    "gates": {},
    "rules": {"HE-COMMENT-LINES": {"a.py:N holds a TODO marker": 1}},
}
RECORDS = (
    "import json, pathlib, sys\n"
    "assert sys.argv[1:] == ['adopt', '--update'], sys.argv\n"
    f"pathlib.Path({DEBT_FILE!r}).write_text(json.dumps({RECORDED!r}))\n"
)
CLEAN = f"import pathlib\npathlib.Path({DEBT_FILE!r}).unlink()\n"
FAILS = "import sys\nsys.exit(3)\n"
HANGS = "import time\ntime.sleep(60)\n"
BRANCH = f"refs/heads/{UPDATE_BRANCH}"


def update_branch(root: Path, scan: str, marked_base: bool = False) -> str:
    git(root, "branch", "-M", "main")
    (root / ".hooks").mkdir()
    (root / ".hooks/hard-eng.py").write_text(scan)
    (root / DEBT_FILE).write_text(Record({}, {}, [], True).text())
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
    assert Record({}, rules, [(1, 0)], True).text().startswith(WAITING_HEAD)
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


@pytest.mark.parametrize("scan", [FAILS, HANGS], ids=["fails", "runs-too-long"])
def test_a_scan_that_fails_or_runs_too_long_leaves_the_update_branch_unpushed(
    repository: Path,
    scan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(debt_update, "UPDATE_SCAN_SECONDS", 2)
    tip = update_branch(repository, scan)

    def no_lease(*_: object) -> tuple[str | None, bool]:
        raise AssertionError("the update branch was leased for a push")

    monkeypatch.setattr(update_pr, "tip_refusal", lambda _root: None)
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


def gate_setup(root: Path, ruff: str, rules: str, tests: list[str]) -> None:
    config = {
        "version": 1,
        "shared": [
            {
                "name": "security",
                "command": ["uvx", "semgrep@latest", "scan", "--config=.agents/r.yaml"],
            },
            {"name": "secrets", "command": ["gitleaks", "dir", "."]},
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
    pins = {"ruff": ruff, "biome": "2.0.0", "gitleaks": "8.0.0"}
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
    gate_setup(repository, "0.2.0", "rules: [one]\n", ["pytest", "-q"])
    commit(repository, "release")
    assert debt_update.changed_gate_keys(repository, base) == {
        "./security",
        "app/lint",
        "app/tests",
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
    monkeypatch.setattr(update, "verified_revision", lambda _revision: True)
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
    waiting = Record({}, {}, [], True).text()
    target, base = recorded_update(release, monkeypatch, waiting)
    assert debt_update.update_run(target, [], base) == []
    assert debt_update.judge_update(target, base, NO_GATES, (set(), {})) == 0
    (target / DEBT_FILE).unlink()
    commit(target, "a fresh scan found nothing")
    assert debt_update.judge_update(target, base, NO_GATES, (set(), {})) == 0


def test_pre_push_names_adopt_from_the_head_of_a_waiting_file_without_parsing_it(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import push_text

    (repository / DEBT_FILE).write_text(WAITING_HEAD + " not json past the head")
    commit(repository, "the one-time hop brought the mark")
    assert push_text.push_text_checks(repository, None) == 1
    assert WAITING_ASK in capsys.readouterr().out
    (repository / DEBT_FILE).write_text(json.dumps(RECORDED))
    commit(repository, "adopt recorded the old findings")
    push_text.push_text_checks(repository, None)
    assert WAITING_ASK not in capsys.readouterr().out
