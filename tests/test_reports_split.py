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


@pytest.mark.parametrize("base", ["0" * 40, "missing-base"])
def test_a_base_the_diff_cannot_read_still_prints_every_finding(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], base: str
) -> None:
    """A zero base counts the whole tree as added; a base that names no commit prints the findings as they are."""
    root = tmp_path / "repo"
    init(root)
    source = root / "app/a.py"
    source.parent.mkdir()
    source.write_text("x = 1\n")
    commit(root, "base")
    report = tmp_path / "semgrep.json"
    report.write_text(json.dumps({"results": [result(1)]}))
    gate = {"name": "security", "command": []}
    with keeping("references"):
        KEPT["references"][("freshness base",)] = (root, base)
        print_findings("semgrep", gate, report, root)
    shown = capsys.readouterr().out.splitlines()
    assert shown[0] == "security: app/a.py:1 rule finding 1"
    counted = "security: on lines this change adds: 1; elsewhere: 0"
    assert shown[1:] == ([counted] if base == "0" * 40 else [])


def test_a_nested_gate_that_prints_root_paths_counts_its_own_lines(
    tmp_path: Path,
) -> None:
    """jscpd prints paths from the repository root even for a nested package's gate."""
    from debt_rules import ordered_findings

    root = tmp_path / "repo"
    init(root)
    source = root / "shop/src/a.py"
    source.parent.mkdir(parents=True)
    source.write_text("x = 1\n")
    base = commit(root, "base")
    source.write_text("x = 1\ny = 2\n")
    lines = ["shop/src/b.py:1-2 copies shop/src/a.py:1-2"]
    with keeping("references"):
        KEPT["references"][("freshness base",)] = (root, base)
        shown = ordered_findings(lines, root / "shop", from_root=True)
    assert shown[-1] == "on lines this change adds: 1; elsewhere: 0"


def test_a_nested_gate_path_never_matches_the_same_path_at_the_root(
    tmp_path: Path,
) -> None:
    """Semgrep prints paths from the gate folder; the root's own `src/index.ts` is another file."""
    from debt_rules import ordered_findings

    root = tmp_path / "repo"
    init(root)
    for name in ("src/index.ts", "shop/src/index.ts"):
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text("a\n")
    base = commit(root, "base")
    (root / "src/index.ts").write_text("b\n")
    with keeping("references"):
        KEPT["references"][("freshness base",)] = (root, base)
        shown = ordered_findings(["src/index.ts:1 rule"], root / "shop")
    assert shown[-1] == "on lines this change adds: 0; elsewhere: 1"


@pytest.mark.parametrize(
    "options",
    [
        ["--threshold", "0"],
        ["--threshold", "0", "--output", "fixtures"],
        ["--threshold", "0", "--ignore", "fixtures"],
    ],
)
def test_a_nested_jscpd_gate_with_options_first_counts_its_own_lines(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], options: list[str]
) -> None:
    """The reader names each copy from the root also when options come before the gate's target; an option value is never read as a target, so a mirrored fixtures folder makes no second name."""
    root = tmp_path / "repo"
    init(root)
    report = root / "shop/coverage/jscpd/jscpd-report.json"
    gate = {
        "name": "duplicates",
        "command": ["jscpd", *options, "."],
        "report": {"type": "jscpd", "path": "coverage/jscpd/jscpd-report.json"},
    }
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [{"path": "shop", "checks": [gate]}], "shared": []})
    )
    for name in ("shop/a.ts", "shop/b.ts", "shop/fixtures/a.ts", "shop/fixtures/b.ts"):
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text("x\n")
    base = commit(root, "base")
    (root / "shop/a.ts").write_text("x\ny\nz\n")
    report.parent.mkdir(parents=True)
    copy = {"name": "a.ts", "start": 2, "end": 3}
    other = {"name": "b.ts", "start": 1, "end": 1}
    report.write_text(
        json.dumps({"duplicates": [{"firstFile": copy, "secondFile": other}]})
    )
    with keeping("references"):
        KEPT["references"][("freshness base",)] = (root, base)
        print_findings("jscpd", gate, report, root / "shop")
    shown = capsys.readouterr().out.splitlines()
    assert shown == [
        "duplicates: copied code shop/a.ts:2-3 shop/b.ts:1-1",
        "duplicates: on lines this change adds: 1; elsewhere: 0",
    ]
