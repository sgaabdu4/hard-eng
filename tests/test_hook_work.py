"""`hook-work` counts what a hook entry does on a base tree and a head tree, then times it beside a control."""

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import hook_work
import pytest
from conftest import SOURCE, commit, git, init

FAKE_WORK = """
import os
import re
import subprocess
import threading
from pathlib import Path

VERSION = "{version}"


def work():
    {body}


def note(root):
    log = os.environ.get("FAKE_LOG")
    if log:
        with open(log, "a") as out:
            out.write(f"{{VERSION}} {{Path(__file__).resolve().parents[1].name}} {{Path(root).name}}\\n")


def check(root):
    note(root)
    work()
    Path(root, "wrote.txt").write_text("x")
    if Path(root) != Path(root).resolve():
        return 3
    return {exit_code} if Path(root, "marker.txt").is_file() else 2
"""
FAKE_EVENTS = """import json
import sys


def handle_event(root, event, agent):
    json.load(sys.stdin)
    import fakework

    fakework.work()
    return 0
"""
FAKE_DISPATCHER = """import os
import sys
from pathlib import Path

if os.environ.get("FAKE_DISPATCH_LOG"):
    with open(os.environ["FAKE_DISPATCH_LOG"], "a") as out:
        out.write(" ".join(sys.argv[1:]) + "\\n")
if sys.argv[1:2] in (["session"], ["stop"]):
    from agent_hooks import handle_event

    raise SystemExit(
        handle_event(Path(__file__).resolve().parents[1], sys.argv[1], sys.argv[2])
    )
from gate_runner import run

run()
"""
FAKE_RUNNER = """import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def run():
    import fakework

    if sys.argv[1:2] == ["pre-push"]:
        for line in sys.stdin:
            assert len(line.split()) == 4, line
        fakework.work()
        raise SystemExit(0)
    raise SystemExit(fakework.check(ROOT))
"""
FAKE_GUARD = """import json
import sys

json.load(sys.stdin)
import fakework

fakework.work()
"""
ADDED_WORK = {
    "call": "len('x')",
    "import": "import colorsys",
    "open": "open(__file__).close()",
    "process": "subprocess.run(['git', '--version'], capture_output=True)",
    "regex": "re.compile('unique[0-9]+')",
}
COUNT_ROW = re.compile(
    r"^\s+(\w[\w ]*?)\s+(\d+)\s+(\d+)\s+(\d+)\s+(\d+)\s*$", re.MULTILINE
)
VERDICT = re.compile(
    r"^(\w[\w-]*): counts head <= base: (yes|no); CPU difference inside the control band: (yes|no)$"
)
OPTIONS = ("--samples", "2", "--runs", "1", "--count-runs", "2")


def write_hooks(
    root: Path, version: str, body: str = "pass", exit_code: int = 0
) -> str:
    hooks = root / ".hooks"
    hooks.mkdir(exist_ok=True)
    (hooks / "fakework.py").write_text(
        FAKE_WORK.format(version=version, body=body, exit_code=exit_code)
    )
    (hooks / "hard-eng.py").write_text(FAKE_DISPATCHER)
    (hooks / "gate_runner.py").write_text(FAKE_RUNNER)
    (hooks / "agent_hooks.py").write_text(FAKE_EVENTS)
    (hooks / "polling.py").write_text(FAKE_GUARD)
    return commit(root, version)


def hooks_repository(
    tmp_path: Path, body: str = "pass", exit_code: int = 0
) -> tuple[Path, str, str]:
    root = tmp_path / "hooks-repository"
    init(root)
    base = write_hooks(root, "base")
    head = write_hooks(root, "head", body, exit_code)
    return root, base, head


def case_repository(tmp_path: Path) -> Path:
    root = tmp_path / "case-repository"
    init(root)
    (root / "readme.txt").write_text("one\n")
    commit(root, "one")
    (root / "marker.txt").write_text("two\n")
    commit(root, "two")
    return root


