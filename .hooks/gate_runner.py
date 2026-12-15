"""Run native gate commands and handle the three agreed hook events; `problem add <kind> <text>` records an environment problem that the Stop hook and check show, and `problem close <number>` closes it; `fold [--base <ref>] [--max <n>]` joins the branch's commits under the commit limit with the same tree."""

import fcntl
import os
import subprocess
import sys
import tempfile
import threading
import time
import xml.etree.ElementTree as ET
from collections.abc import Generator
from contextlib import AbstractContextManager, contextmanager, nullcontext
from functools import partial
from pathlib import Path
from typing import IO, TYPE_CHECKING, TextIO

import ci_jobs
import gate_config
import gate_times
import swift_setup
import untrusted_input
from browser import add_browser_command
from ci_jobs import NO_LANGUAGES, LanguageFilter
from dart_boundaries import (
    leave_out_copies,
    validate_dart_boundaries,
    validate_dart_typing,
)
from debt import AFTER_RUN, OUTPUTS, conflicted, judge_later, remember, without_fixes
from dependency_graph import SOURCE_SUFFIXES, biome_children
from gate_config import Gate, GateConfig, Group, nonproduction_source
from generated_marks import generated_sources
from project_files import KEPT, is_ci_env, keep, keeping, problem_note, stop_keeping
from python_setup import leave_out_tests, require_import_contract, validate_pyrefly
from tool_setup import gate_scanner, lost_scanner_note, managed_command, provision_tools

if TYPE_CHECKING:
    from argparse import Namespace

ROOT = Path(__file__).resolve().parents[1]
FAILED_GATES: list[str] = []
CONFIGURED: list[Group] = []
CHANGED_DART: dict[str, list[str]] = {}
RECORDING = threading.Event()


def validate_typing(
    directory: Path,
    language: str | None,
    sources: list[str] | tuple[str, ...] = (),
    children: frozenset[str] = frozenset(),
    copies: frozenset[str] = frozenset(),
) -> None:
    if language == "python":
        validate_pyrefly(directory, ROOT)
    elif language == "dart":
        validate_dart_typing(directory, sources, None, children, copies)
    elif language == "deno":
        from deno_setup import validate_deno_config

        validate_deno_config(directory, ROOT, children)


def production_files(
    directory: Path,
    group: Group,
    *,
    include_tests: bool = False,
    groups: list[Group] | None = None,
) -> set[Path]:
    language, sources = group.get("language"), group.get("sources")
    if language not in SOURCE_SUFFIXES or not isinstance(sources, list) or not sources:
        raise ValueError(
            "Test packages must declare their language and production sources"
        )
    files = set()
    for source in sources:
        if not isinstance(source, str) or not source:
            raise ValueError("Production sources must be nonempty paths")
        root = (directory / source).resolve()
        if not root.is_relative_to(directory) or not root.exists():
            raise ValueError(
                f"Production source must exist inside its package: {source}"
            )
        for file in [root] if root.is_file() else root.rglob("*"):
            if file.is_file() and file.suffix in SOURCE_SUFFIXES[language]:
                if file.name.endswith((".d.ts", ".d.mts", ".d.cts")) or (
                    not include_tests
                    and nonproduction_source(file.relative_to(directory))
                ):
                    continue
                resolved = file.resolve()
                if not resolved.is_relative_to(directory):
                    raise ValueError(
                        f"Production source points outside its package: {file}"
                    )
                files.add(resolved)
    from deno_setup import without_child_packages

    files = without_child_packages(
        ROOT, directory, group, every_group(groups), files, include_tests=include_tests
    )
    excluded = generated_sources(
        directory,
        [] if include_tests else [str(file.relative_to(directory)) for file in files],
    )
    files -= {directory / name for name in excluded} | swift_setup.unchanged_starters(
        files
    )
    if not files:
        raise ValueError("Production sources contain no supported source files")
    return files


def every_group(groups: list[Group] | None) -> list[Group]:
    """A run with a base holds only the changed groups, yet a parent needs its child groups to know what they cover."""
    return CONFIGURED or groups or []


