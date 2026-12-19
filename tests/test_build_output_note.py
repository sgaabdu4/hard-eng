"""A failed build gate names an old build output folder that was in its package before the run (#1537)."""

import os
import re
import subprocess
import sys
import threading
import time
from pathlib import Path
from types import ModuleType

import debt
import failed_gates
import gate_times
import process_group
import pytest
import worktree_cleanup
from conftest import SOURCE, commit, configure, gate, git
from gate_config import Gate, Group

FAILING = "raise SystemExit('Cannot find module in styles.css')"
CONDITION = "If the error names no file that you changed"
OUTPUT_NAMES = {"build", ".gradle", "target", ".next"}
NOW = 1_800_000_000.0


def package(root: Path, path: str, *folders: str) -> Path:
    directory = root / path
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "package.json").write_text("{}\n")
    for folder in folders:
        (directory / folder).mkdir(parents=True)
    return directory


def run_build(
    runner: ModuleType,
    path: str,
    code: str = FAILING,
    role: str = "build",
    timeout: float = 60,
) -> bool:
    build: Gate = {
        "name": "build",
        "role": role,
        "command": [sys.executable, "-c", code],
    }
    group: Group = {"path": path, "language": "javascript", "checks": [build]}
    return runner.run_gate(group, build, timeout, threading.Lock(), [group])


StatPath = int | str | bytes | os.PathLike[str] | os.PathLike[bytes]


def count_looks(monkeypatch: pytest.MonkeyPatch, names: set[str]) -> list[str]:
    real_stat, real_listdir = os.stat, os.listdir
    looked: list[str] = []

    def note(call: str, path: StatPath) -> None:
        if not isinstance(path, int) and Path(os.fsdecode(path)).name in names:
            looked.append(f"{call} {os.fsdecode(path)}")

    def counted(
        path: StatPath, *, dir_fd: int | None = None, follow_symlinks: bool = True
    ) -> os.stat_result:
        note("stat", path)
        return real_stat(path, dir_fd=dir_fd, follow_symlinks=follow_symlinks)

    def listed(path: str | os.PathLike[str] = ".") -> list[str]:
        note("listdir", path)
        return real_listdir(path)

    monkeypatch.setattr(os, "stat", counted)
    monkeypatch.setattr(os, "listdir", listed)
    return looked


def rerun_line(out: str) -> str:
    found = re.findall(r"(?m)^Rerun: (.+)$", out)
    assert len(found) == 1, out
    return found[0]


@pytest.mark.parametrize(("path", "prefix"), [("web", "web/"), (".", "")])
def test_a_failed_build_with_an_old_output_folder_names_the_folder(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    path: str,
    prefix: str,
) -> None:
    directory = package(tmp_path, path, ".next/server")
    monkeypatch.setattr(time, "time", lambda: NOW)
    three_days_ago = NOW - 3 * 86400 - 60
    os.utime(directory / ".next", (three_days_ago, three_days_ago))
    looked = count_looks(monkeypatch, OUTPUT_NAMES | {"dev"})
    assert run_build(runner, path) is True
    out = capsys.readouterr().out
    assert out.count(CONDITION) == 1, out
    note = out[out.index(CONDITION) :]
    assert f"`{prefix}.next`" in note
    assert "last changed 3 days ago" in note
    assert f"\n  rm -rf {prefix}.next\n" in note
    assert note.rstrip("\n").endswith(f"\n  {rerun_line(out)}")
    assert "development server" not in note
    folder = directory / ".next"
    assert looked == [f"listdir {folder}", f"stat {folder}"]


