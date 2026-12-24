"""Load the actual installed-script entry points without invoking their CLI."""

import atexit
import importlib.util
import itertools
import json
import os
import re
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable, Generator
from contextlib import contextmanager
from datetime import UTC, datetime
from pathlib import Path
from types import FrameType, ModuleType, SimpleNamespace
from typing import TYPE_CHECKING
from unittest import mock

import pytest
from local_sockets import block_remote_hosts

if TYPE_CHECKING:
    from gate_config import Gate, Group
    from shipping import Shipment, ShippingPolicy

SOURCE = Path(__file__).resolve().parents[1]
WORKFLOW_TEMPLATE = SOURCE / ".github/hard-eng.yml"
# Local fixture commands must not inherit the hosting workflow's event, branches, gate store or cache flags.
_HOST_ENV = "GITHUB_ACTIONS GITHUB_EVENT_NAME GITHUB_EVENT_PATH GITHUB_BASE_REF GITHUB_HEAD_REF GITHUB_REF GITHUB_REF_NAME GITLAB_CI CI_MERGE_REQUEST_IID CI_MERGE_REQUEST_TARGET_BRANCH_NAME CI_COMMIT_BRANCH GITHUB_REPOSITORY HARD_ENG_GATE_STORE MISE_CACHE_HIT NATIVE_CACHE_HIT HARD_ENG_NATIVE_DATA_DIR"
for _name in _HOST_ENV.split():
    os.environ.pop(_name, None)
SEAL = Path(tempfile.mkdtemp(prefix=f"hard-eng-seal-{os.getpid()}-"))
atexit.register(shutil.rmtree, SEAL, ignore_errors=True)
# Fixture repositories must not take signing, hooks, branch names or a guessed commit name from the developer. They are thrown away, so Git spends no time to compress them.
(SEAL / "gitconfig").write_text(
    "[user]\n\tuseConfigOnly = true\n[core]\n\tcompression = 0\n\tlooseCompression = 0\n"
)
os.environ["GIT_CONFIG_GLOBAL"] = str(SEAL / "gitconfig")
# Nor the developer's gh sign-in or default Git ignore file; bytecode is written as in CI.
(SEAL / "gh").write_text("#!/bin/sh\nexit 1\n")
(SEAL / "gh").chmod(0o755)
(SEAL / "config").mkdir()
os.environ["PATH"] = f"{SEAL}{os.pathsep}{os.environ.get('PATH', '')}"
os.environ["XDG_CONFIG_HOME"] = str(SEAL / "config")
# agent-browser sockets need a path under 104 bytes, which the usual macOS temp folder leaves no room for.
BROWSER_SEAL = Path(
    tempfile.mkdtemp(prefix=f"hard-eng-seal-{os.getpid()}-", dir="/tmp")
)
atexit.register(shutil.rmtree, BROWSER_SEAL, ignore_errors=True)
os.environ["AGENT_BROWSER_SOCKET_DIR"] = str(BROWSER_SEAL)
os.environ.pop("PYTHONDONTWRITEBYTECODE", None)
sys.path[:0] = [str(SOURCE / ".hooks"), str(SOURCE)]
from process_group import drop_git_location

drop_git_location()
CODEBASE_MEMORY = {
    "command": "sh",
    "args": [
        "-c",
        'exec python3 "$(git rev-parse --show-toplevel)/.hooks/codebase-memory-mcp.py"',
    ],
}

import gate_config
import process_group
import runner_fixture
import source_trees
import stale_updates
import text_readers
import update
import update_runner

DEAD_SEAL = re.compile(r"hard-eng-seal-(\d+)-[a-z0-9_]{8}")
RUN_TOOLS = "HARD_ENG_TEST_RUN_TOOLS"
IN_WORKER = "PYTEST_XDIST_WORKER" in os.environ


def remove_dead_seals(temporary: Path) -> None:
    """A signal kills a test process before its exit cleanup; each run removes the seal folders whose owner has ended, and a live owner keeps its folder."""
    for path in temporary.iterdir():
        owner = DEAD_SEAL.fullmatch(path.name)
        if (
            owner
            and not path.is_symlink()
            and path.is_dir()
            and not stale_updates.alive(int(owner[1]))
        ):
            shutil.rmtree(path, ignore_errors=True)


