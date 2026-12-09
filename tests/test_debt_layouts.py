"""Each CI layout judges an update PR in one job, and no gate runs twice across its jobs."""

import json
import sys
from collections import Counter
from pathlib import Path
from types import ModuleType

import gate_config
import pytest
import test_shards
import update
from conftest import git
from gate_config import DEBT_FILE, Gate, Group
from test_basic_mode import no_provisioning
from test_debt_update import answers, ci_update
from test_shards import LOG_HOOKS, log_lines, pytest_group, serve, shard_gate

shard_project = test_shards.shard_project
LAYOUTS = [(None, [None]), (None, ["rest"]), (2, ["1", "2", "rest", "merge"])]


def gates(count: Path, shards: int | None) -> list[Gate]:
    mark = f"import pathlib; p = pathlib.Path({str(count)!r}); p.write_text((p.read_text() if p.exists() else '') + 'x')"
    lint: Gate = {
        "name": "lint",
        "role": "lint",
        "command": [sys.executable, "-c", mark],
    }
    return [lint, shard_gate(shards)]


def update_project(
    root: Path, monkeypatch: pytest.MonkeyPatch, groups: list[Group]
) -> str:
    (root / "pyproject.toml").unlink()
    line = {"executed_lines": [1], "summary": {"covered_lines": 1, "num_statements": 1}}
    covered = {"files": {"lib.py": line}}
    hooks = LOG_HOOKS.format(log=str(root / "log.txt"), low=json.dumps(covered))
    (root / "conftest.py").write_text(hooks)
    (root / "pytest.ini").write_text(
        "[pytest]\ntestpaths = tests\npython_files = test_*.py check_*.py\n"
    )
    base = ci_update(root, monkeypatch, False)
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"packages": groups, "shared": []})
    )
    (root / DEBT_FILE).unlink()
    git(root, "add", "-A")
    git(root, "commit", "-qm", "Update Hard Eng", "--amend")
    return base


@pytest.mark.parametrize(("shards", "jobs"), LAYOUTS)
def test_each_ci_layout_judges_an_update_in_one_job_and_runs_each_gate_once(
    runner: ModuleType,
    shard_project: Path,
    tmp_path_factory: pytest.TempPathFactory,
    monkeypatch: pytest.MonkeyPatch,
    shards: int | None,
    jobs: list[str | None],
) -> None:
    count = tmp_path_factory.mktemp("runs") / "count.txt"
    groups = [pytest_group(".", gates(count, shards))]
    base = update_project(shard_project, monkeypatch, groups)
    monkeypatch.setattr(update, "verified_revision", answers(True))
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    monkeypatch.setattr(gate_config, "load_groups", serve(groups))
    calls: list[str | None] = []
    adopt = runner.adopt

    def counted(update: bool = False, judged: str | None = None) -> int:
        calls.append(judged)
        return adopt(update, judged)

    monkeypatch.setattr(runner, "adopt", counted)
    log_lines(shard_project)
    results = [
        runner.check(base=base, verify_plan=False, shard=job, full=True) for job in jobs
    ]
    ran = Counter(line for line in log_lines(shard_project) if line.startswith("ran "))
    assert (results, calls, count.read_text()) == ([0] * len(jobs), [base], "x")
    assert set(ran.values()) == {1}
