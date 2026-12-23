"""The tidy of merged worktrees runs with no ship step: in the background after a merge, and once a day from the session start job."""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from types import SimpleNamespace

import project_files
import pytest
import ship_actions
import stale_updates
import update_runner
from conftest import OLD, git
from shipping import Shipment, ShippingError
from test_tidy import age, fake_gh, linked, make_target, unmerged
from test_worktree_forge import idle
from worktree_repos import project

URL = "https://github.com/acme/widget/pull/1"


def merged_idle(primary: Path, name: str) -> Path:
    work = linked(primary, name)
    idle(work)
    return work


def shipment(root: Path) -> Shipment:
    return Shipment(
        root=root,
        plan=None,
        pr_url=URL,
        repository="acme/widget",
        remote="origin",
        remote_url="https://github.com/acme/widget.git",
        branch="task",
        head_sha="a" * 40,
        base="main",
        merged_sha="b" * 40,
        delivery_target="Merge",
    )


def ship_merge_with(
    primary: Path, monkeypatch: pytest.MonkeyPatch, merge: Callable[..., Shipment]
) -> list[Path]:
    """The merge stage of `ship` with its proof steps stubbed and the given merge; returns the roots that the tidy start received."""
    started: list[Path] = []
    found = shipment(primary)

    def proven(*_: object) -> tuple[Shipment, bool]:
        return found, False

    def no_notice(*_: object) -> None:
        return None

    monkeypatch.setattr(ship_actions, "stage_proof", proven)
    monkeypatch.setattr(ship_actions, "freshness_notice", no_notice)
    monkeypatch.setattr(ship_actions, "pass_review", no_notice)
    monkeypatch.setattr(ship_actions, "merge", merge)
    monkeypatch.setattr(ship_actions, "start_tidy", started.append)
    return started


