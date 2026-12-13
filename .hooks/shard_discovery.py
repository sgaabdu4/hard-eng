"""Stdlib pytest config and test-file discovery for CI shards."""

import os
import shlex
from fnmatch import fnmatchcase
from glob import has_magic
from pathlib import Path

from coverage_sources import file_sections
from gate_config import Group
from retry_forms import PYTEST_FILES

OVERRIDE_OPTIONS = ("-o", "--override-ini")
SKIP_TEST_DIRS = frozenset(
    {".git", ".venv", "venv", "node_modules", "__pycache__", "build", "dist"}
)
COLLECTION_FLAGS = frozenset(
    {
        "-k",
        "-m",
        "--ignore-glob",
        "--deselect",
        "--doctest-modules",
        "--doctest-glob",
        "--pyargs",
        "--rootdir",
        "--confcutdir",
        "--noconftest",
    }
)
COLLECTION_INI = frozenset(
    {
        "testpaths",
        "python_files",
        "norecursedirs",
        "python_classes",
        "python_functions",
        "doctest_modules",
    }
)


def runner_arguments(command: list[str]) -> list[str]:
    return command[len(command) - command[::-1].index("pytest") :]


def override_given(arguments: list[str], index: int) -> tuple[str, str] | None:
    """The option and the setting that a -o or --override-ini item gives, in each written form."""
    argument = arguments[index]
    if argument.startswith("--override-ini="):
        return "--override-ini", argument.partition("=")[2]
    if argument.startswith("-o") and not argument.startswith("--") and argument != "-o":
        return "-o", argument[2:]
    if argument in OVERRIDE_OPTIONS:
        return argument, "".join(arguments[index + 1 : index + 2])
    return None


def _pytest_table(path: Path) -> dict[str, object] | None:
    section = file_sections(path)
    if path.name == "pyproject.toml":
        table = section("tool.pytest") or {}
        legacy = table.get("ini_options")
        native = {key: table[key] for key in table if key != "ini_options"}
        return native or (legacy if isinstance(legacy, dict) else None)
    return section("tool:pytest" if path.name == "setup.cfg" else "pytest")


def _string_list(value: object, default: list[str]) -> list[str]:
    if isinstance(value, list):
        items = [str(item) for item in value if str(item).strip()]
        return items or default
    if isinstance(value, str) and value.strip():
        return value.split()
    return default


def pytest_config(directory: Path) -> tuple[Path, str, dict[str, object]]:
    folder = directory.resolve()
    for base in (folder, *folder.parents):
        for name in PYTEST_FILES:
            candidate = base / name
            if not candidate.is_file():
                continue
            found = _pytest_table(candidate)
            if found is None and not name.endswith(("pytest.toml", "pytest.ini")):
                continue
            return base, os.path.relpath(candidate, folder), found or {}
    return folder, "", {}


def pytest_addopts(directory: Path) -> tuple[str, list[str]]:
    """The settings file that pytest reads for a run in this folder, by pytest's own search, with its addopts arguments."""
    _, name, table = pytest_config(directory)
    if not name:
        return "", []
    value = table.get("addopts", [])
    return (
        name,
        [str(item) for item in value]
        if isinstance(value, list)
        else shlex.split(str(value)),
    )


def _testpath_starts(base: Path, entry: str) -> list[Path]:
    raw = (
        sorted(base.glob(entry))
        if has_magic(entry) and not Path(entry).is_absolute()
        else [base / entry]
    )
    return [
        resolved
        for path in raw
        if (resolved := path.resolve()).exists() and resolved.is_relative_to(base)
    ]


def _testpath_files(start: Path, patterns: list[str]) -> tuple[list[Path], bool]:
    if start.is_file():
        if start.suffix != ".py" or start.name in {"conftest.py", "__init__.py"}:
            return [], False
        matches_pattern = any(fnmatchcase(start.name, pattern) for pattern in patterns)
        return [start], not matches_pattern
    return (
        [
            path
            for path in sorted(start.rglob("*.py"))
            if path.is_file()
            and any(fnmatchcase(path.name, pattern) for pattern in patterns)
        ],
        False,
    )