if not IN_WORKER:
    for temporary in {Path(tempfile.gettempdir()), BROWSER_SEAL.parent}:
        remove_dead_seals(temporary)
stop_listed_brokers = process_group.stop_idle_codex_brokers
stale_updates.prune_shared_caches = lambda *_args, **_kwargs: None
CACHED_ROLES = gate_config.CACHED_ROLES
# Each gate run in a test runs; only the cache's own tests turn the cache on.
gate_config.CACHED_ROLES = frozenset()


def below(
    rows: list[process_group.Process], roots: set[int]
) -> list[process_group.Process]:
    """The rows of these processes and of each process that they started."""
    mine = set(roots)
    while more := {row.pid for row in rows if row.parent in mine} - mine:
        mine |= more
    return [row for row in rows if row.pid in mine]


def keep_machine_brokers(
    table: list[process_group.Process] | None = None,
) -> tuple[int, int]:
    """A test stops only brokers that it started: not the developer's, not another test's."""
    return stop_listed_brokers(below(table or [], {os.getpid()}))


process_group.stop_idle_codex_brokers = keep_machine_brokers


def run_tool_folder() -> Path:
    """The main process makes the run's tool folder in its own seal folder and passes the path on; its xdist workers use it, so a run installs its tools once."""
    if IN_WORKER:
        return Path(os.environ[RUN_TOOLS])
    folder = SEAL / "runner" / "hard-eng-tools"
    os.environ[RUN_TOOLS] = str(folder)
    return folder


RUN_TOOL_FOLDER = run_tool_folder()
os.environ.setdefault(
    "BUN_INSTALL_CACHE_DIR",
    str(Path(tempfile.gettempdir()) / "hard-eng-test-downloads"),
)


def session_tool_folder() -> Path:
    """Tools install once for a test run, not once for each test."""
    return RUN_TOOL_FOLDER


text_readers.tool_folder = session_tool_folder


def share_session_tools(temporary: Path) -> None:
    """Tools sit in the temporary folder, which child processes read too, so it links to the session's."""
    session_tool_folder().mkdir(parents=True, exist_ok=True)
    (temporary / "hard-eng-tools").symlink_to(
        session_tool_folder(), target_is_directory=True
    )


