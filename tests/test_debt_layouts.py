"""Each CI layout judges each changed gate of an update PR in one job, and no gate runs twice across its jobs."""

import json
import sys
import tempfile
from collections import Counter
from pathlib import Path
from types import ModuleType

import debt_rules
import gate_config
import pytest
import test_shards
import update
from ci_jobs import NO_LANGUAGES, LanguageFilter
from conftest import git
from debt import Record
from gate_config import DEBT_FILE, Gate, Group
from test_basic_mode import no_provisioning
from test_debt_schedule import made_up_release
from test_debt_update import answers, ci_update, made_up
from test_shards import LOG_HOOKS, log_lines, pytest_group, serve, shard_gate

__all__ = ["made_up"]

shard_project = test_shards.shard_project
LINUX, APPLE = LanguageFilter(skip=("swift",)), LanguageFilter(only=("swift",))
LAYOUTS = [
    (None, [(None, NO_LANGUAGES)]),
    (None, [("rest", NO_LANGUAGES)]),
    (2, [(part, NO_LANGUAGES) for part in ("1", "2", "rest", "merge")]),
    (None, [(None, LINUX), (None, APPLE)]),
    (
        2,
        [
            ("1", NO_LANGUAGES),
            ("2", NO_LANGUAGES),
            ("rest", LINUX),
            ("rest", APPLE),
            ("merge", NO_LANGUAGES),
        ],
    ),
]


def counting(name: str, count: Path) -> Gate:
    mark = f"import pathlib; p = pathlib.Path({str(count)!r}); p.write_text((p.read_text() if p.exists() else '') + 'x'); print('a.py:1:1: F1 {name}'); raise SystemExit(1)"
    return {"name": name, "role": "lint", "command": [sys.executable, "-c", mark]}


def update_project(
    runner: ModuleType,
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    shards: int | None,
    proven: bool,
) -> tuple[str, Path]:
    counts = Path(tempfile.mkdtemp())
    (root / "app").mkdir()
    swift: Group = {
        "path": "app",
        "language": "swift",
        "sources": ["."],
        "checks": [],
        "depends_on": [],
    }
    swift["checks"] = [counting("swift-lint", counts / "swift.txt")]
    python = pytest_group(
        ".", [counting("lint", counts / "lint.txt"), shard_gate(shards)]
    )
    python["depends_on"] = []
    groups = [python, swift]
    (root / "pyproject.toml").unlink()
    (root / ".gitignore").write_text(
        "log.txt\nj.xml\nc.json\ncoverage/\n.hard-eng/\n__pycache__/\n.pytest_cache/\n"
    )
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
    made_up_release(monkeypatch, frozenset({"hard-eng.gates.json"}))
    monkeypatch.setattr(update, "check_scaffold_update", answers(proven))
    monkeypatch.setattr(update, "verified_revision", answers(True))
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    monkeypatch.setattr(gate_config, "load_groups", serve(groups))
    assert runner.adopt(update=True) == 0
    git(root, "add", "-A")
    git(root, "commit", "-qm", "Update Hard Eng to b", "--amend")
    for name in ("lint.txt", "swift.txt"):
        (counts / name).unlink()
    log_lines(root)
    return base, counts


@pytest.mark.parametrize("proven", [False, True])
@pytest.mark.parametrize(("shards", "jobs"), LAYOUTS)
def test_each_ci_layout_judges_each_changed_gate_in_one_job_and_runs_it_once(
    runner: ModuleType,
    shard_project: Path,
    tmp_path_factory: pytest.TempPathFactory,
    monkeypatch: pytest.MonkeyPatch,
    shards: int | None,
    jobs: list[tuple[str | None, LanguageFilter]],
    proven: bool,
) -> None:
    base, counts = update_project(runner, shard_project, monkeypatch, shards, proven)
    gates = json.loads((shard_project / DEBT_FILE).read_text())["gates"]
    assert sorted(gates) == ["./lint", "app/swift-lint"]
    calls: list[str | None] = []
    adopt = runner.adopt

    def counted(
        update: bool = False, judged: str | None = None, **chosen: LanguageFilter
    ) -> int:
        calls.append(judged)
        return adopt(update, judged, **chosen)

    monkeypatch.setattr(runner, "adopt", counted)
    results = [
        runner.check(
            base=base, verify_plan=False, shard=job, languages=languages, full=True
        )
        for job, languages in jobs
    ]
    ran = Counter(line for line in log_lines(shard_project) if line.startswith("ran "))
    judges = sum(job in (None, "rest") for job, _ in jobs)
    marks = [(counts / name).read_text() for name in ("lint.txt", "swift.txt")]
    assert (results, calls, marks) == ([0] * len(jobs), [base] * judges, ["x", "x"])
    assert set(ran.values()) == {1}


@pytest.mark.parametrize("proven", [False, True])
def test_a_language_split_judges_each_job_s_own_gate_lines_and_scans_the_rules_once(
    runner: ModuleType,
    shard_project: Path,
    monkeypatch: pytest.MonkeyPatch,
    proven: bool,
) -> None:
    base, _ = update_project(runner, shard_project, monkeypatch, None, proven)
    record = json.loads((shard_project / DEBT_FILE).read_text())
    record["gates"]["app/swift-lint"]["a.py:N:N: FN another"] = 1
    record["schedules"][-1]["total"] += 1
    (shard_project / DEBT_FILE).write_text(json.dumps(record))
    git(shard_project, "commit", "-qam", "a Swift line no scan finds")
    scans: list[bool] = []
    scan = debt_rules.known_rule_lines

    def counted(
        root: Path, base: str | None, limit: Record | None, left_out: Counter[str]
    ) -> tuple[dict[str, Counter[str]], Counter[str], list[str]]:
        scans.append(True)
        return scan(root, base, limit, left_out)

    monkeypatch.setattr(debt_rules, "known_rule_lines", counted)
    assert runner.check(base=base, verify_plan=False, languages=LINUX, full=True) == 0
    judged = len(scans)
    with pytest.raises(ValueError, match="holds 1 line a fresh scan does not find"):
        runner.check(base=base, verify_plan=False, languages=APPLE, full=True)
    assert (judged, len(scans)) == (1, 1)
