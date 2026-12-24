import json
import os
import subprocess
import sys
from collections import Counter
from pathlib import Path
from types import ModuleType
from typing import IO
from unittest.mock import Mock

import debt
import pytest
import update
import update_pr
from conftest import commit, git, seed_repo
from debt import Record
from debt_change import first_record_kind
from gate_config import DEBT_FILE, SOURCE_FILE, WAITING_HEAD, Gate, Group
from hook_chain import SETUP_COMMAND
from test_basic_mode import no_provisioning
from test_debt import adoptable
from test_debt_schedule import made_up_release, project, updated
from test_debt_update import answers
from test_updates import select_release
from update_runner import UPDATE_BRANCH

__all__ = ["project"]


@pytest.fixture(autouse=True)
def made_up(monkeypatch: pytest.MonkeyPatch) -> None:
    made_up_release(monkeypatch)


def scan_groups(monkeypatch: pytest.MonkeyPatch, groups: list[Group]) -> None:
    import gate_config

    def selected(
        _root: Path, _base: str | None = None, **_options: bool
    ) -> list[Group]:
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


def assert_complete_update_proof(root: Path, base: str) -> None:
    original = git(root, "rev-parse", "HEAD")
    assert first_record_kind(root, base) == "sole"
    for path, mode in [("café.ts", "100644"), ("sample.ts", "100644")]:
        if path == "café.ts":
            git(root, "restore", f"--source={base}", "--staged", "--worktree", path)
        else:
            (root / path).chmod(0o644)
            git(root, "update-index", "--chmod=-x", path)
        assert git(root, "ls-files", "--stage", path).startswith(mode)
        git(root, "commit", "--amend", "--no-edit")
        assert first_record_kind(root, base) == "other"
        git(root, "reset", "--hard", original)


def tracked_biome_project(target: Path, config: dict[str, object]) -> str:
    (target / "biome.json").write_text(json.dumps(config, indent=2) + "\n")
    (target / "sample.ts").write_text("export const value={answer:42};\n")
    (target / "sample.ts").chmod(0o755)
    (target / ".gitattributes").write_text("sample.ts text eol=crlf\n")
    (target / "café.ts").write_bytes(b"export const value = { answer: 42 };\r\n")
    (target / DEBT_FILE).write_text(
        Record({"./format-lint": Counter({"old format finding": 1})}, {}).text()
    )
    with (target / ".gitignore").open("a") as ignored:
        ignored.write("\ndraft.ts\n")
    return commit(target, "project uses the old formatter")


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
    config: dict[str, object] = {
        "$schema": schema,
        "files": {"includes": ["**", "!.hooks", "!.hard-eng", "!coverage"]},
    }
    outside_config = runner.ROOT / "outside.json"
    outside_config.write_text(json.dumps(config))
    outside_source = runner.ROOT / "outside.ts"
    outside_source.write_text("export const outside={answer:42};\n")
    (target / "linked.ts").symlink_to(outside_source)
    monkeypatch.setenv("BIOME_CONFIG_PATH", str(outside_config))
    base = tracked_biome_project(target, config)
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
            match=rf"`biome {stops} --write[^`]*` failed:",
        ) as failed:
            update.update(target)
        assert f"Retry with `{SETUP_COMMAND}`" in str(failed.value)
        assert git(target, "rev-parse", "HEAD") == base
        assert not (target / DEBT_FILE).read_text().startswith(WAITING_HEAD)
        return
    update.update(target)

    assert (target / DEBT_FILE).read_text().startswith(WAITING_HEAD)
    assert (target / "café.ts").read_bytes().endswith(b";\n")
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
    recorded = debt.load_record(target)
    assert recorded is None or (not recorded.gates and not recorded.pending)
    assert runner.adopt(judged=base) == 0
    assert_complete_update_proof(target, base)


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
        "    source.write_bytes(source.read_text().replace(before, after).replace('\\n', '\\r\\n').encode())\n"
        "    Path('café.ts').write_text(Path('café.ts').read_text())\n"
        "    if Path('hard-eng.debt.json') in map(Path, files):\n"
        "        debt = Path('hard-eng.debt.json')\n"
        "        debt.write_text(debt.read_text().replace('  ', '\\t', 1))\n"
        "elif operation == 'ci':\n"
        "    assert 'BIOME_CONFIG_PATH' not in os.environ\n"
        f"    if {new!r} not in config.read_text() or source.read_text() != after:\n"
        "        sys.exit('sample.ts format differs')\n"
        "else:\n"
        "    raise AssertionError(operation)\n"
    )
    binary.chmod(0o755)
    return binary


