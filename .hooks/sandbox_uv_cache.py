import importlib.util
import os
import shlex
import shutil
import subprocess
import tempfile
import tomllib
from collections.abc import Mapping
from pathlib import Path

from gate_config import Group
from project_files import (
    SANDBOX_UV_CACHE,
    SANDBOX_UV_FOLDER,
    SANDBOX_UV_TOOLS,
    workspace_matches,
)
from project_setup import workspace_members

UV_SCRIPT_FLAGS = frozenset({"--script", "--gui-script", "-s"})
UV_MODULE_FLAGS = frozenset({"--module", "-m"})
UV_PYTHON_POLICY = frozenset(
    {"--managed-python", "--no-managed-python", "--no-python-downloads"}
)
UV_SHORT_VALUES = frozenset({"-C", "-P", "-f", "-i", "-p", "-w"})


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
                seed_link(entry, destination)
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


def seed_link(source: Path, destination: Path) -> None:
    try:
        destination.symlink_to(source)
    except FileExistsError:
        if destination.is_symlink() and not destination.exists() and source.exists():
            with tempfile.TemporaryDirectory(dir=destination.parent) as temporary:
                replacement = Path(temporary) / destination.name
                replacement.symlink_to(source)
                replacement.replace(destination)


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
                        seed_link(entry, target)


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


def project_cache_setting(directory: Path, workspace: Path) -> str | None:
    parents = (directory, *directory.parents)
    if not directory.is_relative_to(workspace):
        workspace = next(
            (path for path in parents if (path / ".git").exists()), directory
        )
    nearest: Mapping[str, object] | None = None
    member: Path | None = None
    for parent in parents:
        settings = project_uv_settings(parent)
        if nearest is None:
            nearest = settings
        if (
            member is not None
            and (parent / "pyproject.toml").is_file()
            and workspace_matches(
                member.relative_to(parent).as_posix(),
                workspace_members(parent, "python"),
            )
        ):
            return cache_setting(settings)
        if member is None and (parent / "pyproject.toml").is_file():
            member = parent
        if parent == workspace:
            break
    return cache_setting(nearest)


def cache_setting(settings: Mapping[str, object] | None) -> str | None:
    value = (settings or {}).get("cache-dir")
    return value if isinstance(value, str) else None


def uv_directories(
    subcommand: str, options: list[str], directory: Path, environment: Mapping[str, str]
) -> tuple[Path, Path]:
    if not subcommand:
        return directory, directory
    from shards import option_value

    change = option_value(options, "--directory") or environment.get("UV_WORKING_DIR")
    if change:
        directory = (directory / change).resolve()
    project = option_value(options, "--project") or environment.get("UV_PROJECT")
    return directory, (directory / project).resolve() if project else directory


def cache_environment(
    command: list[str],
    directory: Path,
    environment: Mapping[str, str],
    *,
    replay: tuple[Path, Path] | None = None,
) -> dict[str, str]:
    resolved = dict(environment)
    tools = environment[SANDBOX_UV_TOOLS]
    resolved.setdefault("UV_TOOL_DIR", tools)
    if "UV_CACHE_DIR" in environment:
        if command[:1] == ["uvx"]:
            from tool_setup import scanner_uv_env

            return scanner_uv_env(resolved)
        return resolved
    if shared := scanner_cache_for(command):
        resolved["UV_CACHE_DIR"] = shared
    elif (cache := environment.get(SANDBOX_UV_CACHE)) or replay:
        subcommand, options, _ = uv_arguments(command)
        cwd, project = uv_directories(
            subcommand, options, directory.resolve(), environment
        )
        workspace = replay[1] if replay else Path(tools).parents[2]
        configured = gate_cache_setting(options, cwd, project, workspace, environment)
        if configured is None and cache:
            resolved["UV_CACHE_DIR"] = cache
        elif configured and replay and cwd.is_relative_to(replay[1]):
            cache_path = Path(configured)
            if not cache_path.is_absolute():
                live_cwd = replay[0] / cwd.relative_to(replay[1])
                resolved["UV_CACHE_DIR"] = str(live_cwd / cache_path)
    return resolved


