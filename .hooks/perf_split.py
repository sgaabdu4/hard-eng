"""A package with a performance gate runs each performance test once: its tests gate leaves those files out."""

import os
from pathlib import Path, PurePosixPath

from gate_config import Gate, Group

BUN_IGNORE = "--path-ignore-patterns"


def performance_paths(directory: Path, group: Group) -> list[str]:
    """Package-relative files and folders that the performance gates run, read from their commands and package scripts."""
    found: list[str] = []
    for gate in group.get("checks", []):
        if gate.get("role") != "performance":
            continue
        for argument in resolved_arguments(gate["command"], directory, group)[1:]:
            name = os.path.normpath(argument) if not argument.startswith("-") else ""
            path = directory / name
            if (
                name
                and name != "."
                and not name.startswith("..")
                and path.exists()
                and ("/" in argument or path.is_file())
                and PurePosixPath(name).as_posix() not in found
            ):
                found.append(PurePosixPath(name).as_posix())
    return found


def resolved_arguments(command: list[str], directory: Path, group: Group) -> list[str]:
    if group.get("language") != "javascript":
        return command
    from project_setup import package_script_invocation

    try:
        return package_script_invocation(command, directory, bun_only=True)[0]
    except (OSError, TypeError, ValueError):
        return command


def test_files(directory: Path, paths: list[str]) -> tuple[list[str], list[str]]:
    """The Dart test files below `test`, split into those the performance paths hold and the rest."""
    held: list[str] = []
    rest: list[str] = []
    for file in sorted((directory / "test").rglob("*_test.dart")):
        name = file.relative_to(directory).as_posix()
        if any(PurePosixPath(name).is_relative_to(path) for path in paths):
            held.append(name)
        else:
            rest.append(name)
    return held, rest


def left_out(
    directory: Path, command: list[str], group: Group, paths: list[str]
) -> list[str] | None:
    """The tests command without the performance files, or None when this runner has no safe way to do it."""
    language = group.get("language")
    if language == "python" and "pytest" in command:
        runner = len(command) - 1 - command[::-1].index("pytest")
        ignores = [f"--ignore={path}" for path in paths]
        return [*command[: runner + 1], *ignores, *command[runner + 1 :]]
    if language == "deno" and command[:2] == ["deno", "test"]:
        return [*command[:2], f"--ignore={','.join(paths)}", *command[2:]]
    if language == "javascript":
        return left_out_of_bun(directory, command, group, paths)
    if language == "dart":
        return left_out_of_dart(directory, command, paths)
    return None


def left_out_of_bun(
    directory: Path, command: list[str], group: Group, paths: list[str]
) -> list[str] | None:
    arguments = resolved_arguments(command, directory, group)
    if arguments[:2] != ["bun", "test"] or "&&" in arguments:
        return None
    if not any(argument.startswith(BUN_IGNORE) for argument in arguments):
        paths = [*bunfig_ignores(directory), *paths]
    return [*command, *(f"{BUN_IGNORE}={path}" for path in paths)]


def bunfig_ignores(directory: Path) -> list[str]:
    """The `[test] pathIgnorePatterns` of the bunfig.toml in the folder Bun runs in; Bun drops that list when the command line has one of these flags."""
    import tomllib

    try:
        found = tomllib.loads((directory / "bunfig.toml").read_text())["test"][
            "pathIgnorePatterns"
        ]
    except (OSError, ValueError, KeyError, TypeError):
        return []
    patterns = [found] if isinstance(found, str) else found
    if not isinstance(patterns, list):
        return []
    return [pattern for pattern in patterns if isinstance(pattern, str)]


def left_out_of_dart(
    directory: Path, command: list[str], paths: list[str]
) -> list[str] | None:
    from project_setup import DART_TESTS, FLUTTER_TESTS

    if command not in (FLUTTER_TESTS, DART_TESTS):
        return None
    held, rest = test_files(directory, paths)
    if not held:
        return command
    return [*command, *rest] if rest else None


def leave_out_performance(
    root: Path, command: list[str], group: Group, gate: Gate, related: bool = False
) -> list[str]:
    """Leave the files that the package's performance gate runs out of its tests gate, and say which; a related-tests run keeps its own selection."""
    if gate.get("role") != "tests" or related or not command:
        return command
    directory = root / group["path"]
    paths = performance_paths(directory, group)
    if not paths:
        return command
    name = f"{group['path']}/{gate['name']}"
    changed = left_out(directory, command, group, paths)
    if changed == command:
        return command
    if changed is None:
        print(
            f"Hard Eng: {name} also runs {', '.join(paths)}, which the performance gate runs; "
            "this command has no safe way to leave them out, so they run twice.",
            flush=True,
        )
        return command
    print(
        f"Hard Eng: {name} leaves out {', '.join(paths)}; the performance gate runs them.",
        flush=True,
    )
    return changed