@pytest.mark.parametrize(
    "command", [["bun", "run", "lint"], ["sh", "-c", "biome ci --reporter default ."]]
)
def test_biome_debt_through_launchers_matches_ci(
    tmp_path: Path, command: list[str]
) -> None:
    gate: Gate = {"name": "lint", "command": command}
    group: Group = {"path": ".", "checks": [gate]}
    (tmp_path / "package.json").write_text(
        json.dumps({"scripts": {"lint": "env biome ci --reporter default ."}})
    )
    local = "✖ A finding\nChecked 3 files in 1561µs. No fixes applied.\n"
    ci = "::error title=lint::A finding\n× A finding\nChecked 3 files in 5ms. No fixes applied.\n"
    assert debt.fingerprints(tmp_path, group, gate, local) == {"✖ A finding": 1}
    assert debt.fingerprints(tmp_path, group, gate, ci) == {"✖ A finding": 1}


def test_old_biome_timing_does_not_become_a_fixed_finding(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    group: Group = {"path": ".", "checks": []}
    gate: Gate = {"name": "format-lint", "command": ["biome", "ci", "."]}
    before = {
        "./format-lint": Counter(
            {"✖ A finding": 1, "Checked N files in Nms. No fixes applied.": 1}
        )
    }
    monkeypatch.setattr(debt, "load", Mock(return_value=before))
    monkeypatch.setattr("debt_change.fixed_line_problem", Mock(return_value=True))
    assert not debt.judge(runner.ROOT, group, gate, True, "✖ A finding\n")


def test_biome_update_refuses_config_extending_an_external_link(tmp_path: Path) -> None:
    from update_gates import biome_installs

    root = tmp_path / "tree"
    root.mkdir()
    external = tmp_path / "shared.json"
    external.write_text("{}\n")
    (root / "shared.json").symlink_to(external)
    (root / "biome.json").write_text('{"extends":["./shared.json"]}\n')
    with pytest.raises(ValueError, match="biome.json.*shared.json"):
        biome_installs(root, {"biome.json"}, {"biome.json"})


def test_biome_update_refuses_a_linked_default_config(tmp_path: Path) -> None:
    from tool_setup import TOOL_VERSIONS
    from update_gates import PIN_FILE, plan_formatter_update

    new = TOOL_VERSIONS["biome"]
    major, minor, patch = new.split(".")
    old = f"{major}.{minor}.{int(patch) - 1}"
    pins = f'TOOL_VERSIONS: dict[str, str] = {{"biome": "{old}"}}\n'
    external = tmp_path / "external.json"
    external.write_text("{}\n")
    target = seed_repo(tmp_path, {PIN_FILE: pins, "main.js": "const x = 1;\n"})
    (target / "biome.json").symlink_to(external)
    commit(target, "tracked configuration link")
    group: Group = {
        "path": ".",
        "checks": [{"name": "format", "command": ["biome", "ci", "."]}],
    }
    with pytest.raises(ValueError, match="regular file.*biome.json"):
        plan_formatter_update(
            target,
            target,
            {PIN_FILE: pins.replace(old, new)},
            {"packages": [group], "shared": []},
        )
    assert external.read_text() == "{}\n"


def test_biome_config_override_cannot_be_set_by_a_gate() -> None:
    from gitleaks_scan import validate_config_variables

    with pytest.raises(ValueError, match="BIOME_CONFIG_PATH"):
        validate_config_variables(
            ["env", "BIOME_CONFIG_PATH=other.json", "biome", "ci", "."]
        )


def test_biome_config_override_uses_the_exact_key_outside_the_general_patterns() -> (
    None
):
    from gitleaks_scan import TOOL_VARIABLES, config_variable_hits, scan_environment

    key = "BIOME_CONFIG_PATH"
    assert TOOL_VARIABLES.fullmatch(key) is None
    assert scan_environment({key: "other.json", f"MY_{key}": "kept"}) == {
        f"MY_{key}": "kept"
    }
    assert config_variable_hits("settings.yml", f'  "{key}": other.json')
    assert not config_variable_hits("settings.yml", f"  MY_{key}: kept")


def test_the_switch_off_reference_distinguishes_refused_and_removed_variables() -> None:
    source = Path(__file__).resolve().parents[1]
    reference = source / ".agents/skills/he/references/switch-offs.md"
    listed = next(
        line
        for line in reference.read_text().splitlines()
        if "`GITLEAKS_CONFIG`" in line
    )
    refused, _, removed = listed.partition("(Hard Eng removes ")
    assert "`BIOME_CONFIG_PATH`" in refused
    assert "`CARGO_HOME`" in refused
    note = removed.partition(")")[0]
    assert "every refused variable" in note
    assert "`XDG_CONFIG_HOME`, which it allows in assignments" in note


def test_biome_migrates_a_config_without_an_editor_schema(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from update_gates import migrate_biome_configs

    config = tmp_path / "biome.json"
    config.write_text('{"files":{"ignore":["dist"]}}\n')
    migrate = Mock()
    monkeypatch.setattr("update_gates.run_formatter", migrate)
    migrate_biome_configs(tmp_path, {"biome.json"}, "2.6.11")
    migrate.assert_called_once_with(
        ["biome", "migrate", "--write", "--config-path=biome.json"], tmp_path
    )


def test_biome_formats_default_and_explicit_gate_targets(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import update_gates

    files = {"src/app.ts", "docs/page.ts", "style.jsonc", "lint.jsonc"}
    for name in files:
        path = tmp_path / name
        path.parent.mkdir(exist_ok=True)
        path.write_text("{}\n")
    native = Mock()
    monkeypatch.setattr("tool_setup.provision_batch", Mock())
    monkeypatch.setattr(update_gates, "run_formatter", native)
    checks: list[Gate] = [
        {"name": "source", "command": ["biome", "ci", "src"]},
        {
            "name": "docs",
            "command": [
                "biome",
                "format",
                "--config-path=style.jsonc",
                "--indent-style",
                "space",
                "docs",
            ],
        },
        {
            "name": "lint",
            "command": ["biome", "lint", "--config-path=lint.jsonc", "src"],
        },
    ]
    scopes, configs = update_gates.biome_scopes(
        tmp_path, {"packages": [{"path": ".", "checks": checks}], "shared": []}, files
    )
    update_gates.run_biome_update(tmp_path, files, scopes, configs, "2.6.11")
    formatted = [
        (command, paths)
        for command, _, paths in (
            call.args for call in native.call_args_list if len(call.args) == 3
        )
    ]
    assert len(formatted) == 2
    assert {paths for _, paths in formatted} == {"./src/app.ts\0", "./docs/page.ts\0"}
    assert any(
        "--config-path=style.jsonc" in command and "--indent-style=space" in command
        for command, _ in formatted
    )


def test_biome_lint_in_a_deno_package_does_not_take_over_formatting(
    tmp_path: Path,
) -> None:
    from update_gates import biome_scopes

    (tmp_path / "biome.json").write_text("{}\n")
    group: Group = {
        "path": ".",
        "language": "deno",
        "checks": [
            {
                "name": "typing",
                "role": "typing-style",
                "command": ["biome", "lint", "."],
            },
            {"name": "format", "role": "format", "command": ["deno", "fmt", "--check"]},
        ],
    }
    scopes, configs = biome_scopes(
        tmp_path, {"shared": [], "packages": [group]}, {"biome.json", "app.ts"}
    )
    assert configs == {"biome.json"}
    assert not scopes


@pytest.mark.parametrize("broken", [False, True])
def test_biome_update_formats_only_files_in_the_directory_gate(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, broken: bool
) -> None:
    import update_gates

    excluded = {
        "vendor/lib.min.js": "var x=function(){return 1}\n",
        "generated/product.ts": "export const generated=1;\n",
    }
    if broken:
        excluded["unjudged.json"] = "// not valid JSON\n{}\n"
    inputs = {
        **excluded,
        ".gitattributes": "generated/product.ts linguist-generated\n",
        "biome.json": "{}\n",
        "app.ts": "export const app=1;\n",
    }
    root = seed_repo(tmp_path, inputs).resolve()

    def native(_command: list[str], directory: Path, paths: str | None = None) -> None:
        if paths is None:
            return
        selected = [directory / name for name in paths.split("\0") if name]
        for path in selected:
            if path.name == "unjudged.json":
                raise ValueError("Biome cannot parse unjudged.json")
            path.write_text("formatted\n")

    monkeypatch.setattr("tool_setup.provision_batch", Mock())
    monkeypatch.setattr(update_gates, "run_formatter", native)
    gate: Gate = {
        "name": "format-lint",
        "role": "format-lint",
        "command": ["biome", "ci", "."],
    }
    group: Group = {"path": ".", "language": "javascript", "checks": [gate]}
    files = set(inputs)
    scopes, configs = update_gates.biome_scopes(
        root, {"packages": [group], "shared": []}, files
    )
    update_gates.run_biome_update(root, files, scopes, configs, "2.6.11")
    assert (root / "app.ts").read_text() == "formatted\n"
    assert {name: (root / name).read_text() for name in excluded} == excluded


def test_biome_update_preserves_native_scope_when_the_gate_has_no_paths(
    tmp_path: Path,
) -> None:
    from update_gates import biome_scopes

    inputs = {
        "biome.json": "{}\n",
        "app.ts": "export const app=1;\n",
        "client.json": '{"name":"app"}\n',
        "style.css": "body{color:red}\n",
        "vendor/lib.js": "var lib=1;\n",
    }
    root = seed_repo(tmp_path, inputs).resolve()
    gate: Gate = {
        "name": "format-lint",
        "role": "format-lint",
        "command": ["biome", "ci"],
    }
    group: Group = {"path": ".", "language": "javascript", "checks": [gate]}
    scopes, _ = biome_scopes(root, {"packages": [group], "shared": []}, set(inputs))
    assert list(scopes.values()) == [set(inputs)]


def test_biome_fallback_leaves_gate_owned_files_to_the_gate(tmp_path: Path) -> None:
    from update_gates import biome_scopes

    files = {
        "biome.json": "{}\n",
        "root.ts": "export const root=1;\n",
        "web/app.ts": "export const app=1;\n",
    }
    root = seed_repo(tmp_path, files).resolve()
    gate: Gate = {
        "name": "format-lint",
        "role": "format-lint",
        "command": ["biome", "ci", ".", "--line-width=100"],
    }
    group: Group = {"path": "web", "language": "javascript", "checks": [gate]}
    scopes, _ = biome_scopes(root, {"packages": [group], "shared": []}, set(files))
    assert scopes == {
        (Path("."), "", ()): {"root.ts"},
        (Path("web"), "", ("--line-width=100",)): {"web/app.ts"},
    }


@pytest.mark.parametrize("standalone", [False, True])
def test_biome_formats_nested_configs_in_their_native_scope(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, standalone: bool
) -> None:
    import tool_setup
    import update_gates

    files = {"biome.json", "root.ts", "app/biome.json", "app/child.ts"}
    (tmp_path / "app").mkdir()
    for name in files:
        (tmp_path / name).write_text("{}\n")
    (tmp_path / "app/biome.json").write_text(json.dumps({"root": standalone}))
    seen = {}

    def native(_command: list[str], directory: Path, paths: str | None = None) -> None:
        if paths is not None:
            seen[directory.relative_to(tmp_path)] = set(paths.split("\0")) - {""}

    provision = Mock()
    monkeypatch.setattr(tool_setup, "provision_batch", provision)
    monkeypatch.setattr(update_gates, "run_formatter", native)
    gate: Gate = {"name": "format", "command": ["biome", "ci", "."]}
    scopes, configs = update_gates.biome_scopes(
        tmp_path, {"packages": [{"path": ".", "checks": [gate]}], "shared": []}, files
    )
    update_gates.run_biome_update(tmp_path, files, scopes, configs, "2.6.11")
    provision.assert_called_once()
    if standalone:
        assert seen == {
            Path("."): {"./root.ts"},
            Path("app"): {"./child.ts"},
        }
    else:
        assert seen == {Path("."): {"./root.ts", "./app/child.ts"}}


@pytest.mark.parametrize(
    ("first", "pin_move", "wrapped"),
    [
        (".", True, False),
        ("app", True, False),
        ("both", False, False),
        ("app", False, False),
        ("app", False, True),
    ],
)
def test_ci_records_the_same_biome_debt_when_its_scan_is_split(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    first: str,
    pin_move: bool,
    wrapped: bool,
) -> None:
    import gate_config
    import update_drops

    root = runner.ROOT
    base = biome_scope_update(root, pin_move, wrapped)
    groups = gate_config.config_groups(
        gate_config.parse_config((root / "hard-eng.gates.json").read_text())
    )
    scan_groups(monkeypatch, groups)
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    monkeypatch.setattr(runner, "run_projects", biome_scan)
    monkeypatch.setattr(update, "verified_revision", answers(True))
    if not pin_move:
        monkeypatch.setattr(update_drops, "verified_update_files", verified_fixture)
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    assert runner.adopt(update=True) == 0
    recorded = debt.load_record(root)
    assert recorded is not None
    assert set(recorded.gates) == {
        f"{'app' if pin_move and not wrapped else '.'}/format-lint"
    }
    git(root, "add", DEBT_FILE)
    git(root, "commit", "-q", "--amend", "--no-edit")
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    debt.judge_later(root, base)
    runner.run_gates(
        [group for group in groups[:2] if first in {"both", group["path"]}], 10, None
    )
    assert not debt.judged_late(runner.adopt, runner.FAILED_GATES, None, root, base)


def verified_fixture(
    _root: Path, _base: str, names: set[str], found: tuple[str, str]
) -> tuple[str, str, set[str]]:
    return *found, names


def biome_scope_update(root: Path, pin_move: bool, wrapped: bool) -> str:
    adoptable(root, "print('clean')", installed=True)
    gate: Gate = {
        "name": "format-lint",
        "role": "format-lint",
        "command": ["biome", "ci", ".", "--error-on-warnings"],
    }
    packages: list[Group] = [
        {
            "path": ".",
            "language": "javascript",
            "checks": [
                gate if pin_move else {**gate, "command": ["biome", "ci", "root.ts"]}
            ],
            "depends_on": [],
        },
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
    if pin_move:
        pins.write_text(pins.read_text().replace("2.6.10", "2.6.11"))
    else:
        command = ["env", "biome", "ci", "app/child.ts"] if wrapped else gate["command"]
        packages[0]["checks"] = [{**gate, "command": command}]
        (root / "hard-eng.gates.json").write_text(
            json.dumps({"packages": packages, "shared": []})
        )
    (root / DEBT_FILE).write_text(Record({}, {}, [], "main").text())
    commit(root, "Update Hard Eng to b")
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


def judge_cleared_split(root: Path, keys: list[str], job: str) -> int:
    import debt_update
    from ci_jobs import LanguageFilter
    from update_gates import PIN_FILE

    web: Group = {
        "path": "web",
        "language": "javascript",
        "checks": [{"name": "format", "command": ["biome", "ci", "."]}],
    }
    app: Group = {
        "path": "app",
        "language": "swift",
        "checks": [{"name": "lint", "command": ["swiftlint"]}],
    }
    shared: list[Gate] = []
    config = {"version": 1, "shared": shared, "packages": [web, app]}
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    (root / "app/blog/[slug]/page2.py").write_text("value0 = 0\n")
    pins = 'TOOL_VERSIONS: dict[str, str] = {"biome": "%s"}\n'
    (root / PIN_FILE).write_text(pins % "2.6.10")
    record = {
        "version": 1,
        "schedules": [{"total": len(keys), "prs": 0}],
        "gates": {key: {"web/a.ts format": 1} for key in keys},
        "rules": {"HE-COMMENT-LINES": {"web/a.ts:N holds a TODO marker": 1}},
    }
    (root / DEBT_FILE).write_text(json.dumps(record))
    base = commit(root, "Biome findings on the base")
    git(root, "switch", "-qc", UPDATE_BRANCH)
    updated(root, "b" * 40)
    (root / PIN_FILE).write_text(pins % "2.6.11")
    (root / DEBT_FILE).unlink()
    commit(root, "Update Hard Eng to b")
    assert first_record_kind(root, base) == "sole"
    languages, ran = {
        "linux": (LanguageFilter(skip=("swift",)), web),
        "apple": (LanguageFilter(only=("swift",)), app),
    }[job]
    run = ([web, app], [ran])
    return debt_update.judge_update(root, base, run, (set(), {}), languages)


@pytest.mark.parametrize("job", ["linux", "apple"])
def test_each_language_job_accepts_an_update_that_clears_every_old_finding(
    project: Path, job: str
) -> None:
    assert judge_cleared_split(project, ["web/format"], job) == 0


@pytest.mark.parametrize("job", ["linux", "apple"])
def test_a_removed_record_with_a_gate_no_job_scans_is_refused(
    project: Path, job: str
) -> None:
    with pytest.raises(ValueError, match="keeps each schedule"):
        judge_cleared_split(project, ["web/format", "app/retired"], job)
