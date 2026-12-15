import os
import subprocess
from collections.abc import Mapping
from functools import cache
from hashlib import sha256
from pathlib import Path
from threading import Lock

from gate_config import Group
from project_files import SANDBOX_UV_CACHE, SANDBOX_UV_FOLDER, SANDBOX_UV_SOURCE
from regression_shell import shell_segments, split_env_prefix
from tool_setup import command_uv_env, scanner_uv_cache

SEED_LOCK = Lock()


def link_uv_cache(
    source: Path,
    target: Path,
    *,
    descend: bool,
    git_entries: bool = False,
    source_tree: bool = False,
) -> None:
    target.mkdir(parents=True, exist_ok=True)
    for entry in source.iterdir():
        if (not git_entries and entry.name.startswith(".")) or entry.suffix == ".lock":
            continue
        destination = target / entry.name
        try:
            merge = (
                git_entries and not destination.is_symlink() and destination.is_dir()
            )
            unpacked = (
                source_tree
                and entry.name == "src"
                and (source.parent / "revision.http").is_file()
                and next(source.glob("*.whl"), None) is not None
            )
            if (
                (descend or merge)
                and not unpacked
                and not entry.is_symlink()
                and entry.is_dir()
            ):
                link_uv_cache(
                    entry,
                    destination,
                    descend=True,
                    git_entries=git_entries,
                    source_tree=source_tree,
                )
            else:
                destination.symlink_to(entry)
        except (FileExistsError, FileNotFoundError):
            continue


def seed_uv_cache(source: Path, cache: Path) -> None:
    if not source.is_dir():
        return
    for bucket in source.iterdir():
        if bucket.name.startswith(("archive-", "files-")):
            link_uv_cache(bucket, cache / bucket.name, descend=False)
        elif bucket.name.startswith("sdists-"):
            link_uv_cache(bucket, cache / bucket.name, descend=True, source_tree=True)
        elif bucket.name.startswith(("wheels-", "simple-", "flat-index-")):
            link_uv_cache(bucket, cache / bucket.name, descend=True)
        elif bucket.name.startswith("git-"):
            for name in ("db", "checkouts"):
                entries = bucket / name
                if entries.is_dir():
                    link_uv_cache(
                        entries,
                        cache / bucket.name / name,
                        descend=False,
                        git_entries=True,
                    )


def seed_yaml_cache(source: Path, cache: Path) -> None:
    for bucket in source.glob("*"):
        if bucket.name.startswith("files-"):
            link_uv_cache(bucket, cache / bucket.name, descend=False)
        elif bucket.name.startswith("flat-index-"):
            link_uv_cache(bucket, cache / bucket.name, descend=True)
        elif bucket.name.startswith(("simple-", "wheels-", "sdists-")):
            for pattern in ("*/pyyaml*", "*/*/pyyaml*"):
                for entry in bucket.glob(pattern):
                    if entry.name.partition(".")[0] != "pyyaml":
                        continue
                    target = cache / entry.relative_to(source)
                    if entry.is_dir():
                        link_uv_cache(entry, target, descend=True, source_tree=True)
                        link_yaml_archives(entry, source, cache)
                    else:
                        target.parent.mkdir(parents=True, exist_ok=True)
                        try:
                            target.symlink_to(entry)
                        except FileExistsError:
                            pass


def link_yaml_archives(package: Path, source: Path, cache: Path) -> None:
    for link in package.rglob("*"):
        if not link.is_symlink():
            continue
        entry = link.resolve()
        if not entry.is_relative_to(source):
            continue
        stored = entry.relative_to(source)
        if not stored.parts or not stored.parts[0].startswith("archive-"):
            continue
        target = cache / stored
        target.parent.mkdir(parents=True, exist_ok=True)
        try:
            target.symlink_to(entry)
        except FileExistsError:
            pass


@cache
def seeded_cache(source: str, home: str) -> None:
    seed_uv_cache(Path(source), Path(home) / "uv")