def gate_cache_setting(
    flags: list[str],
    cwd: Path,
    project: Path,
    workspace: Path,
    environment: Mapping[str, str],
) -> str | None:
    from shards import option_value

    explicit = option_value(flags, "--config-file") or environment.get("UV_CONFIG_FILE")
    if explicit:
        path = cwd / explicit
        return (
            cache_setting(tomllib.loads(path.read_text())) if path.is_file() else None
        )
    if "--no-config" in flags or environment.get("UV_NO_CONFIG", "").lower() in {
        "1",
        "true",
        "yes",
        "on",
        "y",
        "t",
    }:
        return None
    return project_cache_setting(project, workspace)


def scanner_cache_for(command: list[str]) -> str | None:
    from tool_setup import UVX_TOOLS, scanner_uv_cache

    tool, _ = uvx_request(command)
    if tool and tool.partition("@")[0] in UVX_TOOLS - {"poetry"}:
        return str(scanner_uv_cache())
    return None


def uvx_request(command: list[str]) -> tuple[str | None, str | None]:
    if command[:1] != ["uvx"]:
        return None, None
    cache = None
    arguments = iter(command[1:])
    for word in arguments:
        if word == "--cache-dir":
            cache = next(arguments, None)
        elif word.startswith("--cache-dir="):
            cache = word.partition("=")[2]
        elif word != "--offline":
            return (None if word.startswith("-") else word), cache
    return None, cache


def gate_tool_inventory(
    root: Path, groups: list[Group]
) -> tuple[set[str], set[str], dict[Path, set[str]]]:
    from tool_setup import UVX_TOOLS, _group_executables

    first: set[str] = set()
    executables: set[str] = set()
    targets: dict[Path, set[str]] = {}
    for group in groups:
        launches, used = _group_executables(root, [group])
        first.update(launches)
        executables.update(used)
        if tools := launches & UVX_TOOLS:
            targets.setdefault(root / group["path"], set()).update(tools)
    return first, executables, targets


def warm_gate_tools(targets: dict[Path, set[str]], timeout: float) -> None:
    from project_files import parallel_map
    from tool_setup import TOOL_VERSIONS, warm_tool_version

    warmups: dict[tuple[str, str | None, str], tuple[str, Path, dict[str, str]]] = {}
    for directory, names in targets.items():
        for name in sorted(names):
            tool = f"{name}@{TOOL_VERSIONS[name]}"
            env = cache_environment(["uvx", tool], directory, os.environ)
            key = (tool, env.get("UV_CACHE_DIR"), env["UV_TOOL_DIR"])
            warmups.setdefault(key, (tool, directory, env))

    def warm(item: tuple[str, Path, dict[str, str]]) -> None:
        tool, directory, env = item
        cache = env.get("UV_CACHE_DIR")
        stamps = Path(directory, cache, "hard-eng-warmed") if cache else None
        warm_tool_version(tool, env, timeout, stamps, directory)

    parallel_map(warm, list(warmups.values()))


def cache_failure_note(
    command: list[str], directory: Path, environment: Mapping[str, str], output: str
) -> str:
    if SANDBOX_UV_TOOLS not in environment:
        return ""
    message = output.lower()
    poetry_venv = (
        "creating virtualenv" in message
        and "virtualenv: error:" in message
        and ("not write-able" in message or "permission denied" in message)
    )
    tool, explicit = uvx_request(command)
    inner = poetry_uv(command, tool)
    uv = command[inner:] if inner else command
    subcommand, flags, program = uv_arguments(uv)
    uv_download = (subcommand in {"run", "sync"} or tool is not None) and (
        "failed to download" in message or "failed to fetch:" in message
    )
    if (
        not poetry_venv
        and not uv_download
        and not any(
            phrase in message
            for phrase in (
                "was not found in the cache",
                "wasn't found in the cache",
                "failed to initialize cache",
                "failed to fetch commit",
            )
        )
    ):
        return ""
    project_fill = ""
    if not poetry_venv and (not tool or inner):
        script = uv_inline_script(subcommand, flags, program, directory, environment)
        project_fill = uv_project_fill(subcommand, flags, script)
    inner_fill = ""
    if inner and not poetry_venv:
        launcher = shlex.join(word for word in command[:inner] if word != "--offline")
        inner_fill = fill_prefix(directory, environment, tools=True) + launcher
        inner_fill += f" {project_fill}"
    if explicit:
        environment = {**environment, "UV_CACHE_DIR": explicit}
    note = fill_note(
        directory,
        environment,
        tool=tool,
        project_fill=project_fill,
        poetry_venv=poetry_venv,
    )
    if inner_fill:
        note += (
            f"\nIf Poetry starts and its uv dependency is missing, run:\n  {inner_fill}"
        )
    return "\n" + note


