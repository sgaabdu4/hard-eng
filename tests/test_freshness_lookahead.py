"""A failing freshness check repairs every pin that today's cutoff already reaches, so the next move of the merge base uncovers none of them; the gate and the bump name the same steps, and a cached registry table hides no stale row."""

import os
import re
from datetime import datetime
from functools import partial
from pathlib import Path

import freshness
import gate_runner
import pytest
import tool_setup
from conftest import commit
from dependency_bump import due_repairs, repair_commands
from freshness import validate_freshness
from gate_config import Gate, Group
from project_files import keeping
from test_dependency_bump import FIXTURES as BUN_REPORTS
from test_freshness import Registry, fixture, moment
from test_freshness_cutoff import RECORDS, dated_base, named

UV_GATE: Gate = {
    "name": "freshness",
    "role": "freshness",
    "command": ["uv", "tree", "--frozen", "--outdated", "--all-groups", "--depth", "1"],
    "report": {"type": "freshness", "path": "coverage/freshness.txt", "stdout": True},
}
BUN_GATE: Gate = {
    "name": "freshness",
    "role": "freshness",
    "command": ["bun", "outdated", "--minimum-release-age=172800"],
    "report": {"type": "freshness", "path": "coverage/freshness.txt", "stdout": True},
}
BEHIND_AT_BASE_AND_TODAY = (
    "demo v0.1.0\n"
    "├── httpx v0.27.0 (latest: v0.28.1)\n"
    "└── pytest v8.3.4 (group: dev) (latest: v9.1.1)\n"
)


def gate_commands(
    root: Path, report: str, base: str, now: datetime, monkeypatch: pytest.MonkeyPatch
) -> list[str] | None:
    path = root / "freshness.report"
    path.write_text(report)
    with keeping("references"):
        named(root, base, monkeypatch)
        with pytest.raises(ValueError) as failure:
            validate_freshness(path, UV_GATE, Registry(RECORDS), now, directory=root)
    return repair_commands(str(failure.value))


def skip_provision(_root: Path, _groups: list[Group], _timeout: float) -> None:
    return None


def stub_tool(
    root: Path, monkeypatch: pytest.MonkeyPatch, name: str, body: str
) -> None:
    tool = root / "bin" / name
    tool.parent.mkdir(exist_ok=True)
    tool.write_text(f"#!/bin/sh\n{body}\n")
    tool.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tool.parent}:{os.environ['PATH']}")
    monkeypatch.setattr(gate_runner, "ROOT", root)
    monkeypatch.setattr(tool_setup, "provision_tools", skip_provision)


@pytest.mark.parametrize(
    ("now", "expected"),
    [
        (
            "2026-12-11T00:00:00+00:00",
            ["uv add 'httpx>=0.28.1'", "uv add --group dev 'pytest>=9.1.1'"],
        ),
        ("2024-12-09T12:00:00+00:00", ["uv add 'httpx>=0.28.1'"]),
    ],
)
def test_a_failing_gate_moves_every_pin_that_todays_cutoff_reaches_and_no_younger_one(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, now: str, expected: list[str]
) -> None:
    base = dated_base(tmp_path, monkeypatch)
    (tmp_path / "pyproject.toml").write_text('[project]\nname = "demo"\n')
    commands = gate_commands(
        tmp_path, BEHIND_AT_BASE_AND_TODAY, base, moment(now), monkeypatch
    )
    assert commands == expected


def test_the_gate_and_the_bump_name_the_same_repair_commands(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = dated_base(tmp_path, monkeypatch)
    (tmp_path / "pyproject.toml").write_text('[project]\nname = "demo"\n')
    today = moment("2026-12-11T00:00:00+00:00")
    report = tmp_path / "tree.txt"
    report.write_text(fixture("uv-tree.txt"))
    stub_tool(tmp_path, monkeypatch, "uv", f'case "$1" in tree) cat {report};; esac')
    monkeypatch.setattr(
        freshness,
        "validate_freshness",
        partial(validate_freshness, fetch=Registry(RECORDS), now=today),
    )
    groups: list[Group] = [{"path": ".", "checks": [UV_GATE]}]
    repairs, manual = due_repairs(tmp_path, groups)
    assert manual == []
    gate = gate_commands(tmp_path, fixture("uv-tree.txt"), base, today, monkeypatch)
    assert gate == [command for _, command in repairs]


def test_a_row_that_the_package_manager_cache_hides_is_still_found(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stale, fresh = BUN_REPORTS / "bun-outdated.txt", BUN_REPORTS / "bun-up-to-date.txt"
    stub_tool(
        tmp_path,
        monkeypatch,
        "bun",
        f'case "$*" in outdated*--no-cache*) cat {stale};; outdated*) cat {fresh};; esac',
    )
    repairs, manual = due_repairs(tmp_path, [{"path": ".", "checks": [BUN_GATE]}])
    assert manual == []
    assert [command for _, command in repairs] == [
        "bun update --latest --minimum-release-age=172800 --ignore-scripts is-odd left-pad"
    ]


def test_a_later_merge_base_flags_none_of_the_moved_pins(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = dated_base(tmp_path, monkeypatch)
    (tmp_path / "pyproject.toml").write_text('[project]\nname = "demo"\n')
    first = moment("2026-12-11T00:00:00+00:00")
    commands = gate_commands(tmp_path, fixture("uv-tree.txt"), base, first, monkeypatch)
    moved = dict(re.findall(r"'([a-z]+)>=([^']+)'", " ".join(commands or [])))
    with monkeypatch.context() as dated:
        dated.setenv("GIT_COMMITTER_DATE", "2026-12-12T12:00:00Z")
        dated.setenv("GIT_AUTHOR_DATE", "2026-12-12T12:00:00Z")
        later = commit(tmp_path, "merged repair")
    path = tmp_path / "freshness.report"
    path.write_text(
        "demo v0.1.0\n"
        f"├── httpx v{moved['httpx']} (latest: v0.28.1)\n"
        f"└── pytest v{moved['pytest']} (group: dev) (latest: v9.1.1)\n"
    )
    with keeping("references"):
        named(tmp_path, later, monkeypatch)
        validate_freshness(
            path,
            UV_GATE,
            Registry(RECORDS),
            moment("2026-12-13T00:00:00+00:00"),
            directory=tmp_path,
        )


UV_LOCK = (
    '[[package]]\nname = "httpx"\nversion = "<httpx>"\n\n'
    '[[package]]\nname = "pytest"\nversion = "8.3.4"\n'
)


@pytest.mark.parametrize(("base_httpx", "here"), [("0.26.0", True), ("0.27.0", False)])
def test_a_base_pin_due_only_by_todays_cutoff_goes_with_the_failing_pins(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, base_httpx: str, here: bool
) -> None:
    (tmp_path / "uv.lock").write_text(UV_LOCK.replace("<httpx>", base_httpx))
    base = dated_base(tmp_path, monkeypatch)
    (tmp_path / "uv.lock").write_text(UV_LOCK.replace("<httpx>", "0.27.0"))
    (tmp_path / "pyproject.toml").write_text('[project]\nname = "demo"\n')
    path = tmp_path / "freshness.report"
    path.write_text(BEHIND_AT_BASE_AND_TODAY)
    with keeping("references"):
        named(tmp_path, base, monkeypatch)
        with pytest.raises(ValueError) as failure:
            validate_freshness(
                path,
                UV_GATE,
                Registry(RECORDS),
                moment("2026-12-11T00:00:00+00:00"),
                directory=tmp_path,
            )
    message = str(failure.value)
    assert ("in this PR." in message) == here
    assert ("(baseline repair)" in message) != here