def prepare_command(
    group: Group,
    gate: Gate,
    timeout: float,
    groups: list[Group] | None = None,
    ci_security: bool = False,
) -> list[str]:
    from deno_setup import prepare_deno_command
    from hot_paths import pinned_scan, semgrep_options
    from reports import osv_lockfiles
    from shellcheck_rc import ignoring_settings

    directory = ROOT / group["path"]
    command = osv_lockfiles(managed_command(gate["command"], directory), directory)
    if not command:
        return []
    command = prepare_deno_command(
        directory, command, gate.get("role"), group, every_group(groups)
    )
    command = semgrep_options(
        ROOT, group, gate, command, every_group(groups), groups, ci_security
    )
    command = pinned_scan(command)
    if not command:
        return []
    command = ignoring_settings(without_fixes(command))
    if command[0] == "biome" and "." in command:
        from project_setup import javascript_files

        files = javascript_files(
            ROOT / group["path"],
            biome_children(ROOT, group, gate, groups or [], every_group(groups)),
        )
        if not files:
            return []
        if gate.get("role") == "typing-style":
            untrusted_input.reject_jsdoc_casts(ROOT / group["path"], files)
        command = [
            value
            for argument in command
            for value in (files if argument == "." else [argument])
        ]
    if gate.get("role") == "types":
        directory = ROOT / group["path"]
        language = group.get("language")
        from dart_boundaries import typing_scope

        children, copies = typing_scope(ROOT, group, every_group(groups), timeout)
        validate_typing(directory, language, group.get("sources", []), children, copies)
        if language == "python":
            from project_setup import python_target

            native = (
                "pyrefly.toml"
                if (directory / "pyrefly.toml").exists()
                else "pyproject.toml"
            )
            scope: Group = {
                **group,
                "sources": [
                    *group.get("sources", []),
                    *(
                        name
                        for name in ("test", "tests")
                        if (directory / name).is_dir()
                    ),
                ],
            }
            command = [
                *command,
                "--config",
                native,
                *python_target(directory, timeout),
                *map(
                    str, sorted(production_files(directory, scope, include_tests=True))
                ),
            ]
        elif language == "javascript":
            untrusted_input.next_route_types(directory, timeout)
            expected = production_files(directory, group, groups=groups)
            untrusted_input.validate_typescript(
                ROOT, command, directory, expected, timeout
            )
    validate_dart_boundaries(command, ROOT / group["path"], timeout)
    require_import_contract(ROOT / group["path"], group, gate)
    return command


def run_gate(
    group: Group,
    gate: Gate,
    timeout: float,
    output_lock: AbstractContextManager[object],
    groups: list[Group] | None = None,
    related_base: str | None = None,
    all_groups: list[Group] | None = None,
    ci_security: bool = False,
) -> bool:
    """Run a gate under its own limit and record how long a pass took."""
    import gate_memory
    from gate_schedule import STATIC_RUN, gate_memory_bytes
    from process_group import emit_rerun, install_key, note_install

    if STATIC_RUN.previewing():
        failed = run_limited_gate(
            group, gate, timeout, output_lock, groups, related_base
        )
        if failed:
            target: Gate = {**gate, "name": gate["name"].removesuffix("-preview")}
            emit_rerun(output_lock, group, target, all_groups or groups, static=True)
        return failed
    key = gate_times.gate_key(group, gate, related_base)
    limit = gate_times.gate_limit(ROOT, key, timeout)
    name = f"{group['path']}/{gate['name']}"
    OUTPUTS.pop(name, None)
    gate_times.STOPPED_AT_LIMIT.discard(key)
    files = CHANGED_DART.get(name)
    if files is not None:
        from dart_changed import changed_pass

        if changed_pass(
            gate,
            files,
            group["path"],
            partial(passes_alone, group, timeout=limit, groups=groups),
            limit,
        ):
            return False
    started = time.monotonic()
    with gate_memory.tracking(key) if gate_memory_bytes(gate) else nullcontext():
        failed = run_limited_gate(
            group, gate, limit, output_lock, groups, related_base, ci_security
        )
    if gate_config.cached_role(gate):
        from gate_cache import skipped

        if skipped():
            gate_times.MEASURED.pop(key, None)
            return False
    if not RECORDING.is_set():
        from debt import judge

        failed = judge(ROOT, group, gate, failed, OUTPUTS.get(name, ""))
    failed = gate_times.settle_gate_time(ROOT, key, failed, time.monotonic() - started)
    if gate_config.cached_role(gate):
        from gate_cache import settle

        settle(failed)
    note_install(install_key(group), gate.get("role"), failed)
    if failed:
        FAILED_GATES.append(key)
        emit_rerun(
            output_lock,
            group,
            gate,
            all_groups or groups,
            lost_scanner_note(OUTPUTS.get(name, "")),
        )
    return failed


