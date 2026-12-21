"""The split of the pytest tests over CI shards stays safe when test files are new, changed or run twice."""

import json
import sys
from pathlib import Path

import gate_config
import pytest
import shards
from project_files import KEPT
from test_shards import pytest_group, shard_gate

COMMAND = [sys.executable, "-m", "pytest", "--junitxml=j.xml"]
SIZES = {"alpha": 900, "beta": 700, "gamma": 500, "delta": 300, "epsilon": 100}
TIMES = {"alpha": 9000, "beta": 3000, "gamma": 6000, "delta": 2000, "epsilon": 1000}
ONCE = {"1": ["alpha"], "2": ["gamma"], "3": ["beta", "delta", "epsilon"]}
BETA_TWICE = {"1": ["alpha"], "2": ["beta", "delta"], "3": ["epsilon", "gamma"]}
NESTED = "inner_pkg/nested"


def file_name(name: str) -> str:
    folder, _, leaf = name.rpartition("/")
    return f"tests/{folder + '/' if folder else ''}test_{leaf}.py"


def short_name(path: str) -> str:
    folder, _, leaf = path.removeprefix("tests/").removesuffix(".py").rpartition("/")
    return f"{folder + '/' if folder else ''}{leaf.removeprefix('test_')}"


def build(
    root: Path, sizes: dict[str, int], times: dict[str, int] | None = None
) -> None:
    (root / "pyproject.toml").write_text(
        '[tool.pytest.ini_options]\ntestpaths = ["tests"]\n'
    )
    for name, size in sizes.items():
        path = root / file_name(name)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("#" * size)
    if times is not None:
        (root / shards.SHARD_TIMES_FILE).write_text(
            json.dumps({file_name(name): ms for name, ms in times.items()})
        )


def lists(root: Path, count: int = 3) -> dict[str, list[str]]:
    group = pytest_group(".", [shard_gate(count)])
    found: dict[str, list[str]] = {}
    for part in (str(number) for number in range(1, count + 1)):
        chosen = shards.shard_groups([group], part)[0]
        shards.part_command(root, chosen, chosen["checks"][0], COMMAND, None, 300)
        listed = (root / "coverage/shards" / part / "shard-files.txt").read_text()
        found[part] = [short_name(line) for line in listed.splitlines()]
    return found


def judge_against(
    monkeypatch: pytest.MonkeyPatch, root: Path, base: str, changed: set[str]
) -> None:
    monkeypatch.setitem(KEPT, "references", {("freshness base",): (root, base)})
    monkeypatch.setattr(gate_config, "changed_files", lambda _root, _base: changed)


@pytest.fixture(autouse=True)
def plain_settings(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("PYTEST_ADDOPTS", "COVERAGE_RCFILE"):
        monkeypatch.delenv(name, raising=False)


def test_a_changed_test_file_counts_twice_on_a_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, SIZES, TIMES)
    judge_against(monkeypatch, tmp_path, "main", {file_name("beta")})
    assert lists(tmp_path) == BETA_TWICE
    judge_against(monkeypatch, tmp_path, "main", set())
    assert lists(tmp_path) == ONCE
    judge_against(monkeypatch, tmp_path, "", {file_name("beta")})
    assert lists(tmp_path) == ONCE


def test_a_file_the_second_run_leaves_out_counts_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, {**SIZES, NESTED: 400}, {**TIMES, NESTED: 3000})
    (tmp_path / "tests/inner_pkg/pyproject.toml").write_text("")
    left_out = {"lib.py", "tests/test_gone.py", file_name(NESTED)}
    judge_against(monkeypatch, tmp_path, "main", {file_name("beta"), *left_out})
    assert lists(tmp_path) == {
        "1": ["alpha"],
        "2": [NESTED, "beta"],
        "3": ["delta", "epsilon", "gamma"],
    }
