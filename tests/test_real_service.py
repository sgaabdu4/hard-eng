"""The real-service run record: the command records only a run that exits 0 on a test project, and the Complete check and `ship ready` refuse a new `Real service: Passed` line whose plan has no record (#1011)."""

import hashlib
import json
import subprocess
import sys
from pathlib import Path
from typing import cast

import pytest
from conftest import SOURCE, commit, git, init
from shipping import ShippingPolicy, _PullRequest

PLAN = "features/pay/PLAN.md"
REQUIRED = "Real service: Required — svc: one create call on the test project.\n"
LINES = (
    "Real service: Passed — svc: called create, got 201\n",
    "Real service: Passed — payments API: pending payment was created on the test account.\n",
)
NO_RECORD = (
    f"{PLAN}: no record of this run; run it with "
    f"`python3 .hooks/hard-eng.py real-service --plan {PLAN} --target"
)


def local_run(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("GITHUB_ACTIONS", "CI"):
        monkeypatch.delenv(name, raising=False)


def plan_text(line: str, note: str = "") -> str:
    return f"# Pay\n\nStatus: Complete\n{note}\n## Verification\n\n{line}"


def project(tmp_path: Path, line: str) -> tuple[Path, str]:
    root = tmp_path / "repo"
    init(root)
    (root / "environments").mkdir()
    for name in ("staging", "local", "production"):
        (root / f"environments/{name}.json").write_text('{"svc": {"url": "x"}}\n')
    (root / PLAN).parent.mkdir(parents=True)
    (root / PLAN).write_text(plan_text(line))
    base = commit(root, "base")
    git(root, "switch", "-qc", "task")
    return root, base


def real_service(root: Path, *words: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(SOURCE / ".hooks/hard-eng.py"), "real-service", *words],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )


def records(root: Path) -> list[dict[str, object]]:
    path = root / ".git/hard-eng/real-service.jsonl"
    return (
        [json.loads(line) for line in path.read_text().splitlines()]
        if path.is_file()
        else []
    )


def record(root: Path, plan: str, at: str) -> None:
    path = root / ".git/hard-eng/real-service.jsonl"
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a") as file:
        file.write(json.dumps({"commit": at, "plan": plan}) + "\n")


