"""The seal folder of a test process: named for its owner, removed by the next run when a signal killed the owner, and one tool folder for the workers of a run."""

import json
import os
import re
import signal
import subprocess
import sys
import time
from pathlib import Path
from types import SimpleNamespace
from typing import cast

import conftest
import pytest

TESTS = Path(__file__).resolve().parent
WAIT = """
import json, os, time
from pathlib import Path
import conftest


def test_wait():
    Path(os.environ["REPORT"]).write_text(json.dumps({"seal": str(conftest.SEAL)}))
    time.sleep(120)
"""
PASS = "def test_pass():\n    pass\n"
RETENTION = ("-o", "tmp_path_retention_policy=failed")
BASE = """
import json, os, time
from pathlib import Path


def test_base(tmp_path_factory):
    report = Path(os.environ["REPORT"])
    row = {"run": os.environ["RUN"], "base": str(tmp_path_factory.getbasetemp())}
    with report.open("a") as rows:
        rows.write(json.dumps(row) + "\\n")
    deadline = time.monotonic() + 90
    while len(report.read_text().splitlines()) < 2 and time.monotonic() < deadline:
        time.sleep(0.1)
    assert os.environ["RUN"] != "fails"
"""
CACHE = """
import json, os
import conftest


def test_report_cache():
    with open(os.environ["REPORT"], "a") as report:
        row = {"cache": os.environ.get("BUN_INSTALL_CACHE_DIR", ""), "seal": str(conftest.SEAL)}
        report.write(json.dumps(row) + "\\n")
"""
SHARE = """
import json, os, time
import conftest
import text_readers


def test_build_one_reader():
    def build(staging):
        with open(os.environ["BUILDS"], "a") as builds:
            builds.write("x")
        time.sleep(1)
        (staging / "reader.exe").write_text("ok")

    text_readers.reader_folder("dart", [b"key"], build)
    with open(os.environ["REPORT"], "a") as report:
        row = {"pid": os.getpid(), "tools": str(conftest.session_tool_folder()), "seal": str(conftest.SEAL)}
        report.write(json.dumps(row) + "\\n")
"""


def start(tmp_path: Path, body: str, *arguments: str) -> subprocess.Popen[str]:
    """A real pytest run of one test file, with its own temporary folder and the suite's conftest, in its own process group so that a kill reaches its workers."""
    test = tmp_path / "test_child.py"
    test.write_text(body)
    temporary = tmp_path / "temporary"
    temporary.mkdir(exist_ok=True)
    environment = {
        name: value
        for name, value in os.environ.items()
        if not name.startswith(("PYTEST_", "HARD_ENG_TEST_", "BUN_INSTALL_CACHE_DIR"))
    }
    environment |= {
        "TMPDIR": str(temporary),
        "PYTHONPATH": str(TESTS),
        "REPORT": str(tmp_path / "report"),
        "BUILDS": str(tmp_path / "builds"),
    }
    return subprocess.Popen(
        [
            sys.executable,
            "-m",
            "pytest",
            "-q",
            "-p",
            "no:cacheprovider",
            "-p",
            "conftest",
            *arguments,
            str(test),
        ],
        cwd=tmp_path,
        env=environment,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        start_new_session=True,
    )


def seal_folders(tmp_path: Path) -> list[Path]:
    return sorted((tmp_path / "temporary").glob("hard-eng-seal-*"))


def test_a_test_reads_no_target_branch_from_the_ci_run_around_it(
    tmp_path: Path,
) -> None:
    names = (
        "GITHUB_BASE_REF",
        "GITHUB_HEAD_REF",
        "GITHUB_REF",
        "GITHUB_REF_NAME",
        "GITLAB_CI",
        "CI_MERGE_REQUEST_IID",
        "CI_MERGE_REQUEST_TARGET_BRANCH_NAME",
        "CI_COMMIT_BRANCH",
        "GITHUB_REPOSITORY",
    )
    listed = "import os, sys, conftest\nprint(*(n for n in sys.argv[1:] if os.environ.get(n) is not None))"
    child = subprocess.run(
        [sys.executable, "-c", listed, *names],
        env={
            **os.environ,
            **dict.fromkeys(names, "main"),
            "TMPDIR": str(tmp_path),
            "PYTHONPATH": str(TESTS),
        },
        capture_output=True,
        text=True,
        check=False,
        timeout=120,
    )
    assert child.returncode == 0, child.stderr
    assert child.stdout.split() == []


def test_a_seal_folder_name_carries_the_owner_process_id() -> None:
    assert re.fullmatch(
        rf"hard-eng-seal-{os.getpid()}-[a-z0-9_]{{8}}", conftest.SEAL.name
    )


def test_a_killed_run_leaves_its_seal_folder_and_the_next_run_removes_it(
    tmp_path: Path,
) -> None:
    first = start(tmp_path, WAIT)
    report = tmp_path / "report"
    try:
        deadline = time.monotonic() + 90
        while not (report.exists() and report.read_text()):
            assert first.poll() is None, first.communicate()[0]
            assert time.monotonic() < deadline, "the child run never began its test"
            time.sleep(0.1)
    finally:
        os.killpg(first.pid, signal.SIGKILL)
        first.wait()
    seal = Path(json.loads(report.read_text())["seal"])
    assert seal.is_dir()
    assert seal_folders(tmp_path) == [seal]

    second = start(tmp_path, PASS)
    output, _ = second.communicate(timeout=120)
    assert second.returncode == 0, output
    assert seal_folders(tmp_path) == []