def passes_alone(
    group: Group, gate: Gate, timeout: float, groups: list[Group] | None
) -> bool:
    command = prepare_command(group, gate, timeout, groups)
    with tempfile.TemporaryFile(mode="w+") as log:
        ran = run_projects(
            group, gate, command, ROOT / group["path"], timeout, log, log
        )
    return not ran.returncode


def run_projects(
    group: Group,
    gate: Gate,
    command: list[str],
    directory: Path,
    timeout: float,
    stdout: IO[str] | None,
    stderr: IO[str],
) -> subprocess.CompletedProcess[bytes]:
    """Run the gate once, or a TypeScript types gate once per referenced config."""
    if not command:
        return subprocess.CompletedProcess(command, 0)
    from gitleaks_scan import run_gate_command

    projects: list[list[str]] = [[]]
    if gate.get("role") == "types" and group.get("language") == "javascript":
        projects = untrusted_input.typescript_projects(ROOT, command, directory)
    space = None
    if gate.get("role") == "tests":
        from temp_budget import budget_bytes

        space = budget_bytes(gate)
    results = [
        run_gate_command(
            gate.get("role"),
            untrusted_input.project_command(command, project),
            directory,
            timeout,
            stdout,
            stderr,
            space,
        )
        for project in projects
    ]
    return next((result for result in results if result.returncode), results[-1])


def after_run(
    group: Group, gate: Gate, command: list[str], timeout: float, rerun: bool
) -> None:
    """Keep a shard part's reports, and run the changed test files of a passing full tests run again behind UTC."""
    if gate.get("part"):
        from shards import keep_reports

        keep_reports(ROOT, group, gate)
    if rerun and (
        base := keep("references", ("freshness base",), lambda: (Path(), ""))[1]
    ):
        from zone_rerun import rerun_behind_utc

        rerun_behind_utc(ROOT, group, gate, command, (timeout, base))


def prepared_command(
    group: Group,
    gate: Gate,
    timeout: float,
    groups: list[Group] | None,
    ci_security: bool = False,
) -> list[str]:
    """The command to run, after the settings its tool will read are judged."""
    command = prepare_command(group, gate, timeout, groups, ci_security)
    if command:
        from resolved_settings import judge_before_run

        judge_before_run(ROOT, group, gate, every_group(groups), timeout)
    return command