def discover_files(
    root: Path, group: Group, every: list[Group] | None = None
) -> tuple[Path, dict[str, int], bool]:
    directory = (root / group["path"]).resolve()
    base, _, table = pytest_config(directory)
    testpaths = _string_list(table.get("testpaths"), ["."])
    patterns = _string_list(table.get("python_files"), ["test_*.py", "*_test.py"])
    children = [
        (root / child["path"]).resolve()
        for child in (every or [])
        if (root / child["path"]).resolve() != directory
        and (root / child["path"]).resolve().is_relative_to(directory)
    ]
    sizes: dict[str, int] = {}
    ambiguous = False
    for entry in testpaths:
        for start in _testpath_starts(base, entry):
            files, file_ambiguous = _testpath_files(start, patterns)
            for path in files:
                rel = path.relative_to(base)
                parents = rel.parts[:-1]
                if "fixtures" in parents:
                    ambiguous = True
                    continue
                if (
                    not SKIP_TEST_DIRS.isdisjoint(parents)
                    or any(
                        part.startswith(".") or part.endswith(".egg")
                        for part in parents
                    )
                    or any(path.is_relative_to(child) for child in children)
                ):
                    continue
                sizes[rel.as_posix()] = path.stat().st_size
                if file_ambiguous:
                    ambiguous = True
    return base, sizes, ambiguous


def _collection_ignores(directory: Path, arguments: list[str]) -> list[Path] | None:
    """Resolved `--ignore` paths from pytest args, or None when any option alters collection."""
    ignores: list[Path] = []
    index = 0
    while index < len(arguments):
        arg = arguments[index]
        if arg == "--ignore":
            if index + 1 >= len(arguments):
                return None
            ignores.append((directory / arguments[index + 1]).resolve())
            index += 2
            continue
        if arg.startswith("--ignore="):
            ignores.append((directory / arg.partition("=")[2]).resolve())
        elif (
            arg.partition("=")[0] in COLLECTION_FLAGS
            or (arg.startswith(("-k", "-m")) and not arg.startswith("--"))
            or (
                (ov := override_given(arguments, index)) is not None
                and ov[1].partition("=")[0] in COLLECTION_INI
            )
        ):
            return None
        index += 1
    return ignores


def _has_conftest_ignore(base: Path, sizes: dict[str, int]) -> bool:
    folders = {base}
    for name in sizes:
        folder = (base / name).parent
        while folder != base and folder.is_relative_to(base):
            folders.add(folder)
            folder = folder.parent
    return any(
        (path := folder / "conftest.py").is_file()
        and (
            "collect_ignore" in (text := path.read_text(errors="replace"))
            or "pytest_ignore_collect" in text
        )
        for folder in folders
    )


def discovered_files(
    root: Path,
    group: Group,
    command: list[str],
    every: list[Group] | None = None,
) -> tuple[Path, dict[str, int]] | None:
    """Stdlib test discovery matching `collected()`, or None when pytest collection is needed."""
    directory = (root / group["path"]).resolve()
    base, _, table = pytest_config(directory)
    if table.keys() & (COLLECTION_INI - {"testpaths", "python_files"}) or (
        base != directory and "testpaths" not in table
    ):
        return None
    ignores = _collection_ignores(
        directory, [*pytest_addopts(directory)[1], *runner_arguments(command)]
    )
    if ignores is None:
        return None
    base, sizes, ambiguous = discover_files(root, group, every)
    if ambiguous or not sizes or _has_conftest_ignore(base, sizes):
        return None
    if ignores:
        sizes = {
            name: size
            for name, size in sizes.items()
            if not any((base / name).resolve().is_relative_to(ign) for ign in ignores)
        }
    if not sizes:
        return None
    shown_base = root / group["path"] if base == directory else base
    return shown_base, sizes
