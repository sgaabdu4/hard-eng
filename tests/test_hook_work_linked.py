"""`hook-work` counts the Stop, pre-push and session work in a plain clone and in a linked worktree."""

from pathlib import Path

import pytest
from conftest import init
from test_hook_work import (
    case_repository,
    hooks_repository,
    run_command,
    write_hooks,
)

import hook_work

CHECKED = "if {negate}os.path.isfile(Path.cwd() / '.git'):\n        {then}"
START = "subprocess.run(['git', '--version'], capture_output=True)"


def added_start_verdict(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], entry: str, negate: str
) -> str:
    """The counts verdict for a head that starts a process in one form of checkout only."""
    source, base, head = hooks_repository(
        tmp_path,
        CHECKED.format(negate=negate, then=START),
        base_body=CHECKED.format(negate=negate, then="pass"),
    )
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", entry
    )
    start = f"{entry}: counts head <= base: "
    said = next(line for line in lines if line.startswith(start))
    return said.removeprefix(start).split(";")[0]


@pytest.mark.parametrize("entry", ["session", "stop", "pre-push"])
def test_work_that_only_a_linked_worktree_does_is_counted(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], entry: str
) -> None:
    assert added_start_verdict(tmp_path, capsys, entry, "") == "no"


def test_work_that_only_a_plain_clone_does_still_fails(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert added_start_verdict(tmp_path, capsys, "session", "not ") == "no"


def test_the_common_git_folder_of_a_linked_worktree_is_named_as_the_clone(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    read = (
        "open(Path(Path('.git').read_text().split()[1]).parents[1] / 'config').close()"
    )
    more = f"{read}\n        open('marker.txt').close()"
    source, base, head = hooks_repository(
        tmp_path,
        CHECKED.format(negate="", then=more),
        base_body=CHECKED.format(negate="", then=read),
    )
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    assert any("'marker.txt': base 0, head 1" in line for line in lines), lines
    assert not [line for line in lines if "-case/.git" in line]


# Runs of head in the linked worktree that do the extra step: all, or the unmeasured one and the first two counted.
STEPPED = """if os.path.isfile(Path.cwd() / '.git'):
        with open({log!r}, "a") as out:
            out.write("x")
        seen = Path({log!r} + Path.cwd().name)
        with open(seen, "a") as out:
            out.write("x")
        if seen.stat().st_size <= {steps} and "-head-case" in os.getcwd():
            {step}"""
CALLS = """for _ in range(300):
                len("x")"""


def stepped_run(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    steps: int,
    step: str = CALLS,
) -> tuple[str, int]:
    """The session verdict and the hook starts in linked worktrees, for two equal trees."""
    log = tmp_path / "linked-starts"
    body = STEPPED.format(log=str(log), steps=steps, step=step)
    source, base, head = hooks_repository(tmp_path, body, base_body=body)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    said = next(line for line in lines if line.startswith("session: counts head"))
    return said, len(log.read_text())


def test_a_step_that_two_linked_runs_show_on_one_side_is_counted_again(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    said, _ = stepped_run(tmp_path, capsys, 3)
    assert "counts head <= base: yes" in said


def test_a_true_rise_in_linked_calls_still_fails_after_more_runs(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    said, starts = stepped_run(tmp_path, capsys, 1000)
    assert "counts head <= base: no" in said
    assert "more work in a linked worktree" in said
    assert starts == 3 * (1 + 2) + 3 * (1 + 5)


def test_linked_calls_that_fit_make_no_extra_run(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    # These small runs differ by 7 calls under load, which would rightly count again.
    monkeypatch.setattr(hook_work, "CALL_SHARE", 100)
    said, starts = stepped_run(tmp_path, capsys, 0)
    assert "counts head <= base: yes" in said
    assert starts == 3 * (1 + 2)


def test_a_linked_process_start_that_two_runs_show_is_not_counted_again(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    said, starts = stepped_run(tmp_path, capsys, 3, START)
    assert "counts head <= base: no" in said
    assert starts == 3 * (1 + 2)


# In a linked worktree head reads a process's `stat`, a sampler read, where base reads its `status`.
SAMPLED = """import gate_memory

    name = "status"
    if os.path.isfile(Path.cwd() / ".git") and "-head-case" in os.getcwd():
        name = "stat"
    gate_memory.resident_by_session(name)"""
SAMPLER = """import os


def read_one(path):
    open(path).close()


def resident_by_session(name):
    read_one(f"/proc/{os.getpid()}/stat")
    read_one(f"/proc/{os.getpid()}/{name}")
"""


def sampled_lines(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], body: str
) -> list[str]:
    """The session lines for two equal trees whose hook runs the sampler."""
    source = tmp_path / "hooks-repository"
    init(source)
    (source / ".hooks").mkdir()
    (source / ".hooks/gate_memory.py").write_text(SAMPLER)
    base = write_hooks(source, "base", body)
    head = write_hooks(source, "head", body)
    return run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )


def test_more_sampler_reads_in_a_linked_worktree_alone_are_shown_and_named(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lines = sampled_lines(tmp_path, capsys, SAMPLED)
    assert any(line.startswith("session-linked: exit codes") for line in lines), lines
    said = next(line for line in lines if line.startswith("session: counts head"))
    assert "counts head <= base: no" in said
    assert "more work in a linked worktree; sampler reads per scan" in said


# Head reads the sampler's `stat` in one form of checkout and starts one more process in the other.
CROSSED = """import gate_memory

    head = "-head-case" in os.getcwd()
    sampled = os.path.isfile(Path.cwd() / ".git") == {linked}
    gate_memory.resident_by_session("stat" if head and sampled else "status")
    if head and not sampled:
        subprocess.run(["git", "--version"], capture_output=True)"""


@pytest.mark.parametrize("linked", [False, True], ids=["start", "sampler"])
def test_a_failure_of_the_plain_clone_hides_no_other_failure_of_a_linked_worktree(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], linked: bool
) -> None:
    """The plain clone says `no` for its sampler reads or its process start, and the linked worktree alone has the other one."""
    lines = sampled_lines(tmp_path, capsys, CROSSED.format(linked=linked))
    assert any(line.startswith("session-linked: exit codes") for line in lines), lines
    said = next(line for line in lines if line.startswith("session: counts head"))
    assert "counts head <= base: no" in said
    assert "more work in a linked worktree" in said


def test_sampler_reads_that_two_linked_runs_show_are_counted_again(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    step = STEPPED.format(log=str(tmp_path / "seen"), steps=3, step='name = "stat"')
    body = f"""import gate_memory

    name = "status"
    {step}
    gate_memory.resident_by_session(name)"""
    lines = sampled_lines(tmp_path, capsys, body)
    said = next(line for line in lines if line.startswith("session: counts head"))
    assert "counts head <= base: yes" in said
