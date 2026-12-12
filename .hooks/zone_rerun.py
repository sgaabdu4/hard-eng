"""A changed test that passed at UTC+14 runs again at UTC-12, so a test that reads the local date fails at every hour of the day, not only after 10:00 UTC."""

import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path, PurePosixPath
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from gate_config import Gate, Group

ROLE = "tests-behind-utc"
ZONE = "Etc/GMT+12"
NO_TESTS_COLLECTED = 5
TEST_NAMES = {
    "python-tests": re.compile(r"\.py$"),
    "lcov-tests": re.compile(r"\.(test|spec)\.[cm]?[jt]sx?$"),
    "dart-tests": re.compile(r"^test/.*_test\.dart$"),
}
BUN_COVERAGE_ON = re.compile(r"(?m)^\s*coverage\s*=\s*true")
DART_OPTIONS = {
    "--coverage": False,
    "--coverage-path": True,
    "--coverage-package": True,
    "--branch-coverage": False,
    "--reporter": True,
    "-r": True,
    "--file-reporter": True,
    "--machine": False,
}
BUN_OPTIONS = {
    "--coverage": False,
    "--coverage-reporter": True,
    "--coverage-dir": True,
    "--reporter": True,
    "--reporter-outfile": True,
}
VITEST_OPTIONS = {"--coverage": False, "--reporter": True, "--outputFile": True}
JEST_OPTIONS = {
    "--coverage": False,
    "--coverageReporters": True,
    "--coverageDirectory": True,
    "--reporters": True,
    "--json": False,
    "--outputFile": True,
    "--testResultsProcessor": True,
}
Narrowed = tuple[list[str], Path]


def changed_test_files(
    root: Path, group: "Group", base: str, directory: Path, kind: str
) -> list[str]:
    """The changed and added test files that the report type names, still on disk, relative to the group folder."""
    from gate_config import changed_files
    from plans import _is_test

    prefix = "" if group["path"] in {".", ""} else f"{PurePosixPath(group['path'])}/"
    pattern = TEST_NAMES.get(kind)
    return sorted(
        name[len(prefix) :]
        for name in changed_files(root, base) or ()
        if pattern
        and name.startswith(prefix)
        and pattern.search(name[len(prefix) :])
        and _is_test(PurePosixPath(name))
        and (directory / name[len(prefix) :]).is_file()
    )


def without(words: list[str], options: dict[str, bool], dotted: str = "") -> list[str]:
    """The words minus the listed options, each with its separate value when it takes one; `dotted` also drops every option under that prefix."""
    kept: list[str] = []
    skip = False
    for word in words:
        name = word.split("=", 1)[0]
        if skip:
            skip = False
        elif name in options or (dotted and name.startswith(dotted)):
            skip = options.get(name, False) and "=" not in word
        else:
            kept.append(word)
    return kept


def pytest_rerun(
    ran: list[str], files: list[str], directory: Path, report: Path
) -> Narrowed | None:
    """The gate command with its own test paths replaced by the changed files and its JUnit file sent away, with coverage off; None when pytest cannot take the files safely."""
    from shards import named_path, pytest_addopts, runner_arguments, uses_coverage

    try:
        runner_arguments(ran)
    except ValueError:
        return None
    if named_path(directory, pytest_addopts(directory)[1]):
        return None
    kept = without(
        [word for word in ran if named_path(directory, [word]) is None],
        {"--junitxml": False},
    )
    return [
        *kept,
        f"--junitxml={report}",
        *(["--no-cov"] if uses_coverage(directory, ran) else []),
        *files,
    ], directory


def dart_rerun(ran: list[str], files: list[str], directory: Path) -> Narrowed | None:
    """`dart test` and `flutter test` with their coverage and report options dropped; a path or a separate option value in the command is too unclear to narrow."""
    if ran[:2] not in (["dart", "test"], ["flutter", "test"]):
        return None
    rest = without(ran[2:], DART_OPTIONS)
    if any(not word.startswith("-") for word in rest):
        return None
    return [*ran[:2], *rest, "--reporter=expanded", *files], directory


