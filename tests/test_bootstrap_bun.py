"""The generated workflow asks setup-bun for an exact version a runner can reuse."""

import json
import os
import sys
from collections.abc import Sequence
from pathlib import Path
from types import ModuleType

import bun_reach
import pytest
import tool_setup
import update
import yaml
from ci_jobs import bootstrap_bun
from conftest import WORKFLOW_TEMPLATE
from gate_config import Gate, Group
from gitleaks_scan import run_gate_command
from test_apple_jobs import generated, migrate
from test_swift import app_config, impact_module
from tool_setup import TOOL_VERSIONS

BUN = TOOL_VERSIONS["bun"]
EXPRESSION = "${{ steps.impact.outputs.bun || '" + BUN + "' }}"
WORKFLOW = ".github/workflows/hard-eng.yml"


@pytest.fixture
def actions(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("GITHUB_EVENT_NAME", "workflow_dispatch")


def test_a_project_pinned_bun_is_kept() -> None:
    assert bootstrap_bun(["uv@x", "bun@1.3.1"]) == "1.3.1"


def test_a_floating_bun_takes_the_table_pin_in_actions(actions: None) -> None:
    assert bootstrap_bun(["uv@x", "bun@latest"]) == BUN
    assert bootstrap_bun([]) == BUN


def test_outside_actions_the_version_is_left_to_setup_bun(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    assert bootstrap_bun([]) is None


def proven(_base: str, **_: object) -> bool:
    return True


def unproven(_base: str, **_: object) -> bool:
    return False


def test_impact_prints_the_version_only_when_the_gates_run(
    installer: ModuleType,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    actions: None,
) -> None:
    module = impact_module(installer, tmp_path, "ios/Runner/Box.swift")
    monkeypatch.setattr(module, "proven_elsewhere", unproven)
    assert module.impact("HEAD") == 0
    assert f"bun={BUN}" in capsys.readouterr().out.splitlines()
    monkeypatch.setattr(module, "proven_elsewhere", proven)
    assert module.impact("HEAD") == 0
    assert "proven=true" in capsys.readouterr().out.splitlines()


def bun_versions(workflow: str) -> list[str]:
    jobs = yaml.safe_load(workflow)["jobs"]
    return [
        step["with"]["bun-version"]
        for job in jobs.values()
        for step in job["steps"]
        if str(step.get("uses", "")).startswith("oven-sh/setup-bun@")
    ]


def test_generated_workflows_ask_for_the_resolved_version(
    installer: ModuleType, tmp_path: Path
) -> None:
    _, plain, swift = generated(installer, tmp_path)
    template = WORKFLOW_TEMPLATE.read_text()
    assert bun_versions(template) == [EXPRESSION]
    assert bun_versions(plain) == [EXPRESSION]
    assert bun_versions(swift) == [EXPRESSION, EXPRESSION]


def test_older_workflows_move_to_the_resolved_version_once(
    installer: ModuleType, tmp_path: Path
) -> None:
    root, _, swift = generated(installer, tmp_path)
    older = swift.replace(EXPRESSION, "latest")
    config = app_config(installer, root)
    assert migrate(root, older, config) == {WORKFLOW: swift}
    assert migrate(root, swift, config) == {}


def test_a_chosen_version_stays(installer: ModuleType, tmp_path: Path) -> None:
    root, plain, _ = generated(installer, tmp_path)
    chosen = plain.replace(EXPRESSION, "1.2.3")
    assert migrate(root, chosen, installer.gate_config(root)) == {}


def stand_in(folder: Path, says: str) -> Path:
    folder.mkdir(parents=True, exist_ok=True)
    for name in ("bun", "bunx"):
        program = folder / name
        program.write_text(f"#!/bin/sh\necho {says}\n")
        program.chmod(0o755)
    return folder


def says_arguments(store: Path) -> Path:
    (store / "bun").write_text('#!/bin/sh\necho pinned "$@" "$(command -v bun)"\n')
    (store / "bunx").write_text("#!/bin/sh\necho unread\n")
    return store / "bun"


@pytest.fixture
def store(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A tool store and a Bun of another version first on PATH."""
    data = tmp_path / "store"
    monkeypatch.setenv("HARD_ENG_NATIVE_DATA_DIR", str(data))
    other = stand_in(tmp_path / "other", "1.0.0")
    monkeypatch.setenv("PATH", f"{other}{os.pathsep}{os.environ['PATH']}")
    return data / "installs" / "bun" / BUN / "bin"


def gate_output(role: str, command: list[str], directory: Path) -> str:
    with (directory / "out.txt").open("w+") as out:
        run_gate_command(role, command, directory, 30, out, sys.stderr)
        out.seek(0)
        return out.read().strip()


def test_a_bun_tests_gate_starts_the_pinned_bun_from_the_store(
    tmp_path: Path, store: Path
) -> None:
    """Regression #1616: the coverage input comes from the pinned Bun, as in CI, not from the Bun first on PATH."""
    bun = says_arguments(stand_in(store, "pinned"))
    for role in ("tests", "tests-behind-utc"):
        for command, start in (
            (["bun", "test"], "test"),
            (["bun", "run", "test"], "run test"),
            (["bunx", "x"], "x x"),
        ):
            assert gate_output(role, command, tmp_path) == f"pinned {start} {bun}"


def test_a_bun_tests_gate_stops_when_the_store_has_no_pinned_bun(
    tmp_path: Path, store: Path
) -> None:
    del store
    with pytest.raises(ValueError) as stop:
        run_gate_command("tests", ["bun", "test"], tmp_path, 30, None, sys.stderr)
    assert str(stop.value) == (
        f"The tests gate makes coverage only with the pinned Bun {BUN}, and the tool "
        "store has no bun of it; the gate's own bun is Bun 1.0.0. Run "
        "`python3 .hooks/hard-eng.py check --full` once with a network connection to "
        "install the pinned tools."
    )


def test_a_tests_gate_that_does_not_start_bun_keeps_its_path(
    tmp_path: Path, store: Path
) -> None:
    stand_in(store, "pinned")
    command = [sys.executable, "-c", "import os; print(os.environ['PATH'])"]
    assert gate_output("tests", command, tmp_path) == os.environ["PATH"]
    assert gate_output("lockfiles", ["bun", "install"], tmp_path) == "1.0.0"
    assert gate_output("performance", ["bun", "test"], tmp_path) == "1.0.0"


def tool_batches(monkeypatch: pytest.MonkeyPatch) -> list[list[str]]:
    """The tools of each batch that a check asks for, with none installed."""
    batches: list[list[str]] = []

    def batch(selected: list[str], timeout: float) -> None:
        del timeout
        batches.append(selected)

    monkeypatch.setattr(tool_setup, "provision_batch", batch)
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
    return batches


def test_the_tool_batch_gets_the_pinned_bun_only_for_a_bun_tests_gate(
    tmp_path: Path, store: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    del store
    batches = tool_batches(monkeypatch)
    before = os.environ["PATH"]
    lint = {"name": "format-lint", "command": ["biome", "ci", "."]}

    def group(language: str, tests: list[str]) -> Group:
        gate = {"name": "tests", "role": "tests", "command": tests}
        return {"path": ".", "language": language, "checks": [lint, gate]}

    for checked in (group("python", ["pytest"]), group("javascript", ["npx", "x"])):
        tool_setup.provision_tools(tmp_path, [checked], 30)
    tool_setup.provision_tools(tmp_path, [group("javascript", ["bun", "test"])], 30)
    biome = tool_setup.package_spec("biome")
    assert batches == [[biome], [biome], [biome, f"bun@{BUN}"]]
    assert os.environ["PATH"] == before


def test_a_store_bun_already_on_path_stays_there(
    store: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    store.mkdir(parents=True)
    monkeypatch.setenv("PATH", f"{os.environ['PATH']}{os.pathsep}{store}")
    before = os.environ["PATH"]
    listed = json.dumps({"PATH": os.pathsep.join([str(store), before])})
    tool_setup.export_tool_paths(listed, store.parents[3])
    assert os.environ["PATH"] == before


def test_the_native_tool_list_names_the_pinned_bun_for_a_bun_tests_gate(
    tmp_path: Path,
) -> None:
    lint = {"name": "format-lint", "command": ["biome", "ci", "."]}
    tests = {"name": "tests", "role": "tests", "command": ["bun", "test"]}
    group: Group = {"path": ".", "language": "javascript", "checks": [lint, tests]}
    biome = tool_setup.package_spec("biome")
    assert tool_setup.required_native_packages(tmp_path, [group]) == [
        biome,
        f"bun@{BUN}",
    ]
    group["checks"] = [lint]
    assert tool_setup.required_native_packages(tmp_path, [group]) == [biome]


def test_a_path_qualified_bun_tests_gate_starts_the_store_executable(
    tmp_path: Path, store: Path
) -> None:
    bun = says_arguments(stand_in(store, "pinned"))
    stand_in(tmp_path / "node_modules" / ".bin", "project")
    command = ["./node_modules/.bin/bun", "test", "--coverage"]
    found = gate_output("tests", command, tmp_path)
    assert found == f"pinned test --coverage {bun}"
    assert gate_output("performance", command, tmp_path) == "project"


def test_a_bunx_tests_gate_starts_the_store_bun_with_x(
    tmp_path: Path, store: Path
) -> None:
    bun = says_arguments(stand_in(store, "pinned"))
    (store / "bunx").unlink()
    found = gate_output("tests", ["bunx", "tsc", "--noEmit"], tmp_path)
    assert found == f"pinned x tsc --noEmit {bun}"


def test_a_store_folder_without_a_runnable_bun_stops_with_the_incomplete_line(
    tmp_path: Path, store: Path
) -> None:
    stand_in(store, "pinned")
    (store / "bun").chmod(0o644)
    with pytest.raises(ValueError) as stop:
        run_gate_command("tests", ["bunx", "x"], tmp_path, 30, None, sys.stderr)
    assert str(stop.value) == (
        f"The tests gate makes coverage only with the pinned Bun {BUN}, and the tool "
        f"store's Bun {BUN} is incomplete: its bun is absent or cannot run. Remove "
        f"the folder `{store.parent}`, then run `python3 .hooks/hard-eng.py check "
        "--full` once with a network connection to install the pinned tools."
    )


def test_the_incomplete_store_step_makes_the_full_check_install_the_pinned_bun(
    tmp_path: Path, store: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import shlex
    import shutil
    import subprocess

    stand_in(store, "pinned")
    (store / "bun").unlink()
    offline = tmp_path / "mise"
    offline.write_text(
        f"#!/bin/sh\necho {shlex.quote(json.dumps({'PATH': str(store)}))}\n"
    )
    offline.chmod(0o755)
    calls: list[list[str]] = []

    def mise(
        command: list[str],
        arguments: list[str],
        storage: Path,
        environment: dict[str, str],
        timeout: float,
    ) -> subprocess.CompletedProcess[str]:
        del command, storage, environment, timeout
        calls.append(arguments)
        return subprocess.CompletedProcess(arguments, 0, '{"PATH": ""}', "")

    monkeypatch.setattr(tool_setup, "run_mise", mise)
    batch = [f"bun@{BUN}"]

    def full_check() -> None:
        data = {"PATH": os.environ["PATH"], "MISE_DATA_DIR": str(store.parents[3])}
        tool_setup._install_and_export(batch, tmp_path, data, offline, 30)

    full_check()
    assert calls == []
    with pytest.raises(ValueError) as stop:
        run_gate_command("tests", ["bun", "test"], tmp_path, 30, None, sys.stderr)
    shutil.rmtree(str(stop.value).split("`")[1])
    full_check()
    assert calls[0] == ["install", *batch]


def test_the_stop_step_keeps_the_tests_gate_when_ci_owns_full_checks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import process_group
    import ship_actions
    import shipping
    from gate_schedule import CI_LEAVES
    from reports import quick_groups

    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)

    def policy(root: Path, required: bool = False) -> object:
        del root, required
        return object()

    def leaves(root: Path, chosen: object) -> bool:
        del root, chosen
        return True

    monkeypatch.setattr(shipping, "load_policy", policy)
    monkeypatch.setattr(ship_actions, "base_leaves_checks_to_ci", leaves)
    gate = {"name": "tests", "role": "tests", "command": ["bun", "test"]}
    group: Group = {"path": ".", "language": "javascript", "checks": [gate]}

    def asked(words: Sequence[str]) -> list[str]:
        quick, full = "--quick" in words, "--full" in words
        owned = process_group.leaves_full_check_to_ci(tmp_path, quick, full, None)
        chosen = quick_groups(tmp_path, [group], quick, ci_owned=owned)
        return bun_reach.bun_tests_batch(chosen)

    step = bun_reach.MISSING_PIN.split("`")[1].split()
    try:
        assert step[:3] == ["python3", ".hooks/hard-eng.py", "check"]
        assert asked(step[2:]) == [f"bun@{BUN}"]
        assert asked(["check"]) == []
    finally:
        CI_LEAVES.clear()


def test_the_added_paths_leave_out_the_store_bun(store: Path) -> None:
    data = store.parents[3]
    biome = data / "installs" / "npm-biomejs-biome" / "2.0.0" / "bin"
    for folder in (biome, store):
        folder.mkdir(parents=True, exist_ok=True)
    before = os.environ["PATH"]
    listed = json.dumps({"PATH": os.pathsep.join([str(biome), str(store), before])})
    tool_setup.export_tool_paths(listed, data)
    assert os.environ["PATH"] == os.pathsep.join([str(biome.resolve()), before])


SHELL_FORMS = [
    ["sh", "-c", "bun test --coverage"],
    ["bash", "-c", "cd . && CI=1 bun test"],
    ["/bin/sh", "-ec", "exec bun test"],
    ["bash", "-c", "(bunx vitest)"],
    ["sh", "-c", "if true; then bun test; fi"],
    ["sh", "-c", "true\nenv A=1 bun test"],
    ["sh", "-c", "bun -v >/dev/null && bun i >/dev/null && bun run test"],
    ["bash", "-e", "-c", "bun test"],
    ["bash", "-euo", "pipefail", "-c", "bun test"],
]
NPX_FORMS = [
    ["npx", "bun", "test"],
    ["npx", "--yes", "bun", "test"],
    ["npx", "-y", "bun", "test"],
]
LOGIN_FORMS = [["bash", "-lc", "bun test"], ["bash", "--login", "-c", "bun test"]]


@pytest.mark.parametrize("command", SHELL_FORMS, ids=" ".join)
def test_a_shell_tests_gate_gets_the_store_bun_first_on_path(
    tmp_path: Path, store: Path, command: list[str]
) -> None:
    """Regression #1616: a Bun that a shell starts was the one first on PATH, so its coverage differed from CI."""
    stand_in(store, "pinned")
    assert gate_output("tests", command, tmp_path) == "pinned"
    assert gate_output("performance", command, tmp_path) == "1.0.0"


@pytest.mark.parametrize("command", NPX_FORMS, ids=" ".join)
def test_an_npx_bun_tests_gate_starts_the_store_bun(
    tmp_path: Path, store: Path, command: list[str]
) -> None:
    """Regression #1616: npx runs its own copy of the npm package `bun` and does not read PATH, so the gate starts the store's Bun itself."""
    bun = says_arguments(stand_in(store, "pinned"))
    assert gate_output("tests", command, tmp_path) == f"pinned test {bun}"


@pytest.mark.parametrize(
    "command",
    [
        ["sh", "-c", "echo bun"],
        ["sh", "-c", "cat docs/bun/readme"],
        ["sh", "-c", "./tools/bun test"],
        ["sh", "-c", "pytest # && bun test"],
        ["sh", "-c", "echo 'x && bun test'"],
        ["sh", "-c", "bundle exec rspec"],
        ["sh", "bun", "test"],
        ["sh", "--norc", "bun test"],
        ["bash", "run.sh", "-c", "bun test"],
        ["sh", "-c", "bun install --frozen-lockfile && pytest"],
        ["sh", "-c", "bun i; bun add x; bun remove x; bun update; pytest"],
        ["sh", "-c", "bun pm ls && pytest"],
        ["sh", "-c", "if bun --version; then pytest; fi"],
        ["sh", "-c", "bun -v; bun --revision; command -v bun; pytest"],
        ["sh", "-c", 'case "$PM" in\n bun) pytest;;\n *) tox;;\nesac'],
        ["sh", "-c", 'case "$PM" in\n bun|bunx) pytest;;\nesac'],
        ["sh", "-c", "bun() { pytest; }; pytest"],
        ["npx", "vitest", "bun"],
        ["npx", "bun@1.3.0", "test"],
        ["npx", "bunx", "vitest"],
        ["npx", "--package", "bun", "bun", "test"],
        ["npx"],
        ["pytest", "-k", "bun"],
    ],
    ids=" ".join,
)
def test_a_command_that_only_names_bun_is_not_a_bun_tests_gate(
    command: list[str],
) -> None:
    gate: Gate = {"name": "tests", "role": "tests", "command": command}
    group: Group = {"path": ".", "language": "javascript", "checks": [gate]}
    assert bun_reach.bun_tests_batch([group]) == []


@pytest.mark.parametrize(
    "command", [*SHELL_FORMS, *NPX_FORMS, *LOGIN_FORMS], ids=" ".join
)
def test_each_form_that_starts_bun_puts_the_pin_in_the_tool_lists(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, command: list[str]
) -> None:
    batches = tool_batches(monkeypatch)
    gate: Gate = {"name": "tests", "role": "tests", "command": command}
    group: Group = {"path": ".", "language": "javascript", "checks": [gate]}
    tool_setup.provision_tools(tmp_path, [group], 30)
    assert batches == [[f"bun@{BUN}"]]
    assert tool_setup.required_native_packages(tmp_path, [group]) == [f"bun@{BUN}"]


MAKES, STARTS = "makes coverage only with", "starts Bun through a shell and needs"
NPX_VERSION = "npx --no --offline bun --version"


@pytest.mark.parametrize(
    ("command", "does", "name", "found"),
    [
        (["sh", "-c", "bun test"], STARTS, "bun", "1.0.0"),
        (["bash", "-c", "bunx vitest"], STARTS, "bunx", "1.0.0"),
        (["bash", "-euo", "pipefail", "-c", "bun test"], STARTS, "bun", "1.0.0"),
        (["npx", "--yes", "bun", "test"], MAKES, "bun", NPX_VERSION),
    ],
)
def test_a_shell_or_npx_tests_gate_stops_when_the_store_has_no_pinned_bun(
    tmp_path: Path, store: Path, command: list[str], does: str, name: str, found: str
) -> None:
    npx = tmp_path / "other/npx"
    npx.write_text('#!/bin/sh\necho npx "$@"\n')
    npx.chmod(0o755)
    says = f"The tests gate {does} the pinned Bun {BUN}"
    step = "`python3 .hooks/hard-eng.py check --full` once with a network connection"
    with pytest.raises(ValueError) as stop:
        run_gate_command("tests", command, tmp_path, 30, None, sys.stderr)
    assert str(stop.value) == (
        f"{says}, and the tool store has no bun of it; the gate's own {name} is Bun "
        f"{found}. Run {step} to install the pinned tools."
    )
    stand_in(store, "pinned")
    (store / name).unlink()
    with pytest.raises(ValueError) as stop:
        run_gate_command("tests", command, tmp_path, 30, None, sys.stderr)
    assert str(stop.value) == (
        f"{says}, and the tool store's Bun {BUN} is incomplete: its {name} is absent "
        f"or cannot run. Remove the folder `{store.parent}`, then run {step} to "
        "install the pinned tools."
    )


def config_of(*commands: list[str]) -> str:
    gates = [
        {"name": f"t{at}", "role": "tests", "command": command}
        for at, command in enumerate(commands)
    ]
    group = {"name": "a", "path": ".", "language": "javascript", "checks": gates}
    return json.dumps({"version": 1, "packages": [group], "shared": []})


def test_an_update_that_moves_the_pinned_bun_says_which_gates_use_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """#1616: the text of the update that moves the pin of a project whose tests gate starts Bun holds the line one time, so a background update shows it too; nothing else prints it."""
    pin_file, gates_file = ".hooks/tool_setup.py", "hard-eng.gates.json"

    def pin(version: str) -> str:
        return f'TOOL_VERSIONS: dict[str, str] = {{"bun": "{version}"}}\n'

    def nothing(*_: object) -> None:
        return None

    planned: dict[str, str | None] = {}

    def plan(
        *_: object, **__: object
    ) -> tuple[
        dict[str, str | None], dict[str, str | None], tuple[str, str], list[str]
    ]:
        return planned, {}, ("hook", ""), []

    (tmp_path / ".hooks").mkdir()
    (tmp_path / pin_file).write_text(pin("1.4.3"))
    monkeypatch.setattr(update, "update_plan", plan)
    for name in ("commit_update", "local_settings", "retire_local_generation"):
        monkeypatch.setattr(update, name, nothing)
    monkeypatch.setattr(update, "install_planned_hook", nothing)

    updated = (
        "Updated Hard Eng to abc; created an isolated local commit without pushing."
    )

    def added(gates: str, changes: dict[str, str | None]) -> str:
        (tmp_path / gates_file).write_text(gates)
        planned.clear()
        planned.update(changes)
        text = update.install_revision(tmp_path, tmp_path, tmp_path, "abc")
        assert capsys.readouterr().out == ""
        assert text.startswith(updated)
        return text.removeprefix(updated)

    bun, other = ["bun", "test"], ["pytest"]
    line = (
        "\nHard Eng moves its pinned Bun from 1.4.3 to 1.4.5. It gives that Bun to "
        "these tests gates: {}. Other gates use the Bun on PATH."
    )
    moved: dict[str, str | None] = {pin_file: pin("1.4.5")}
    three = config_of(bun, other, ["sh", "-c", "bun test"])
    assert added(three, moved) == line.format("./t0, ./t2")
    assert added(three, {pin_file: pin("1.4.3")}) == ""
    assert added(three, {"a.txt": "x"}) == ""
    assert added(config_of(other), moved) == ""
    assert added(config_of(other), {**moved, gates_file: config_of(bun)}) == (
        line.format("./t0")
    )