@pytest.fixture
def own_browsers(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """Ship cleanup removes old browser copies; a test's copies live in its own folder, never this machine's."""
    import browser_engine

    folder = tmp_path / "browsers"
    monkeypatch.setattr(browser_engine, "browsers_folder", lambda: folder)
    monkeypatch.setattr(browser_engine, "agent_browser", lambda: None)
    monkeypatch.delenv("RUNNER_TEMP", raising=False)
    return folder


@pytest.hookimpl(tryfirst=True)
def pytest_configure(config: pytest.Config) -> None:
    """A direct run with no `--basetemp` keeps its tests in its own seal folder, which its exit or the next run's sweep removes; xdist hands each worker a folder below it."""
    if not IN_WORKER and config.option.basetemp is None:
        config.option.basetemp = str(SEAL / "t")


def pytest_sessionfinish() -> None:
    """The capture tests share one browser per worker; it closes when the worker's tests end."""
    if capture := sys.modules.get("ui_capture"):
        capture.close_shared()


@pytest.fixture(autouse=True)
def own_temporary(
    tmp_path: Path,
    tmp_path_factory: pytest.TempPathFactory,
    monkeypatch: pytest.MonkeyPatch,
) -> Path:
    """Each test gets its own temporary folder beside its tmp_path, so an update sweep never reaches this machine's or another test's; tmp_path starts first, so pytest removes it only after the test's patches are undone. Each test also starts outside a static run, with no gate left to CI and no install result of an earlier test's check."""
    from gate_schedule import CI_LEAVES, STATIC_RUN
    from process_group import INSTALLS

    CI_LEAVES.clear()
    STATIC_RUN.clear()
    INSTALLS.clear()
    return isolate_temporary(tmp_path_factory.mktemp("temporary"), monkeypatch)


def isolate_temporary(folder: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A Mac reaches its temporary folder through a link, so each test does too."""
    (folder / "real").mkdir()
    share_session_tools(folder / "real")
    (folder / "tmp").symlink_to(folder / "real", target_is_directory=True)
    monkeypatch.setenv("TMPDIR", str(folder / "tmp"))
    monkeypatch.setattr(tempfile, "tempdir", None)
    return Path(tempfile.gettempdir())


def spawner(pid_file: Path) -> list[str]:
    """A command whose own child outlives it unless its whole process group is stopped."""
    child = "import time; time.sleep(60)"
    return [
        sys.executable,
        "-c",
        (
            "import subprocess, sys, time; "
            f"child = subprocess.Popen([sys.executable, '-c', {child!r}]); "
            f"open({str(pid_file)!r}, 'w').write(str(child.pid)); time.sleep(60)"
        ),
    ]


def running(pid_file: Path) -> bool:
    state = subprocess.run(
        ["ps", "-o", "stat=", "-p", pid_file.read_text()],
        capture_output=True,
        text=True,
        check=False,
    ).stdout.strip()
    return bool(state) and not state.startswith("Z")


def gone(pid_file: Path) -> bool:
    """A killed process can stay scheduled for a moment on a loaded machine."""
    deadline = time.monotonic() + 5
    while running(pid_file):
        if time.monotonic() > deadline:
            return False
        time.sleep(0.05)
    return True


def load_module(name: str, path: Path) -> ModuleType:
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


block_remote_hosts()


def git(root: Path, *arguments: str) -> str:
    return subprocess.check_output(["git", *arguments], cwd=root, text=True).strip()


def commit(root: Path, message: str) -> str:
    git(root, "add", ".")
    git(root, "commit", "-qm", message)
    return git(root, "rev-parse", "HEAD")


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol() -> Generator[None, object, object]:
    """A test that runs a hook in this process leaves the handlers of the run, so a time limit or a cancel still stops it."""
    stops = (signal.SIGTERM, signal.SIGHUP, signal.SIGALRM)
    held = {number: signal.getsignal(number) for number in stops}
    try:
        return (yield)
    finally:
        for number, handler in held.items():
            signal.signal(number, handler)


def skill_folders(root: Path) -> list[Path]:
    """Each skill of a checkout: a folder, or a link to one that a submodule owns, also when the link is broken. A plain file in the skills folder is not a skill, and neither is a folder that git ignores, such as what the setup of a removed skill left behind."""
    names = sorted(
        entry.name
        for entry in (root / ".agents/skills").iterdir()
        if entry.is_symlink() or entry.is_dir()
    )
    ignored = subprocess.run(
        ["git", "check-ignore", *(f".agents/skills/{name}" for name in names)],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    ).stdout.splitlines()
    return [
        root / ".agents/skills" / name
        for name in names
        if f".agents/skills/{name}" not in ignored
    ]


def assert_skill_removed(target: Path, skill: str, installed: set[str]) -> None:
    """The head commit deleted each installed file of one skill and its link, and kept the other skills."""
    deleted = git(
        target,
        "diff-tree",
        "--no-commit-id",
        "--name-only",
        "--diff-filter=D",
        "-r",
        "HEAD",
    )
    assert set(deleted.splitlines()) == installed
    assert not (target / skill).exists()
    assert not (target / ".claude/skills" / Path(skill).name).is_symlink()
    assert (target / ".claude/skills/he/SKILL.md").is_file()


def init(root: Path) -> None:
    """A run reads the index once; each test builds its own repository, so a new one forgets the proofs."""
    import generated_marks

    generated_marks.reset()
    root.mkdir()
    subprocess.run(["git", "init", "-q", str(root)], check=True)
    with (root / ".git/config").open("a") as config:
        config.write("[user]\n\tname = Fixture\n\temail = fixture@example.invalid\n")


def seed_repo(tmp_path: Path, files: dict[str, str], name: str = "repo") -> Path:
    root = tmp_path / name
    root.parent.mkdir(parents=True, exist_ok=True)
    init(root)
    for rel, content in files.items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content)
    commit(root, "seed")
    return root


def change(tmp_path: Path, name: str, before: str, after: str) -> Path:
    root = tmp_path / "repo"
    root.parent.mkdir(exist_ok=True)
    init(root)
    (root / "README.md").write_text("fixture\n")
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(before)
    commit(root, "baseline")
    (root / name).write_text(after)
    return root


def flutter_project(tmp_path: Path, before: str, after: str, flutter: bool) -> Path:
    root = change(tmp_path, "lib/screen.dart", before, before)
    (root / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [
                    {"name": "app", "path": ".", "language": "dart"},
                    {"name": "tool", "path": "tool", "language": "dart"},
                ],
                "shared": [],
            }
        )
    )
    sdk = (
        "dependencies:\n  flutter:\n    sdk: flutter\n"
        if flutter
        else "environment:\n  sdk: ^3.11.0\n"
    )
    (root / "pubspec.yaml").write_text(f"name: app\n{sdk}")
    commit(root, "project files")
    (root / "lib/screen.dart").write_text(after)
    return root


def add_origin(root: Path) -> Path:
    git(root, "branch", "-M", "main")
    remote = root.parent / "origin.git"
    git(root, "clone", "--bare", str(root), str(remote))
    git(root, "remote", "add", "origin", str(remote))
    return remote


@pytest.fixture
def installer() -> ModuleType:
    return load_module("installer", SOURCE / "setup.py")


@pytest.fixture
def repository(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    root = tmp_path / "repository"
    init(root)
    git(root, "commit", "--allow-empty", "-qm", "baseline")
    return root


def plan_document() -> str:
    return """# Fixture command behavior
Status: Complete
## Outcome + scope
Verify fixture command exits; no product release.
## Sources + coverage
Sources: N/A — the request is the only source.
## Repository context
The test creates commands in a temporary Git repository.
Same cause: N/A — fixture command, not a fix.
Single source: N/A — fixture command owns no rule.
## Decisions + authorization
Blockers: None
Handoff: Approval
Authorized test fixture; no external actions.
## Acceptance + steps
- [x] Observe the configured command exit → N/A — fixture plan has no product test.
## Baseline + execution
Result: Passed
Evidence: Controlled fixture baseline; not production acceptance.
One test actor.
## Risks + recovery
N/A — temporary fixture is removed by pytest.
## ux_reference
N/A — fixture commands have no visual interface.
## Verification
Result: Passed
Evidence: The test asserts the observed command exit; this is fixture data.
Real service: N/A — the fixture command calls no outside service.
E2E: Passed — fixture command is invoked through the native CLI and its exit is asserted.
Retro: None — fixture command, no check failed.
"""


@pytest.fixture
def completed_plan() -> str:
    return plan_document()


def ready_plan(plan: str) -> str:
    return plan.replace("Status: Complete", "Status: Ready").replace("[x]", "[ ]")


def draft_plan(plan: str, handoff: str, blockers: str) -> str:
    return (
        plan.replace("Status: Complete", "Status: Draft")
        .replace("Blockers: None", f"Blockers: {blockers}")
        .replace("Handoff: Approval", f"Handoff: {handoff}")
    )


def plan_stage(tmp_path: Path, plan: str, *, changed: bool = True) -> str:
    import plans

    path = tmp_path / "PLAN.md"
    path.write_text(plan)
    return plans.validate_plan(path, changed=changed)


def install_ux_reference(root: Path) -> None:
    """Put the UX reference where an installed project holds it, for the plan check that reads its rule labels."""
    path = ".agents/skills/he-plan/references/ux.md"
    (root / path).parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(SOURCE / path, root / path)


def ux_rules_block(**verdicts: str) -> str:
    """A UX Rules field with one line for each Usability rule; a keyword replaces the rule's `Verdict — text`."""
    from plans import usability_rules

    lines = ["Rules: Judged the proposed image at 375 and 1280 px."]
    for label, units in usability_rules():
        key = label.replace(" ", "_").replace("-", "_")
        default = "Pass — " + (", ".join(f"4 {unit}" for unit in units) or "checked")
        default += " (helper lines)" if "removed" in units else ""
        lines.append(f"- {label}: {verdicts.get(key, default)}")
    return "\n".join(lines)


def with_jobs(plan: str) -> str:
    """The plan with the role and job table that a plan with a screen change holds."""
    jobs = (
        "| Role | Job on the screen | Proof row |\n| --- | --- | --- |\n"
        "| Visitor | Read the account label | Observe the configured command exit |\n\n"
    )
    return plan.replace("## Sources + coverage", jobs + "## Sources + coverage")


@pytest.fixture
def visual_plan(completed_plan: str) -> str:
    return with_jobs(completed_plan).replace(
        "N/A — fixture commands have no visual interface.",
        "Result: Passed\n"
        "Evidence: Synthetic capture contract for this test, not app acceptance.\n"
        "Surface: Existing — /account, rendered by app/account/page.tsx\n"
        "Before: ![Before](https://example.test/account-before.png)\n"
        "Proposed: ![Proposed](https://example.test/account-proposed.png)\n"
        "Controls: None — the fixture changes only wording.\n"
        "Capture: Native browser test account.spec.ts passed the route and screen assertions.\n"
        "Review: Inspected both account captures at the same viewport; only the proposed label differs.\n"
        + ux_rules_block(),
    )


PRODUCT_LINK = re.compile(r"\[([^\]]+)\]\([^)]+\)")


def product_docs() -> dict[str, str]:
    """This repository's product and design docs with each link cut to its label, so a fixture project holds no link to a file it lacks."""
    return {
        name: PRODUCT_LINK.sub(r"\1", (SOURCE / name).read_text())
        for name in ("PRODUCT.md", "DESIGN.md")
    }


def count_hook_calls(run: Callable[[], object]) -> int:
    """How many calls the hook code makes in one run, to Python and to built-in functions."""
    hooks = str(SOURCE / ".hooks")
    calls = [0]

    def watch(frame: FrameType, event: str, _: object) -> None:
        if event == "call":
            caller = frame.f_back
            calls[0] += caller is not None and caller.f_code.co_filename.startswith(
                hooks
            )
        elif event == "c_call":
            calls[0] += frame.f_code.co_filename.startswith(hooks)

    run()
    sys.setprofile(watch)
    try:
        run()
    finally:
        sys.setprofile(None)
    return calls[0]


def hook_files() -> list[Path]:
    """The hook files that a selective copy of `.hooks` needs: the Python files and the starter lines that a check reads."""
    hooks = SOURCE / ".hooks"
    return [*sorted(hooks.glob("*.py")), hooks / "doc_starters.txt"]


def copy_product_docs(target: Path) -> None:
    for name, text in product_docs().items():
        (target / name).write_text(text)


runner = pytest.fixture(runner_fixture.isolated_runner)


def use_installed_mise(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """Stand in for the installed launcher when a test observes mise's own commands."""
    import tool_setup

    @contextmanager
    def launcher(*_arguments: object) -> Generator[Path]:
        yield tmp_path / "launcher/mise"

    monkeypatch.setattr(tool_setup, "mise_launcher", launcher)


def default_policy() -> "ShippingPolicy":
    return {
        "base": "main",
        "checks": ["hard-eng"],
        "ui_paths": [],
        "ui_library": [],
        "ci_seconds": 180.0,
        "pre_push_seconds": 180.0,
        "pre_push_mutation_seconds": 120.0,
        "pre_push_checks": "local",
        "delivery": [],
    }


@pytest.fixture
def shipping_policy() -> "ShippingPolicy":
    return default_policy()


def secrets_gates() -> list[dict[str, object]]:
    template = json.loads(
        (SOURCE / ".agents/skills/he/templates/hard-eng.javascript.json").read_text()
    )
    return [
        gate
        for gate in template["shared"]
        if gate.get("role") in {"secrets-files", "secrets-history"}
    ]


@pytest.fixture(scope="session")
def release_template(tmp_path_factory: pytest.TempPathFactory) -> tuple[Path, str]:
    """One installed project per test process; each test receives its own copy."""
    root = tmp_path_factory.mktemp("release")
    source, target = root / "source", root / "target"
    shipping_policy = default_policy()
    init(source)
    for name in (".hooks", ".agents", ".github"):
        shutil.copytree(
            SOURCE / name,
            source / name,
            ignore=shutil.ignore_patterns(
                "__pycache__", "skill-sources", "node_modules"
            ),
        )
    shutil.copytree(SOURCE / ".claude/rules", source / ".claude/rules")
    shutil.copytree(SOURCE / ".claude/output-styles", source / ".claude/output-styles")
    for name in (
        "setup.py",
        "setup.sh",
        "AGENTS.md",
        "PRODUCT.md",
        "DESIGN.md",
        ".gitignore",
        "pyproject.toml",
        "uv.lock",
    ):
        shutil.copyfile(SOURCE / name, source / name)
    (source / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [],
                "shared": [
                    {
                        "name": "source-check",
                        "command": ["python3", "-c", "print('SOURCE_CHECK')"],
                    }
                ],
            }
        )
    )
    old = commit(source, "source baseline")
    init(target)
    (target / "package.json").write_text(
        json.dumps(
            {
                "private": True,
                "scripts": {
                    "test:coverage": "bun test --coverage",
                    "test:performance": "bun test perf",
                },
            }
        )
    )
    (target / "bun.lock").write_text('{"lockfileVersion": 1}\n')
    (target / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": [], "shipping": shipping_policy})
    )
    subprocess.run(
        [sys.executable, str(source / "setup.py"), str(target)],
        check=True,
        capture_output=True,
    )
    copy_product_docs(target)
    installed_gates = json.loads((target / "hard-eng.gates.json").read_text())
    (target / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": installed_gates["packages"],
                "shared": [
                    {
                        "name": "application-check",
                        "command": ["python3", "-c", "raise SystemExit(1)"],
                    },
                    {
                        "name": "actionlint",
                        "role": "workflows",
                        "command": ["actionlint"],
                    },
                    {
                        "name": "zizmor",
                        "role": "ci-security",
                        "command": ["zizmor", "."],
                    },
                    *secrets_gates(),
                ],
            }
        )
    )
    (target / "project.txt").write_text("original\n")
    commit(target, "installed baseline")
    for project in (source, target):
        git(project, "repack", "-adq")
    reference = source / ".agents/skills/he/references/workflow.md"
    reference.write_text(reference.read_text() + "\nUpdated fixture instruction.\n")
    return root, old