def project_uv_environment(
    environment: Mapping[str, str], cache_home: str
) -> dict[str, str]:
    if source := environment.get(SANDBOX_UV_SOURCE):
        with SEED_LOCK:
            seeded_cache(source, cache_home)
    return {**environment, "XDG_CACHE_HOME": cache_home}


def prepare_sandbox_uv_cache(
    workspace: Path, *, bootstrap: bool = True
) -> tuple[str, ...]:
    if os.environ.get("CODEX_SANDBOX_NETWORK_DISABLED") != "1" or "CI" in os.environ:
        return ()
    offline = ("--offline",)
    if "UV_CACHE_DIR" in os.environ:
        return offline
    try:
        default = subprocess.check_output(
            ["uv", "cache", "dir"], text=True, stderr=subprocess.DEVNULL, timeout=10
        )
    except (OSError, subprocess.SubprocessError):
        return offline
    source = Path(default.strip()).resolve()
    parent = next(path for path in (source, *source.parents) if path.exists())
    if os.access(parent, os.W_OK):
        return offline

    key = sha256(os.fsencode(source)).hexdigest()[:16]
    cache = (workspace / ".hard-eng" / SANDBOX_UV_FOLDER / key / "uv").resolve()
    if not cache.is_relative_to(workspace):
        return offline
    if bootstrap:
        seed_yaml_cache(source, cache)
    os.environ[SANDBOX_UV_CACHE] = str(cache.parent)
    os.environ[SANDBOX_UV_SOURCE] = str(source)
    return (*offline, "--cache-dir", str(cache))


def prepare_project_cache(workspace: Path, groups: list[Group]) -> None:
    if SANDBOX_UV_CACHE not in os.environ and any(
        group.get("language") == "python"
        or any(uses_project_uv(gate["command"]) for gate in group["checks"])
        for group in groups
    ):
        prepare_sandbox_uv_cache(workspace, bootstrap=False)


def uses_project_uv(command: list[str]) -> bool:
    for segment in shell_segments(command):
        _, tokens = split_env_prefix(segment)
        programs = [Path(token).name for token in tokens]
        if programs[:1] == ["exec"]:
            programs = programs[1:]
        if programs[:1] == ["uv"] or any(
            program.partition("@")[0] == "poetry"
            and programs[index + 1 : index + 3] == ["run", "uv"]
            for index, program in enumerate(programs)
        ):
            return True
    return False


def sandbox_uv_command(
    command: list[str], environment: dict[str, str]
) -> tuple[list[str], dict[str, str]]:
    cache = environment.get(SANDBOX_UV_CACHE)
    if not cache or not uses_project_uv(command):
        return command, command_uv_env(command, environment) or environment
    uv_env = project_uv_environment(environment, cache)
    for index, token in enumerate(command):
        launcher = command[index + 1 : index + 3]
        if Path(token).name.partition("@")[0] == "poetry" and launcher == ["run", "uv"]:
            at = index + 2
            command = [*command[:at], "env", f"XDG_CACHE_HOME={cache}", *command[at:]]
            break
    else:
        return command, uv_env
    routed = environment.copy()
    if command[:1] == ["uvx"]:
        command = ["uvx", "--cache-dir", str(scanner_uv_cache()), *command[1:]]
        if "UV_TOOL_DIR" not in routed:
            routed["UV_TOOL_DIR"] = str(workspace_uv_tools(cache, environment))
    return command, routed


def workspace_uv_tools(cache: str, environment: dict[str, str]) -> Path:
    tools = Path(cache) / "uv-tools"
    try:
        normal = subprocess.check_output(
            ["uv", "tool", "dir"],
            env=environment,
            text=True,
            stderr=subprocess.DEVNULL,
            timeout=10,
        )
    except (OSError, subprocess.SubprocessError):
        return tools
    installed = Path(normal.strip())
    if installed.is_dir():
        link_uv_cache(installed, tools, descend=False)
    return tools
