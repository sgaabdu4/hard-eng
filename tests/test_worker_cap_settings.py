"""#1496: a worker count that sits only in a pytest settings file or in PYTEST_ADDOPTS gets the memory cap, and the real pytest-xdist agrees on which runs hold one."""

import os
import subprocess
import sys
from pathlib import Path

import pytest
import shard_discovery
from test_temp_budget import GIB, gate_words, plain

__all__ = ["plain"]

PROBE = """
import pytest


@pytest.hookimpl(tryfirst=True)
def pytest_xdist_auto_num_workers(config):
    return 7


def pytest_configure(config):
    options = config.option
    print("PROBE", options.numprocesses == 7 and options.maxprocesses is None)
    raise SystemExit(0)
"""
INI = "[pytest]\naddopts = {}\n"
Files = dict[str, str]
AUTOMATIC: list[tuple[Files, str | None, list[str]]] = [
    ({"pytest.ini": INI.format("-n auto")}, None, []),
    ({"pytest.ini": INI.format("-ra -nlogical --dist=worksteal")}, None, []),
    ({"tox.ini": INI.format("--numprocesses=auto")}, None, []),
    ({"setup.cfg": "[tool:pytest]\naddopts = --numprocesses auto\n"}, None, []),
    (
        {"pyproject.toml": '[tool.pytest.ini_options]\naddopts = "-n logical"\n'},
        None,
        [],
    ),
    (
        {"pyproject.toml": '[tool.pytest.ini_options]\naddopts = ["-n", "auto"]\n'},
        None,
        [],
    ),
    ({"pytest.toml": '[pytest]\naddopts = ["-n=auto"]\n'}, None, []),
    ({"pytest.ini": INI.format("")}, "-n auto", []),
    ({"pytest.ini": INI.format("-n 4")}, "-n auto", []),
    ({"pytest.ini": INI.format("-n auto")}, "-p no:cacheprovider", ["tests"]),
    ({"tests/pytest.ini": INI.format("-n auto")}, None, ["tests"]),
    ({"tests/pytest.ini": INI.format("-n auto")}, "tests", []),
    ({"pytest.ini": INI.format('-n auto -m "not slow"')}, None, []),
    ({"pytest.ini": INI.format("-n auto --verbosity 1 --log-level INFO")}, None, []),
    ({"pytest.ini": INI.format("-n auto")}, None, ["--log-level", "INFO"]),
    ({"pytest.ini": INI.format("-n auto")}, "--log-level INFO", []),
    ({"pytest.ini": INI.format("")}, "-n auto --log-level INFO", ["tests"]),
]
OTHER: list[tuple[Files, str | None, list[str]]] = [
    ({"pytest.ini": INI.format("")}, None, []),
    ({"pytest.ini": INI.format("-n 4")}, None, []),
    ({"pytest.ini": INI.format("-n auto -n 4")}, None, []),
    ({"pytest.ini": INI.format("-n auto")}, None, ["-n", "4"]),
    ({"pytest.ini": INI.format("-n auto")}, "-n 4", []),
    ({"pytest.ini": INI.format("-n auto")}, None, ["-vn4"]),
    ({"pytest.ini": INI.format("-n auto")}, None, ["-xn0"]),
    ({"pytest.ini": INI.format("-n auto")}, None, ["-vdn4"]),
    ({"pytest.ini": INI.format("-n auto")}, "-qn4", []),
    ({"pytest.ini": INI.format("-n auto -qn4")}, None, []),
    ({"pytest.ini": INI.format("-n auto --maxprocesses=2")}, None, []),
    ({"pytest.ini": INI.format("-n auto")}, "--maxprocesses 2", []),
    ({"pytest.ini": INI.format("-n auto")}, None, ["--maxprocesses=2"]),
    ({"pytest.ini": INI.format("--maxprocesses=2")}, "-n auto", []),
    (
        {"pytest.ini": INI.format("-n auto"), "tests/pytest.ini": INI.format("")},
        None,
        ["tests"],
    ),
    (
        {"pytest.ini": INI.format("-n auto"), "more.txt": "--maxprocesses=2\n"},
        "@more.txt",
        [],
    ),
    (
        {"pytest.ini": INI.format("-n auto @more.txt"), "more.txt": "-n4\n"},
        None,
        [],
    ),
    (
        {"pytest.ini": INI.format("-n 4"), "tests/pytest.ini": INI.format("-n auto")},
        None,
        ["--ignore", "tests"],
    ),
    ({"pytest.ini": INI.format("-n auto")}, "-o addopts=", []),
    (
        {"pytest.ini": INI.format("-n auto"), "other.ini": INI.format("")},
        "-c other.ini",
        [],
    ),
]


