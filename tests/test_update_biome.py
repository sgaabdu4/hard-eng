import json
import os
import subprocess
import sys
from pathlib import Path
from types import ModuleType
from typing import IO

import debt
import pytest
import update
import update_pr
from conftest import commit, git
from debt import Record
from debt_change import first_record_kind
from gate_config import DEBT_FILE, SOURCE_FILE, Gate, Group
from test_basic_mode import no_provisioning
from test_debt import adoptable
from test_debt_schedule import made_up_release
from test_debt_update import answers
from test_updates import select_release
from update_runner import UPDATE_BRANCH


@pytest.fixture(autouse=True)
def made_up(monkeypatch: pytest.MonkeyPatch) -> None:
    made_up_release(monkeypatch)


def scan_groups(monkeypatch: pytest.MonkeyPatch, groups: list[Group]) -> None:
    import gate_config

    def selected(_root: Path) -> list[Group]:
        return groups

    monkeypatch.setattr(gate_config, "load_groups", selected)


def configure_biome_scan(
    runner: ModuleType, target: Path, binary: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    gate: Gate = {
        "name": "format-lint",
        "role": "format-lint",
        "command": ["biome", "ci", "sample.ts"],
    }
    scan_groups(monkeypatch, [{"path": ".", "checks": [gate]}])
    monkeypatch.setattr(runner, "ROOT", target)
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    monkeypatch.setenv(
        "PATH", os.pathsep.join([str(binary.parent), os.environ["PATH"]])
    )


@pytest.mark.parametrize("stops", ["", "migrate", "format"])
def test_an_update_migrates_and_formats_before_recording_biome_debt(
    release: tuple[Path, Path, str],
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    stops: str,
) -> None:
    from tool_setup import TOOL_VERSIONS

    source, target, _ = release
    old = TOOL_VERSIONS["biome"]
    series, patch = old.rsplit(".", 1)
    new = f"{series}.{int(patch) + 1}"
    binary = fake_update_biome(runner.ROOT, old, new, monkeypatch)
    schema = f"https://biomejs.dev/schemas/{old}/schema.json"
    config = {
        "$schema": schema,
        "files": {"includes": ["**", "!.hooks", "!.hard-eng", "!coverage"]},
    }
    outside_config = runner.ROOT / "outside.json"
    outside_config.write_text(json.dumps(config))
    outside_source = runner.ROOT / "outside.ts"
    outside_source.write_text("export const outside={answer:42};\n")
    (target / "linked.ts").symlink_to(outside_source)
    monkeypatch.setenv("BIOME_CONFIG_PATH", str(outside_config))
    (target / "biome.json").write_text(json.dumps(config, indent=2) + "\n")
    (target / "sample.ts").write_text("export const value={answer:42};\n")
    with (target / ".gitignore").open("a") as ignored:
        ignored.write("\ndraft.ts\n")
    base = commit(target, "project uses the old formatter")
    git(target, "branch", "-M", "main")
    git(target, "switch", "-qc", UPDATE_BRANCH)
    (target / "draft.ts").write_text("export const draft={answer:42};\n")
    pins = source / ".hooks/tool_setup.py"
    pins.write_text(pins.read_text().replace(f'"biome": "{old}"', f'"biome": "{new}"'))
    select_release(source, monkeypatch)
    monkeypatch.setattr(update, "verified_revision", answers(True))
    if stops:
        monkeypatch.setenv("FIXTURE_BIOME_STOPS", stops)
        with pytest.raises(
            ValueError,
            match=rf"Run `[^\n]*biome {stops} --write[^\n]*` from the project root",
        ):
            update.update(target)
        assert git(target, "rev-parse", "HEAD") == base
        assert not (target / DEBT_FILE).exists()
        return
    update.update(target)

    assert json.loads(git(target, "show", "HEAD:biome.json"))[
        "$schema"
    ] == schema.replace(old, new)
    assert (
        git(target, "show", "HEAD:sample.ts") == "export const value = { answer: 42 };"
    )
    assert (target / "draft.ts").read_text() == "export const draft={answer:42};\n"
    assert json.loads(outside_config.read_text())["$schema"] == schema
    assert outside_source.read_text() == "export const outside={answer:42};\n"
    assert update.check_scaffold_update(target, base, sources=False)
    configure_biome_scan(runner, target, binary, monkeypatch)

    def scan_update(tree: Path, _branch: str) -> bool:
        assert tree == target
        return runner.adopt(update=True) == 0

    monkeypatch.setattr(update_pr, "scan_update", scan_update)
    assert update_pr.record_waiting(target)
    assert git(target, "rev-list", "--count", f"{base}..HEAD") == "1"
    assert not (target / DEBT_FILE).exists()
    assert first_record_kind(target, base) == "sole"
    assert runner.adopt(judged=base) == 0


def fake_update_biome(
    scratch: Path, old: str, new: str, monkeypatch: pytest.MonkeyPatch
) -> Path:
    from test_mise_cache import _write_fake_mise
    from tool_setup import LAUNCHER_FOLDER, MISE_BINARY, TOOL_VERSIONS

    monkeypatch.setenv("RUNNER_TEMP", str(scratch))
    storage = scratch / "hard-eng-tools"
    data = storage / "mise/data"
    monkeypatch.setenv("HARD_ENG_TOOLS_DIR", str(storage))
    monkeypatch.setenv("HARD_ENG_NATIVE_DATA_DIR", str(data))
    launcher = storage / LAUNCHER_FOLDER / TOOL_VERSIONS["mise"] / MISE_BINARY
    _write_fake_mise(launcher, scratch, allow_offline_hit=True)
    binary = data / "installs/npm-biomejs-biome" / new / "bin/biome"
    binary.parent.mkdir(parents=True)
    binary.write_text(
        f"#!{sys.executable}\n"
        "from pathlib import Path\n"
        "import os, sys\n"
        "operation, *files = sys.argv[1:]\n"
        "if operation == os.getenv('FIXTURE_BIOME_STOPS'):\n"
        "    sys.exit(f'{operation} stopped')\n"
        "config = Path('biome.json')\n"
        "source = Path('sample.ts')\n"
        "before = 'export const value={answer:42};\\n'\n"
        "after = 'export const value = { answer: 42 };\\n'\n"
        "if operation == '--version':\n"
        f"    print('Version: {new}')\n"
        "elif operation == 'migrate':\n"
        "    assert '--write' in files\n"
        "    assert '--config-path=biome.json' in files\n"
        "    assert 'BIOME_CONFIG_PATH' not in os.environ\n"
        f"    config.write_text(config.read_text().replace({old!r}, {new!r}))\n"
        "elif operation == 'format':\n"
        "    assert '--write' in files\n"
        "    assert source in map(Path, files) and Path('draft.ts') not in map(Path, files)\n"
        "    assert Path('linked.ts') not in map(Path, files)\n"
        "    assert 'BIOME_CONFIG_PATH' not in os.environ\n"
        f"    assert {new!r} in config.read_text()\n"
        "    source.write_text(source.read_text().replace(before, after))\n"
        "elif operation == 'ci':\n"
        f"    if {new!r} not in config.read_text() or source.read_text() != after:\n"
        "        sys.exit('sample.ts format differs')\n"
        "else:\n"
        "    raise AssertionError(operation)\n"
    )
    binary.chmod(0o755)
    return binary


@pytest.mark.parametrize("first", [".", "app"])
def test_ci_records_the_same_biome_debt_when_its_scan_is_split(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, first: str
) -> None:
    import gate_config

    root = runner.ROOT
    base = biome_scope_update(root)
    groups = gate_config.config_groups(
        gate_config.parse_config((root / "hard-eng.gates.json").read_text())
    )
    scan_groups(monkeypatch, groups)
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    monkeypatch.setattr(runner, "run_projects", biome_scan)
    monkeypatch.setattr(update, "verified_revision", answers(True))
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    assert runner.adopt(update=True) == 0
    recorded = debt.load_record(root)
    assert recorded is not None
    assert set(recorded.gates) == {"app/format-lint"}
    git(root, "add", DEBT_FILE)
    git(root, "commit", "-q", "--amend", "--no-edit")
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    debt.judge_later(root, base)
    assert (
        runner.run_gates(
            [group for group in groups[:2] if group["path"] == first], 10, None
        )
        is False
    )
    assert not debt.judged_late(runner.adopt, runner.FAILED_GATES, None, root, base)


def biome_scope_update(root: Path) -> str:
    adoptable(root, "print('clean')", installed=True)
    gate: Gate = {
        "name": "format-lint",
        "role": "format-lint",
        "command": ["biome", "ci", ".", "--error-on-warnings"],
    }
    packages: list[Group] = [
        {"path": ".", "language": "javascript", "checks": [gate], "depends_on": []},
        {
            "path": "app",
            "language": "javascript",
            "checks": [gate],
            "depends_on": ["."],
        },
    ]
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"packages": packages, "shared": []})
    )
    (root / "app").mkdir()
    (root / "root.ts").write_text("export const root = true;\n")
    (root / "app/child.ts").write_text("export const child=true;\n")
    (root / SOURCE_FILE).write_text(json.dumps({"revision": "a" * 40}))
    pins = root / ".hooks/tool_setup.py"
    pins.write_text('TOOL_VERSIONS: dict[str, str] = {"biome": "2.6.10"}\n')
    base = commit(root, "old pin")
    git(root, "branch", "-M", "main")
    git(root, "switch", "-qc", UPDATE_BRANCH)
    (root / SOURCE_FILE).write_text(json.dumps({"revision": "b" * 40}))
    pins.write_text(pins.read_text().replace("2.6.10", "2.6.11"))
    (root / DEBT_FILE).write_text(Record({}, {}, [], "main").text())
    commit(root, "Update Hard Eng")
    return base


def biome_scan(
    _group: Group,
    _gate: Gate,
    command: list[str],
    directory: Path,
    _timeout: float,
    _stdout: IO[str] | None,
    log: IO[str],
) -> subprocess.CompletedProcess[bytes]:
    for file in ("child.ts", "app/child.ts"):
        if file in command:
            if os.environ.get("GITHUB_ACTIONS") == "true":
                log.write(
                    f"::error title=format,file={directory / file}::File content differs from formatting output\n"
                )
                symbol = "×"
            else:
                symbol = "✖"
            log.write(
                f"{file} format ━━━━━\n  {symbol} File content differs from formatting output\n"
            )
            return subprocess.CompletedProcess(command, 1)
    return subprocess.CompletedProcess(command, 0)