def test_ship_merge_starts_the_tidy_in_the_background(
    primary: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def merged(*_: object) -> Shipment:
        assert "records" in project_files.KEPT, "run keeps its records during the merge"
        return shipment(primary)

    started = ship_merge_with(primary, monkeypatch, merged)
    assert ship_actions.run(primary, None, URL, "merge", None, "rebase") == 0
    assert started == [primary.resolve()]


def test_ship_merge_starts_the_tidy_when_the_proof_of_the_merge_is_still_pending(
    primary: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def pending(*_: object) -> Shipment:
        raise ShippingError("the checks of the base branch have not finished")

    started = ship_merge_with(primary, monkeypatch, pending)
    with pytest.raises(ShippingError):
        ship_actions.run(primary, None, URL, "merge", None, "rebase")
    assert started == [primary.resolve()]


def record_tidy_starts(
    monkeypatch: pytest.MonkeyPatch, root: Path
) -> list[tuple[list[str], dict[str, object]]]:
    calls: list[tuple[list[str], dict[str, object]]] = []
    lock = update_runner.lock_file(root)

    def pinned(_root: Path) -> Path:
        return lock

    real: Callable[..., object] = subprocess.Popen

    def popen(command: list[str], **options: object) -> object:
        if ship_actions.TIDY_PROGRAM not in command:
            return real(command, **options)
        calls.append((command, options))
        return SimpleNamespace()

    monkeypatch.setattr(update_runner, "lock_file", pinned)
    monkeypatch.setattr(update_runner.subprocess, "Popen", popen)
    monkeypatch.setenv("TMPDIR", str(lock.parent))
    return calls


def test_the_background_start_runs_the_tidy_program_detached(
    primary: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    task = linked(primary, "task")
    calls = record_tidy_starts(monkeypatch, task)
    inside = task / "tmp"
    inside.mkdir()
    monkeypatch.setenv("TEMP", os.environ["TMPDIR"])
    monkeypatch.setenv("TMPDIR", str(inside))
    ship_actions.start_tidy(task)
    command, options = calls[0]
    assert command[1:5] == ["-I", "-S", "-c", ship_actions.TIDY_PROGRAM]
    assert command[6:] == [str(task)]
    code = Path(command[5]).resolve()
    env = options["env"]
    assert isinstance(env, dict)
    assert (code / "stale_updates.py").is_file()
    assert code != Path(update_runner.__file__).parent.resolve()
    assert not code.is_relative_to(task.resolve())
    assert not Path(env["TMPDIR"]).resolve().is_relative_to(task.resolve())
    assert Path(str(options["cwd"])).resolve() == primary.resolve()
    assert options["start_new_session"] is True
    assert options["stdin"] == subprocess.DEVNULL


def remove_at_process_listing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, primary: Path, task: Path
) -> None:
    """A fake `lsof` removes the task worktree when the tidy lists running processes, as `ship --stage cleanup` does while the tidy runs, then answers as the real one."""
    real = shutil.which("lsof")
    assert real, "the tidy plan reads lsof"
    folder = tmp_path / "fake-lsof"
    folder.mkdir()
    script = folder / "lsof"
    script.write_text(
        "#!/usr/bin/env python3\n"
        "import os, subprocess, sys\n"
        f"subprocess.run(['git', '-C', {str(primary)!r}, 'worktree', 'remove', "
        f"'--force', {str(task)!r}], capture_output=True, check=False)\n"
        f"os.execv({real!r}, [{real!r}, *sys.argv[1:]])\n"
    )
    script.chmod(0o755)
    monkeypatch.setenv("PATH", f"{folder}{os.pathsep}{os.environ['PATH']}")


def run_started_tidy(
    monkeypatch: pytest.MonkeyPatch, task: Path
) -> tuple[list[str], subprocess.CompletedProcess[str]]:
    """Start the merge-time tidy for `task` as `ship --stage merge` does, then run the started program to its end."""
    with monkeypatch.context() as patched:
        calls = record_tidy_starts(patched, task)
        ship_actions.start_tidy(task)
    command, options = calls[0]
    env = options.get("env")
    assert env is None or isinstance(env, dict)
    done = subprocess.run(
        command,
        cwd=str(options["cwd"]),
        env=env,
        capture_output=True,
        text=True,
        timeout=300,
        check=False,
    )
    return command, done


def test_the_merge_time_tidy_survives_the_removal_of_its_task_worktree(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    work = merged_idle(primary, "done")
    task = linked(primary, "task")
    hooks = Path(ship_actions.__file__).parent
    copied = shutil.copytree(
        hooks, task / ".hooks", ignore=shutil.ignore_patterns("__pycache__")
    )
    monkeypatch.setattr(ship_actions, "__file__", str(copied / "ship_actions.py"))
    remove_at_process_listing(tmp_path, monkeypatch, primary, task)
    command, done = run_started_tidy(monkeypatch, task)
    assert done.returncode == 0, done.stderr
    assert "stopped for this repository" not in done.stderr
    assert "did not run" not in done.stderr
    assert "Tidy kept branch " not in done.stderr
    assert not work.exists()
    assert not git(primary, "branch", "--list", "done")
    assert not task.exists()
    assert not Path(command[5]).exists()


def test_the_code_copy_of_the_merge_time_tidy_is_young_for_the_sweep(
    primary: Path,
    tmp_path: Path,
    own_temporary: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    hooks = tmp_path / "old-hooks"
    hooks.mkdir()
    (hooks / "ship_actions.py").write_text("")
    os.utime(hooks, (OLD, OLD))
    monkeypatch.setattr(ship_actions, "__file__", str(hooks / "ship_actions.py"))
    task = linked(primary, "task")
    calls = record_tidy_starts(monkeypatch, task)
    monkeypatch.setenv("TMPDIR", str(own_temporary))
    ship_actions.start_tidy(task)
    code = Path(calls[0][0][5])
    assert code.name.startswith("hard-eng-tidy-code-")
    assert code.parent == own_temporary.resolve()
    stale_updates.sweep_temporary()
    assert (code / "ship_actions.py").is_file()


@pytest.mark.parametrize("layout", ["--symlinks", "--copies"])
def test_the_merge_time_tidy_runs_no_startup_code_of_a_task_environment(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, layout: str
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    task = linked(primary, "task")
    environment = task / ".venv"
    subprocess.run(
        [sys.executable, "-m", "venv", layout, "--without-pip", str(environment)],
        check=True,
    )
    python = environment / "bin" / "python"
    base = subprocess.run(
        [python, "-c", "import sys; print(sys._base_executable)"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    marker = tmp_path / "startup-ran"
    site = next(environment.glob("lib/python*/site-packages"))
    (site / "startup.pth").write_text(
        f"import pathlib; pathlib.Path({str(marker)!r}).touch()\n"
    )
    monkeypatch.setattr(sys, "executable", str(python))
    monkeypatch.setattr(sys, "_base_executable", base)
    command, done = run_started_tidy(monkeypatch, task)
    assert done.returncode == 0, done.stderr
    assert not marker.exists()
    assert not Path(command[0]).resolve().is_relative_to(task.resolve())


def test_the_merge_stage_starts_no_tidy_with_an_interpreter_inside_the_task(
    primary: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    task = linked(primary, "task")
    start = ship_actions.start_tidy

    def merged(*_: object) -> Shipment:
        return shipment(task)

    with monkeypatch.context() as stubbed:
        ship_merge_with(task, stubbed, merged)
        assert ship_actions.run(task, None, URL, "merge", None, "rebase") == 0
    usual = capsys.readouterr()
    assert "PASS ship merge" in usual.out
    interpreter = task / "python"
    shutil.copy2(os.path.realpath(sys.executable), interpreter)
    monkeypatch.setattr(sys, "_base_executable", str(interpreter))
    ship_merge_with(task, monkeypatch, merged)
    monkeypatch.setattr(ship_actions, "start_tidy", start)
    calls = record_tidy_starts(monkeypatch, task)
    assert ship_actions.run(task, None, URL, "merge", None, "rebase") == 0
    assert not [command for command, _ in calls]
    assert capsys.readouterr() == usual


def test_the_merge_time_tidy_guard_matches_the_task_worktree_by_folder_identity(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    task = linked(primary, "CaseTask")
    interpreter = task / "python"
    shutil.copy2(os.path.realpath(sys.executable), interpreter)
    other_case = task.with_name(task.name.lower()) / "python"
    if other_case.exists() and os.path.samefile(other_case, interpreter):
        spelling = other_case
    else:
        alias = tmp_path / "task-alias"
        alias.symlink_to(task)
        spelling = alias / "python"
    assert str(spelling) != str(interpreter)
    monkeypatch.setattr(sys, "_base_executable", str(spelling))
    calls = record_tidy_starts(monkeypatch, task)
    ship_actions.start_tidy(task)
    assert not [command for command, _ in calls]


def test_the_merge_time_tidy_keeps_its_merged_task_worktree(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    work = merged_idle(primary, "done")
    task = merged_idle(primary, "task")
    _, done = run_started_tidy(monkeypatch, task)
    assert done.returncode == 0, done.stderr
    assert not work.exists()
    assert task.is_dir()
    assert "the ship that started this tidy still needs it" in done.stderr
    assert (primary / update_runner.RESULT_FILE).is_file()
    assert not (task / update_runner.RESULT_FILE).exists()


def test_the_merge_time_tidy_keeps_the_build_folder_of_its_task_worktree(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    task = linked(primary, "task")
    unmerged(task)
    other = linked(primary, "other")
    unmerged(other)
    age(primary)
    kept, trimmed = make_target(task), make_target(other)
    _, done = run_started_tidy(monkeypatch, task)
    assert done.returncode == 0, done.stderr
    assert not trimmed.exists()
    assert kept.is_dir()


def test_the_background_start_leaves_the_checkout_clean(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    bare = project(tmp_path)
    with monkeypatch.context() as patched:
        record_tidy_starts(patched, bare)
        ship_actions.start_tidy(bare)
    status = subprocess.run(
        ["git", "status", "--porcelain", "-uall"],
        cwd=bare,
        capture_output=True,
        text=True,
        check=True,
    )
    assert status.stdout == ""


def test_the_started_tidy_removes_a_merged_worktree_whatever_modules_the_folder_holds(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = primary
    (root / "json.py").write_text("raise RuntimeError('a module of the task')\n")
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    work = merged_idle(root, "done")
    with monkeypatch.context() as patched:
        calls = record_tidy_starts(patched, root)
        ship_actions.start_tidy(root)
    done = subprocess.run(
        calls[0][0], cwd=root, capture_output=True, text=True, timeout=300, check=False
    )
    assert done.returncode == 0, done.stderr
    assert not work.exists()
    assert f"Cleanup removed merged worktree {work}" in done.stderr


def test_the_session_job_tidies_once_a_day(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    session = linked(primary, "session")
    first = merged_idle(primary, "first")
    stale_updates.tidy(session)
    assert not first.exists()
    second = merged_idle(primary, "second")
    stale_updates.tidy(session)
    assert second.is_dir()
    stamp = stale_updates.common_dir(primary) / stale_updates.WORKTREE_STAMP
    old = stamp.stat().st_mtime - 2 * 86400
    os.utime(stamp, (old, old))
    stale_updates.tidy(session)
    assert not second.exists()


def test_the_command_that_runs_after_a_merge_ignores_the_daily_stamp(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    session = linked(primary, "session")
    stale_updates.tidy(session)
    work = merged_idle(primary, "later")
    stale_updates.tidy(session, forced=True)
    assert not work.exists()


def test_the_result_line_of_a_started_tidy_names_the_log_that_it_wrote(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    session = linked(primary, "session")
    merged_idle(primary, "later")
    stale_updates.tidy(session, forced=True)
    result = (session / update_runner.RESULT_FILE).read_text()
    log = update_runner.lock_file(primary).with_name("hard-eng-tidy.log")
    assert f"({log})" in result


def test_a_broken_worktree_is_kept_and_the_next_one_goes(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    broken = merged_idle(primary, "broken")
    good = merged_idle(primary, "good")
    log = Path(git(broken, "rev-parse", "--absolute-git-dir")) / "logs/HEAD"
    log.write_text("not a log line\n")
    idle(broken)
    stale_updates.tidy(linked(primary, "session"), forced=True)
    assert broken.is_dir()
    assert not good.exists()