def run_settled(
    owner: tuple[Group, Gate],
    command: list[str],
    directory: Path,
    timeout: float,
    streams: tuple[IO[str] | None, TextIO],
    report_path: Path | None,
    uncut: list[str],
) -> subprocess.CompletedProcess[bytes]:
    """Run the gate. A Semgrep scan that is complete but for named files that it ran out of time on runs again, up to three scans, with Semgrep's own `--include` for each left file added to the command before the gate store cut it, and each retry report folds into the first; a file fails only when no scan analysed it in full."""
    from hot_paths import pack_ids, semgrep_retry_command
    from process_group import complete_log
    from semgrep_report import SCANS, merge_retry, timed_out

    result = run_projects(*owner, command, directory, timeout, *streams)
    scan = 1
    while (
        report_path is not None
        and not result.returncode
        and (left := timed_out(report_path, directory))
        and complete_log(streams[1])
    ):
        note = f"Semgrep ran out of time on {', '.join(sorted(left))}"
        if scan == SCANS:
            print(f"{note} in all {SCANS} scans", flush=True)
            break
        scan += 1
        print(f"{note}; scan {scan} of {SCANS}", flush=True)
        streams[1].seek(0)
        streams[1].truncate()
        first = report_path.read_text()
        report_path.unlink()
        retry = semgrep_retry_command(uncut, left, directory)
        try:
            result = run_projects(*owner, retry, directory, timeout, *streams)
        except BaseException:
            report_path.write_text(first)
            raise
        clear = not result.returncode and complete_log(streams[1])
        merge_retry(report_path, first, left, clear)
    pack_ids(command, report_path)
    return result


def run_limited_gate(
    group: Group,
    gate: Gate,
    timeout: float,
    output_lock: AbstractContextManager[object],
    groups: list[Group] | None = None,
    related_base: str | None = None,
    ci_security: bool = False,
) -> bool:
    started = time.monotonic()
    result = None
    print(f"CHECK {group['path']}/{gate['name']}", flush=True)
    try:
        report_path = coverage_path = None
        directory = ROOT / group["path"]
        expected_sources: set[Path] = set()
        command = prepared_command(group, gate, timeout, groups, ci_security)
        if not command:
            reason = (
                ": uv.lock locks no third-party package to scan"
                if gate.get("role") == "vulnerabilities"
                else " by selected child checks"
            )
            print(
                f"COVERED {gate['name']}{reason}; elapsed {time.monotonic() - started:.3f}s"
            )
            return False
        from process_group import (
            gate_status_line,
            judge_scanner_log,
            prepare_reports,
            remembered_output,
        )
        from reports import (
            SCANNERS,
            dart_test_failure,
            judge_test_reports,
            related_command,
            scanner_result,
        )

        report = gate.get("report", {})
        kind = report.get("type", "")
        tests = gate.get("role") == "tests"
        scanner = gate_scanner(group, gate, kind if kind in SCANNERS else None)
        if tests or scanner:
            report_path, coverage_path, directory, expected_sources, command = (
                prepare_reports(
                    ROOT,
                    group,
                    report,
                    kind,
                    tests,
                    scanner,
                    command,
                    partial(production_files, groups=groups),
                )
            )
        command = leave_out_copies(
            ROOT,
            leave_out_tests(ROOT, command, group, gate, related_base is not None),
            group,
            every_group(groups),
            timeout,
        )
        command, coverage_path = related_command(
            command, coverage_path, gate, groups or [group], directory, related_base
        )
        if gate.get("part") or gate.get("shards"):
            from shards import shard_command

            command, coverage_path = shard_command(
                ROOT, group, gate, command, coverage_path, timeout
            )
        uncut = command
        if gate_config.cached_role(gate):
            from gate_cache import cached_command

            if (
                command := cached_command(
                    ROOT,
                    (group, gate),
                    command,
                    (directory, report_path),
                    bool(related_base) or (RECORDING.is_set() and conflicted(ROOT)),
                    started,
                )
            ) is None:
                return False
        capture = (tests and kind == "dart-tests" and report.get("stdout", True)) or (
            scanner and report.get("stdout") is True
        )
        with tempfile.TemporaryFile(
            mode="w+", encoding="utf-8", errors="replace"
        ) as log:
            try:
                with (
                    report_path.open("w")
                    if capture and report_path is not None
                    else nullcontext()
                ) as output:
                    result = run_settled(
                        (group, gate),
                        command,
                        directory,
                        timeout,
                        (output if capture else log, log),
                        report_path if scanner == "semgrep" and not capture else None,
                        uncut,
                    )
            finally:
                summary = dart_test_failure(result, tests, kind, report_path)
                with output_lock:
                    sys.stdout.write(
                        f"OUTPUT {group['path']}/{gate['name']}\n"
                        + remembered_output(group, gate, command, result, log, remember)
                        + (f"{summary}\n" if summary else "")
                    )
                    sys.stdout.flush()
            judge_scanner_log(scanner, log, result.returncode)
        unfixed = bool(
            scanner
            and report_path is not None
            and scanner_result(
                result.returncode,
                scanner,
                gate,
                report_path,
                command,
                directory,
                timeout,
            )
        )
        if result.returncode == 0 and coverage_path is not None:
            judge_test_reports(
                (report_path, coverage_path), kind, tests, directory, expected_sources
            )
        after_run(
            group,
            gate,
            command,
            timeout,
            tests and not (result.returncode or related_base),
        )
        print(
            gate_status_line(
                (group, gate),
                (result.returncode, unfixed),
                (time.monotonic() - started, timeout),
                (tests, command, report_path),
            ),
            flush=True,
        )
        return result.returncode != 0 and not unfixed
    except (
        ImportError,
        OSError,
        TypeError,
        ValueError,
        ET.ParseError,
        subprocess.TimeoutExpired,
        subprocess.CalledProcessError,
    ) as error:
        from process_group import gate_error_line

        shown, note = gate_times.stopped_at_limit(
            ROOT, group, gate, related_base, error
        )
        text = (
            str(shown)
            if gate_times.run_not_finished(shown, group, gate, related_base)
            else remember(group, gate, str(shown))
        )
        print(
            gate_error_line(
                group,
                gate,
                text,
                time.monotonic() - started,
                timeout,
                note,
                result.returncode if result else None,
            )
        )
        return True


