"""`hook-work` counts the Stop, pre-push and session work in a plain clone and in a linked worktree."""

from pathlib import Path

import pytest
from test_hook_work import case_repository, hooks_repository, run_command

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