def base_rows(tmp_path: Path) -> list[dict[str, str]]:
    report = tmp_path / "report"
    return [json.loads(line) for line in report.read_text().splitlines()]


def test_two_runs_without_a_base_folder_each_get_their_own_and_remove_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """#1403: each test waits until both runs are in their tests, so the two runs overlap."""
    monkeypatch.setenv("RUN", "passes")
    first = start(tmp_path, BASE, *RETENTION)
    deadline = time.monotonic() + 90
    while not ((tmp_path / "report").exists() and base_rows(tmp_path)):
        assert first.poll() is None, first.communicate()[0]
        assert time.monotonic() < deadline, "the first run never began its test"
        time.sleep(0.1)
    monkeypatch.setenv("RUN", "fails")
    second = start(tmp_path, BASE, *RETENTION)
    outputs = [run.communicate(timeout=240)[0] for run in (first, second)]
    assert [first.returncode, second.returncode] == [0, 1], outputs
    bases = {row["run"]: Path(row["base"]) for row in base_rows(tmp_path)}
    assert not bases["passes"].is_relative_to(bases["fails"]), bases
    assert not bases["fails"].is_relative_to(bases["passes"]), bases
    assert [base for base in bases.values() if base.exists()] == []

    given = tmp_path / "given"
    monkeypatch.setenv("RUN", "given")
    third = start(tmp_path, BASE, f"--basetemp={given}")
    output, _ = third.communicate(timeout=240)
    assert third.returncode == 0, output
    assert Path(base_rows(tmp_path)[-1]["base"]) == given.resolve()


def test_a_worker_or_a_caller_keeps_its_base_folder_and_a_plain_run_gets_one(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    def chosen(basetemp: str | None, *, worker: bool) -> str | None:
        monkeypatch.setattr(conftest, "IN_WORKER", worker)
        config = SimpleNamespace(option=SimpleNamespace(basetemp=basetemp))
        conftest.pytest_configure(cast("pytest.Config", config))
        return config.option.basetemp

    assert chosen("given", worker=False) == "given"
    assert chosen(None, worker=True) is None
    assert chosen(None, worker=False) == str(conftest.SEAL / "t")


def test_the_sweep_keeps_a_live_owners_folder_an_old_name_a_link_and_a_file(
    tmp_path: Path,
) -> None:
    ended = subprocess.Popen([sys.executable, "-c", "pass"])
    ended.wait()
    dead = ended.pid
    folders = {
        "removed": tmp_path / f"hard-eng-seal-{dead}-abcd1234",
        "alive": tmp_path / f"hard-eng-seal-{os.getpid()}-abcd1234",
        "old": tmp_path / "hard-eng-seal-abcd1234",
        "other": tmp_path / f"hard-eng-gate-{dead}-abcd1234",
        "longer": tmp_path / f"hard-eng-seal-{dead}-abcd1234-more",
    }
    for folder in folders.values():
        folder.mkdir()
    kept_by_link = tmp_path / "linked-target"
    kept_by_link.mkdir()
    link = tmp_path / f"hard-eng-seal-{dead}-efgh5678"
    link.symlink_to(kept_by_link, target_is_directory=True)
    file = tmp_path / f"hard-eng-seal-{dead}-ijkl9012"
    file.write_text("not a folder")

    conftest.remove_dead_seals(tmp_path)

    assert not folders["removed"].exists()
    assert all(path.exists() for name, path in folders.items() if name != "removed")
    assert link.is_symlink()
    assert kept_by_link.is_dir()
    assert file.is_file()


def test_test_runs_share_one_download_cache_outside_their_seal(tmp_path: Path) -> None:
    for _ in range(2):
        run = start(tmp_path, CACHE)
        output, _ = run.communicate(timeout=120)
        assert run.returncode == 0, output
    rows = [json.loads(line) for line in (tmp_path / "report").read_text().splitlines()]
    caches = {row["cache"] for row in rows}
    assert len({row["seal"] for row in rows}) == 2
    assert len(caches) == 1, rows
    cache = Path(caches.pop())
    assert cache.parent == tmp_path / "temporary", rows
    assert not conftest.DEAD_SEAL.fullmatch(cache.name)
    assert not any(Path(row["seal"]) in cache.parents for row in rows)


def test_the_workers_of_one_run_share_one_tool_folder(tmp_path: Path) -> None:
    run = start(tmp_path, SHARE, "-n", "2", "--dist", "each")
    output, _ = run.communicate(timeout=240)
    assert run.returncode == 0, output
    rows = [json.loads(line) for line in (tmp_path / "report").read_text().splitlines()]
    assert len({row["pid"] for row in rows}) == 2
    assert len({row["tools"] for row in rows}) == 1
    tools = Path(rows[0]["tools"])
    assert not any(Path(row["seal"]) in tools.parents for row in rows)
    assert (tmp_path / "builds").read_text() == "x"
    assert seal_folders(tmp_path) == []