@contextmanager
def check_lock(root: Path, update: bool = False) -> Generator[IO[str]]:
    """Gates write fixed report paths, so one check runs per checkout at a time; an update recording waits only `gate_times.lock_limit` for it."""
    from process_group import check_lock_file

    with check_lock_file(root) as (lock, held):
        if held:
            print("Waiting for another Hard Eng check in this checkout", flush=True)
            if not update:
                fcntl.flock(lock, fcntl.LOCK_EX)
            elif not gate_times.timed_flock(
                lock, limit := gate_times.lock_limit(root), 0.2
            ):
                raise TimeoutError(
                    f"Hard Eng stopped waiting for {lock.name}: another Hard Eng run "
                    f"held it for {limit:.0f} seconds. Stop or finish that run, then run again."
                )
        yield lock


def proven_elsewhere(
    base: str | None,
    quick: bool = False,
    judge: LanguageFilter | None = NO_LANGUAGES,
    full: bool = False,
) -> bool:
    """A merged PR or verified upstream release already proved this change; with `judge` None, CI's impact step leaves an update's debt record to a later judge; else the judge takes the gates of those languages."""
    from release_history import update_candidate
    from update import check_scaffold_update

    if base is None:
        return False
    if not full and is_ci_env():
        from ci_usage import reused_check

        if reused_check(ROOT, base):
            return True
    proven = check_scaffold_update(ROOT, base, sources=not quick, rules_proven=False)
    if quick or (not proven and judge is None):
        return proven
    if (candidate := update_candidate(ROOT, base)) is None:
        return False if full else proven
    from debt_change import judged_update

    judged = judged_update(ROOT, base, candidate)
    if judge is None or not judged:
        return False if full and not judged else proven
    return not adopt(judged=base, chosen=judge) if proven else judge_later(ROOT, base)


