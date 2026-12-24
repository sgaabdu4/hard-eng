"""A rerun of `hook-work` on the same base counts only the head; a doubt counts the base again."""

import json
import sys
from pathlib import Path

import pytest
import tool_setup
from conftest import commit, git
from test_hook_work import (
    OPTIONS,
    case_repository,
    command_line,
    hooks_repository,
    run_command,
    verdicts,
    write_hooks,
)

import hook_work

STORED = "stored by an earlier run"
OTHER_CHECKOUT = """
import json, subprocess, sys
from pathlib import Path

revision, *setup = sys.argv[1:]
subprocess.run(setup, check=True)
marker = Path(".hooks/hard-eng-source.json")
marker.write_text(json.dumps({**json.loads(marker.read_text()), "revision": revision}))
with open(".hooks/polling.py", "a") as hook:
    hook.write(f"revision = {revision!r}\\n")
subprocess.run(["git", "commit", "-qa", "--amend", "--no-edit"], check=True)
"""


class Repeated:
    """Runs of the session entry on one base, each with the hook runs that it logged."""

    def __init__(
        self,
        tmp_path: Path,
        capsys: pytest.CaptureFixture[str],
        monkeypatch: pytest.MonkeyPatch,
    ) -> None:
        self.source, self.base, self.head = hooks_repository(tmp_path)
        self.case = case_repository(tmp_path)
        self.capsys = capsys
        self.log = tmp_path / "fake.log"
        monkeypatch.setenv("FAKE_LOG", str(self.log))
        # These small runs differ by 7 calls under load, which would rightly count base again.
        monkeypatch.setattr(hook_work, "CALL_SHARE", 100, raising=False)

    def run(self, *words: str) -> tuple[int, str, list[str]]:
        """The hook runs of base, the counts verdict and the output of one run."""
        self.log.unlink(missing_ok=True)
        lines = run_command(
            self.capsys,
            self.source,
            self.case,
            self.base,
            self.head,
            "--entry",
            "session",
            *words,
        )
        ran = self.log.read_text().splitlines()
        base = sum(
            line.startswith("base ") and "control" not in line.split("cwd=")[1]
            for line in ran
        )
        return base, verdicts(lines)["session"][0], lines

    def records(self) -> list[Path]:
        return sorted((self.source / ".git/hard-eng/hook-work").glob("*.json"))


def test_a_rerun_on_the_same_base_counts_only_the_head(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    runs = Repeated(tmp_path, capsys, monkeypatch)
    first_base, first_verdict, first = runs.run()
    again_base, again_verdict, again = runs.run()
    assert (first_verdict, again_verdict) == ("yes", "yes")
    assert again_base < first_base
    assert any(STORED in line for line in again)
    assert not any(STORED in line for line in first)
    assert hook_work.main(command_line(runs.source, runs.case, "no-such", runs.head))


def test_a_new_base_commit_with_an_equal_tree_uses_the_stored_record(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    runs = Repeated(tmp_path, capsys, monkeypatch)
    full = runs.run()[0]
    words = ("commit-tree", f"{runs.base}^{{tree}}", "-p", runs.head, "-m", "rebased")
    runs.base = git(runs.source, *words)
    again, _, lines = runs.run()
    assert again < full
    assert any(STORED in line for line in lines)


def test_a_changed_part_of_the_key_or_a_damaged_record_counts_base_again(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    runs = Repeated(tmp_path, capsys, monkeypatch)
    full = runs.run()[0]
    again = runs.run()[0]
    assert again < full
    assert runs.run("--count-runs", "3")[0] > again
    (runs.case / "marker.txt").write_text("three\n")
    commit(runs.case, "three")
    assert runs.run()[0] == full
    monkeypatch.setenv("HARD_ENG_SOMETHING", "on")
    assert runs.run()[0] == full
    for record in runs.records():
        record.write_text(json.dumps({"runs": "damaged"}))
    assert runs.run()[0] == full
    assert runs.run()[0] < full


def test_a_head_with_more_work_counts_base_again_and_is_refused(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    runs = Repeated(tmp_path, capsys, monkeypatch)
    full = runs.run()[0]
    runs.head = write_hooks(
        runs.source, "head", "subprocess.run(['git', '--version'], capture_output=True)"
    )
    again, verdict, lines = runs.run()
    assert (again, verdict) == (full, "no")
    assert not any(STORED in line for line in lines)


@pytest.mark.parametrize(
    ("step", "busy", "added"),
    [("len('x')", 20000, 10000), ("open({times!r}).close()", 40, 5)],
    ids=["calls", "file opens"],
)
def test_a_stored_base_that_this_machine_no_longer_counts_is_counted_again(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    step: str,
    busy: int,
    added: int,
) -> None:
    runs = Repeated(tmp_path, capsys, monkeypatch)
    times = tmp_path / "times"
    step = step.format(times=str(times))
    body = f"for _ in range(int(Path({str(times)!r}).read_text())):\n        {step}"
    more = f"{body}\n    for _ in range({added}):\n        {step}"
    times.write_text(str(busy))
    runs.base = write_hooks(runs.source, "base", body)
    runs.head = write_hooks(runs.source, "head", body)
    full = runs.run()[0]
    times.write_text("0")
    runs.head = write_hooks(runs.source, "head", more)
    again, verdict, lines = runs.run()
    assert (again, verdict) == (full, "no")
    assert not any(STORED in line for line in lines)


def test_a_setting_that_no_hook_gets_keeps_the_stored_record(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    runs = Repeated(tmp_path, capsys, monkeypatch)
    full = runs.run()[0]
    for name in ("GIT_PAGER", "HARD_ENG_GATE_STORE", "NO_PROXY", "HTTPS_PROXY"):
        monkeypatch.setenv(name, "changed")
    assert runs.run()[0] < full


def test_two_commits_of_this_tool_share_the_record_of_the_standard_case(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    runs = Repeated(tmp_path, capsys, monkeypatch)
    setup = tool_setup.yaml_python

    def run_as(revision: str) -> list[str]:
        monkeypatch.setattr(
            tool_setup,
            "yaml_python",
            lambda *words: [
                sys.executable,
                "-c",
                OTHER_CHECKOUT,
                revision,
                *setup(*words),
            ],
        )
        words = ["--source", str(runs.source), "--base", runs.base, "--head", runs.head]
        entries = ["--entry", "session", "--entry", "guard"]
        assert hook_work.main([*words, *OPTIONS, *entries]) == 0
        return capsys.readouterr().out.splitlines()

    first = run_as("a" * 40)
    again = run_as("b" * 40)
    assert not any(STORED in line for line in first)
    assert sum(STORED in line for line in again) == 2