def run_command(
    capsys: pytest.CaptureFixture[str],
    source: Path,
    case: Path,
    base: str,
    head: str,
    *words: str,
) -> list[str]:
    code = hook_work.main(
        [
            "--source",
            str(source),
            "--case",
            str(case),
            "--base",
            base,
            "--head",
            head,
            "--case-base",
            "HEAD~1",
            *OPTIONS,
            *words,
        ]
    )
    assert code == 0
    return capsys.readouterr().out.splitlines()


def verdicts(lines: list[str]) -> dict[str, tuple[str, str]]:
    found = {}
    for line in lines:
        if matched := VERDICT.match(line):
            found[matched.group(1)] = (matched.group(2), matched.group(3))
    return found


def count_table(lines: list[str]) -> dict[str, list[int]]:
    return {
        match.group(1).strip(): [int(match.group(index)) for index in range(2, 6)]
        for match in COUNT_ROW.finditer("\n".join(lines))
    }


def test_a_tree_against_its_own_copy_does_no_more_work(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, _ = hooks_repository(tmp_path)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, base, "--entry", "session"
    )
    assert verdicts(lines)["session"][0] == "yes", lines


@pytest.mark.parametrize("kind", sorted(ADDED_WORK))
def test_each_kind_of_added_work_flips_the_verdict(
    kind: str, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path, ADDED_WORK[kind])
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    assert verdicts(lines)["session"][0] == "no", lines