@pytest.fixture
def release(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    release_template: tuple[Path, str],
) -> Generator[tuple[Path, Path, str]]:
    template, old = release_template
    source, target = tmp_path / "source", tmp_path / "target"
    for name in ("source", "target"):
        shutil.copytree(template / name, tmp_path / name, symlinks=True)
    monkeypatch.setenv("GIT_CONFIG_COUNT", "1")
    monkeypatch.setenv("GIT_CONFIG_KEY_0", f"url.{source.as_uri()}.insteadOf")
    monkeypatch.setenv(
        "GIT_CONFIG_VALUE_0", f"https://github.com/{update.UPSTREAM}.git"
    )
    source_trees.forget_all()
    yield source, target, old
    source_trees.forget_all()


@pytest.fixture
def feature(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, Path, Path]:
    source, target, _ = release
    remote = add_origin(target)
    git(target, "switch", "-qc", "feature/work")
    monkeypatch.setattr(update_runner.signal, "signal", mock.Mock())
    return source, target, remote


def remove_application(target: Path) -> None:
    """The installed project keeps no package: no manifest and no group."""
    (target / "package.json").unlink()
    gates = target / "hard-eng.gates.json"
    config = json.loads(gates.read_text())
    config["packages"] = []
    gates.write_text(json.dumps(config))


