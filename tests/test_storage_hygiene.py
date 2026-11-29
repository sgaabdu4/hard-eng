"""Tests for O(1) shared tool storage, daily uvx cutoff, Dart cache isolation and tidy cache pruning."""

import fcntl
import os
import shutil
import subprocess
import tempfile
import time
from datetime import UTC, datetime
from pathlib import Path

import gitleaks_scan
import pytest
import ship_actions
import stale_updates
import tidy_guards
import tool_setup
from conftest import OLD, commit, git, init
from test_tidy import age, age_folders, linked, tidy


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
    old_tool = shared / "shared/mise/data/installs/npm-biomejs-biome"
    (old_tool / "1.0.0").mkdir(parents=True)
    (old_tool / "2.0.0").mkdir(parents=True)
    (old_tool / "latest").symlink_to("2.0.0")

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
    assert sorted(path.name for path in old_tool.iterdir()) == ["2.0.0", "latest"]


def test_release_cutoff_floors_to_the_utc_day() -> None:
    morning = datetime(2026, 11, 10, 1, 15, 59, tzinfo=UTC)
    evening = datetime(2026, 11, 10, 23, 59, 59, tzinfo=UTC)
    assert tool_setup.release_cutoff(morning) == "2026-11-08T00:00:00Z"
    assert tool_setup.release_cutoff(evening) == "2026-11-08T00:00:00Z"


def test_managed_uvx_scanners_use_the_shared_scanner_uv_cache_outside_ci(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.delenv("UV_CACHE_DIR", raising=False)
    monkeypatch.setenv("RUNNER_TEMP", str(tmp_path / "runner"))
    expected = str(tmp_path / "runner/hard-eng-tools/uv-cache")
    assert tool_setup.scanner_uv_env({})["UV_CACHE_DIR"] == expected

    seen: list[str | None] = []

    def fake_run(
        command: list[str], *, env: dict[str, str] | None = None, **_: object
    ) -> subprocess.CompletedProcess[str]:
        seen.append(None if env is None else env.get("UV_CACHE_DIR"))
        return subprocess.CompletedProcess(command, 0, "ruff 9.9.9\n", "")

    monkeypatch.setattr(subprocess, "run", fake_run)
    assert tool_setup.scanner_version("ruff", False, 30) == "9.9.9"
    assert seen == [expected]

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
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "repo"
    init(root)
    (root / "README.md").write_text("x\n")
    commit(root, "start")
    scratch = tmp_path / "tmp"
    scratch.mkdir()
    monkeypatch.setattr(stale_updates.tempfile, "gettempdir", lambda: str(scratch))
    push = scratch / "hard-eng-push-abcd1234/project"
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
    fresh_seal = tmp_path / "hard-eng-seal-efgh5678"
    old_seal.mkdir()
    fresh_seal.mkdir()
    os.utime(old_seal, (OLD, OLD))
    stale_updates.sweep_temporary()
    assert not old_seal.exists()
    assert fresh_seal.exists()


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
    eight_days = time.time() - 8 * 86400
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