def test_a_module_file_added_to_the_hooks_folder_adds_no_call(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, _ = hooks_repository(tmp_path)
    (source / ".hooks/spare_one.py").write_text("")
    (source / ".hooks/spare_two.py").write_text("")
    head = commit(source, "two more modules")
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    base_calls, head_calls = count_table(lines)["calls"][:2]
    assert head_calls == base_calls, lines
    assert verdicts(lines)["session"][0] == "yes", lines


def test_work_in_a_worker_thread_is_counted(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    body = "threading.Thread(target=lambda: [len('x') for _ in range(300)]).start()"
    source, base, head = hooks_repository(tmp_path, body)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    base_calls, head_calls = count_table(lines)["calls"][:2]
    assert head_calls - base_calls >= 300, lines


def test_a_head_that_exits_differently_gets_no_verdict(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path, exit_code=1)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "stop"
    )
    assert verdicts(lines) == {}
    assert any(
        line == "stop: no verdict, the exit codes differ (base 0, head 1, control 0)"
        for line in lines
    ), lines


def test_the_case_repository_is_left_as_it_was(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path)
    case = case_repository(tmp_path)

    def snapshot() -> list[tuple[str, int]]:
        return sorted((str(path), path.stat().st_mtime_ns) for path in case.rglob("*"))

    before = snapshot()
    run_command(capsys, source, case, base, head, "--entry", "stop")
    assert snapshot() == before
    assert git(case, "status", "--porcelain") == ""


def test_hook_code_comes_from_the_ref_and_the_root_from_the_case(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    log = tmp_path / "fake.log"
    monkeypatch.setenv("FAKE_LOG", str(log))
    source, base, head = hooks_repository(tmp_path)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "stop"
    )
    versions = {line.split()[0] for line in log.read_text().splitlines()}
    assert versions == {"base", "head"}
    for line in log.read_text().splitlines():
        _, tree, root = line.split()
        assert tree.endswith("-tree") and root.endswith("-case"), line
    assert verdicts(lines)["stop"][0] == "yes", lines


def test_the_case_clone_path_holds_no_link(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    linked = tmp_path / "linked-temp"
    (tmp_path / "real-temp").mkdir()
    linked.symlink_to(tmp_path / "real-temp")
    monkeypatch.setenv("TMPDIR", str(linked))
    monkeypatch.setattr(tempfile, "tempdir", None)
    source, base, head = hooks_repository(tmp_path)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "stop"
    )
    assert "stop: exit codes base 0 head 0 control 0" in lines, lines


@pytest.mark.parametrize(
    ("entry", "arguments"),
    [("stop", "check --quick --base"), ("pre-push", "pre-push")],
)
def test_the_stop_and_pre_push_entries_run_through_the_dispatcher_script(
    entry: str,
    arguments: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    log = tmp_path / "dispatch.log"
    monkeypatch.setenv("FAKE_DISPATCH_LOG", str(log))
    source, base, head = hooks_repository(tmp_path)
    run_command(capsys, source, case_repository(tmp_path), base, head, "--entry", entry)
    lines = log.read_text().splitlines()
    assert lines and all(line.startswith(arguments) for line in lines), lines


def test_a_crash_of_the_entry_shows_its_traceback(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path, "import no_such_module")
    code = hook_work.main(
        [
            "--source",
            str(source),
            "--case",
            str(case_repository(tmp_path)),
            "--base",
            base,
            "--head",
            head,
            "--case-base",
            "HEAD~1",
            *OPTIONS,
            "--entry",
            "session",
        ]
    )
    assert code == 1
    assert "no_such_module" in capsys.readouterr().err


def test_uncommitted_hook_edits_are_not_measured(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, _, head = hooks_repository(tmp_path)
    write_hooks_file = source / ".hooks/fakework.py"
    write_hooks_file.write_text(
        write_hooks_file.read_text().replace("    pass", "    open(__file__).close()")
    )
    lines = run_command(
        capsys, source, case_repository(tmp_path), head, head, "--entry", "session"
    )
    assert verdicts(lines)["session"][0] == "yes", lines


@pytest.mark.parametrize("entry", ["stop", "pre-push", "session", "guard"])
def test_every_entry_runs_on_both_sides_with_the_same_exit_code(
    entry: str, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", entry
    )
    assert verdicts(lines)[entry][0] == "yes", lines
    assert f"{entry}: exit codes base 0 head 0 control 0" in lines


@pytest.mark.parametrize(
    ("bases", "heads", "controls", "inside"),
    [
        ([10.0], [9.0], [10.2], True),
        ([10.0], [11.5], [11.9], True),
        ([10.0], [12.0], [11.9], False),
        ([10.0, 10.4], [10.1, 10.6], [10.2, 9.9], True),
        ([10.0, 10.4], [12.0, 12.3], [10.2, 9.9], False),
    ],
)
def test_the_cpu_difference_is_inside_the_band_of_two_copies_of_the_base(
    bases: list[float], heads: list[float], controls: list[float], inside: bool
) -> None:
    assert hook_work.inside_band(bases, heads, controls) is inside


def test_the_output_is_counts_then_cpu_then_one_verdict_line_per_entry(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path)
    lines = run_command(
        capsys,
        source,
        case_repository(tmp_path),
        base,
        head,
        "--entry",
        "session",
        "--entry",
        "stop",
    )
    first_count = next(
        i for i, line in enumerate(lines) if line.strip().startswith("calls")
    )
    first_cpu = next(i for i, line in enumerate(lines) if line.startswith("CPU"))
    first_verdict = next(i for i, line in enumerate(lines) if VERDICT.match(line))
    assert first_count < first_cpu < first_verdict
    assert [line.split(":")[0] for line in lines if VERDICT.match(line)] == [
        "session",
        "stop",
    ]
    assert all(VERDICT.match(line) for line in lines[first_verdict:] if line)


@pytest.mark.parametrize("event", ["session", "stop"])
def test_session_and_stop_load_no_hook_work_module(event: str) -> None:
    script = SOURCE / ".hooks/hard-eng.py"
    code = (
        "import runpy, sys\n"
        f"sys.argv = [{str(script)!r}, {event!r}, 'claude']\n"
        f"try:\n    runpy.run_path({str(script)!r}, run_name='__main__')\n"
        "except SystemExit:\n    pass\n"
        "print('hook_work' in sys.modules)\n"
    )
    result = subprocess.run(
        [sys.executable, "-c", code],
        input="[]",
        capture_output=True,
        text=True,
        check=True,
        env={**os.environ, "PYTHONPATH": str(SOURCE / ".hooks")},
    )
    assert result.stdout.splitlines()[-1] == "False", result.stdout


def test_the_dispatcher_runs_the_command() -> None:
    result = subprocess.run(
        [sys.executable, str(SOURCE / ".hooks/hard-eng.py"), "hook-work", "--help"],
        capture_output=True,
        text=True,
        check=True,
    )
    assert "--entry" in result.stdout
