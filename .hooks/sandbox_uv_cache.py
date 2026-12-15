import importlib.util
import os
import shlex
import shutil
import subprocess
import tempfile
import tomllib
from collections.abc import Mapping
from pathlib import Path

from project_files import SANDBOX_UV_CACHE, SANDBOX_UV_FOLDER, SANDBOX_UV_TOOLS


def start_check(workspace: Path) -> None:
    from tool_setup import ensure_python_runtime

    missing = importlib.util.find_spec("yaml") is None
    ensure_python_runtime(
        options=prepare_sandbox_uv_cache(workspace, bootstrap=missing)
    )


def link_uv_cache(
    source: Path,
    target: Path,
    *,
    descend: bool,
) -> None:
    target.mkdir(parents=True, exist_ok=True)
    for entry in source.iterdir():
        if entry.name.startswith(".") or entry.suffix == ".lock":
            continue
        destination = target / entry.name
        try:
            if descend and not entry.is_symlink() and entry.is_dir():
                if entry.name == "src":
                    copy_cache_directory(entry, destination)
                else:
                    link_uv_cache(entry, destination, descend=True)
            else:
                destination.symlink_to(entry)
        except (FileExistsError, FileNotFoundError):
            continue


def copy_cache_directory(source: Path, destination: Path) -> None:
    if destination.exists():
        return
    with tempfile.TemporaryDirectory(dir=destination.parent) as temporary:
        copy = Path(temporary) / destination.name
        shutil.copytree(source, copy, symlinks=True)
        try:
            copy.rename(destination)
        except OSError:
            if not destination.is_dir():
                raise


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
                        link_uv_cache(entry, target, descend=True)
                        copy_yaml_archives(entry, source, cache)
                    else:
                        target.parent.mkdir(parents=True, exist_ok=True)
                        try:
                            target.symlink_to(entry)
                        except FileExistsError:
                            pass


def copy_yaml_archives(package: Path, source: Path, cache: Path) -> None:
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
            copy_cache_directory(entry, target)
        except FileNotFoundError:
            pass


def project_uv_settings(directory: Path) -> Mapping[str, object] | None:
    native = directory / "uv.toml"
    if native.is_file():
        return tomllib.loads(native.read_text())
    project = directory / "pyproject.toml"
    if project.is_file():
        return tomllib.loads(project.read_text()).get("tool", {}).get("uv")
    return None


def cache_environment(
    command: list[str], directory: Path, environment: Mapping[str, str]
) -> dict[str, str]:
    resolved = dict(environment)
    tools = environment[SANDBOX_UV_TOOLS]
    resolved.setdefault("UV_TOOL_DIR", tools)
    cache = environment.get(SANDBOX_UV_CACHE)
    if "UV_CACHE_DIR" in environment:
        if command[:1] == ["uvx"]:
            from tool_setup import scanner_uv_env

            return scanner_uv_env(resolved)
        return resolved
    root = Path(tools).parents[2]
    directory = directory.resolve()
    if directory.is_relative_to(root):
        for parent in (directory, *directory.parents):
            if (settings := project_uv_settings(parent)) is not None:
                if "cache-dir" in settings:
                    return resolved
                break
            if parent == root:
                break
    if selected := scanner_cache_for(command, cache):
        resolved["UV_CACHE_DIR"] = selected
    return resolved


def scanner_cache_for(command: list[str], cache: str | None) -> str | None:
    from tool_setup import UVX_TOOLS, scanner_uv_cache

    tool = command[2:3] if command[1:2] == ["--offline"] else command[1:2]
    if (
        command[:1] == ["uvx"]
        and tool
        and tool[0].partition("@")[0] in UVX_TOOLS - {"poetry"}
    ):
        return str(scanner_uv_cache())
    return cache


def fill_note(
    directory: Path, environment: Mapping[str, str], *, tool: str | None = None
) -> str:
    from tool_setup import TOOL_VERSIONS

    cache = environment.get("UV_CACHE_DIR")
    fill = f"cd {shlex.quote(str(directory))} && "
    if cache:
        fill += f"UV_CACHE_DIR={shlex.quote(cache)} "
    tools = shlex.quote(environment["UV_TOOL_DIR"])
    fallback = environment.get(SANDBOX_UV_CACHE) if not cache else None
    option = f"--cache-dir {shlex.quote(fallback)} " if fallback else ""
    poetry = f"uvx {option}poetry@{TOOL_VERSIONS['poetry']} --version"
    config_help = (
        f"uvx uses a separate cache from the project. Add {option.strip()} to uvx in the gate.\n"
        if fallback
        else ""
    )
    command = f"{fill}UV_TOOL_DIR={tools} "
    if tool:
        return (
            f"To fill the tool cache, run outside the sandbox:\n"
            f"  {command}uvx {option}{shlex.quote(tool)} --version\n{config_help}"
        )
    return (
        "If uv needs a cached package, run outside the sandbox:\n"
        f"  {fill}uv sync --locked\n"
        f"For a missing Poetry tool, run:\n"
        f"  {command}{poetry}\n{config_help}"
        "If uv failed on a read-only cache after this gate changed directory, set cache-dir "
        "to a writable path in that package's uv.toml or launch from its gate directory."
    )


def uv_cache_directory(bootstrap: bool) -> Path | None:
    try:
        location = subprocess.check_output(
            ["uv", "cache", "dir", *([] if bootstrap else ["--no-config"])],
            text=True,
            stderr=subprocess.DEVNULL,
            timeout=10,
        ).strip()
    except FileNotFoundError:
        return Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache") / "uv"
    except subprocess.SubprocessError:
        return None
    return Path(location).resolve() if location else None


def writable_parent(path: Path) -> bool:
    parent = next(parent for parent in (path, *path.parents) if parent.exists())
    return os.access(parent, os.W_OK)


def prepare_sandbox_uv_cache(
    workspace: Path, *, bootstrap: bool = True
) -> tuple[str, ...]:
    for marker, setting in (
        (SANDBOX_UV_CACHE, "UV_CACHE_DIR"),
        (SANDBOX_UV_TOOLS, "UV_TOOL_DIR"),
    ):
        previous = os.environ.pop(marker, None)
        if previous and os.environ.get(setting) == previous:
            os.environ.pop(setting)
    if os.environ.get("CODEX_SANDBOX_NETWORK_DISABLED") != "1" or "CI" in os.environ:
        return ()
    offline = ("--offline",)
    home = (workspace / ".hard-eng" / SANDBOX_UV_FOLDER).resolve()
    if not home.is_relative_to(workspace):
        return offline
    tools = (home / "tools").resolve()
    if not bootstrap and tools.is_relative_to(home):
        os.environ[SANDBOX_UV_TOOLS] = str(tools)
    if "UV_CACHE_DIR" in os.environ:
        return offline
    source = uv_cache_directory(bootstrap)
    if source is None or writable_parent(source):
        return offline

    cache = (home / ("bootstrap" if bootstrap else "uv")).resolve()
    if not cache.is_relative_to(workspace):
        return offline
    if bootstrap:
        seed_yaml_cache(source, cache)
        return (*offline, "--link-mode", "copy", "--cache-dir", str(cache))
    os.environ[SANDBOX_UV_CACHE] = str(cache)
    return offline