def poetry_uv(command: list[str], tool: str | None) -> int:
    if not tool or tool.partition("@")[0] != "poetry":
        return 0
    start = command.index(tool) + 1
    return start + 1 if command[start : start + 2] == ["run", "uv"] else 0


def uv_inline_script(
    subcommand: str,
    flags: list[str],
    program: list[str],
    directory: Path,
    environment: Mapping[str, str],
) -> str | None:
    if subcommand != "run" or not program or UV_MODULE_FLAGS.intersection(flags):
        return None
    script = program[0]
    if Path(script).suffix not in {".py", ".pyw"} and not UV_SCRIPT_FLAGS.intersection(
        flags
    ):
        return None
    cwd, _ = uv_directories(subcommand, flags, directory, environment)
    return script if has_inline_metadata(cwd / script) else None


def has_inline_metadata(path: Path) -> bool:
    if not path.is_file():
        return False
    try:
        with path.open("rb") as source:
            if not any(line.rstrip(b"\r\n") == b"# /// script" for line in source):
                return False
            for raw in source:
                line = raw.rstrip(b"\r\n")
                if line == b"# ///":
                    return True
                if line != b"#" and not line.startswith(b"# "):
                    return False
    except OSError:
        return False
    return False


def uv_project_fill(subcommand: str, options: list[str], script: str | None) -> str:
    from regression_shell import keep_flags

    options = [
        word for word in options if word not in {"--offline", "--no-offline", "--"}
    ]
    if subcommand == "sync":
        return shlex.join(["uv", "sync", *options, "--no-offline"])
    options = normalize_uv_short_values(options)
    with_packages = subcommand == "run" and any(
        word.partition("=")[0] in {"--with", "--with-editable", "--with-requirements"}
        or word.startswith("-w")
        for word in options
    )
    if with_packages and not script:
        options = [
            word for word in options if word not in UV_MODULE_FLAGS | UV_SCRIPT_FLAGS
        ]
        return shlex.join(
            ["uv", "run", *options, "--no-offline", "python", "-c", "pass"]
        )
    location = keep_flags(
        options,
        frozenset(
            {
                "--directory",
                "--project",
                "--python",
                "-p",
                "--cache-dir",
                "--config-file",
                "--index",
                "--default-index",
                "--index-url",
                "-i",
                "--extra-index-url",
                "--index-strategy",
                "--keyring-provider",
                "--find-links",
                "-f",
                "--allow-insecure-host",
                "--resolution",
                "--prerelease",
                "--prerelease-package",
                "--fork-strategy",
                "--exclude-newer",
                "--exclude-newer-package",
                "--no-binary-package",
                "--no-build-package",
                "--no-build-isolation-package",
                "--config-setting",
                "-C",
                "--config-settings-package",
                "--extra",
                "--group",
            }
        ),
        UV_PYTHON_POLICY
        | frozenset(
            {
                "--no-config",
                "--no-index",
                "--system-certs",
                "--no-binary",
                "--no-build",
                "--no-build-isolation",
                "--all-groups",
                "--all-extras",
            }
        ),
    )
    if script:
        lock = keep_flags(options, frozenset(), frozenset({"--locked", "--frozen"}))
        script_sync = shlex.join(
            ["uv", "sync", "--script", script, *location, *lock, "--no-offline"]
        )
        if with_packages:
            warm = uv_script_extras(script, options)
            return shlex.join(["sh", "-c", f"{script_sync} && {warm}"])
        return script_sync
    return shlex.join(["uv", "sync", "--locked", *location, "--no-offline"])