@keeping("freshness")
def run_gates(
    groups: list[Group], timeout: float, related: str | None, ci_security: bool = False
) -> bool | None:
    """Gate chains of separate packages overlap; None when dependency setup failed."""
    import gate_memory
    from compiler_twin import same_compiler
    from gate_schedule import run_checks

    lock = threading.Lock()
    FAILED_GATES.clear()
    config = gate_config.parse_config((ROOT / "hard-eng.gates.json").read_text())
    all_groups = gate_config.config_groups(config)

    def note_reused_failure(group: Group, gate: Gate) -> None:
        from process_group import emit_rerun

        FAILED_GATES.append(gate_times.gate_key(group, gate, related))
        emit_rerun(lock, group, gate, all_groups)

    CONFIGURED[:] = config["packages"]
    try:
        result = run_checks(
            [(group, gate) for group in groups for gate in group["checks"]],
            lambda g, k: run_gate(
                g, k, timeout, lock, groups, related, all_groups, ci_security
            ),
            config["packages"],
            *gate_memory.scheduling(ROOT, related),
            None if RECORDING.is_set() else partial(same_compiler, ROOT),
            note_reused_failure,
        )
    finally:
        CONFIGURED.clear()
    gate_memory.report_peaks(ROOT, related)
    return result


@keeping("references", "listings", "records")
def check(
    timeout: float | None = None,
    base: str | None = None,
    plan_stage: str | None = None,
    *,
    verify_plan: bool = True,
    dependents: bool = True,
    related_tests: bool = False,
    quick: bool = False,
    languages: LanguageFilter = NO_LANGUAGES,
    shard: str | None = None,
    static: bool = False,
    full: bool = False,
    gate: str | None = None,
) -> int:
    import change_size
    import plans
    import process_group
    from ci_setup import push_base, require_ci_base
    from debt import checked_rules, judged_late, judging_job, refused_at_end
    from reports import quick_groups

    try:
        ci = require_ci_base(base, ROOT)
        base = push_base(ROOT, base)
        config = gate_config.parse_config(
            gate_config.kept_text(ROOT / "hard-eng.gates.json")
        )
        if shard == "merge":
            from shards import proven_shard

            if proven_shard(ROOT):
                return 0
        elif not gate and proven_elsewhere(
            base, quick, languages if judging_job(shard) else None, full
        ):
            if shard:
                from shards import mark_shard

                mark_shard(ROOT, shard, True)
            return 0
        with check_lock(ROOT) as lock:
            installed = process_group.read_installed(lock, ROOT)
            narrowed = (
                (
                    ci_owned := process_group.leaves_full_check_to_ci(
                        ROOT, quick, full, shard, gate
                    )
                )
                or quick
                or languages != NO_LANGUAGES
                or not dependents
                or related_tests
                or shard is not None
                or gate is not None
            )
            start = process_group.clean_start(lock, ROOT, base, plan_stage, narrowed)
            every = gate_config.load_groups(
                ROOT,
                plans.plan_base(ROOT, base, plan_stage, full),
                dependents=dependents,
                workflow_checked=ci_jobs.merging_in_workflow(shard),
                all_groups=gate is not None,
            )
            groups = process_group.select_gate(
                quick_groups(
                    ROOT,
                    ci_jobs.language_groups(every, languages, config["packages"]),
                    quick,
                    installed,
                    static,
                    ci_owned,
                ),
                gate,
                shard,
                config["packages"],
            )
            timeout = timeout or gate_times.gate_budget(ROOT)
            plan_stage, late = change_size.deferred_stage(
                ROOT, base, plan_stage, quick, verify_plan
            )
            part = ci_jobs.shard_scope(shard) == "part"
            rules: tuple[set[str], list[str]] = (set(), [])
            if not part:
                rules = checked_rules(ROOT, base, shard != "merge", quick, plan_stage)
                changed_file_rules(rules[0], quick, verify_plan)
            plans.validate_records(ROOT, base)
            before_gates(groups, quick, base)
            stop_keeping("listings", "records")
            if shard != "merge":
                provision_tools(ROOT, groups, timeout)
                if not quick and not part:
                    judge_settings(groups, timeout, config)
            related = base if related_tests else None
            started = time.time()
            if ci and not quick:
                from generated_marks import pre_push_snapshot

                ran = run_gates(groups, timeout, related, not pre_push_snapshot(ROOT))
            else:
                ran = run_gates(groups, timeout, related)
            failed = (
                (ran is not False)
                | refused_at_end([*late, *rules[1]])
                | judged_late(
                    partial(adopt, chosen=languages), FAILED_GATES, shard, ROOT, base
                )
            )
            failed = process_group.finish_check(
                lock,
                ROOT,
                base,
                (start, installed, started, verify_plan),
                (failed, plan_stage, FAILED_GATES, late, rules[1]),
                (quick, static, shard, gate, groups),
            )
            if shard:
                from shards import mark_shard

                mark_shard(ROOT, shard, False)
            return int(failed)
    except Exception as error:
        process_group.ci_repro_note(ROOT, base, shard, FAILED_GATES, [str(error)])
        raise


