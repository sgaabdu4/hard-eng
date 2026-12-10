"""A skill submodule pin or an official skill copy that trails its repository's default branch past the freshness cutoff fails the freshness check; the bump job moves it, and moves a pinned Marionette MCP entry to the locked version."""

import json
import os
from collections.abc import Callable
from datetime import UTC, datetime
from pathlib import Path

import dependency_bump
import freshness
import pytest
from conftest import SOURCE, commit, git, init
from dependency_bump import repair_commands, repin_mcp
from freshness import validate_freshness
from gate_config import SOURCE_FILE, Gate, Group
from test_submodule_sync import allow_file_protocol

NOW = datetime(2026, 12, 6, 12, tzinfo=UTC)
OLD, TARGET, AHEAD, OFF = "a" * 40, "b" * 40, "c" * 40, "d" * 40
GATE: Gate = {
    "name": "source-freshness",
    "role": "freshness",
    "command": [
        "git",
        "ls-files",
        "--stage",
        "--",
        ".agents/skill-sources",
        ":(glob).agents/skills/*/references/official/**/SOURCE.json",
    ],
    "report": {"type": "freshness", "path": "coverage/sources.txt", "stdout": True},
}
SUBMODULE = ".agents/skill-sources/skill-a"
SYNCED = ".agents/skills/backend/references/official/vendor-x/SOURCE.json"
SECOND = ".agents/skills/backend/references/official/vendor-z/SOURCE.json"
UNSYNCED = ".agents/skills/other/references/official/vendor-y/SOURCE.json"
SCRIPT = ".agents/skills/backend/scripts/sync-official.sh"


BEFORE, AFTER = "2026-12-03T10:00:00Z", "2026-12-05T10:00:00Z"
COMPARES: dict[str, dict[str, object]] = {
    OLD: {
        "status": "ahead",
        "commits": [
            {"sha": TARGET, "commit": {"committer": {"date": BEFORE}}},
            {"sha": AHEAD, "commit": {"committer": {"date": AFTER}}},
        ],
    },
    TARGET: {
        "status": "ahead",
        "commits": [{"sha": AHEAD, "commit": {"committer": {"date": AFTER}}}],
    },
    AHEAD: {"status": "identical", "commits": []},
    OFF: {"status": "diverged", "commits": []},
}


def github() -> tuple[Callable[[str], object], list[str]]:
    """GitHub compares a pin with the default branch head: OLD lacks TARGET, dated before the cutoff, and AHEAD, dated after it."""
    asked: list[str] = []

    def fetch(url: str) -> object:
        asked.append(url)
        pinned = url.rsplit("/compare/", 1)[1].removesuffix("...HEAD")
        return COMPARES[pinned]

    return fetch, asked


def sources(tmp_path: Path, pins: dict[str, str]) -> Path:
    """The gate's listing of each pin, with .gitmodules, SOURCE.json files and one sync script on disk."""
    (tmp_path / ".gitmodules").write_text(
        f'[submodule "{SUBMODULE}"]\n\tpath = {SUBMODULE}\n\turl = https://github.com/example/skill-a.git\n'
    )
    lines = []
    for path, sha in pins.items():
        if path == SUBMODULE:
            lines.append(f"160000 {sha} 0\t{path}")
            continue
        target = tmp_path / path
        target.parent.mkdir(parents=True, exist_ok=True)
        name = target.parent.name
        target.write_text(
            json.dumps(
                {"repo": f"example/{name}", "path": f"skills/{name}", "commit": sha}
            )
        )
        lines.append(f"100644 {'e' * 40} 0\t{path}")
    script = tmp_path / SCRIPT
    script.parent.mkdir(parents=True, exist_ok=True)
    script.write_text("#!/bin/sh\n")
    listing = tmp_path / "coverage/sources.txt"
    listing.parent.mkdir(parents=True, exist_ok=True)
    listing.write_text("".join(f"{line}\n" for line in lines))
    return listing