def uv_script_extras(script: str, options: list[str]) -> str:
    from regression_shell import keep_flags

    extras = [
        word
        for word in options
        if word not in UV_SCRIPT_FLAGS | {"--locked", "--frozen", "--no-project"}
    ]
    warm = ["uv", "run", "--no-project", *extras, "--no-offline"]
    if keep_flags(options, frozenset({"--python", "-p"})):
        return shlex.join([*warm, "python", "-c", "pass"])
    discovery = keep_flags(
        options,
        frozenset({"--directory", "--project", "--cache-dir", "--config-file"}),
        UV_PYTHON_POLICY | {"--no-config"},
    )
    interpreter = shlex.join(["uv", "python", "find", "--script", script, *discovery])
    return f'interpreter=$({interpreter}) && {shlex.join(warm)} --python "$interpreter" python -c pass'


def normalize_uv_short_values(options: list[str]) -> list[str]:
    if not options:
        return options
    value_flags = uv_value_flags()
    args = iter(options)
    result: list[str] = []
    for argument in args:
        if (
            len(argument) > 2
            and argument[:2] in UV_SHORT_VALUES
            and not argument.startswith("--")
        ):
            result.extend((argument[:2], argument[2:].removeprefix("=")))
        else:
            result.append(argument)
            if argument in value_flags and (value := next(args, None)) is not None:
                result.append(value)
    return result


def uv_value_flags() -> frozenset[str]:
    from doc_checks import UV_VALUE_FLAGS

    return (
        UV_VALUE_FLAGS
        | UV_SHORT_VALUES
        | {
            "--allow-insecure-host",
            "--color",
            "--config-file",
            "--config-setting",
            "--config-settings-package",
            "--index",
            "--default-index",
            "--extra-index-url",
            "--exclude-newer",
            "--exclude-newer-package",
            "--find-links",
            "--fork-strategy",
            "--index-strategy",
            "--keyring-provider",
            "--link-mode",
            "--no-binary-package",
            "--no-build-isolation-package",
            "--no-build-package",
            "--no-editable-package",
            "--no-extra",
            "--no-group",
            "--no-sources-package",
            "--only-group",
            "--prerelease",
            "--prerelease-package",
            "--python-platform",
            "--reinstall-package",
            "--resolution",
            "--upgrade-group",
        }
    )


def uv_arguments(command: list[str]) -> tuple[str, list[str], list[str]]:
    if not command or Path(command[0]).name != "uv":
        return "", [], []
    from doc_checks import _skip_flags

    value_flags = uv_value_flags()
    index = _skip_flags(command, 1, value_flags)
    subcommand = command[index] if index < len(command) else ""
    limit = (
        _skip_flags(command, index + 1, value_flags)
        if subcommand == "run"
        else len(command)
    )
    return subcommand, command[1:index] + command[index + 1 : limit], command[limit:]


def probe_output(
    command: list[str], directory: Path, environment: dict[str, str], timeout: float
) -> str:
    try:
        return subprocess.check_output(
            command,
            cwd=directory,
            env=environment,
            text=True,
            timeout=timeout,
            stderr=subprocess.PIPE,
        )
    except subprocess.CalledProcessError as error:
        if not error.stderr:
            raise
        note = cache_failure_note(command, directory, environment, error.stderr)
        raise ValueError(error.stderr.strip() + note) from error


