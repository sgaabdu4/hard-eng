"""The split of the pytest tests over CI shards stays safe when test files are new, changed or run twice."""

import json
import random
import socket
import subprocess
import sys
import time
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
BYTES = {"1": ["alpha"], "2": ["beta", "epsilon"], "3": ["delta", "gamma"]}
NEW_FILE = {"1": ["alpha", "delta"], "2": ["epsilon", "zeta"], "3": ["beta", "gamma"]}
NESTED = "inner_pkg/nested"
ONE_BYTE = {"a": 124, "b": 1093, "c": 1306, "d": 1480, "e": 654, "f": 680, "g": 737}
ONE_BYTE_TIMES = {"d": 4000, "e": 2000, "f": 3000, "g": 4000}
FAMILIES = [
    pytest.param({}, TIMES, "", set(), ONCE, id="all files recorded"),
    pytest.param({"beta": 701}, TIMES, "", set(), ONCE, id="one grown file"),
    pytest.param(
        {}, {**TIMES, "gone": 4000}, "", set(), ONCE, id="a file that no longer exists"
    ),
    pytest.param({}, TIMES, "main", set(), ONCE, id="a base push, no file changed"),
    pytest.param(
        {}, TIMES, "", {"tests/test_beta.py"}, ONCE, id="a changed file, no base"
    ),
    pytest.param({}, None, "", set(), BYTES, id="no times file at all"),
    pytest.param({}, {"gone": 4000}, "", set(), BYTES, id="no recorded file left"),
    pytest.param({"zeta": 5000}, TIMES, "", set(), NEW_FILE, id="one new file"),
    pytest.param(
        {}, TIMES, "main", {"tests/test_beta.py"}, BETA_TWICE, id="a changed file"
    ),
]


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


def test_a_file_with_no_recorded_time_weighs_the_90th_percentile(
    tmp_path: Path,
) -> None:
    ten = {file_name(f"t{number:02d}"): number * 1000 for number in range(1, 11)}
    (tmp_path / shards.SHARD_TIMES_FILE).write_text(json.dumps(ten))
    for size in (1, 10**6):
        sizes = {name: 100 for name in ten} | {file_name("new"): size}
        weights = shards.shard_weights(
            tmp_path, pytest_group(".", []), tmp_path, sizes
        )
        assert weights[file_name("new")] == 9000
        assert weights[file_name("t05")] == 5000


def test_one_changed_byte_moves_no_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for base, changed in (("", set()), ("main", {file_name("d")})):
        judge_against(monkeypatch, tmp_path, base, changed)
        build(tmp_path, ONE_BYTE, ONE_BYTE_TIMES)
        held = lists(tmp_path)
        for name, size in ONE_BYTE.items():
            build(tmp_path, {**ONE_BYTE, name: size + 1}, ONE_BYTE_TIMES)
            assert lists(tmp_path) == held, name


def refuse(*_: object, **__: object) -> None:
    raise AssertionError("the split reads no clock, network or random source")


def git(folder: Path, *words: str) -> None:
    identity = ["-c", "user.name=Test", "-c", "user.email=test@example.com"]
    subprocess.run(
        ["git", *identity, *words], cwd=folder, check=True, capture_output=True
    )


def test_two_runs_on_one_commit_give_equal_lists_on_every_shard(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for name in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"):
        monkeypatch.delenv(name, raising=False)
    first, second = tmp_path / "first", tmp_path / "second"
    first.mkdir()
    build(first, SIZES, TIMES)
    for words in (("init", "-q", "-b", "main"), ("add", "-A"), ("commit", "-qm", "one")):
        git(first, *words)
    git(tmp_path, "clone", "-q", str(first), str(second))
    found = []
    for folder in (first, second):
        (folder / file_name("beta")).write_text("#" * 701)
        monkeypatch.setitem(KEPT, "references", {("freshness base",): (folder, "HEAD")})
        with monkeypatch.context() as stopped:
            stopped.setattr(time, "time", refuse)
            stopped.setattr(random, "random", refuse)
            stopped.setattr(socket, "socket", refuse)
            found.append(lists(folder))
    assert found == [BETA_TWICE, BETA_TWICE]


@pytest.mark.parametrize(("sizes", "times", "base", "changed", "expected"), FAMILIES)
def test_unchanged_families_keep_the_lists_of_the_base_branch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    sizes: dict[str, int],
    times: dict[str, int] | None,
    base: str,
    changed: set[str],
    expected: dict[str, list[str]],
) -> None:
    build(tmp_path, {**SIZES, **sizes}, times)
    judge_against(monkeypatch, tmp_path, base, changed)
    assert lists(tmp_path) == expected