def test_a_copy_that_the_root_sync_script_rebuilds_gets_that_script_as_its_repair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("GH_TOKEN", "test-token")
    fetch, _ = github()
    (tmp_path / "official_skills.py").write_text("print('synced')\n")
    with pytest.raises(ValueError) as failure:
        validate_freshness(
            sources(tmp_path, {UNSYNCED: OLD}), GATE, fetch, NOW, directory=tmp_path
        )
    assert repair_commands(str(failure.value)) == [
        f"python3 .hooks/source_pins.py pin {UNSYNCED} {TARGET}",
        "python3 official_skills.py",
    ]


def test_pins_behind_the_cutoff_fail_with_one_step_each_and_pins_at_or_past_it_pass(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("GH_TOKEN", "test-token")
    fetch, asked = github()
    behind: dict[str, str] = {SUBMODULE: OLD, SYNCED: OLD, SECOND: OLD, UNSYNCED: OLD}
    with pytest.raises(ValueError) as failure:
        validate_freshness(
            sources(tmp_path, behind), GATE, fetch, NOW, directory=tmp_path
        )
    message = str(failure.value)
    for path in behind:
        assert f"{path} {OLD} → {TARGET}" in message
    assert "no sync script at .agents/skills/other/scripts/sync-official.*" in message
    assert repair_commands(message) is None
    del behind[UNSYNCED]
    with pytest.raises(ValueError) as synced:
        validate_freshness(
            sources(tmp_path, behind), GATE, fetch, NOW, directory=tmp_path
        )
    assert repair_commands(str(synced.value)) == [
        f"git submodule update --init -- {SUBMODULE} && git -C {SUBMODULE} checkout --quiet {TARGET}",
        f"python3 .hooks/source_pins.py pin {SYNCED} {TARGET}",
        f"python3 .hooks/source_pins.py pin {SECOND} {TARGET}",
        SCRIPT,
    ]

    listing = sources(tmp_path, {})
    listing.write_text(f"160000 {OLD} 0\t.agents/skill-sources/unlisted\n")
    with pytest.raises(ValueError, match="has no GitHub URL in .gitmodules"):
        validate_freshness(listing, GATE, fetch, NOW, directory=tmp_path)

    with pytest.raises(ValueError) as off_branch:
        validate_freshness(
            sources(tmp_path, {SUBMODULE: OFF}), GATE, fetch, NOW, directory=tmp_path
        )
    assert repair_commands(str(off_branch.value)) is None
    assert "not on its default branch" in str(off_branch.value)

    with pytest.raises(ValueError) as unsynced:
        validate_freshness(
            sources(tmp_path, {UNSYNCED: OLD}), GATE, fetch, NOW, directory=tmp_path
        )
    assert repair_commands(str(unsynced.value)) is None

    listing = sources(tmp_path, {SUBMODULE: TARGET, SYNCED: AHEAD, SECOND: AHEAD})
    (tmp_path / SECOND).write_text((tmp_path / SYNCED).read_text())
    asked.clear()
    validate_freshness(listing, GATE, fetch, NOW, directory=tmp_path)
    assert len(asked) == 2


def test_the_bump_command_moves_a_submodule_pin_and_the_locked_marionette_entry_only(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    allow_file_protocol(monkeypatch)
    upstream = tmp_path / "upstream"
    init(upstream)
    (upstream / "SKILL.md").write_text("one\n")
    first = commit(upstream, "one")
    (upstream / "SKILL.md").write_text("two\n")
    second = commit(upstream, "two")
    project = tmp_path / "project"
    init(project)
    git(project, "submodule", "add", "-q", str(upstream), SUBMODULE)
    git(project, "-C", SUBMODULE, "checkout", "-q", first)
    (project / "pubspec.yaml").write_text(
        "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n  marionette_flutter: ^2.0.0\n"
    )
    (project / "pubspec.lock").write_text(
        'packages:\n  marionette_flutter:\n    version: "2.0.1"\n'
    )
    entry = {"command": "dart", "args": ["run", "marionette_mcp@1.9.0"]}
    (project / ".mcp.json").write_text(
        json.dumps({"mcpServers": {"marionette": entry}}, indent=2) + "\n"
    )
    record = project / SYNCED
    record.parent.mkdir(parents=True)
    record.write_text(
        '{"repo": "example/vendor-x", "path": "skills/vendor-x", "commit": "'
        + OLD
        + '"}\n'
    )
    script = project / SCRIPT
    script.parent.mkdir(parents=True)
    script.write_text(f"#!/bin/sh\ncat {SYNCED} > synced.txt\n")
    script.chmod(0o755)
    (project / ".hooks").mkdir()
    for name in ("source_pins.py", "project_files.py"):
        (project / ".hooks" / name).write_text((SOURCE / ".hooks" / name).read_text())
    (project / SOURCE_FILE).write_text("{}\n")
    commit(project, "pin the first commit")
    step = f"git submodule update --init -- {SUBMODULE} && git -C {SUBMODULE} checkout --quiet {second}"
    official = [f"python3 .hooks/source_pins.py pin {SYNCED} {TARGET}", SCRIPT]
    steps = tmp_path / "steps.txt"

    def due(
        _root: Path, _groups: list[Group]
    ) -> tuple[list[tuple[Path, str]], list[str]]:
        return [(project, command) for command in (step, *official)], []

    def no_groups(_root: Path) -> list[Group]:
        return []

    monkeypatch.setattr(dependency_bump, "due_repairs", due)
    monkeypatch.setattr("gate_config.load_groups", no_groups)

    assert dependency_bump.bump(project, steps) == 0

    assert git(project, "-C", SUBMODULE, "rev-parse", "HEAD").strip() == second
    assert f"M {SUBMODULE}" in git(project, "status", "--porcelain").splitlines()
    assert (
        steps.read_text()
        == "".join(f".: {line}\n" for line in (step, *official))
        + ".mcp.json: marionette_mcp@2.0.1\n"
    )
    moved = (
        '{"repo": "example/vendor-x", "path": "skills/vendor-x", "commit": "'
        + TARGET
        + '"}\n'
    )
    assert record.read_text() == moved
    assert (project / "synced.txt").read_text() == moved
    assert "marionette_mcp@2.0.1" in (project / ".mcp.json").read_text()
    assert repin_mcp(project) == []
    assert not (project / ".codex/config.toml").exists()
    assert not (project / ".agents/mcp_config.json").exists()


def test_a_project_with_no_marionette_entry_gets_none(tmp_path: Path) -> None:
    project = tmp_path / "project"
    init(project)
    (project / "pubspec.yaml").write_text(
        "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n  marionette_flutter: ^2.0.0\n"
    )
    (project / "pubspec.lock").write_text(
        'packages:\n  marionette_flutter:\n    version: "2.0.1"\n'
    )
    (project / ".mcp.json").write_text('{"mcpServers": {}}\n')
    commit(project, "no entry")
    assert repin_mcp(project) == []
    assert (project / ".mcp.json").read_text() == '{"mcpServers": {}}\n'


def stub_gh(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    tools = tmp_path / "tools"
    tools.mkdir()
    marker = tmp_path / "gh-ran"
    (tools / "gh").write_text(f"#!/bin/sh\ntouch {marker}\necho cli-token\n")
    (tools / "gh").chmod(0o755)
    monkeypatch.setenv("PATH", f"{tools}:{os.environ['PATH']}")
    monkeypatch.delenv("GH_TOKEN", raising=False)
    monkeypatch.setattr(freshness, "CLI_TOKEN", [])
    return marker


def test_github_calls_use_an_environment_token_first_and_else_the_gh_login_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    marker = stub_gh(tmp_path, monkeypatch)
    monkeypatch.setenv("GITHUB_TOKEN", "ci-token")
    freshness.load_cli_token()
    assert freshness.github_token() == "ci-token"
    assert not marker.exists()

    monkeypatch.delenv("GITHUB_TOKEN")
    freshness.load_cli_token()
    freshness.load_cli_token()
    assert freshness.github_token() == "cli-token"
    assert freshness.CLI_TOKEN == ["cli-token"]