def javascript_rerun(
    ran: list[str], files: list[str], directory: Path
) -> Narrowed | None:
    """Bun, Vitest and Jest, also behind a package script, with coverage and report options dropped and the changed files named."""
    from project_setup import package_script_invocation
    from reports import SHELL_OPERATOR

    try:
        words, folder = package_script_invocation(ran, directory)
    except (OSError, ValueError, TypeError, KeyError):
        return None
    if not words or any(SHELL_OPERATOR.search(word) for word in words):
        return None
    paths = [os.path.relpath(directory / name, folder) for name in files]
    runner = Path(words[0]).name
    if words[:2] == ["bun", "test"]:
        bunfig = folder / "bunfig.toml"
        if bunfig.is_file() and BUN_COVERAGE_ON.search(bunfig.read_text()):
            return None
        rest = without(words[2:], BUN_OPTIONS)
        wanted = [f"./{name}" for name in paths]
        command = [*words[:2], *rest, *wanted]
    elif runner in {"vitest", "jest"}:
        binary = next(
            (
                found
                for base in (folder, *folder.parents)
                if (found := base / "node_modules/.bin" / runner).is_file()
            ),
            None,
        )
        options = VITEST_OPTIONS if runner == "vitest" else JEST_OPTIONS
        rest = without(words[1:], options, "--coverage." if runner == "vitest" else "")
        if binary is None:
            return None
        extra = (
            ["--coverage.enabled=false", "--reporter=default", "--passWithNoTests"]
            if runner == "vitest"
            else [
                "--coverage=false",
                "--reporters=default",
                "--passWithNoTests",
                "--runTestsByPath",
            ]
        )
        command = [str(binary), *rest, *extra, *paths]
        rest = [word for word in rest if word != "run"]
    else:
        return None
    if any(not word.startswith("-") for word in rest):
        return None
    return command, folder


def narrowed_command(
    kind: str, ran: list[str], files: list[str], directory: Path, report: Path
) -> Narrowed | None:
    """The second-run command and its folder for a runner that takes the changed files safely, with the first run's reports and coverage left alone; None for any other command."""
    if kind == "python-tests":
        return pytest_rerun(ran, files, directory, report)
    if kind == "dart-tests":
        return dart_rerun(ran, files, directory)
    if kind == "lcov-tests":
        return javascript_rerun(ran, files, directory)
    return None


def shard_files(files: list[str], ran: list[str], directory: Path) -> list[str]:
    """On a CI shard, only the changed files that this shard's own command names."""
    from shards import named_path

    mine = {
        os.path.relpath(word, directory)
        for word in ran
        if named_path(directory, [word])
    }
    return [name for name in files if name in mine]


def rerun_behind_utc(
    root: Path,
    group: "Group",
    gate: "Gate",
    ran: list[str],
    outcome: tuple[float, subprocess.CompletedProcess[bytes], str | None],
) -> None:
    """After a tests gate passes in `check` or CI, run its changed test files again at UTC-12; a result that changes fails with the zone and the files named. A related run, a quick check and a run with no base run nothing."""
    from project_files import keep

    timeout, passed, related_base = outcome
    base = keep("references", ("freshness base",), lambda: (Path(), ""))[1]
    if gate.get("role") != "tests" or passed.returncode or related_base or not base:
        return
    directory = root / group["path"]
    kind = gate.get("report", {}).get("type", "")
    files = changed_test_files(root, group, base, directory, kind)
    if gate.get("part"):
        files = shard_files(files, ran, directory)
    if not files:
        return
    name = f"{group['path']}/{gate['name']}"
    with tempfile.TemporaryDirectory(prefix="hard-eng-zone-") as folder:
        narrowed = narrowed_command(kind, ran, files, directory, Path(folder) / "z.xml")
        if narrowed is None:
            print(
                f"ZONE-RERUN skipped for {name}: the runner of this gate cannot take the changed test files safely",
                flush=True,
            )
            return
        from gitleaks_scan import run_gate_command
        from temp_budget import budget_bytes

        started = time.monotonic()
        with tempfile.TemporaryFile(
            mode="w+", encoding="utf-8", errors="replace"
        ) as log:
            result = run_gate_command(
                ROLE, narrowed[0], narrowed[1], timeout, log, log, budget_bytes(gate)
            )
            log.seek(0)
            text = log.read()
    elapsed = time.monotonic() - started
    if result.returncode in (0, NO_TESTS_COLLECTED):
        print(
            f"ZONE-RERUN {name} passed at TZ={ZONE} (UTC-12) for {len(files)} changed test file(s); elapsed {elapsed:.3f}s",
            flush=True,
        )
        return
    sys.stdout.write(f"OUTPUT {name} at TZ={ZONE}\n{text}\n")
    raise ValueError(
        f"changed tests passed at UTC+14 and fail at TZ={ZONE} (UTC-12), so they read the local date or time: "
        f"{', '.join(files)}. Pin the clock and the zone in the test, or use UTC "
        f"(zone rerun elapsed {elapsed:.3f}s)"
    )
