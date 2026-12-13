"""Refuse test selection flags in a full-suite gate command."""

import os
import shlex
from collections.abc import Callable
from pathlib import Path
from typing import TYPE_CHECKING

import swift_setup
from project_setup import package_script_arguments as test_arguments
from python_setup import pytest_options

if TYPE_CHECKING:
    from gate_config import Group, Report

TEST_REPORTS = {"python-tests", "lcov-tests", "dart-tests", "xcode-tests"}

SUITE_FILTERS = {
    "python": "--lf --last-failed --deselect --stepwise --sw --ignore --ignore-glob",
    "javascript": "--test-only --test-name-pattern --test-skip-pattern --testNamePattern "
    "--testPathPattern --testPathPatterns --testPathIgnorePatterns --grep --fgrep "
    "--changed --onlyChanged --findRelatedTests --related --onlyFailures "
    "--shard --project --selectProjects",
    "dart": "--name --plain-name --tags --exclude-tags --total-shards --shard-index",
    "deno": "--filter --ignore --changed --related --shard --retry "
    "--permit-no-files --no-check --no-lock --no-config --no-run --fail-fast "
    "-c --config --lock --lock-write --import-map --doc-only",
}


def reject_test_filters(
    command: list[str], directory: Path, language: str | None
) -> None:
    if language == "swift":
        return swift_setup.reject_test_filters(command)
    arguments = test_arguments(command, directory)
    short_flags: tuple[str, ...] = ("-n", "-N", "-t", "-x")
    if language == "python":
        short_flags = ()
        for index, argument in enumerate(arguments):
            if Path(argument).name in {"pytest", "py.test"}:
                arguments = arguments[index + 1 :]
                arguments += shlex.split(os.environ.get("PYTEST_ADDOPTS", ""))
                arguments += pytest_options(directory)
                short_flags = ("-k", "-m")
                break
    elif language == "javascript":
        short_flags = ("-t", "-g", "-f")
    elif language == "deno":
        short_flags = ()
    long_flags = SUITE_FILTERS.get(language or "", SUITE_FILTERS["dart"]).split()
    for argument in arguments:
        if (
            argument.split("=", 1)[0] in long_flags
            or argument.startswith(short_flags)
            or (language == "python" and "::" in argument)
        ):
            raise ValueError(
                f"Focused test selection is not allowed in the full-suite gate: {argument}"
            )
    if language == "deno":
        from deno_setup import reject_deno_test_targets

        reject_deno_test_targets(command, arguments)


def prepare_reports(
    root: Path,
    group: "Group",
    report: "Report",
    kind: str | None,
    tests: bool,
    scanner: str | None,
    command: list[str],
    production: Callable[[Path, "Group"], set[Path]],
) -> tuple[Path, Path | None, Path, set[Path], list[str]]:
    coverage_path, expected_sources = None, set()
    supported, names = (
        (TEST_REPORTS, ("tests", "coverage")) if tests else ({scanner}, ("path",))
    )
    if kind not in supported or any(
        not isinstance(report.get(name), str) or not report[name] for name in names
    ):
        raise ValueError("Check must declare complete supported reports")
    directory = (root / group["path"]).resolve()
    paths = [(directory / report[name]).resolve() for name in names]
    if len(set(paths)) != len(paths) or any(
        not path.is_relative_to(directory) or path == directory for path in paths
    ):
        raise ValueError("Reports must be separate package files")
    report_path = paths[0]
    if tests:
        coverage_path = paths[1]
        expected_sources = production(directory, group)
        reject_test_filters(command, directory, group["language"])
    elif scanner == "import-linter" and any(
        argument.split("=", 1)[0] == "--contract" for argument in command
    ):
        raise ValueError("Import Linter must run all configured contracts")
    if scanner in {"performance-junit", "performance-dart", "performance-xcode"}:
        from performance_reports import prepare_performance_gate

        command = prepare_performance_gate(
            scanner, command, directory, group.get("language"), reject_test_filters
        )
    for path in paths:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.unlink(missing_ok=True)
    return report_path, coverage_path, directory, expected_sources, command