def migrates_to_template(root: Path, old: str) -> None:
    """An old generated workflow becomes today's template, which then needs no change."""
    from ci_setup import configure_ci

    template = WORKFLOW_TEMPLATE.read_text()
    path = root / ".github/workflows/hard-eng.yml"
    path.parent.mkdir(parents=True)
    path.write_text(old)
    changes: dict[str, str] = {}
    configure_ci(root, SOURCE, {"packages": [], "shared": []}, changes)
    assert changes == {".github/workflows/hard-eng.yml": template}
    path.write_text(template)
    changes.clear()
    configure_ci(root, SOURCE, {"packages": [], "shared": []}, changes)
    assert changes == {}


def gate(name: str, code: str, **options: object) -> dict[str, object]:
    return {"name": name, "command": [sys.executable, "-c", code], **options}


def pass_one_check(
    runner: ModuleType, root: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_times

    monkeypatch.setattr(gate_times, "GATE_FLOOR_SECONDS", 1)
    configure(root, [gate("suite", "pass")])
    assert runner.check(timeout=120) == 0


def hang_one_check(root: Path) -> None:
    configure(root, [gate("suite", "import time; time.sleep(60)")])


def configure(root: Path, checks: list[dict[str, object]]) -> None:
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": checks})
    )


def pin_ruff(root: Path, version: str) -> None:
    (root / ".hooks/tool_setup.py").write_text(
        f"TOOL_VERSIONS: dict[str, str] = {{'ruff': '{version}'}}\n"
    )


