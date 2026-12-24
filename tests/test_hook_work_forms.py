"""The new lines of `hook-work` when the base counts come from a stored record, and in a linked worktree."""

import json
from pathlib import Path

import pytest
from test_hook_work import (
    case_repository,
    hooks_repository,
    quiet_calls,
    run_command,
    write_hooks,
)

STORED = "  base and control counts: stored by an earlier run"
LINKED_RISE = """def step():
        len('')

    runs = Path(os.environ['TMPDIR']) / ('runs-' + Path.cwd().name)
    with runs.open('a') as out:
        out.write('.')
    for _ in range(40 * (runs.stat().st_size % 2)):
        step()
    if os.path.isfile(Path.cwd() / '.git'):
        for _ in range({rise}):
            abs(0)"""


def session_lines(
    capsys: pytest.CaptureFixture[str], source: Path, case: Path, base: str, head: str
) -> list[str]:
    return run_command(capsys, source, case, base, head, "--entry", "session")


def steady(lines: list[str]) -> list[str]:
    return [
        line
        for line in lines
        if line.startswith(("session: steady", "  session steady", "  session-linked"))
    ]


def records(source: Path) -> list[Path]:
    return sorted((source / ".git/hard-eng/hook-work").glob("*.json"))


def test_a_stored_base_gives_the_steady_line_its_calls(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    quiet_calls(monkeypatch)
    source, base, head = hooks_repository(tmp_path)
    case = case_repository(tmp_path)
    first = session_lines(capsys, source, case, base, head)
    again = session_lines(capsys, source, case, base, head)
    assert STORED not in first
    assert STORED in again
    assert steady(again) == ["session: steady calls head <= base: yes (net +0)"]


def test_a_record_without_calls_by_function_is_counted_again(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    quiet_calls(monkeypatch)
    source, base, head = hooks_repository(tmp_path)
    case = case_repository(tmp_path)
    session_lines(capsys, source, case, base, head)
    for record in records(source):
        held = json.loads(record.read_text())
        del held["functions"]
        record.write_text(json.dumps(held))
    assert STORED not in session_lines(capsys, source, case, base, head)


def test_a_steady_rise_over_a_stored_base_counts_base_again_and_reads_no(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    quiet_calls(monkeypatch)
    source, base, head = hooks_repository(tmp_path, "abs(0)", base_body="abs(0)")
    case = case_repository(tmp_path)
    session_lines(capsys, source, case, base, head)
    more = write_hooks(source, "head", "abs(0)\n    abs(0)")
    lines = session_lines(capsys, source, case, base, more)
    assert STORED not in lines
    assert "session: steady calls head <= base: no (net +1)" in lines, lines


def test_a_steady_rise_that_only_a_linked_worktree_does_reads_no(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(
        tmp_path,
        LINKED_RISE.format(rise=5),
        base_body=LINKED_RISE.format(rise=0),
    )
    lines = session_lines(capsys, source, case_repository(tmp_path), base, head)
    assert "session: steady calls head <= base: no (net +5)" in lines, lines
    row = "  session-linked steady .hooks/fakework.py:work -> abs: base 0/0/0/0/0 head 5/5/5/5/5"
    assert row in lines, lines


def test_a_changed_function_that_only_a_linked_worktree_reaches_is_timed(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    body = "if os.path.isfile(Path.cwd() / '.git'):\n        import extra\n        extra.run()"
    source = hooks_repository(tmp_path)[0]
    (source / ".hooks/extra.py").write_text("def run():\n    return 1\n")
    base = write_hooks(source, "base", body)
    (source / ".hooks/extra.py").write_text("def run():\n    return 2\n")
    head = write_hooks(source, "head", body)
    lines = session_lines(capsys, source, case_repository(tmp_path), base, head)
    assert any(
        line.startswith("  session changed .hooks/extra.py:run: base worst ")
        for line in lines
    ), lines