def arrange(
    monkeypatch: pytest.MonkeyPatch, folder: Path, files: Files, added: str | None
) -> None:
    (folder / "pytest.ini").unlink()
    (folder / "tests").mkdir()
    (folder / "tests" / "test_one.py").write_text("def test_one():\n    assert True\n")
    (folder / "probe.py").write_text(PROBE)
    for name, text in files.items():
        (folder / name).write_text(text)
    if added is not None:
        monkeypatch.setenv("PYTEST_ADDOPTS", added)


def xdist_counts_by_itself(folder: Path, words: list[str]) -> bool:
    """Whether the real pytest-xdist picks the count of this run itself, with no limit from the project."""
    ran = subprocess.run(
        [sys.executable, "-m", "pytest", "-s", "-p", "probe", *words],
        cwd=folder,
        env={**os.environ, "PYTHONPATH": str(folder)},
        capture_output=True,
        text=True,
        check=False,
    )
    [said] = [line for line in ran.stdout.splitlines() if line.startswith("PROBE")]
    return said == "PROBE True"


@pytest.mark.parametrize(("files", "added", "words"), AUTOMATIC)
def test_an_automatic_count_outside_the_command_gets_the_cap(
    tmp_path: Path,
    plain: pytest.MonkeyPatch,
    files: Files,
    added: str | None,
    words: list[str],
) -> None:
    arrange(plain, tmp_path, files, added)
    assert xdist_counts_by_itself(tmp_path, words)
    command = ["uv", "run", "--no-sync", "pytest", *words]
    started, _, reads = gate_words(plain, tmp_path, 4 * GIB, ("tests", command))
    assert started == [[*command[:4], "--maxprocesses=2", *words]]
    assert reads == 1
    large = gate_words(plain, tmp_path, 16 * GIB, ("tests", command))[0]
    lint = gate_words(plain, tmp_path, 4 * GIB, ("lint", command))[0]
    own = ["env", "A=1", *command[3:]]
    launched = gate_words(plain, tmp_path, 4 * GIB, ("tests", own))[0]
    assert (large, lint, launched) == ([command], [command], [own])
    plain.setenv("PYTEST_XDIST_AUTO_NUM_WORKERS", "4")
    assert gate_words(plain, tmp_path, 4 * GIB, ("tests", command))[0] == [command]


@pytest.mark.parametrize(("files", "added", "words"), OTHER)
def test_a_run_that_no_automatic_count_decides_keeps_the_command(
    tmp_path: Path,
    plain: pytest.MonkeyPatch,
    files: Files,
    added: str | None,
    words: list[str],
) -> None:
    arrange(plain, tmp_path, files, added)
    assert not xdist_counts_by_itself(tmp_path, words)
    command = ["pytest", *words]
    started, _, reads = gate_words(plain, tmp_path, 4 * GIB, ("tests", command))
    assert (started, reads) == ([command], 0)


@pytest.mark.parametrize(
    ("words", "added", "opened"),
    [([], None, 1), (["-n", "4"], None, 0), ([], "-n 4", 0), ([], "-n 'auto", 0)],
)
def test_a_run_with_no_count_in_its_command_opens_its_settings_file_one_time(
    tmp_path: Path,
    plain: pytest.MonkeyPatch,
    words: list[str],
    added: str | None,
    opened: int,
) -> None:
    arrange(plain, tmp_path, {"pytest.ini": INI.format("-p no:cacheprovider")}, added)
    read: list[Path] = []
    table = shard_discovery._pytest_table

    def recorded(path: Path) -> dict[str, object] | None:
        read.append(path)
        return table(path)

    plain.setattr(shard_discovery, "_pytest_table", recorded)
    command = ["pytest", *words]
    started, _, reads = gate_words(plain, tmp_path, 4 * GIB, ("tests", command))
    assert (started, reads, len(read)) == ([command], 0, opened)


def test_an_option_value_too_long_for_a_file_name_is_no_path(
    tmp_path: Path, plain: pytest.MonkeyPatch
) -> None:
    text = "%(message)s" * 60
    none: list[str] = []
    for given, words in (
        ("-n auto", ["--log-format", text]),
        (f"-n auto {text}", none),
    ):
        (tmp_path / "pytest.ini").write_text(INI.format(given))
        command = ["pytest", *words]
        started = gate_words(plain, tmp_path, 4 * GIB, ("tests", command))[0]
        assert started == [["pytest", "--maxprocesses=2", *words]]