def fill_prefix(
    directory: Path, environment: Mapping[str, str], *, tools: bool = False
) -> str:
    fill = f"cd {shlex.quote(str(directory))} && UV_OFFLINE=false "
    for setting in ("UV_CONFIG_FILE", "UV_NO_CONFIG", "UV_WORKING_DIR", "UV_PROJECT"):
        if value := environment.get(setting):
            fill += f"{setting}={shlex.quote(value)} "
    if cache := environment.get("UV_CACHE_DIR"):
        fill += f"UV_CACHE_DIR={shlex.quote(cache)} "
    if tools:
        fill += f"UV_TOOL_DIR={shlex.quote(environment['UV_TOOL_DIR'])} "
    return fill


def fill_note(
    directory: Path,
    environment: Mapping[str, str],
    *,
    tool: str | None = None,
    project_fill: str = "uv sync --locked",
    poetry_venv: bool = False,
) -> str:
    from tool_setup import TOOL_VERSIONS

    fill = fill_prefix(directory, environment)
    fallback = (
        environment.get(SANDBOX_UV_CACHE) if "UV_CACHE_DIR" not in environment else None
    )
    option = f"--cache-dir {shlex.quote(fallback)} " if fallback else ""
    poetry = f"uvx {option}poetry@{TOOL_VERSIONS['poetry']} --version"
    config_help = (
        f"uvx uses a separate cache from the project. Add {option.strip()} to uvx in the gate.\n"
        if fallback
        else ""
    )
    command = fill_prefix(directory, environment, tools=True)
    if poetry_venv:
        setup = "sync" if (directory / "poetry.lock").is_file() else "env use python"
        launcher = (
            f"uvx {option}{shlex.quote(tool)}"
            if tool and tool.partition("@")[0] == "poetry"
            else "poetry"
        )
        return f"To prepare the Poetry virtualenv, run outside the sandbox:\n  {command}{launcher} {setup}"
    if tool:
        return (
            f"To fill the tool cache, run outside the sandbox:\n"
            f"  {command}uvx {option}{shlex.quote(tool)} --version\n{config_help}"
        )
    return (
        "If uv needs a cached package, run outside the sandbox:\n"
        f"  {fill}{project_fill}\n"
        f"For a missing Poetry tool, run:\n"
        f"  {command}{poetry}\n{config_help}"
        "If uv failed on a read-only cache after this gate changed directory, set cache-dir "
        "to a writable path in that package's uv.toml or launch from its gate directory."
    )


def uv_cache_directory(*, configured: bool = False) -> Path | None:
    environment = None
    if not configured and "UV_CONFIG_FILE" in os.environ:
        environment = os.environ.copy()
        environment.pop("UV_CONFIG_FILE")
    try:
        location = subprocess.check_output(
            ["uv", "cache", "dir", *([] if configured else ["--no-config"])],
            env=environment,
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
    try:
        with tempfile.TemporaryFile(dir=parent):
            return True
    except OSError:
        return False


def clear_inherited_uv_cache() -> None:
    for marker, setting in (
        (SANDBOX_UV_CACHE, "UV_CACHE_DIR"),
        (SANDBOX_UV_TOOLS, "UV_TOOL_DIR"),
    ):
        previous = os.environ.pop(marker, None)
        if previous and os.environ.get(setting) == previous:
            os.environ.pop(setting)


def yaml_cache_options(source: Path, cache: Path) -> tuple[str, ...]:
    configured = uv_cache_directory(configured=True) or source
    if configured == source and writable_parent(source):
        return "--cache-dir", str(source)
    for warm in dict.fromkeys((configured, source)):
        if warm != cache:
            seed_yaml_cache(warm, cache)
    return "--link-mode", "copy", "--cache-dir", str(cache)


def prepare_sandbox_uv_cache(
    workspace: Path, *, bootstrap: bool = True
) -> tuple[str, ...]:
    clear_inherited_uv_cache()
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
    source = uv_cache_directory()
    if source is None:
        return offline

    cache = (home / ("bootstrap" if bootstrap else "uv")).resolve()
    if not cache.is_relative_to(workspace):
        return offline
    if bootstrap:
        return (*offline, *yaml_cache_options(source, cache))
    if not writable_parent(source):
        os.environ[SANDBOX_UV_CACHE] = str(cache)
    return offline