def test_the_note_starts_with_its_condition_and_gives_the_remove_command_before_the_rerun_line(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    package(tmp_path, "web", ".next/server")
    assert run_build(runner, "web") is True
    out = capsys.readouterr().out
    assert CONDITION in out, out
    lines = out[out.index(CONDITION) :].rstrip("\n").splitlines()
    assert lines[0].startswith(CONDITION)
    assert "`web/.next`" in lines[0]
    assert "last changed less than a minute ago" in out
    assert lines[-2:] == ["  rm -rf web/.next", f"  {rerun_line(out)}"]


@pytest.mark.parametrize(
    ("inside", "calls"), [("types", ["listdir"]), ("server", ["listdir", "stat"])]
)
def test_a_passing_build_looks_at_one_folder_name(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    inside: str,
    calls: list[str],
) -> None:
    directory = package(tmp_path, "web", f".next/{inside}", "build", "target")
    looked = count_looks(monkeypatch, OUTPUT_NAMES | {"dev", "package.json", inside})
    assert run_build(runner, "web", "pass") is False
    assert looked == [f"{call} {directory / '.next'}" for call in calls]
    assert CONDITION not in capsys.readouterr().out


@pytest.mark.parametrize(
    ("inside", "noted"),
    [((), False), (("types",), False), (("types", "server"), True)],
)
def test_a_folder_that_holds_only_typegen_output_prints_no_note(
    runner: ModuleType,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    inside: tuple[str, ...],
    noted: bool,
) -> None:
    directory = package(tmp_path, "web", ".next")
    for entry in inside:
        (directory / ".next" / entry).mkdir()
    assert run_build(runner, "web") is True
    out = capsys.readouterr().out
    assert "FAIL build" in out
    assert (CONDITION in out) is noted


def test_a_dev_server_folder_inside_asks_to_stop_the_server_first(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    package(tmp_path, "web", ".next/dev")
    assert run_build(runner, "web") is True
    note = capsys.readouterr().out.partition(CONDITION)[2]
    assert "`web/.next/dev`" in note
    assert "Stop that server first" in note


@pytest.mark.parametrize("folders", [(), ("node_modules",)])
def test_a_failed_build_with_no_output_folder_prints_no_note(
    runner: ModuleType,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    folders: tuple[str, ...],
) -> None:
    package(tmp_path, "web", *folders)
    assert run_build(runner, "web") is True
    out = capsys.readouterr().out
    assert "FAIL build" in out
    assert CONDITION not in out


def test_a_passing_build_prints_no_note(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    package(tmp_path, "web", ".next/server")
    assert run_build(runner, "web", "pass") is False
    out = capsys.readouterr().out
    assert "PASS build" in out
    assert CONDITION not in out


def test_a_folder_that_the_failing_build_made_prints_no_note(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    package(tmp_path, "web")
    made = "import os; os.mkdir('.next'); raise SystemExit(1)"
    assert run_build(runner, "web", made) is True
    assert (tmp_path / "web/.next").is_dir()
    assert CONDITION not in capsys.readouterr().out


def test_a_failed_gate_of_another_role_prints_no_note(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    package(tmp_path, "web", ".next/server")
    assert run_build(runner, "web", role="lint") is True
    out = capsys.readouterr().out
    assert "FAIL build" in out
    assert CONDITION not in out


def test_a_build_stopped_at_its_time_limit_prints_no_note(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(gate_times, "GATE_FLOOR_SECONDS", 1)
    package(tmp_path, "web", ".next/server")
    assert run_build(runner, "web", "import time; time.sleep(30)", timeout=1) is True
    assert "web/build" in gate_times.STOPPED_AT_LIMIT
    assert CONDITION not in capsys.readouterr().out


def test_a_stopped_check_prints_no_note() -> None:
    from build_output_note import build_output_note

    build: Gate = {"name": "build", "role": "build", "command": ["bun", "run", "build"]}
    group: Group = {"path": "web", "language": "javascript", "checks": [build]}
    before = [(".next", NOW, False)]
    assert build_output_note(before, (group, build), "web/stop-test", [group])
    process_group.STOPPED.set()
    try:
        note = build_output_note(before, (group, build), "web/stop-test", None)
    finally:
        process_group.STOPPED.clear()
    assert note == ""


FINDINGS = "import pathlib, sys; text = pathlib.Path('findings.txt').read_text(); print(text, end=''); sys.exit(bool(text))"


def test_a_passing_build_that_must_cut_its_debt_record_prints_no_note(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    directory = package(tmp_path, "web")
    build: Gate = {
        "name": "build",
        "role": "build",
        "command": [sys.executable, "-c", FINDINGS],
    }
    group: Group = {"path": "web", "language": "javascript", "checks": [build]}
    (directory / "findings.txt").write_text("src/a.ts:3:1: error old\n")
    runner.RECORDING.set()
    try:
        assert runner.run_gate(group, build, 60, threading.Lock(), [group]) is True
    finally:
        runner.RECORDING.clear()
    assert debt.record(tmp_path, [group], set(runner.FAILED_GATES), debt.OUTPUTS) == 0
    (directory / "findings.txt").write_text("")
    capsys.readouterr()
    assert runner.run_gate(group, build, 60, threading.Lock(), [group]) is True
    plain = capsys.readouterr().out
    assert "recorded lines are fixed" in plain
    (directory / ".next/server").mkdir(parents=True)
    assert runner.run_gate(group, build, 60, threading.Lock(), [group]) is True
    noted = capsys.readouterr().out
    assert CONDITION not in noted
    timeless = re.compile(r"elapsed [0-9.]+s")
    assert timeless.sub("", noted) == timeless.sub("", plain)


def test_the_note_changes_no_result_and_no_other_output(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    directory = package(tmp_path, "web")
    plain_result = run_build(runner, "web")
    plain = capsys.readouterr().out
    (directory / ".next/server").mkdir(parents=True)
    noted_result = run_build(runner, "web")
    noted = capsys.readouterr().out
    assert plain_result is noted_result is True
    assert CONDITION in noted
    without_note = noted.partition(CONDITION)[0]
    timeless = re.compile(r"elapsed [0-9.]+s")
    assert timeless.sub("", without_note) == timeless.sub("", plain)
    assert failed_gates.FAILED_COMMAND_LINE.findall(
        noted
    ) == failed_gates.FAILED_COMMAND_LINE.findall(plain)


CHECK_WITH_SPY = """
import importlib.util, os, sys
from pathlib import Path
hooks, root, base, mode = sys.argv[1:5]
sys.path.insert(0, hooks)
names, looked, real, real_list = {"build", ".gradle", "target", ".next"}, [], os.stat, os.listdir
def counted(target, *args, **options):
    if Path(os.fspath(target)).name in names:
        looked.append(os.fspath(target))
    return real(target, *args, **options)
def listed(target="."):
    if Path(os.fspath(target)).name in names:
        looked.append(os.fspath(target))
    return real_list(target)
os.stat, os.listdir = counted, listed
spec = importlib.util.spec_from_file_location("runner", hooks + "/gate_runner.py")
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)
runner.ROOT = Path(root)
runner.provision_tools = lambda *_: None
code = runner.check(base=base, quick=mode == "quick", verify_plan=False)
print(code, "build_output_note" in sys.modules, len(looked))
"""


def test_a_quick_check_loads_no_note_module_and_reads_no_output_folder(
    runner: ModuleType, tmp_path: Path
) -> None:
    configure(
        tmp_path,
        [
            gate("lint", "pass", role="lint"),
            gate("build", "raise SystemExit(1)", role="build"),
        ],
    )
    (tmp_path / "Cargo.toml").write_text("[package]\n")
    (tmp_path / ".gitignore").write_text("target/\n__pycache__/\n")
    (tmp_path / "app.py").write_text("value = 1\n")
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    base = commit(tmp_path, "Add the project")
    (tmp_path / "app.py").write_text("value = 2\n")
    (tmp_path / "target").mkdir()
    printed = {}
    for mode in ("quick", "full"):
        ran = subprocess.run(
            [
                sys.executable,
                "-c",
                CHECK_WITH_SPY,
                str(SOURCE / ".hooks"),
                str(tmp_path),
                base,
                mode,
            ],
            cwd=tmp_path,
            capture_output=True,
            text=True,
            check=True,
        )
        printed[mode] = ran.stdout
    assert printed["quick"].splitlines()[-1] == "0 False 0", printed["quick"]
    assert "PASS lint" in printed["quick"]
    assert "FAIL build" in printed["full"]
    assert CONDITION not in printed["full"]
    assert printed["full"].splitlines()[-1] == "1 True 0", printed["full"]


@pytest.mark.parametrize(
    ("folder", "manifest", "regenerable"),
    [
        ("node_modules", "package.json", True),
        (".dart_tool", "pubspec.yaml", True),
        ("build", "pubspec.yaml", True),
        ("build", "build.gradle", True),
        ("build", "build.gradle.kts", True),
        (".gradle", "build.gradle", True),
        (".gradle", "build.gradle.kts", True),
        ("target", "Cargo.toml", True),
        ("Pods", "Podfile", True),
        ("vendor", "composer.json", True),
        ("web/.next", "web/package.json", True),
        (".next", "package.json", True),
        (".next", None, False),
        ("dist", "package.json", False),
        ("out", "package.json", False),
    ],
)
def test_ship_cleanup_still_judges_the_same_folders(
    tmp_path: Path, folder: str, manifest: str | None, regenerable: bool
) -> None:
    (tmp_path / folder).mkdir(parents=True)
    if manifest:
        (tmp_path / manifest).write_text("{}\n")
    assert worktree_cleanup.regenerable(tmp_path, f"{folder}/", []) is regenerable
