"""#1042: a failed report gate lists the findings on the change's own lines first, then the rest, with both counts."""

import json
from pathlib import Path

import pytest
from conftest import commit, init
from project_files import KEPT, keeping
from reports import print_findings


def result(line: int) -> dict[str, object]:
    return {
        "check_id": "rule",
        "path": "app/a.py",
        "start": {"line": line},
        "extra": {"message": f"finding {line}"},
    }


def test_a_failed_report_gate_lists_the_changes_own_findings_first(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = tmp_path / "repo"
    init(root)
    source = root / "app/a.py"
    source.parent.mkdir()
    source.write_text("".join(f"x{n} = {n}\n" for n in range(1, 6)))
    base = commit(root, "base")
    source.write_text(source.read_text() + "x6 = 6\n")
    report = tmp_path / "semgrep.json"
    report.write_text(json.dumps({"results": [result(2), result(6), result(3)]}))
    with keeping("references"):
        KEPT["references"][("freshness base",)] = (root, base)
        lines = print_findings(
            "semgrep", {"name": "security", "command": []}, report, root
        )
    shown = capsys.readouterr().out.splitlines()
    assert len(lines) == 3
    assert shown == [
        "security: app/a.py:6 rule finding 6",
        "security: app/a.py:2 rule finding 2",
        "security: app/a.py:3 rule finding 3",
        "security: on lines this change adds: 1; elsewhere: 2",
    ]
