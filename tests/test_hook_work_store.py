"""A rerun of `hook-work` on the same base counts only the head; a doubt counts the base again."""

import json
import re
import sys
from collections.abc import Callable
from pathlib import Path

import pytest
import tool_setup
from conftest import commit, git
from test_hook_work import (
    OPTIONS,
    case_repository,
    command_line,
    hooks_repository,
    quiet_calls,
    run_command,
    verdicts,
    write_hooks,
)

import hook_work
import hook_work_case

STORED = "stored by an earlier run"
DROPPED = "stored counts not used: "
EQUAL = re.compile(
    r"^(\S+): equal code: no measure needed \(installed tree [0-9a-f]{12}\); counts head <= base: yes$"
)
ELAPSED = re.compile(r"^  session: elapsed [0-9.]+ s(, expected ([0-9.]+) s)?$")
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
        quiet_calls(monkeypatch)
        # Other tests put tools in the shared folder at the same time, which rightly makes a new record.
        versions = hook_work_case.tool_versions()
        monkeypatch.setattr(hook_work_case, "tool_versions", lambda: versions)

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
    assert any(STORED in line for line in again), again
    assert again_base < first_base
    assert not any(STORED in line or DROPPED in line for line in first)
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
    [why] = [line for line in lines if DROPPED in line]
    assert "head has more " in why and "process starts (1, stored base 0" in why


@pytest.mark.parametrize(
    ("step", "busy", "added", "moved"),
    [
        ("len('x')", 20000, 10000, "calls of base moved from "),
        ("open({times!r}).close()", 40, 5, "file opens of base moved from "),
    ],
    ids=["calls", "file opens"],
)
def test_a_stored_base_that_this_machine_no_longer_counts_is_counted_again(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    step: str,
    busy: int,
    added: int,
    moved: str,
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
    assert any(DROPPED in line and moved in line for line in lines), lines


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
        def other_setup(*words: str) -> list[str]:
            run = [sys.executable, "-c", OTHER_CHECKOUT, revision]
            return [*run, *setup(*words)]

        monkeypatch.setattr(tool_setup, "yaml_python", other_setup)
        words = ["--source", str(runs.source), "--base", runs.base, "--head", runs.head]
        entries = ["--entry", "session", "--entry", "guard"]
        assert hook_work.main([*words, *OPTIONS, *entries]) == 0
        return capsys.readouterr().out.splitlines()

    first = run_as("a" * 40)
    again = run_as("b" * 40)
    assert not any(STORED in line for line in first)
    assert sum(STORED in line for line in again) == 2, again


def test_a_head_with_the_installed_tree_of_base_is_not_measured(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    log = tmp_path / "fake.log"
    monkeypatch.setenv("FAKE_LOG", str(log))
    source, base, _ = hooks_repository(tmp_path)
    git(source, "reset", "-q", "--hard", base)
    (source / "hook_work.py").write_text("# the tool of head\n")
    head = commit(source, "a change outside the installed folders")
    words = ["--source", str(source), "--case", str(case_repository(tmp_path))]
    words += ["--base", base, "--head", head, *OPTIONS]
    assert hook_work.main([*words, "--entry", "session", "--entry", "guard"]) == 0
    lines = capsys.readouterr().out.splitlines()
    assert [m[1] for line in lines if (m := EQUAL.match(line))] == ["session", "guard"]
    timed = [line for line in lines if re.search(r"elapsed \d+\.\d s", line)]
    assert len(timed) == 2
    assert not log.exists()


def add_file(root: Path) -> None:
    (root / ".hooks/added.py").write_text("")


def change_bytes(root: Path) -> None:
    with (root / ".hooks/gate_runner.py").open("a") as runner:
        runner.write("\n")


def change_mode(root: Path) -> None:
    (root / ".hooks/gate_runner.py").chmod(0o755)


def retarget_link(root: Path) -> None:
    (root / ".agents/link.py").unlink()
    (root / ".agents/link.py").symlink_to("../.hooks/polling.py")


def file_for_link(root: Path) -> None:
    (root / ".agents/link.py").unlink()
    (root / ".agents/link.py").write_text("../.hooks/gate_runner.py")


@pytest.mark.parametrize(
    "change", [add_file, change_bytes, change_mode, retarget_link, file_for_link]
)
def test_a_head_whose_installed_tree_differs_is_measured(
    change: Callable[[Path], None],
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    source, _, _ = hooks_repository(tmp_path)
    (source / ".agents").mkdir()
    (source / ".agents/link.py").symlink_to("../.hooks/gate_runner.py")
    base = commit(source, "a link")
    change(source)
    head = commit(source, "one difference")
    case = case_repository(tmp_path)
    lines = run_command(capsys, source, case, base, head, "--entry", "guard")
    assert verdicts(lines)["guard"][0] == "yes", lines
    assert not any(EQUAL.match(line) for line in lines)
    assert any(line.startswith("guard: exit codes") for line in lines)


def test_each_entry_prints_its_time_and_the_time_of_the_stored_record(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    runs = Repeated(tmp_path, capsys, monkeypatch)

    def times() -> list[str | None]:
        return [m[2] for line in runs.run()[2] if (m := ELAPSED.match(line))]

    assert times() == [None]
    [record] = [p for p in runs.records() if "seconds" in json.loads(p.read_text())]
    stored = json.loads(record.read_text())
    record.write_text(json.dumps({**stored, "seconds": 1234.5}))
    assert times() == ["1234.5"]
    old = json.loads(record.read_text())
    del old["seconds"]
    record.write_text(json.dumps(old))
    assert times() == [None]
    assert "seconds" in json.loads(record.read_text())


@pytest.mark.parametrize(
    "seconds", ["9" * 401, "NaN", "Infinity", "-5", "true", '"soon"', "null"]
)
def test_a_damaged_stored_time_gives_no_expected_time(
    tmp_path: Path, seconds: str
) -> None:
    record = tmp_path / "record.json"
    record.write_text(f'{{"seconds": {seconds}}}')
    assert hook_work_case.stored_seconds(record) is None
