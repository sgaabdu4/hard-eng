"""HE-SEND-LIMIT: a bulk change of live rows goes through `live-change`, which fails and prints the undo when a row outside the list changed."""

import json
import shlex
import subprocess
import sys
from pathlib import Path

import pytest
from conftest import SOURCE
from live_change import live_change

ROWS = [
    {"$id": "a", "status": "open"},
    {"$id": "b", "status": "open"},
    {"$id": "c", "status": "open"},
]
EDIT = """
import json, sys
rows = json.load(open("table.json"))
for row in rows:
    if row["$id"] in sys.argv[1:]:
        row["status"] = "closed"
json.dump(rows, open("table.json", "w"))
if "fail" in sys.argv:
    sys.exit(3)
"""


@pytest.fixture
def table(tmp_path: Path) -> Path:
    (tmp_path / "table.json").write_text(json.dumps(ROWS))
    (tmp_path / "edit.py").write_text(EDIT)
    (tmp_path / "ids.txt").write_text("# rows to close\na\nb\n")
    return tmp_path


def snapshot() -> str:
    return f"{shlex.quote(sys.executable)} -c 'print(open(\"table.json\").read())'"


def edit(*ids: str) -> str:
    return " ".join([shlex.quote(sys.executable), "edit.py", *ids])


def test_a_change_of_only_the_listed_rows_passes(
    table: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert (
        live_change(table, table / "ids.txt", snapshot(), edit("a", "b"), yes=True) == 0
    )
    assert "Passed: only listed rows changed." in capsys.readouterr().out


def test_a_change_that_touches_a_row_outside_the_list_fails_and_prints_the_undo(
    table: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert (
        live_change(table, table / "ids.txt", snapshot(), edit("a", "b", "c"), yes=True)
        == 1
    )
    out = capsys.readouterr().out
    assert "Failed: rows outside the list changed: c" in out
    assert '{"id": "c", "before": {"$id": "c", "status": "open"}}' in out


def test_the_dry_run_changes_no_row(
    table: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert (
        live_change(
            table, table / "ids.txt", snapshot(), edit("a", "b", "c"), yes=False
        )
        == 0
    )
    assert json.loads((table / "table.json").read_text()) == ROWS
    assert "Apply command, not run" in capsys.readouterr().out


def test_the_command_line_refuses_a_listed_row_that_the_snapshot_lacks(
    table: Path,
) -> None:
    (table / "ids.txt").write_text("a\nz\n")
    done = subprocess.run(
        [
            sys.executable,
            str(SOURCE / ".hooks/hard-eng.py"),
            "live-change",
            "--ids",
            "ids.txt",
            "--snapshot",
            snapshot(),
            "--apply",
            edit("a"),
            "--yes",
        ],
        cwd=table,
        capture_output=True,
        text=True,
        check=False,
    )
    assert done.returncode == 1
    assert "listed rows not in the snapshot: z" in done.stdout + done.stderr
    assert json.loads((table / "table.json").read_text()) == ROWS


def test_an_apply_command_that_fails_after_a_change_still_prints_the_undo(
    table: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert (
        live_change(table, table / "ids.txt", snapshot(), edit("a", "fail"), yes=True)
        == 1
    )
    out = capsys.readouterr().out
    assert "Failed: the apply command failed" in out
    assert '{"id": "a", "before": {"$id": "a", "status": "open"}}' in out


def test_a_second_snapshot_that_fails_points_to_the_before_rows(
    table: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    script = table / "apply.py"
    script.write_text(
        "import os, subprocess, sys\n"
        "subprocess.run([sys.executable, 'edit.py', 'a'], check=True)\n"
        "os.remove('table.json')\n"
    )
    assert (
        live_change(
            table,
            table / "ids.txt",
            snapshot(),
            f"{shlex.quote(sys.executable)} apply.py",
            yes=True,
        )
        == 1
    )
    out = capsys.readouterr().out
    assert "Failed: the second snapshot failed" in out
    assert "before.json" in out