def changed_file_rules(changed: set[str], quick: bool, verify_plan: bool) -> None:
    """The quick check scans the changed sources for backend query names and dropped replies, which the full check scans in the whole-project pass; only the full check reads the test projects of the changed plans."""
    if quick:
        from comments import UNOWNED
        from source_scan import reply_candidates

        if own := reply_candidates(ROOT, sorted(changed), UNOWNED):
            from changed_scans import scan_refusal

            scan_refusal(ROOT, own)
    elif verify_plan:
        from plan_runs import staging_skip_check

        staging_skip_check(ROOT, changed)


def judge_settings(groups: list[Group], timeout: float, config: GateConfig) -> None:
    """The full check judges what the tools print and what the ignore file hides, once they are installed; each group is judged against every group of the project, not only the changed ones."""
    from gitleaks_entries import validate_entries
    from resolved_settings import validate_resolved

    every = gate_config.config_groups(config)
    validate_entries(ROOT, timeout)
    validate_resolved(ROOT, groups, timeout, every, defer_gate_judges=True)


def before_gates(groups: list[Group], quick: bool, base: str | None) -> None:
    """A full check prints the commit note; a quick check with a base names the changed Dart files of its first runs; every check names its root and base to the freshness verdicts."""
    KEPT["references"][("freshness base",)] = (ROOT, base or "")
    CHANGED_DART.clear()
    if not quick:
        import change_size

        if note := change_size.count_note(change_size.branch_commits(ROOT)):
            print(note)
    elif base:
        from dart_changed import changed_dart
        from gate_config import changed_files

        CHANGED_DART.update(changed_dart(ROOT, groups, changed_files(ROOT, base)))


def impact(
    base: str, languages: LanguageFilter = NO_LANGUAGES, shard: str | None = None
) -> int:
    """Tell CI the runner, the tools and whether Swift is affected, before tools."""
    from ci_jobs import impact_outputs

    return impact_outputs(ROOT, base, proven_elsewhere, languages, shard)


def pre_push() -> int:
    from process_group import drop_git_location
    from ship_actions import pre_push as verify_push

    drop_git_location()
    return verify_push(ROOT)


def deliver(args: "Namespace") -> int:
    from deliver import deliver as run_command

    return run_command(ROOT, args, adopt)


@keeping("references")
def adopt(
    update: bool = False,
    judged: str | None = None,
    chosen: LanguageFilter = NO_LANGUAGES,
) -> int:
    """Record old findings at an install or update; in a later PR, drop the fixed ones and count the PR. `judged`: CI derives an update PR's record again from that base."""
    from debt import record, settled_run
    from debt_change import resolved_update_base
    from debt_update import judge_update, unrun, update_run
    from tool_setup import ensure_python_runtime

    ensure_python_runtime()
    with nullcontext() if AFTER_RUN else check_lock(ROOT, update):
        groups = gate_config.load_groups(ROOT)
        judged = resolved_update_base(ROOT, judged) if judged else None
        update = update or judged is not None
        run = update_run(ROOT, groups, judged, chosen) if update else groups
        timeout = gate_times.gate_budget(ROOT)
        provision_tools(ROOT, run, timeout)
        RECORDING.set()
        try:
            settled_run(
                ROOT, lambda: run_gates(unrun(run), timeout, None), update, judged
            )
        finally:
            RECORDING.clear()
        found = set(FAILED_GATES), OUTPUTS
        if judged:
            return judge_update(ROOT, judged, (groups, run), found, chosen)
        return record(ROOT, groups, *found, run, update)


