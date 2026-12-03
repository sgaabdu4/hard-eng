"""Tests for O(1) shared tool storage, daily uvx cutoff, Dart cache isolation and tidy cache pruning."""

import fcntl
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from datetime import UTC, datetime
from pathlib import Path

import gitleaks_scan
import hot_paths
import mutation
import poetry_freshness
import project_setup
import pytest
import resolved_settings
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


def test_managed_uvx_scanners_use_the_shared_scanner_uv_cache_outside_ci(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    expected = _configure_scanner_cache(tmp_path, monkeypatch)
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


def _push_copy(root: Path, folder: Path, name: str, revision: str) -> Path:
    copy = folder / name
    git(root, "worktree", "add", "-q", "--detach", str(copy / "project"), revision)
    return copy


def test_new_push_copy_removes_copies_whose_owner_process_ended(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "README.md").write_text("x\n")
    revision = commit(root, "start")
    scratch = tmp_path / "tmp"
    scratch.mkdir()
    monkeypatch.setattr(tempfile, "tempdir", str(scratch))
    folder = tool_setup.push_copies(scratch)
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
    tool_setup.push_copies(visible).mkdir(parents=True)
    hidden.mkdir()
    monkeypatch.setattr(stale_updates.tempfile, "gettempdir", lambda: str(hidden))
    monkeypatch.setattr(tool_setup, "VISIBLE_TEMP", visible)
    old = [
        tool_setup.push_copies(visible) / "hard-eng-push-abcd1234",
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
    launchers = storage / "mise-launcher"
    stale = launchers / "2026.11.15"
    current = launchers / "2026.11.14"
    for directory in (stale, current):
        binary = directory / tool_setup.MISE_BINARY
        binary.parent.mkdir(parents=True)
        binary.write_text("#!/bin/sh\nexit 0\n")
        binary.chmod(0o755)
    data = storage / "mise/data"
    tool_bin = data / "installs/npm-biomejs-biome/2.0.1/bin"
    tool_bin.mkdir(parents=True)
    (data / "installs/npm-biomejs-biome/latest").symlink_to("2.0.1")
    biome = tool_bin / "biome"
    biome.write_text("#!/bin/sh\necho 2.0.1\n")
    biome.chmod(0o755)

    real_newest = tool_setup.newest_launcher
    picks = 0

    def racing_newest(folder: Path) -> Path | None:
        nonlocal picks
        picked = real_newest(folder)
        picks += 1
        if picks == 1 and picked == stale:
            shutil.rmtree(stale)
        return picked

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
        latest_bin = str(data / "installs/npm-biomejs-biome/latest/bin")
        return subprocess.CompletedProcess(
            command, 0, json.dumps({"PATH": latest_bin}), ""
        )

    monkeypatch.setattr(tool_setup, "newest_launcher", racing_newest)
    monkeypatch.setattr(subprocess, "run", fake_run)
    monkeypatch.setenv("PATH", os.environ["PATH"])
    ok = tool_setup.use_installed_tools(
        ["npm:@biomejs/biome@latest"],
        storage,
        {"MISE_DATA_DIR": str(data)},
        30,
    )
    assert ok
    assert picks == 2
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
        "age = os.environ['MISE_MINIMUM_RELEASE_AGE']\n"
        "version = '2.0.1' if age == '2d' else '2.0.2'\n"
        "if args[0] == 'uninstall':\n"
        "    for spec in args[1:]:\n"
        "        shutil.rmtree(tool / spec.rsplit('@', 1)[1])\n"
        "elif args[0] == 'install':\n"
        "    bin_dir = tool / version / 'bin'\n"
        "    bin_dir.mkdir(parents=True, exist_ok=True)\n"
        "    script = '#!/bin/sh\\nexit 1\\n' if version == '2.0.1' else '#!/bin/sh\\necho 2.0.2\\n'\n"
        "    (bin_dir / 'biome').write_text(script)\n"
        "    (bin_dir / 'biome').chmod(0o755)\n"
        "    (tool / 'latest').unlink(missing_ok=True)\n"
        "    (tool / 'latest').symlink_to(version)\n"
        "elif args[0] == 'env':\n"
        "    print(json.dumps({'PATH': str(tool / 'latest/bin')}))\n"
    )
    mise.chmod(0o755)
    monkeypatch.setenv("PATH", os.environ["PATH"])
    tool_setup._install_and_export(
        ["npm:@biomejs/biome@latest"],
        storage,
        {"PATH": os.environ["PATH"], "MISE_DATA_DIR": str(data)},
        mise,
        30,
    )
    commands = (tmp_path / "commands").read_text().splitlines()
    assert "uninstall npm:@biomejs/biome@2.0.1" in commands
    assert not any("--all" in line for line in commands)
    assert (working / "biome").is_file()
    assert not (installs / "2.0.1").exists()
    assert os.environ["PATH"].split(os.pathsep)[0] == str(
        (installs / "2.0.2/bin").resolve()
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


def test_pin_python_scanners_runs_concurrently_and_records_deterministic_order(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import threading

    barrier = threading.Barrier(2, timeout=5)

    def probe(name: str, _offline: bool, _timeout: float) -> str:
        barrier.wait()
        return "2.0.0" if name == "semgrep" else "1.0.0"

    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
    monkeypatch.setattr(tool_setup, "SCANNER_VERSIONS", {})
    monkeypatch.setattr(tool_setup, "scanner_version", probe)
    monkeypatch.setenv("RUNNER_TEMP", str(tmp_path / "runner"))
    monkeypatch.delenv("HARD_ENG_TOOLS_DIR", raising=False)
    for key in ("MISE_STATE_DIR", "MISE_DATA_DIR", "MISE_CACHE_DIR"):
        monkeypatch.delenv(key, raising=False)
    tool_setup.pin_python_scanners(["ruff", "semgrep"], 30)
    assert list(tool_setup.SCANNER_VERSIONS.items()) == [
        ("ruff", "1.0.0"),
        ("semgrep", "2.0.0"),
    ]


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

    def fake_pin(_names: list[str], _timeout: float) -> None:
        return None

    monkeypatch.setattr(tool_setup, "provision_batch", fake_batch)
    monkeypatch.setattr(tool_setup, "pin_python_scanners", fake_pin)
    groups: list[Group] = [
        {"path": ".", "checks": [{"name": "lock", "command": ["uv", "sync"]}]}
    ]

    monkeypatch.setenv("MISE_DATA_DIR", str(mise_data))
    monkeypatch.setenv("PATH", f"{mise_bin}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.delenv("__MISE_DIFF", raising=False)
    tool_setup.provision_tools(tmp_path, groups, 30)
    assert seen == [["uv@latest"]]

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
    assert seen == [["uv@latest"]]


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
    assert (
        tool_setup.scanner_store()
        == runner_temp / "hard-eng-tools/scanner-versions.json"
    )
    assert readers.tool_folder() == runner_temp / "hard-eng-tools"

    monkeypatch.setenv("MISE_DATA_DIR", str(runner_temp / "hard-eng-tools/mise/data"))
    assert tool_setup.persistent_tool_folder() == runner_temp / "hard-eng-tools"

    monkeypatch.setenv("MISE_STATE_DIR", str(outside))
    assert tool_setup.persistent_tool_folder() == outside / "hard-eng"
    assert tool_setup.scanner_store() == outside / "hard-eng/scanner-versions.json"
    assert readers.tool_folder() == outside / "hard-eng"

    monkeypatch.setenv("HARD_ENG_TOOLS_DIR", str(custom))
    assert tool_setup.persistent_tool_folder() == custom
    assert tool_setup.scanner_store() == custom / "scanner-versions.json"
    assert readers.tool_folder() == custom

    seen_launchers: list[Path | None] = []

    def fake_provision_latest(
        _batch: list[str],
        _storage: Path,
        _env: dict[str, str],
        _timeout: float,
        launchers: Path | None = None,
    ) -> None:
        seen_launchers.append(launchers)

    monkeypatch.setattr(tool_setup, "provision_latest", fake_provision_latest)
    tool_setup.provision_batch(["aqua:gitleaks/gitleaks@latest"], 30, offline=False)
    assert seen_launchers == [custom / "mise-launcher"]


def test_update_sweeps_keep_an_old_push_copy_whose_owner_lock_is_held(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "README.md").write_text("x\n")
    revision = commit(root, "start")
    scratch = tmp_path / "tmp"
    scratch.mkdir()
    monkeypatch.setattr(stale_updates.tempfile, "gettempdir", lambda: str(scratch))
    folder = tool_setup.push_copies(scratch)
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
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "README.md").write_text("x\n")
    revision = commit(root, "start")
    scratch = tmp_path / "tmp"
    scratch.mkdir()
    monkeypatch.setattr(tempfile, "tempdir", str(scratch))
    other = scratch / "hard-eng-pushes"
    other.mkdir()
    other.chmod(0o555)
    try:
        with ship_actions.snapshot(root, revision, os.environ.copy(), False) as copy:
            assert copy.is_dir()
            assert tool_setup.push_copies(scratch) in copy.parents
    finally:
        other.chmod(0o755)
    assert tool_setup.push_copies(scratch) != other