@pytest.mark.parametrize("line", LINES)
def test_a_passed_line_needs_a_run_record(
    tmp_path: Path, line: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    from real_service import record_problem, record_problems

    local_run(monkeypatch)
    root, base = project(tmp_path, REQUIRED)
    (root / PLAN).write_text(plan_text(line))
    head = commit(root, "the run line says Passed")
    problem = record_problem(root, PLAN, base)
    assert problem is not None and problem.startswith(NO_RECORD)
    assert "the approved test account" in problem
    assert record_problems(root, base) == [problem]
    record(root, "features/other/PLAN.md", head)
    git(root, "switch", "-qc", "elsewhere", base)
    (root / "note.txt").write_text("not on the branch\n")
    record(root, PLAN, commit(root, "a commit that the head does not hold"))
    git(root, "switch", "-q", "-")
    assert record_problem(root, PLAN, base) is not None
    record(root, PLAN, base)
    assert record_problem(root, PLAN, base) is None

    (tmp_path / "old").mkdir()
    old, at = project(tmp_path / "old", line)
    (old / PLAN).write_text(plan_text(line, "An edit that keeps the line.\n"))
    commit(old, "edit")
    assert record_problem(old, PLAN, at) is None


def test_a_moved_line_is_old_and_only_the_verification_line_counts(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from real_service import record_problem

    local_run(monkeypatch)
    (tmp_path / "moved").mkdir()
    root, base = project(tmp_path / "moved", LINES[0])
    archive = "features/archive/PLAN.md"
    (root / archive).parent.mkdir(parents=True)
    git(root, "mv", PLAN, archive)
    assert record_problem(root, archive, base) is None
    commit(root, "archive the plan")
    assert record_problem(root, archive, base) is None

    (tmp_path / "quoted").mkdir()
    root, base = project(tmp_path / "quoted", REQUIRED)
    quote = "```\nReal service: Passed — svc: the issue's own words\n```\n"
    (root / PLAN).write_text(plan_text(LINES[0], quote))
    commit(root, "the plan quotes the issue")
    assert record_problem(root, PLAN, base) is not None
    spaced = plan_text(LINES[0]).replace("## Verification\n", "## Verification \n")
    (root / PLAN).write_text(spaced)
    commit(root, "a space after the heading")
    assert record_problem(root, PLAN, base) is not None


def test_the_command_records_only_a_run_that_exits_0(tmp_path: Path) -> None:
    root, head = project(tmp_path, LINES[0])
    printed = "import os; print('201', os.environ['HARD_ENG_TARGET'])"
    done = real_service(
        root, "--plan", PLAN, "--target", "staging", "--", sys.executable, "-c", printed
    )
    assert done.returncode == 0, done.stderr
    assert "201 environments/staging.json" in done.stdout
    [entry] = records(root)
    assert entry["commit"] == head and entry["plan"] == PLAN
    assert entry["target"] == "staging"
    assert entry["command"] == [sys.executable, "-c", printed]
    assert (
        entry["digest"]
        == hashlib.sha256(b"201 environments/staging.json\n").hexdigest()
    )
    assert isinstance(entry["time"], str) and entry["time"]

    failed = real_service(
        root,
        "--plan",
        PLAN,
        "--target",
        "staging",
        "--",
        sys.executable,
        "-c",
        "raise SystemExit(3)",
    )
    assert failed.returncode == 3
    assert "no record" in failed.stderr
    assert len(records(root)) == 1


def test_a_record_still_counts_after_its_branch_is_rewritten(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from real_service import record_problem

    local_run(monkeypatch)
    root, base = project(tmp_path, REQUIRED)
    (root / PLAN).write_text(plan_text(LINES[0]))
    commit(root, "the run line says Passed")
    run = [sys.executable, "-c", "print('201')"]
    done = real_service(root, "--plan", PLAN, "--target", "staging", "--", *run)
    assert done.returncode == 0, done.stderr
    git(root, "commit", "-q", "--amend", "-m", "the same change, rewritten")
    assert record_problem(root, PLAN, base) is None

    git(root, "switch", "-qc", "other", base)
    (root / PLAN).write_text(plan_text(LINES[1]))
    commit(root, "another task with the same plan path")
    assert record_problem(root, PLAN, base) is not None


@pytest.mark.parametrize("target", ["local", "production", "missing", "../staging"])
def test_the_command_runs_only_against_a_test_project(
    tmp_path: Path, target: str
) -> None:
    root, _ = project(tmp_path, LINES[0])
    marker = root / "ran"
    done = real_service(
        root, "--plan", PLAN, "--target", target, "--", "touch", str(marker)
    )
    assert done.returncode == 2
    assert "environments/" in done.stderr
    assert "the approved test account" in done.stderr
    assert not marker.exists() and records(root) == []


def test_a_linked_test_project_file_is_refused(tmp_path: Path) -> None:
    root, _ = project(tmp_path, LINES[0])
    (root / "environments/linked.json").symlink_to("production.json")
    marker = root / "ran"
    done = real_service(
        root, "--plan", PLAN, "--target", "linked", "--", "touch", str(marker)
    )
    assert done.returncode == 2
    assert not marker.exists() and records(root) == []

    (root / "environments/linked.json").unlink()
    (root / "environments").rename(root / "settings")
    (root / "environments").symlink_to("settings")
    done = real_service(
        root, "--plan", PLAN, "--target", "staging", "--", "touch", str(marker)
    )
    assert done.returncode == 2
    assert not marker.exists() and records(root) == []


def test_with_no_test_project_file_the_target_names_the_test_account(
    tmp_path: Path,
) -> None:
    root, _ = project(tmp_path, LINES[0])
    git(root, "rm", "-rq", "environments")
    commit(root, "no hosted environments")
    run = [sys.executable, "-c", "import os; print(os.environ.get('HARD_ENG_TARGET'))"]
    refused = real_service(root, "--plan", PLAN, "--target", "production", "--", *run)
    assert refused.returncode == 2 and records(root) == []
    done = real_service(root, "--plan", PLAN, "--target", "test-patient", "--", *run)
    assert done.returncode == 0, done.stderr
    assert "None" in done.stdout
    assert [entry["target"] for entry in records(root)] == ["test-patient"]


def test_only_the_complete_check_and_ship_ready_read_the_records(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans
    import ship_scope
    from change_size import deferred_stage
    from real_service import record_problem, record_problems
    from shipping import ShippingError

    local_run(monkeypatch)
    root, base = project(tmp_path, REQUIRED)
    (root / PLAN).write_text(plan_text(LINES[0]))
    commit(root, "the run line says Passed")
    for stage, quick, refused in ((None, False, False), ("Complete", True, False)):
        late = deferred_stage(root, None, stage, quick, True)[1]
        assert any("no record of this run" in item for item in late) is refused
    assert any(
        "no record of this run" in item
        for item in deferred_stage(root, None, "Complete", False, True)[1]
    )

    def plan_target(_root: Path, plan: Path) -> tuple[Path, str]:
        return plan, "Merge"

    monkeypatch.setattr(ship_scope, "plan_target", plan_target)
    policy = cast(ShippingPolicy, {"delivery": [], "base": "develop"})

    def fetch() -> _PullRequest:
        return cast(_PullRequest, None)

    ship_scope.resolve_scope(root, root / PLAN, policy, fetch, False)
    with pytest.raises(ShippingError, match="no record of this run"):
        ship_scope.resolve_scope(root, root / PLAN, policy, fetch, True)

    def no_lookup(_root: Path) -> str | None:
        raise AssertionError("CI looked up the branch point")

    for name in ("GITHUB_ACTIONS", "CI"):
        with monkeypatch.context() as ci:
            ci.setenv(name, "true")
            ci.setattr(plans, "default_branch_point", no_lookup)
            assert record_problem(root, PLAN, base) is None
            assert record_problems(root, None) == []