def check_command(args: "Namespace") -> int:
    from process_group import drop_git_location, exit_when_stopped
    from tool_setup import ensure_python_runtime

    if not ci_jobs.merging_in_workflow(args.shard):
        ensure_python_runtime()
    exit_when_stopped()
    if args.commit_secrets:
        from push_text import commit_secrets_check

        return commit_secrets_check(ROOT, args.base)
    drop_git_location()
    return check(
        base=args.base,
        plan_stage=args.plan_stage,
        dependents=not args.without_dependents,
        related_tests=args.related_tests,
        quick=args.quick or args.static,
        languages=ci_jobs.language_filter(args),
        shard=args.shard,
        static=args.static,
        full=args.full,
        gate=getattr(args, "gate", None),
    )


def _direct(name: str, argv: list[str]) -> int:
    if name == "fold":
        from fold import fold_command as command
    elif name == "mistakes":
        from mistakes import mistakes_command as command
    else:
        from failures import problem_command as command
    return command(ROOT, argv)


def main() -> int:
    import argparse

    if sys.argv[1:2] in (["problem"], ["fold"], ["mistakes"]):
        return _direct(sys.argv[1], sys.argv[2:])
    if "pre-push" in (Path(sys.argv[0]).name, *sys.argv[1:2]) and not {
        "-h",
        "--help",
    } & set(sys.argv[1:]):
        return pre_push()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.set_defaults(apply=False, merge=True)
    commands = parser.add_subparsers(dest="command", required=True)
    checks = commands.add_parser("check", help="Run applicable native checks")
    ci_jobs.add_shard_option(ci_jobs.add_language_filters(checks))
    checks.add_argument("--base", help="Git base; unknown impact runs all checks")
    checks.add_argument("--plan-stage", choices=("Draft", "Ready", "Complete"))
    ci_jobs.add_scope_options(checks)
    if sys.argv[1:2] != ["check"]:
        impacts = commands.add_parser(
            "impact",
            help="Print docs_only, tools, runner and apple for the change, for CI jobs",
        )
        ci_jobs.add_shard_option(ci_jobs.add_language_filters(impacts))
        impacts.add_argument("--base", required=True)
        from deliver import add_deliver_commands

        add_deliver_commands(commands.add_parser)
        ci_jobs.add_text_commands(commands.add_parser)
        add_browser_command(commands.add_parser)
        for event in ("session", "stop"):
            hook = commands.add_parser(event, help=f"Handle a native {event} hook")
            hook.add_argument("agent", choices=("claude", "codex", "agy"))
    args = parser.parse_args()
    if args.command == "check":
        return check_command(args)
    if args.command == "impact":
        return impact(args.base, ci_jobs.language_filter(args), args.shard)
    if args.command == "mutation":
        from ship_actions import mutate

        return mutate(ROOT, args.base, args.seconds, args.in_place, production_files)
    if args.command in {"update", "update-pr"}:
        from update_runner import update_main

        return update_main(ROOT, args)
    from deliver import DELIVER_COMMANDS

    if args.command in DELIVER_COMMANDS:
        return deliver(args)
    from agent_hooks import handle_event

    return handle_event(ROOT, args.command, args.agent)


def run() -> None:
    """Run the command line; print one `Hard Eng:` line and exit 1 on an error."""
    try:
        # ssh under `git push` shares this pipe and leaves it non-blocking.
        for stream in (sys.stdout, sys.stderr):
            os.set_blocking(stream.fileno(), True)
        raise SystemExit(main())
    except (
        ImportError,
        OSError,
        TypeError,
        ValueError,
        KeyError,
        subprocess.SubprocessError,
    ) as error:
        print(f"Hard Eng: {error}", file=sys.stderr)
        raise SystemExit(1) from error
    finally:
        if (
            sys.argv[1:2] == ["check"]
            and "--commit-secrets" not in sys.argv
            and (note := problem_note(ROOT))
        ):
            print(note, end="", flush=True)
