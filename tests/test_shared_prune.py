"""The daily prune of Hard Eng's shared tool folder, run in a folder of the test only."""

import fcntl
import os
import shlex
import shutil
import subprocess
import threading
from pathlib import Path
from typing import IO

import pytest
import tidy_guards
import tool_setup

BIOME = tool_setup.TOOL_VERSIONS["biome"]
INSTALLS = "shared/mise/data/installs"
# A fixed install time: the prune keeps the newest versions, so only the order counts.
INSTALLED = 1_767_225_600


@pytest.fixture
def shared(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """uv's own cache and home folder are the test's, so no prune reaches this machine's."""
    for name in (
        "RUNNER_TEMP",
        "UV_CACHE_DIR",
        "UV_CONFIG_FILE",
        "HARD_ENG_NATIVE_DATA_DIR",
        "MISE_DATA_DIR",
    ):
        monkeypatch.delenv(name, raising=False)
    (tmp_path / "home").mkdir()
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    monkeypatch.setenv("XDG_CACHE_HOME", str(tmp_path / "xdg"))
    return tmp_path / "tools"


def daily_tidy(shared: Path) -> None:
    tidy_guards.prune_shared_caches(
        shared=shared, home=shared.parent / "home", opened=set()
    )


def days_later(folder: Path, days: int) -> None:
    """Each entry below the folder, and the folder, was last written that much earlier."""
    for path in (folder, *folder.rglob("*")):
        before = path.lstat().st_mtime - days * 86400
        os.utime(path, (before, before), follow_symlinks=False)


def filled(path: Path) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("x\n")
    return path


def pinned_uv(shared: Path) -> Path:
    """The store's pinned uv, as a stand-in that starts the uv of this machine."""
    real = shutil.which("uv")
    assert real
    path = shared / INSTALLS / "uv" / tool_setup.TOOL_VERSIONS["uv"] / "build/uv"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(f'#!/bin/sh\nexec {shlex.quote(real)} "$@"\n')
    path.chmod(0o755)
    return path


def uv_cache(path: Path) -> Path:
    """A folder that uv takes for a cache of its own, with one entry that no one uses."""
    filled(path / "archive-v0/unused/file")
    (path / "CACHEDIR.TAG").write_text(tidy_guards.CARGO_SIGNATURE)
    return path


def test_a_skipped_prune_runs_again(
    shared: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    cache = uv_cache(shared / "uv-cache")
    pinned_uv(shared)
    pruned: list[tuple[str, ...]] = []
    real = tidy_guards.tidy_run

    def spy(cwd: Path, limit: float, *command: str) -> subprocess.CompletedProcess[str]:
        if command[-2:] == ("--cache-dir", str(cache)):
            pruned.append(command)
        return real(cwd, limit, *command)

    monkeypatch.setattr(tidy_guards, "tidy_run", spy)
    with (cache / ".lock").open("a") as held:
        fcntl.flock(held, fcntl.LOCK_SH)
        daily_tidy(shared)
    assert pruned == []

    daily_tidy(shared)
    daily_tidy(shared)

    assert len(pruned) == 1


def test_the_tidy_prunes_the_shared_uv_cache_with_the_real_uv(shared: Path) -> None:
    pinned_uv(shared)
    cache = uv_cache(shared / "uv-cache")

    daily_tidy(shared)

    assert not (cache / "archive-v0/unused").exists()


def test_the_shared_uv_cache_needs_the_pinned_uv_and_no_check(shared: Path) -> None:
    cache = uv_cache(shared / "uv-cache")
    other = filled(cache / "wheels-v1/pypi/entry")
    unused = cache / "archive-v0/unused"

    daily_tidy(shared)
    assert unused.is_dir()
    assert other.is_file()

    pinned_uv(shared)
    with filled(shared / "shared/use.lock").open("a") as held:
        fcntl.flock(held, fcntl.LOCK_SH)
        daily_tidy(shared)
    assert unused.is_dir()
    assert other.is_file()

    daily_tidy(shared)
    assert not unused.exists()
    assert not other.exists()


@pytest.mark.parametrize("folder_lost", [False, True])
def test_a_prune_keeps_the_warmed_marks_only_while_uv_keeps_each_folder(
    shared: Path, folder_lost: bool
) -> None:
    cache = uv_cache(shared / "uv-cache")
    pinned_uv(shared)
    warmed = filled(cache / "hard-eng-warmed/ruff@1.0.0")
    if folder_lost:
        filled(cache / "wheels-v1/pypi/entry")

    daily_tidy(shared)

    assert not (cache / "archive-v0/unused").exists()
    assert warmed.exists() != folder_lost


@pytest.mark.parametrize("place", ["xdg/uv", "named-by-setting"])
def test_the_tidy_never_prunes_the_persons_uv_cache(
    shared: Path, monkeypatch: pytest.MonkeyPatch, place: str
) -> None:
    pinned_uv(shared)
    cache = uv_cache(shared.parent / place)
    if place != "xdg/uv":
        monkeypatch.setenv("UV_CACHE_DIR", str(cache))

    daily_tidy(shared)

    assert (cache / "archive-v0/unused/file").is_file()


def test_a_check_that_waits_for_a_prune_says_so(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(tool_setup, "HELD", [])
    storage = tmp_path / "shared"
    with filled(storage / "use.lock").open("a") as pruner:
        fcntl.flock(pruner, fcntl.LOCK_EX)
        release = threading.Timer(1, fcntl.flock, (pruner, fcntl.LOCK_UN))
        release.start()
        tool_setup.checkout_storage(tmp_path)
        release.join()
    for handle in tool_setup.HELD:
        handle.close()

    assert "Waiting for a prune" in capsys.readouterr().err


def bun_and_mise_caches(shared: Path) -> tuple[list[Path], list[Path]]:
    """Old entries and entries that are new or must stay, in the layouts of Bun and mise."""
    bun, mise = shared / "bun/cache", shared / "shared/mise/cache"
    old = [
        filled(bun / "left-pad@1.0.0@@@1/index.js"),
        filled(bun / "393db5268d5a2f91.npm"),
        filled(bun / "@types/node@20.0.0@@@1/index.d.ts"),
        filled(mise / "aqua-koalaman-shellcheck/0.10.0/bin_paths.msgpack.z"),
        filled(mise / "downloads-cas/blobs/0590037ce2ba2567"),
    ]
    (bun / "left-pad").mkdir()
    (bun / "left-pad/1.0.0@@@1").symlink_to(bun / "left-pad@1.0.0@@@1")
    kept = [filled(bun / "links/store/index.js")]
    days_later(bun, 40)
    days_later(mise, 40)
    kept += [
        filled(bun / "@types/node@22.0.0@@@1/index.d.ts"),
        filled(bun / "is-number@7.0.0@@@1/index.js"),
        filled(mise / "aqua-koalaman-shellcheck/remote_versions.msgpack.z"),
        filled(mise / "downloads-cas/blobs/7eaa079cede2c55a"),
    ]
    return old, kept


def test_old_bun_and_mise_cache_entries_go(shared: Path, tmp_path: Path) -> None:
    old, kept = bun_and_mise_caches(shared)
    assert shared.is_relative_to(tmp_path)

    daily_tidy(shared)

    assert [path for path in old if path.exists()] == []
    assert [path for path in kept if not path.exists()] == []
    assert not (shared / "bun/cache/left-pad@1.0.0@@@1").exists()


def test_a_held_store_keeps_its_caches_and_tools(shared: Path) -> None:
    old, _ = bun_and_mise_caches(shared)
    dropped = filled(shared / INSTALLS / "aqua-old-backend/1.0.0/tool").parents[1]
    lock = filled(shared / "shared/use.lock")
    with lock.open("a") as held:
        fcntl.flock(held, fcntl.LOCK_SH)
        daily_tidy(shared)
    assert [path for path in old if not path.exists()] == []
    assert dropped.is_dir()

    daily_tidy(shared)

    assert [path for path in old if path.exists()] == []


def test_an_unnamed_tool_folder_goes_after_thirty_days(shared: Path) -> None:
    installs = shared / INSTALLS
    dropped = filled(installs / "aqua-old-backend/1.0.0/tool").parents[1]
    named = filled(installs / "npm-biomejs-biome" / BIOME / "tool").parents[1]
    bun = filled(installs / "bun/1.0.0/bin/bun").parents[2]
    returned = filled(installs / "aqua-new-backend/1.0.0/tool").parents[1]
    filled(installs / ".mise-installs.toml")
    days_later(shared, 90)

    daily_tidy(shared)
    days_later(shared, 20)
    daily_tidy(shared)
    assert dropped.is_dir()

    days_later(shared, 11)
    with pytest.MonkeyPatch.context() as newer:
        newer.setitem(tool_setup.PACKAGES, "new", "aqua:new/backend")
        daily_tidy(shared)

    assert not dropped.exists()
    assert named.is_dir()
    assert bun.is_dir()
    assert returned.is_dir()
    days_later(shared, 2)
    daily_tidy(shared)
    assert returned.is_dir()
    assert (installs / ".mise-installs.toml").is_file()


def marked_tool(installs: Path) -> Path:
    """A tool folder that this revision does not name, seen so 31 days ago."""
    tool = filled(installs / "aqua-old-backend/1.0.0/tool").parents[1]
    mark = filled(tool / ".hard-eng-unnamed")
    days_later(tool, 31)
    assert mark.is_file()
    return tool


def test_a_tool_folder_with_a_new_install_stays(shared: Path) -> None:
    tool = marked_tool(shared / INSTALLS)
    new = filled(tool / "1.1.0/tool")

    daily_tidy(shared)

    assert new.is_file()


def test_a_revision_that_names_a_tool_clears_its_mark_on_any_day(
    shared: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    daily_tidy(shared)
    tool = filled(shared / INSTALLS / "aqua-old-backend/1.0.0/tool").parents[1]
    filled(tool / ".hard-eng-unnamed")
    filled(tool.parent / ".hard-eng-unnamed")
    filled(shared / "tools-pruned")
    monkeypatch.setitem(tool_setup.PACKAGES, "old", "aqua:old/backend")

    daily_tidy(shared)

    assert not (tool / ".hard-eng-unnamed").exists()


def test_a_check_that_provisions_a_tool_clears_its_mark(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("MISE_DATA_DIR", str(tmp_path / "data"))
    monkeypatch.delenv("HARD_ENG_NATIVE_DATA_DIR", raising=False)
    monkeypatch.setattr(tool_setup, "shared_tool_folder", lambda: tmp_path / "tools")
    monkeypatch.setattr(
        tool_setup, "persistent_tool_folder", lambda: tmp_path / "tools"
    )
    monkeypatch.setattr(tool_setup, "HELD", [])

    def installed(*_arguments: object) -> bool:
        return True

    monkeypatch.setattr(tool_setup, "use_installed_tools", installed)
    monkeypatch.setattr(os, "environ", os.environ.copy())
    installs = tmp_path / "data/installs"
    mark = filled(installs / "npm-biomejs-biome/.hard-eng-unnamed")
    filled(installs / ".hard-eng-unnamed")

    tool_setup.provision_batch([tool_setup.package_spec("biome")], 30, offline=True)

    assert not mark.exists()
    for handle in tool_setup.HELD:
        handle.close()


@pytest.mark.parametrize("link", ["shared/mise/data", "shared/mise/data/installs"])
def test_a_link_out_of_the_shared_folder_is_not_followed(
    shared: Path, link: str
) -> None:
    person = shared.parent / "person"
    installs = person if link.endswith("installs") else person / "installs"
    biome = installs / "npm-biomejs-biome"
    for version in (BIOME, "1.2.0", "1.1.0", "1.0.0"):
        filled(biome / version / "tool")
    other = filled(installs / "node/20.1.0/tool")
    (shared / link).parent.mkdir(parents=True)
    (shared / link).symlink_to(person)

    daily_tidy(shared)
    days_later(person, 31)
    (shared / "tools-pruned").unlink(missing_ok=True)
    daily_tidy(shared)

    assert other.is_file()
    assert (biome / "1.0.0").is_dir()


@pytest.mark.parametrize(
    "link", ["uv-cache", "bun", "bun/cache", "bun/cache/@scope", "shared/mise/cache"]
)
def test_a_linked_cache_is_not_followed(shared: Path, link: str) -> None:
    pinned_uv(shared)
    person = uv_cache(shared.parent / "person")
    kept = [
        filled(person / "package@1.0.0/file"),
        filled(person / "cache/package@1.0.0/file"),
        person / "archive-v0/unused/file",
    ]
    days_later(person, 40)
    (shared / link).parent.mkdir(parents=True, exist_ok=True)
    (shared / link).symlink_to(person)

    daily_tidy(shared)

    assert [path for path in kept if not path.is_file()] == []


def test_a_session_never_holds_a_removed_lock_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    binary = filled(
        tmp_path / tool_setup.TOOL_VERSIONS["mise"] / tool_setup.MISE_BINARY
    )
    lock = tmp_path / f"{tool_setup.TOOL_VERSIONS['mise']}.lock"
    real = fcntl.flock
    removed: list[bool] = []

    def pruned_first(handle: IO[str], operation: int) -> None:
        if not removed:
            lock.unlink()
            removed.append(True)
        real(handle, operation)

    monkeypatch.setattr(fcntl, "flock", pruned_first)
    with tool_setup.held_launcher(tmp_path) as launcher:
        assert launcher == binary.parents[len(tool_setup.MISE_BINARY.parts) - 1]
        with lock.open("a") as pruner, pytest.raises(BlockingIOError):
            real(pruner, fcntl.LOCK_EX | fcntl.LOCK_NB)


@pytest.mark.parametrize(
    ("variable", "place", "pruned"),
    [
        ("HARD_ENG_NATIVE_DATA_DIR", "tools/native/data", True),
        ("HARD_ENG_NATIVE_DATA_DIR", "kept-mise", False),
        ("MISE_DATA_DIR", "tools/elsewhere/data", True),
        ("MISE_DATA_DIR", "person-mise", False),
    ],
)
def test_only_a_data_folder_of_hard_eng_is_pruned(
    shared: Path,
    monkeypatch: pytest.MonkeyPatch,
    variable: str,
    place: str,
    pruned: bool,
) -> None:
    data = shared.parent / place
    monkeypatch.setenv(variable, str(data))
    biome = data / "installs/npm-biomejs-biome"
    for age, version in enumerate((BIOME, "1.2.0", "1.1.0", "1.0.0")):
        filled(biome / version / "tool")
        stamp = INSTALLED - age * 3600
        os.utime(biome / version, (stamp, stamp))
    dropped = filled(data / "installs/node/20.1.0/tool").parents[1]

    daily_tidy(shared)
    days_later(shared.parent, 31)
    daily_tidy(shared)

    assert (biome / "1.0.0").is_dir() != pruned
    assert dropped.is_dir() != pruned
    assert (biome / BIOME).is_dir()
    assert (biome / "1.2.0").is_dir()


def test_an_old_launcher_goes_with_its_lock_file(tmp_path: Path) -> None:
    current = tool_setup.TOOL_VERSIONS["mise"]
    for age, version in enumerate((current, "3.0.0", "2.0.0", "1.0.0")):
        (tmp_path / version).mkdir()
        filled(tmp_path / f"{version}.lock")
        stamp = INSTALLED - age * 3600
        os.utime(tmp_path / version, (stamp, stamp))

    tool_setup.prune_launchers(tmp_path, current)

    kept = sorted(path.name for path in tmp_path.iterdir())
    assert kept == sorted(
        [
            name
            for version in (current, "3.0.0", "2.0.0")
            for name in (version, f"{version}.lock")
        ]
    )
