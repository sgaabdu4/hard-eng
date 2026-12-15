"""Tests for O(1) shared tool storage, daily uvx cutoff, Dart cache isolation and tidy cache pruning."""

import fcntl
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
from collections import Counter
from collections.abc import Iterable
from datetime import UTC, datetime
from pathlib import Path

import browser_engine
import gitleaks_scan
import hot_paths
import mutation
import poetry_freshness
import project_setup
import pytest
import regression_commands
import resolved_settings
import ship_actions
import shards
import stale_updates
import tidy_guards
import tool_setup
from conftest import OLD, commit, git, init
from gate_config import Gate, Group
from project_files import SANDBOX_UV_CACHE
from test_tidy import age, age_folders, linked, tidy
from tool_setup import TOOL_VERSIONS

BIOME = TOOL_VERSIONS["biome"]


def test_local_checkouts_share_one_tool_store_and_prune_legacy_copies(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    shared = tmp_path / "tools"
    first, second = tmp_path / "wt-a", tmp_path / "wt-b"
    for path in (first, second):
        path.mkdir()
    legacy = shared / "checkouts"
    for name, owner in (
        ("gone", tmp_path / "deleted"),
        ("migrated", first),
        ("other", second),
    ):
        (legacy / name / "mise").mkdir(parents=True)
        (legacy / name / "checkout").write_text(str(owner))
    installs = shared / "shared/mise/data/installs"
    old_tool = installs / "npm-biomejs-biome"
    for minutes, version in enumerate(("1.1.0", "1.0.0", "0.9.0", BIOME)):
        (old_tool / version).mkdir(parents=True)
        stamp = OLD - minutes * 60
        os.utime(old_tool / version, (stamp, stamp))
    (old_tool / "latest").symlink_to("0.9.0")
    (installs / "node/20.1.0").mkdir(parents=True)
    (installs / ".mise-installs.toml").write_text("")

    monkeypatch.setattr(tool_setup, "CHECKOUT", first.resolve())
    monkeypatch.setattr(tool_setup, "HELD", [])
    monkeypatch.delenv(tool_setup.TOOL_OWNER, raising=False)
    store_a = tool_setup.checkout_storage(shared)
    tool_setup.HELD[0].close()

    monkeypatch.setattr(tool_setup, "CHECKOUT", second.resolve())
    monkeypatch.setattr(tool_setup, "HELD", [])
    store_b = tool_setup.checkout_storage(shared)
    tool_setup.HELD[0].close()

    assert store_a == store_b == shared / "shared"
    assert sorted(path.name for path in legacy.iterdir()) == []
    assert sorted(path.name for path in old_tool.iterdir()) == sorted(
        ["1.0.0", "1.1.0", BIOME]
    )
    assert (installs / "node/20.1.0").is_dir()


def test_release_cutoff_floors_to_the_utc_day() -> None:
    morning = datetime(2026, 11, 10, 1, 15, 59, tzinfo=UTC)
    evening = datetime(2026, 11, 10, 23, 59, 59, tzinfo=UTC)
    assert tool_setup.release_cutoff(morning) == "2026-11-08T00:00:00Z"
    assert tool_setup.release_cutoff(evening) == "2026-11-08T00:00:00Z"


def _configure_scanner_cache(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> str:
    for name in (
        "CI",
        "UV_CACHE_DIR",
        "HARD_ENG_TOOLS_DIR",
        "MISE_STATE_DIR",
        "MISE_DATA_DIR",
        "MISE_CACHE_DIR",
    ):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("RUNNER_TEMP", str(tmp_path / "runner"))
    return str(tmp_path / "runner/hard-eng-tools/uv-cache")


@pytest.mark.parametrize(
    ("settings", "writable", "network_disabled", "uses_shared_cache"),
    [
        ({"CODEX_SANDBOX": "seatbelt"}, False, True, True),
        ({"CODEX_SANDBOX": "seatbelt"}, False, False, False),
        ({"CODEX_SANDBOX": "seatbelt"}, True, True, False),
        (
            {"CODEX_SANDBOX": "seatbelt", "UV_CACHE_DIR": "chosen-cache"},
            False,
            True,
            False,
        ),
        ({"CODEX_SANDBOX": "seatbelt", "CI": "true"}, False, True, False),
        ({}, False, False, False),
    ],
)
def test_check_selects_a_writable_uv_cache_for_codex(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    settings: dict[str, str],
    writable: bool,
    network_disabled: bool,
    uses_shared_cache: bool,
) -> None:
    from sandbox_uv_cache import prepare_sandbox_uv_cache

    monkeypatch.setattr(os, "environ", os.environ.copy())
    offline_before = os.environ.get("UV_OFFLINE")
    scanner = _configure_scanner_cache(tmp_path, monkeypatch)
    workspace = tmp_path / "project"
    normal = tmp_path / "normal-cache"
    archive = normal / "archive-v0" / "wheel"
    artifact = "yaml/__init__.py"
    (archive / artifact).parent.mkdir(parents=True)
    (archive / artifact).write_text("cached package")
    git_head = normal / "git-v2" / "db" / "repo" / ".git" / "HEAD"
    git_head.parent.mkdir(parents=True)
    git_head.write_text("cached commit")
    monkeypatch.delenv("CODEX_SANDBOX", raising=False)
    monkeypatch.delenv("CODEX_SANDBOX_NETWORK_DISABLED", raising=False)
    monkeypatch.delenv(SANDBOX_UV_CACHE, raising=False)
    if network_disabled:
        monkeypatch.setenv("CODEX_SANDBOX_NETWORK_DISABLED", "1")
    for key, value in settings.items():
        monkeypatch.setenv(key, value)
    launched: list[str] = []

    def cache_dir(_command: list[str], **_options: object) -> str:
        return str(normal)

    def can_write(_path: Path, _mode: int) -> bool:
        return writable

    def missing_yaml(_name: str) -> None:
        return None

    def record_bootstrap(_program: str, command: list[str]) -> None:
        launched.extend(command)

    monkeypatch.setattr(subprocess, "check_output", cache_dir)
    monkeypatch.setattr(os, "access", can_write)
    monkeypatch.setattr(importlib.util, "find_spec", missing_yaml)
    monkeypatch.setattr(os, "execvp", record_bootstrap)

    root = workspace if "CODEX_SANDBOX" in settings else None
    tool_setup.ensure_python_runtime(sandbox_root=root)

    assert ("--offline" in launched) == (
        network_disabled and "CODEX_SANDBOX" in settings and "CI" not in settings
    )
    assert os.environ.get("UV_OFFLINE") == offline_before
    assert os.environ.get("UV_CACHE_DIR") == settings.get("UV_CACHE_DIR")
    selected = os.environ.get(SANDBOX_UV_CACHE)
    if uses_shared_cache:
        assert selected is not None
        cache = Path(selected) / "uv"
        assert cache.parent.parent == workspace / ".hard-eng" / "sandbox-uv-cache"
        cached = cache / archive.relative_to(normal)
        assert cached.is_symlink()
        assert (cached / artifact).read_text() == "cached package"
        assert (cache / git_head.relative_to(normal)).read_text() == "cached commit"
        assert launched[launched.index("--cache-dir") + 1] == str(cache)
        assert tool_setup.scanner_uv_env()["UV_CACHE_DIR"] == scanner
        second = tmp_path / "second-project"
        options = prepare_sandbox_uv_cache(second)
        assert Path(options[-1]).is_relative_to(second)
    else:
        assert selected is None


@pytest.mark.parametrize(
    ("command", "uses_cache"),
    [
        (["uv", "run", "pytest"], True),
        (["poetry", "run", "uv", "run", "pytest"], True),
        (["sh", "-c", "cd app && uv run pytest"], True),
        (["sh", "-c", "cd app && exec uv run pytest"], True),
        (["uvx", "--offline", "poetry@2.5.3", "run", "uv", "run", "pytest"], True),
        (["sh", "-c", "echo uv"], False),
    ],
)
def test_sandbox_uv_gate_preserves_the_launcher(
    command: list[str],
    uses_cache: bool,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from sandbox_uv_cache import sandbox_uv_command

    native_tools = tmp_path / "native-tools"
    native_tools.mkdir()
    (native_tools / "poetry").mkdir()
    cache = tmp_path / "workspace-cache"

    def tool_dir(_command: list[str], **_options: object) -> str:
        return str(native_tools)

    monkeypatch.setattr(subprocess, "check_output", tool_dir)
    wrapped, environment = sandbox_uv_command(command, {SANDBOX_UV_CACHE: str(cache)})

    assert "UV_CACHE_DIR" not in environment
    if command[0] in {"uvx", "poetry"}:
        assert f"XDG_CACHE_HOME={cache}" in wrapped
        assert "XDG_CACHE_HOME" not in environment
    else:
        assert environment.get("XDG_CACHE_HOME") == (str(cache) if uses_cache else None)
        assert wrapped == command
    if command[:1] == ["uvx"]:
        assert environment["UV_TOOL_DIR"] == str(cache / "uv-tools")
        assert (cache / "uv-tools" / "poetry").is_symlink()
        assert wrapped[:3] == ["uvx", "--cache-dir", str(tool_setup.scanner_uv_cache())]


def test_a_sandboxed_shell_gate_runs_with_the_workspace_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("XDG_CACHE_HOME", str(tmp_path / "ordinary"))
    monkeypatch.setenv(SANDBOX_UV_CACHE, str(tmp_path / "sandbox"))
    monkeypatch.delenv("UV_CACHE_DIR", raising=False)

    with tempfile.TemporaryFile(mode="w+") as log:
        result = gitleaks_scan.run_gate_command(
            "tests", ["sh", "-c", "exec uv cache dir"], tmp_path, 30, log, log
        )
        log.seek(0)
        assert result.returncode == 0
        assert log.read().strip() == str(tmp_path / "sandbox" / "uv")


def test_sandbox_gate_probes_use_the_workspace_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv(SANDBOX_UV_CACHE, str(tmp_path / "sandbox"))
    monkeypatch.delenv("UV_CACHE_DIR", raising=False)
    (tmp_path / "test_fixture.py").touch()
    (tmp_path / "pyproject.toml").write_text('[project]\nname = "fixture"\n')
    (tmp_path / "uv.lock").touch()
    uv = ["uv", "run", "--no-sync"]
    calls: list[list[str]] = []

    def probe(
        command: list[str], *, env: dict[str, str] | None = None, **_options: object
    ) -> subprocess.CompletedProcess[str]:
        assert env is not None
        assert env["XDG_CACHE_HOME"] == str(tmp_path / "sandbox")
        calls.append(command)
        output = (
            str(tmp_path / "test_fixture.py") if "--show-files" in command else "ok"
        )
        return subprocess.CompletedProcess(command, 0, output, "")

    def collect(
        command: list[str], *, env: dict[str, str] | None = None, **options: object
    ) -> subprocess.CompletedProcess[str]:
        probe(command, env=env, **options)
        return subprocess.CompletedProcess(command, 0, "test_fixture.py: 1", "")

    def check_output(
        command: list[str], *, env: dict[str, str] | None = None, **options: object
    ) -> str:
        return probe(command, env=env, **options).stdout

    monkeypatch.setattr(project_setup.subprocess, "check_output", check_output)
    monkeypatch.setattr(resolved_settings.subprocess, "run", probe)
    monkeypatch.setattr(shards, "run_in_group", collect)
    gate: Gate = {"name": "tests", "command": [*uv, "pytest"]}
    assert resolved_settings.printed([*uv, "ruff"], [], tmp_path, 30) == "ok"
    assert resolved_settings.shown([*uv, "ruff"], [], tmp_path, 30) == {
        "test_fixture.py"
    }
    assert resolved_settings.own_binary_hits(uv, tmp_path, gate, 30) == []
    group: Group = {"path": ".", "checks": [gate]}
    assert shards.collected(tmp_path, group, gate, [*uv, "pytest"], 30) == (
        tmp_path,
        {"test_fixture.py": 0},
    )
    assert project_setup.python_interpreter(tmp_path, 30) == "ok"
    assert len(calls) == 5


def test_the_pre_fix_regression_uses_the_workspace_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, before = tmp_path / "project", tmp_path / "before"
    for checkout in (root, before):
        (checkout / "tests").mkdir(parents=True)
    cache = str(tmp_path / "sandbox")
    monkeypatch.setenv(SANDBOX_UV_CACHE, cache)
    gate: Gate = {
        "name": "tests",
        "role": "tests",
        "command": ["sh", "-c", "uv run --no-sync pytest tests"],
    }
    group: Group = {"path": ".", "language": "python", "checks": [gate]}

    run = regression_commands.build_run(
        root, before, group, gate, "tests/test_a.py", "test_case", "test_case"
    )

    assert run is not None
    command, environment, _ = run
    assert "--offline" in command
    assert environment["XDG_CACHE_HOME"] == cache


def test_managed_uvx_scanners_use_the_shared_scanner_uv_cache_outside_ci(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    expected = _configure_scanner_cache(tmp_path, monkeypatch)
    assert tool_setup.scanner_uv_env({})["UV_CACHE_DIR"] == expected

    assert tool_setup.command_uv_env(["uvx", "ruff@9.9.9"], {}) == {
        "UV_CACHE_DIR": expected
    }
    assert tool_setup.command_uv_env(["uv", "run"], {}) == {}

    gate_seen: list[str | None] = []

    def fake_group(
        command: list[str], *, env: dict[str, str] | None = None, **_: object
    ) -> subprocess.CompletedProcess[str]:
        gate_seen.append(None if env is None else env.get("UV_CACHE_DIR"))
        return subprocess.CompletedProcess(command, 0, "", "")

    monkeypatch.setattr(gitleaks_scan, "run_in_group", fake_group)
    with tempfile.TemporaryFile(mode="w+") as log:
        gitleaks_scan.run_gate_command(
            "lint", ["uvx", "ruff@9.9.9", "check"], tmp_path, 30, log, log
        )
        gitleaks_scan.run_gate_command(
            "tests", ["uv", "run", "pytest"], tmp_path, 30, log, log
        )
    assert gate_seen == [expected, None]

    monkeypatch.setenv("CI", "true")
    assert "UV_CACHE_DIR" not in tool_setup.scanner_uv_env()
    assert "UV_CACHE_DIR" not in tool_setup.scanner_uv_env({"CI": "true"})


def test_snapshot_dart_analyze_uses_temporary_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "README.md").write_text("x\n")
    revision = commit(root, "start")
    environment = os.environ.copy()
    with ship_actions.snapshot(root, revision, environment) as checkout:
        cache = environment.get(tool_setup.DART_CACHE)
        assert cache is not None
        assert environment.get("ANALYZER_STATE_LOCATION_OVERRIDE") == cache
        assert Path(cache).parent == checkout.parent
        monkeypatch.setenv(tool_setup.DART_CACHE, cache)
        assert tool_setup.managed_command(["dart", "analyze", "--fatal-infos"]) == [
            "dart",
            "analyze",
            f"--cache={cache}",
            "--fatal-infos",
        ]
        custom = ["dart", "analyze", "--cache=/custom", "--fatal-infos"]
        assert tool_setup.managed_command(custom) == custom


def test_missing_locked_push_worktree_is_unlocked_and_pruned(
    tmp_path: Path, own_temporary: Path
) -> None:
    root = tmp_path / "repo"
    init(root)
    (root / "README.md").write_text("x\n")
    commit(root, "start")
    push = own_temporary / "hard-eng-push-abcd1234/project"
    git(root, "worktree", "add", "--lock", "--detach", str(push), "HEAD")
    shutil.rmtree(push.parent)
    assert "hard-eng-push-abcd1234/project" in git(root, "worktree", "list")

    stale_updates.remove_stale_candidates(root)
    assert "hard-eng-push-abcd1234/project" not in git(root, "worktree", "list")


def test_sweep_temporary_removes_stale_seal_folders(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(stale_updates.tempfile, "gettempdir", lambda: str(tmp_path))
    old_seal = tmp_path / "hard-eng-seal-abcd1234"
    owned_seal = tmp_path / "hard-eng-seal-4242-abcd1234"
    fresh_seal = tmp_path / "hard-eng-seal-efgh5678"
    fresh_owned = tmp_path / "hard-eng-seal-4242-efgh5678"
    for seal in (old_seal, owned_seal, fresh_seal, fresh_owned):
        seal.mkdir()
    os.utime(old_seal, (OLD, OLD))
    os.utime(owned_seal, (OLD, OLD))
    stale_updates.sweep_temporary()
    assert not old_seal.exists()
    assert not owned_seal.exists()
    assert fresh_seal.exists()
    assert fresh_owned.exists()


def _push_copy(root: Path, folder: Path, name: str, revision: str) -> Path:
    copy = folder / name
    git(root, "worktree", "add", "-q", "--detach", str(copy / "project"), revision)
    return copy


def _push_project(tmp_path: Path, scratch: Path) -> tuple[Path, str, Path]:
    root = tmp_path / "project"
    init(root)
    (root / "README.md").write_text("x\n")
    revision = commit(root, "start")
    return root, revision, scratch


def test_new_push_copy_removes_copies_whose_owner_process_ended(
    tmp_path: Path, own_temporary: Path
) -> None:
    root, revision, scratch = _push_project(tmp_path, own_temporary)
    folder = tidy_guards.push_copies(scratch)
    folder.mkdir()
    locker = (
        "import fcntl,sys;lock=open(sys.argv[1],'w');"
        "fcntl.flock(lock,fcntl.LOCK_EX);print('held',flush=True);"
        "sys.stdin.readline()"
    )
    ended = _push_copy(root, folder, "hard-eng-push-ended001", revision)
    owner = subprocess.Popen(
        [sys.executable, "-I", "-c", locker, str(ended / "owner.lock")],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
    )
    assert owner.stdout is not None and owner.stdout.readline() == "held\n"
    live = _push_copy(root, folder, "hard-eng-push-live00001", revision)
    with (live / "owner.lock").open("w") as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        starting = _push_copy(root, folder, "hard-eng-push-start0001", revision)
        owner.communicate("\n")
        with ship_actions.snapshot(root, revision, os.environ.copy(), False):
            assert not ended.exists()
            assert live.exists() and starting.exists()
    listing = git(root, "worktree", "list", "--porcelain")
    assert "hard-eng-push-ended001" not in listing
    assert "hard-eng-push-live00001" in listing
    assert "hard-eng-push-start0001" in listing


def test_sweep_temporary_scans_visible_temp_root_when_tmpdir_is_hidden(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    hidden, visible = tmp_path / ".hidden", tmp_path / "visible"
    tidy_guards.push_copies(visible).mkdir(parents=True)
    hidden.mkdir()
    monkeypatch.setattr(stale_updates.tempfile, "gettempdir", lambda: str(hidden))
    monkeypatch.setattr(tool_setup, "VISIBLE_TEMP", visible)
    old = [
        tidy_guards.push_copies(visible) / "hard-eng-push-abcd1234",
        visible / "hard-eng-look-abcd1234",
        visible / "hard-eng-challenge-abcd1234",
        visible / "hard-eng-rules-abcd1234",
    ]
    fresh = visible / "hard-eng-look-efgh5678"
    for path in (*old, fresh):
        path.mkdir()
    for path in old:
        os.utime(path, (OLD, OLD))
    stale_updates.sweep_temporary()
    assert not any(path.exists() for path in old)
    assert fresh.exists()


def test_tidy_prunes_scanner_uv_cache_and_stale_dart_plugins(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    shared = tmp_path / "tools"
    scanner_uv = shared / "uv-cache"
    default_uv = tmp_path / "default-uv"
    dart_pm = tmp_path / "home/.dartServer/.plugin_manager"
    stale_plugin = dart_pm / "oldhash"
    fresh_plugin = dart_pm / "newhash"
    open_plugin = dart_pm / "openhash"
    link_target = tmp_path / "outside"
    for path in (
        scanner_uv,
        default_uv,
        stale_plugin,
        fresh_plugin,
        open_plugin,
        link_target,
    ):
        path.mkdir(parents=True)
    (dart_pm / "symlink").symlink_to(link_target)
    eight_days = OLD
    for folder in (stale_plugin, open_plugin):
        marker = folder / "plugin.aot"
        marker.write_bytes(b"bin")
        os.utime(marker, (eight_days, eight_days))
        os.utime(folder, (eight_days, eight_days))

    calls: list[list[str]] = []
    uv = tmp_path / "bin/uv"
    uv.parent.mkdir()
    uv.write_text("#!/bin/sh\nexit 0\n")
    uv.chmod(0o755)
    monkeypatch.setenv("PATH", f"{uv.parent}{os.pathsep}{os.environ['PATH']}")

    def fake_run(
        cwd: Path, limit: float, *command: str, **_: object
    ) -> subprocess.CompletedProcess[str]:
        del cwd, limit
        calls.append(list(command))
        if command[:3] == ("uv", "cache", "dir"):
            return subprocess.CompletedProcess(command, 0, f"{default_uv}\n", "")
        return subprocess.CompletedProcess(command, 0, "", "")

    monkeypatch.setattr(tidy_guards, "tidy_run", fake_run)
    with (default_uv / ".lock").open("a") as held:
        fcntl.flock(held, fcntl.LOCK_SH)
        tidy_guards.prune_shared_caches(
            shared=shared,
            home=tmp_path / "home",
            opened={str(open_plugin / "plugin.aot")},
        )

    assert not stale_plugin.exists()
    assert fresh_plugin.exists()
    assert open_plugin.exists()
    assert link_target.exists()
    assert ["uv", "cache", "prune", "--cache-dir", str(scanner_uv)] in calls
    assert ["uv", "cache", "prune"] not in calls

    calls.clear()
    tidy_guards.prune_shared_caches(shared=shared, home=tmp_path / "home", opened=set())
    assert calls == []


def test_tidy_trims_idle_flutter_and_next_caches_with_guards(primary: Path) -> None:
    (primary / ".gitignore").write_text(".dart_tool/\n.next/\n")
    (primary / "pubspec.yaml").write_text("name: demo\n")
    (primary / "package.json").write_text('{"name": "demo"}\n')
    commit(primary, "ignore caches")
    git(primary, "push", "-q", "origin", "main")

    work = linked(primary, "idle-caches")
    flutter_build = work / ".dart_tool/flutter_build"
    flutter_other = work / ".dart_tool/package_config.json"
    next_cache = work / ".next/cache"
    next_types = work / ".next/types"
    for folder in (flutter_build / "abc", next_cache / "webpack", next_types):
        folder.mkdir(parents=True)
    (flutter_build / "abc/out").write_text("x\n")
    flutter_other.write_text("{}\n")
    (next_cache / "webpack/pack").write_text("x\n")
    (next_types / "routes.d.ts").write_text("// types\n")
    age_folders(work / ".dart_tool")
    age_folders(work / ".next")
    age(work)

    current = linked(primary, "current")
    fresh = linked(primary, "fresh-caches")
    fresh_next = fresh / ".next/cache"
    fresh_next.mkdir(parents=True)
    (fresh_next / "pack").write_text("x\n")

    tidy(current)
    assert not flutter_build.exists()
    assert flutter_other.exists()
    assert not next_cache.exists()
    assert next_types.exists()
    assert fresh_next.exists()


def test_all_managed_uvx_callers_use_the_scanner_uv_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    expected = _configure_scanner_cache(tmp_path, monkeypatch)
    seen: list[tuple[str, str | None]] = []

    def fake_run(
        command: list[str], *, env: dict[str, str] | None = None, **_: object
    ) -> subprocess.CompletedProcess[str]:
        seen.append((command[0], None if env is None else env.get("UV_CACHE_DIR")))
        stdout = (
            '{"results": [], "errors": []}' if "semgrep" in " ".join(command) else ""
        )
        return subprocess.CompletedProcess(command, 0, stdout, "")

    def fake_output(
        command: list[str], *, env: dict[str, str] | None = None, **_: object
    ) -> str:
        seen.append((command[0], None if env is None else env.get("UV_CACHE_DIR")))
        return "/venv/bin/python\n"

    def fake_group(
        command: list[str], *, env: dict[str, str] | None = None, **_: object
    ) -> subprocess.CompletedProcess[str]:
        seen.append((command[0], None if env is None else env.get("UV_CACHE_DIR")))
        return subprocess.CompletedProcess(command, 0, "", "")

    def fake_dependency(*_args: object) -> tuple[str, list[str], str]:
        return ("poetry", [], "")

    monkeypatch.setattr(subprocess, "run", fake_run)
    monkeypatch.setattr(subprocess, "check_output", fake_output)
    monkeypatch.setattr(mutation, "run_in_group", fake_group)
    monkeypatch.setattr(project_setup, "dependency_command", fake_dependency)
    resolved_settings.printed(["uvx", "ruff@1.0.0"], [], tmp_path, 30)
    resolved_settings.shown(["uvx", "ruff@1.0.0"], [], tmp_path, 30)
    project_setup.python_interpreter(tmp_path, 30)
    hot_paths.findings(tmp_path, ["app.py"], 30)
    poetry_freshness.solver_versions(tmp_path, ["add", "--dry-run", "pkg"])
    mutation.run(
        ["uvx", "poetry@1.0.0", "run", "mutmut"], tmp_path, None, tmp_path / "log"
    )
    assert seen == [("uvx", expected)] * 6


def test_use_installed_tools_holds_launcher_and_install_locks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    storage = tmp_path / "shared"
    launchers = storage / "pinned-mise-launcher"
    current = launchers / "2026.11.14"
    monkeypatch.setitem(tool_setup.TOOL_VERSIONS, "mise", current.name)
    binary = current / tool_setup.MISE_BINARY
    binary.parent.mkdir(parents=True)
    binary.write_text("#!/bin/sh\nexit 0\n")
    binary.chmod(0o755)
    data = storage / "mise/data"
    tool_bin = data / f"installs/npm-biomejs-biome/{BIOME}/bin"
    tool_bin.mkdir(parents=True)
    biome = tool_bin / "biome"
    biome.write_text(f"#!/bin/sh\necho {BIOME}\n")
    biome.chmod(0o755)

    locks_held: list[bool] = []

    def fake_run(command: list[str], **_: object) -> subprocess.CompletedProcess[str]:
        for lock_path in (launchers / "2026.11.14.lock", storage / "install.lock"):
            with lock_path.open("a") as probe:
                try:
                    fcntl.flock(probe, fcntl.LOCK_EX | fcntl.LOCK_NB)
                except BlockingIOError:
                    locks_held.append(True)
                else:
                    locks_held.append(False)
                    fcntl.flock(probe, fcntl.LOCK_UN)
        return subprocess.CompletedProcess(
            command, 0, json.dumps({"PATH": str(tool_bin)}), ""
        )

    monkeypatch.setattr(subprocess, "run", fake_run)
    monkeypatch.setenv("PATH", os.environ["PATH"])
    ok = tool_setup.use_installed_tools(
        [f"npm:@biomejs/biome@{BIOME}"],
        storage,
        {"MISE_DATA_DIR": str(data)},
        30,
    )
    assert ok
    assert locks_held == [True, True]
    assert os.environ["PATH"].split(os.pathsep)[0] == str(tool_bin.resolve())


def test_broken_tool_reinstall_uninstalls_only_the_broken_version(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    storage = tmp_path / "shared"
    data = storage / "mise/data"
    installs = data / "installs/npm-biomejs-biome"
    working = installs / "2.0.0/bin"
    working.mkdir(parents=True)
    (working / "biome").write_text("#!/bin/sh\necho 2.0.0\n")
    (working / "biome").chmod(0o755)
    (tmp_path / "broken-once").touch()

    mise = tmp_path / "bin/mise"
    mise.parent.mkdir(parents=True)
    mise.write_text(
        f"#!{sys.executable}\n"
        "import json, os, shutil, sys\n"
        "from pathlib import Path\n"
        f"state = Path({str(tmp_path)!r})\n"
        "args = sys.argv[2:]\n"
        "with (state / 'commands').open('a') as log:\n"
        "    log.write(' '.join(args) + '\\n')\n"
        "tool = Path(os.environ['MISE_DATA_DIR'], 'installs/npm-biomejs-biome')\n"
        "version = args[-1].rsplit('@', 1)[1]\n"
        "if args[0] == 'uninstall':\n"
        "    for spec in args[1:]:\n"
        "        shutil.rmtree(tool / spec.rsplit('@', 1)[1])\n"
        "elif args[0] == 'install':\n"
        "    bin_dir = tool / version / 'bin'\n"
        "    bin_dir.mkdir(parents=True, exist_ok=True)\n"
        "    once = state / 'broken-once'\n"
        "    script = '#!/bin/sh\\nexit 1\\n' if once.exists() else f'#!/bin/sh\\necho {version}\\n'\n"
        "    once.unlink(missing_ok=True)\n"
        "    (bin_dir / 'biome').write_text(script)\n"
        "    (bin_dir / 'biome').chmod(0o755)\n"
        "elif args[0] == 'env':\n"
        "    print(json.dumps({'PATH': str(tool / version / 'bin')}))\n"
    )
    mise.chmod(0o755)
    monkeypatch.setenv("PATH", os.environ["PATH"])
    tool_setup._install_and_export(
        [f"npm:@biomejs/biome@{BIOME}"],
        storage,
        {"PATH": os.environ["PATH"], "MISE_DATA_DIR": str(data)},
        mise,
        30,
    )
    commands = (tmp_path / "commands").read_text().splitlines()
    assert f"uninstall npm:@biomejs/biome@{BIOME}" in commands
    assert not any("--all" in line for line in commands)
    assert (working / "biome").is_file()
    assert os.environ["PATH"].split(os.pathsep)[0] == str(
        (installs / f"{BIOME}/bin").resolve()
    )


def test_a_bun_that_only_mise_installed_stays_reachable_for_the_npm_installs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """mise runs an npm install without the paths of its own tools, as a clean container showed; a Bun under its data folder is linked from outside it."""
    storage = tmp_path / "shared"
    data = storage / "mise/data"
    bun_bin = data / "installs/bun/1.4.5/bin"
    bun_bin.mkdir(parents=True)
    (bun_bin / "bun").write_text("#!/bin/sh\necho 1.4.5\n")
    (bun_bin / "bun").chmod(0o755)

    mise = tmp_path / "bin/mise"
    mise.parent.mkdir(parents=True)
    mise.write_text(
        f"#!{sys.executable}\n"
        "import json, os, shutil, sys\n"
        "from pathlib import Path\n"
        "data = Path(os.environ['MISE_DATA_DIR']).resolve()\n"
        "tool = data / 'installs/npm-fallow/3.0.0/bin'\n"
        "if sys.argv[2] == 'install':\n"
        "    kept = [entry for entry in os.environ['PATH'].split(os.pathsep)\n"
        "            if not Path(entry).resolve().is_relative_to(data)]\n"
        "    if shutil.which('bun', path=os.pathsep.join(kept)) is None:\n"
        "        sys.exit('`bun` not found: No such file or directory')\n"
        "    tool.mkdir(parents=True, exist_ok=True)\n"
        "    (tool / 'fallow').write_text('#!/bin/sh\\necho 3.0.0\\n')\n"
        "    (tool / 'fallow').chmod(0o755)\n"
        "elif sys.argv[2] == 'env':\n"
        "    print(json.dumps({'PATH': str(tool)}))\n"
    )
    mise.chmod(0o755)
    search = os.pathsep.join([str(bun_bin), "/usr/bin", "/bin"])
    monkeypatch.setenv("PATH", search)
    environment = {"PATH": search, "MISE_DATA_DIR": str(data)}
    tool_setup._install_and_export(
        ["npm:fallow@latest"], storage, environment, mise, 30
    )
    found = shutil.which("bun", path=environment["PATH"])
    assert found is not None
    assert not Path(found).parent.resolve().is_relative_to(data.resolve())
    assert Path(found).resolve() == (bun_bin / "bun").resolve()

    outside = tmp_path / "system/bin"
    outside.mkdir(parents=True)
    shutil.copy(bun_bin / "bun", outside / "bun")
    plain = {"PATH": os.pathsep.join([str(outside), "/usr/bin", "/bin"])}
    plain["MISE_DATA_DIR"] = str(data)
    tool_setup._install_and_export(["npm:fallow@latest"], storage, plain, mise, 30)
    assert shutil.which("bun", path=plain["PATH"]) == str(outside / "bun")


def test_provision_tools_skips_uv_when_already_provided_by_mise(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    mise_data = tmp_path / "mise/data"
    mise_bin = mise_data / "installs/uv/0.9.0/bin"
    other_bin = tmp_path / "system/bin"
    for folder in (mise_bin, other_bin):
        folder.mkdir(parents=True)
        exe = folder / "uv"
        exe.write_text("#!/bin/sh\nexit 0\n")
        exe.chmod(0o755)
    from gate_config import Group

    seen: list[list[str]] = []

    def fake_batch(batch: list[str], _timeout: float) -> None:
        seen.append(list(batch))

    monkeypatch.setattr(tool_setup, "provision_batch", fake_batch)
    groups: list[Group] = [
        {"path": ".", "checks": [{"name": "lock", "command": ["uv", "sync"]}]}
    ]

    monkeypatch.setenv("MISE_DATA_DIR", str(mise_data))
    monkeypatch.setenv("PATH", f"{mise_bin}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.delenv("__MISE_DIFF", raising=False)
    tool_setup.provision_tools(tmp_path, groups, 30)
    assert seen == [[tool_setup.package_spec("uv")]]

    seen.clear()
    monkeypatch.setenv("__MISE_DIFF", "1")
    tool_setup.provision_tools(tmp_path, groups, 30)
    assert seen == []

    seen.clear()
    monkeypatch.delenv("__MISE_DIFF", raising=False)
    monkeypatch.setenv("CI", "true")
    tool_setup.provision_tools(tmp_path, groups, 30)
    assert seen == []

    seen.clear()
    monkeypatch.setenv("PATH", f"{other_bin}{os.pathsep}{os.environ['PATH']}")
    tool_setup.provision_tools(tmp_path, groups, 30)
    assert seen == [[tool_setup.package_spec("uv")]]


def test_persistent_tool_folder_precedence_and_consumers(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from conftest import SOURCE, load_module

    readers = load_module("text_readers_persistent", SOURCE / ".hooks/text_readers.py")
    runner_temp = tmp_path / "runner-temp"
    runner_temp.mkdir()
    outside = tmp_path / "persistent/mise-state"
    outside.mkdir(parents=True)
    custom = tmp_path / "custom-tools"

    for key in (
        "HARD_ENG_TOOLS_DIR",
        "MISE_STATE_DIR",
        "MISE_DATA_DIR",
        "MISE_CACHE_DIR",
    ):
        monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("RUNNER_TEMP", str(runner_temp))

    assert tool_setup.persistent_tool_folder() == runner_temp / "hard-eng-tools"
    assert readers.tool_folder() == runner_temp / "hard-eng-tools"

    monkeypatch.setenv("MISE_DATA_DIR", str(runner_temp / "hard-eng-tools/mise/data"))
    assert tool_setup.persistent_tool_folder() == runner_temp / "hard-eng-tools"

    monkeypatch.setenv("MISE_STATE_DIR", str(outside))
    assert tool_setup.persistent_tool_folder() == outside / "hard-eng"
    assert readers.tool_folder() == outside / "hard-eng"

    monkeypatch.setenv("HARD_ENG_TOOLS_DIR", str(custom))
    assert tool_setup.persistent_tool_folder() == custom
    assert readers.tool_folder() == custom

    seen_launchers: list[Path | None] = []

    def fake_provision_pinned(
        _batch: list[str],
        _storage: Path,
        _env: dict[str, str],
        _timeout: float,
        launchers: Path | None = None,
    ) -> None:
        seen_launchers.append(launchers)

    monkeypatch.setattr(tool_setup, "provision_pinned", fake_provision_pinned)
    tool_setup.provision_batch(["aqua:gitleaks/gitleaks@latest"], 30, offline=False)
    assert seen_launchers == [custom / "pinned-mise-launcher"]


def test_update_sweeps_keep_an_old_push_copy_whose_owner_lock_is_held(
    tmp_path: Path, own_temporary: Path
) -> None:
    root, revision, scratch = _push_project(tmp_path, own_temporary)
    folder = tidy_guards.push_copies(scratch)
    folder.mkdir()
    live = _push_copy(root, folder, "hard-eng-push-livelock", revision)
    legacy = _push_copy(root, folder, "hard-eng-push-legacy01", revision)
    for copy in (live, legacy):
        os.utime(copy, (OLD, OLD))
    with (live / "owner.lock").open("w") as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        os.utime(live, (OLD, OLD))
        stale_updates.sweep_temporary()
        assert live.exists() and not legacy.exists()
        stale_updates.remove_stale_candidates(root)
        assert live.exists()
        assert "hard-eng-push-livelock" in git(root, "worktree", "list")
    os.utime(live, (OLD, OLD))
    stale_updates.remove_stale_candidates(root)
    assert not live.exists()


def test_a_push_copy_folder_that_another_account_owns_does_not_stop_this_account(
    tmp_path: Path, own_temporary: Path
) -> None:
    root, revision, scratch = _push_project(tmp_path, own_temporary)
    other = scratch / "hard-eng-pushes"
    other.mkdir()
    other.chmod(0o555)
    try:
        with ship_actions.snapshot(root, revision, os.environ.copy(), False) as copy:
            assert copy.is_dir()
            assert tidy_guards.push_copies(scratch) in copy.parents
    finally:
        other.chmod(0o755)
    assert tidy_guards.push_copies(scratch) != other


def test_prune_shared_caches_sweeps_stale_browser_namespaces_and_isolates_lsof(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    shared = tmp_path / "tools"
    home = tmp_path / "home"
    existing = tmp_path / "existing-checkout"
    existing.mkdir()
    ns_root = home / ".agent-browser/namespaces"
    stale_legacy = ns_root / "he-2222222222"
    dead_test = ns_root / "he-test-999999"
    kept_existing = ns_root / browser_engine.checkout_namespace(
        existing / ".hard-eng/browser"
    )
    kept_live = ns_root / "he-3333333333"
    kept_fresh = ns_root / "he-4444444444"
    kept_user = ns_root / "user-session"
    for folder in (
        stale_legacy,
        dead_test,
        kept_existing,
        kept_live,
        kept_fresh,
        kept_user,
    ):
        (folder / "run").mkdir(parents=True)
    (kept_live / "run/s1.pid").write_text(f"{os.getpid()}\n")
    for folder in (stale_legacy, kept_existing, kept_live, kept_user):
        os.utime(folder / "run", (OLD, OLD))
        os.utime(folder, (OLD, OLD))
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.delenv("AGENT_BROWSER_SOCKET_DIR", raising=False)
    monkeypatch.delenv("XDG_RUNTIME_DIR", raising=False)
    monkeypatch.setattr(browser_engine, "running_commands", list)
    monkeypatch.setattr(
        tidy_guards,
        "open_paths",
        lambda: (_ for _ in ()).throw(subprocess.TimeoutExpired(["lsof"], 15)),
    )

    tidy_guards.prune_shared_caches(
        shared=tmp_path / "no-list", home=home, opened=set()
    )
    assert stale_legacy.is_dir() and dead_test.is_dir()

    tidy_guards.prune_shared_caches(
        shared=shared,
        home=home,
        keep_checkouts=[existing],
    )
    assert not stale_legacy.exists()
    assert not dead_test.exists()
    assert kept_existing.is_dir()
    assert kept_live.is_dir()
    assert kept_fresh.is_dir()
    assert kept_user.is_dir()


def test_tidy_run_sweeps_namespaces_once_without_extra_worktree_listings(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    shared = tmp_path / "shared-tools"
    monkeypatch.setattr(tool_setup, "shared_tool_folder", lambda: shared)
    monkeypatch.setattr(
        stale_updates, "prune_shared_caches", tidy_guards.prune_shared_caches
    )
    monkeypatch.setattr(browser_engine, "running_commands", list)
    monkeypatch.setattr(tidy_guards, "open_paths", set)

    real_tidy_run = tidy_guards.tidy_run

    def fake_tidy_run(
        cwd: Path,
        limit: float,
        *command: str,
        env: dict[str, str] | None = None,
    ) -> subprocess.CompletedProcess[str]:
        if command[:1] == ("uv",):
            return subprocess.CompletedProcess(command, 1, "", "")
        return real_tidy_run(cwd, limit, *command, env=env)

    monkeypatch.setattr(tidy_guards, "tidy_run", fake_tidy_run)
    sweep_calls: list[tuple[list[Path], list[Path]]] = []
    real_sweep = browser_engine.remove_stale_namespaces

    def spy_sweep(
        keep_checkouts: Iterable[Path],
        *,
        dead_checkouts: Iterable[Path] = (),
        commands: list[str] | None = None,
    ) -> list[Path]:
        keep_list, dead_list = list(keep_checkouts), list(dead_checkouts)
        sweep_calls.append((keep_list, dead_list))
        return real_sweep(keep_list, dead_checkouts=dead_list, commands=commands)

    wt_calls: list[Path] = []
    real_worktrees = ship_actions.worktrees

    def spy_worktrees(root: Path) -> list[dict[str, str]]:
        wt_calls.append(root)
        return real_worktrees(root)

    monkeypatch.setattr(browser_engine, "remove_stale_namespaces", spy_sweep)
    monkeypatch.setattr(ship_actions, "worktrees", spy_worktrees)

    stale_updates.Tidy.open(primary, Counter()).run()
    assert len(sweep_calls) == 1
    assert sweep_calls[0][0] == [primary]
    assert len(wt_calls) == 3

    sweep_calls.clear()
    wt_calls.clear()
    stale_updates.Tidy.open(primary, Counter()).run()
    assert sweep_calls == []
    assert len(wt_calls) == 2

    (primary / ".git" / stale_updates.WORKTREE_STAMP).unlink()
    wt_calls.clear()
    stale_updates.Tidy.open(primary, Counter()).run()
    assert sweep_calls == []
    assert len(wt_calls) == 3

    (shared / tidy_guards.CACHE_PRUNE_STAMP).unlink()
    wt_calls.clear()
    stale_updates.Tidy.open(primary, Counter()).run()
    assert len(sweep_calls) == 1
    assert sweep_calls[0][0] == [primary]
    assert len(wt_calls) == 2