def lint_gated(root: Path) -> "list[Group]":
    lint: Gate = {"name": "lint", "role": "lint", "command": ["ruff"]}
    packages: list[Group] = []
    gates = {"version": 1, "shared": [lint], "packages": packages}
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    pin_ruff(root, "1.0")
    commit(root, "gates")
    return [{"path": ".", "checks": [lint]}]


@pytest.fixture
def site(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Generator[str]:
    from test_browser import serve_pages

    yield from serve_pages(tmp_path, monkeypatch)


@pytest.fixture
def browser(monkeypatch: pytest.MonkeyPatch) -> ModuleType:
    from test_browser import load_browser

    return load_browser(monkeypatch)


OLD = int(datetime(2020, 1, 1, tzinfo=UTC).timestamp())
FUTURE = int(datetime(2100, 1, 1, tzinfo=UTC).timestamp())
PASSED_AT = datetime(2030, 1, 15, 12, tzinfo=UTC).timestamp()
GITIGNORE = "__pycache__/\nnode_modules/\n.hard-eng/\n.venv/\n.env\ntarget/\nbuild/\n"


def passed_at() -> float:
    return PASSED_AT


def freeze_pass_clock(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(process_group, "time", SimpleNamespace(time=passed_at))


def old_log(log: Path) -> None:
    log.write_text(re.sub(r"(> )\d+( [+-]\d{4})", rf"\g<1>{OLD}\g<2>", log.read_text()))


def git_path(root: Path, name: str) -> Path:
    return Path(git(root, "rev-parse", "--path-format=absolute", "--git-path", name))


def age_branch(root: Path, name: str) -> None:
    old_log(git_path(root, f"logs/refs/heads/{name}"))


def build_primary(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Path:
    monkeypatch.setenv("CODEX_HOME", str(tmp_path / "codex"))
    (repository / ".gitignore").write_text(GITIGNORE)
    (repository / "tracked.txt").write_text("one\n")
    (repository / "Cargo.toml").write_text("[package]\n")
    commit(repository, "files")
    remote = add_origin(repository)
    web = "https://github.com/fixture/project.git"
    git(repository, "remote", "set-url", "origin", web)
    git(repository, "config", f"url.{remote}.insteadOf", web)
    age_branch(repository, "main")
    return repository


@pytest.fixture
def primary(repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    return build_primary(repository, tmp_path, monkeypatch)


@pytest.hookimpl(trylast=True)
def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    """Start each long scan case in the first batch of a different xdist worker, because xdist hands a worker a run of neighbouring tests, or one test each in a small run."""
    scans = [item for item in items if item.get_closest_marker("scan")]
    rest = [item for item in items if not item.get_closest_marker("scan")]
    workers = int(os.environ.get("PYTEST_XDIST_WORKER_COUNT", "1"))
    if len(items) < 2 * workers:
        items[:] = [*scans, *rest]
        return
    batch = max(len(items) // workers // 4, 2)
    first: list[list[pytest.Item]] = [[] for _ in range(workers)]
    later: list[pytest.Item] = []
    for number, scan in enumerate(scans):
        held = first[number % workers]
        (held if len(held) < batch else later).append(scan)
    filler = iter([*rest, *later])
    ordered: list[pytest.Item] = []
    for held in first:
        ordered += [*held, *itertools.islice(filler, batch - len(held))]
    items[:] = [*ordered, *filler]


@pytest.fixture
def delivered_worktree(
    tmp_path: Path, completed_plan: str, monkeypatch: pytest.MonkeyPatch
) -> "tuple[Path, Shipment]":
    import ship_actions
    import shipping

    git = shipping.git

    monkeypatch.setattr(ship_actions, "shipping_note", mock.Mock(return_value=None))
    root, bare, task = (tmp_path / name for name in ("checkout", "origin.git", "task"))
    git(tmp_path, "init", "-q", "-b", "main", str(root))
    git(tmp_path, "init", "--bare", "-q", str(bare))
    git(root, "config", "user.name", "Ship Fixture")
    git(root, "config", "user.email", "ship-fixture@example.test")
    (root / "PLAN.md").write_text(completed_plan + "\nDelivery target: Merge\n")
    (root / ".gitignore").write_text("*.private\n")
    git(root, "add", "PLAN.md", ".gitignore")
    git(root, "commit", "-qm", "baseline")
    git(root, "remote", "add", "origin", str(bare))
    git(root, "push", "-q", "origin", "main")
    git(root, "worktree", "add", "-qb", "feature/ship", str(task))
    (task / "change.txt").write_text("authorized behavior\n")
    git(task, "add", "change.txt")
    git(task, "commit", "-qm", "task behavior")
    head = git(task, "rev-parse", "HEAD").strip()
    git(task, "push", "-q", "origin", "feature/ship")
    git(root, "merge", "--squash", "feature/ship")
    git(root, "commit", "-qm", "land task through squash")
    merged = git(root, "rev-parse", "HEAD").strip()
    git(root, "push", "-q", "origin", "main")
    return root, shipping.Shipment(
        root=task,
        plan=task / "PLAN.md",
        pr_url="https://github.com/fixture/project/pull/1",
        repository="fixture/project",
        remote="origin",
        remote_url=str(bare),
        branch="feature/ship",
        head_sha=head,
        base="main",
        merged_sha=merged,
        delivery_target="Merge",
    )


FAKE = """#!{python}
import json, os, sys
log = {{"argv": sys.argv[1:], "cwd": os.getcwd(), "stdin_is_null": os.path.samestat(os.fstat(0), os.stat(os.devnull)), "markers": sorted(k for k in os.environ if k in {{"CLAUDECODE", "GEMINI_HOME"}} or k.startswith(("CODEX_", "ANTIGRAVITY_", "AGY_")))}}
open({log!r}, "w").write(json.dumps(log))
sys.stderr.write({error!r})
print({output!r})
sys.exit({code})
"""


def fake_cli(
    directory: Path, name: str, output: str = "ok", code: int = 0, error: str = ""
) -> Path:
    directory.mkdir(exist_ok=True)
    log = directory / f"{name}.json"
    script = directory / name
    script.write_text(
        FAKE.format(
            python=sys.executable, log=str(log), error=error, output=output, code=code
        )
    )
    script.chmod(script.stat().st_mode | stat.S_IEXEC)
    return log


def passing_code_gates(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr("challenge_host.code_gates", mock.Mock(return_value=True))


@pytest.fixture
def branch(repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    passing_code_gates(monkeypatch)
    monkeypatch.delenv("CLAUDECODE", raising=False)
    monkeypatch.delenv("CODEX_THREAD_ID", raising=False)
    monkeypatch.delenv("ANTIGRAVITY_AGENT", raising=False)
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "xdg"))
    git(repository, "branch", "-M", "main")
    with (repository / ".git/info/exclude").open("a") as ignored:
        ignored.write(".hard-eng/\n")
    (repository / "app.py").write_text("value = 1\n")
    commit(repository, "base")
    git(repository, "checkout", "-qb", "feature")
    for name in ("codex", "agy", "claude"):
        fake_cli(tmp_path / "bin", name, "", 1, f"{name} not faked by this test")
    monkeypatch.setenv("PATH", f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")
    return repository


def no_dart_file_erased(files: set[Path]) -> set[Path]:
    del files
    return set()


def line_coverage(
    path: Path, kind: str, directory: Path, expected: set[Path]
) -> tuple[int, int]:
    import reports

    return reports.coverage_totals(
        path,
        kind,
        directory,
        reports.expected_coverage(path, kind, directory, expected),
    )


def record_challenge(
    root: Path,
    revision: str,
    covers: str | None,
    outcome: str = "clean",
    output_text: str = "",
    reviewer: str = "codex",
) -> Path:
    common = Path(
        git(root, "rev-parse", "--path-format=absolute", "--git-common-dir").strip()
    )
    folder = common / "hard-eng/challenge"
    folder.mkdir(parents=True, exist_ok=True)
    output = folder / f"{revision}.txt"
    output.write_text(output_text or f"VERDICT: {outcome}\n")
    record = folder / f"{revision}.json"
    record.write_text(
        json.dumps(
            {
                "reviewer": reviewer,
                "revision": revision,
                "outcome": outcome,
                "covers": covers,
                "output": str(output),
            }
        )
    )
    return record
