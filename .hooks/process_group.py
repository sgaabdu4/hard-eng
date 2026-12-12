"""Run a command in its own process group so a timeout stops every process it started."""

import fcntl
import json
import os
import re
import signal
import subprocess
import threading
import time
from collections.abc import Callable, Generator, Mapping, Sequence
from contextlib import AbstractContextManager, contextmanager, suppress
from pathlib import Path, PurePosixPath
from typing import IO, TYPE_CHECKING, NamedTuple, TextIO

from project_files import KEPT, clean_tree, is_ci_env

if TYPE_CHECKING:
    from gate_config import Gate, Group, Report
    from shipping import ShippingPolicy

BROKER = re.compile(
    r"^\S+ \S*/app-server-broker\.mjs serve --endpoint \S+ --cwd (.+) --pid-file \S+$"
)
COMPANION = "codex-companion.mjs"
RUNNING: set[int] = set()
TRACKING = threading.local()
STOPPED = threading.Event()
STOP_SIGNAL: list[int] = []
STARTING = threading.Lock()
MAIN_STARTING = threading.Event()
DEFERRED_STOP = threading.Event()
INSTALLS: dict[str, bool] = {}
GIT_ENV_STRIP = frozenset(
    {"GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR"}
    | {"GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES"}
    | {"GIT_LITERAL_PATHSPECS", "GIT_GLOB_PATHSPECS", "GIT_NOGLOB_PATHSPECS"}
    | {"GIT_ICASE_PATHSPECS", "GIT_IMPLICIT_WORK_TREE", "GIT_PREFIX"}
    | {"GIT_SHALLOW_FILE", "GIT_GRAFT_FILE", "GIT_REPLACE_REF_BASE"}
    | {"GIT_NO_REPLACE_OBJECTS"}
)
INSTALLED_FILE = "hard-eng-installed"
PASSED_FILE = "hard-eng-passed"
PASSED_SECONDS = 1800
INSTALL_FOLDERS = (".venv", "node_modules", ".dart_tool")


def drop_git_location() -> None:
    """A caller's GIT_DIR (git bisect run, a hook in a linked worktree) would send a gate's or a test's git to the caller's repository."""
    for name in GIT_ENV_STRIP:
        os.environ.pop(name, None)


class Process(NamedTuple):
    pid: int
    parent: int
    command: str


def _text(output: str | bytes | None) -> str:
    return (
        output.decode(errors="replace") if isinstance(output, bytes) else output or ""
    )


def watched_output(
    process: "subprocess.Popen[str]",
    input: str | None,
    timeout: float | None,
    watch: Callable[[str, str], bool],
    every: float,
) -> tuple[str, str]:
    """`communicate` that hands the output so far to `watch` every `every` seconds; a True answer kills the group and returns what was read."""
    end = time.monotonic() + (timeout if timeout is not None else float("inf"))
    while True:
        try:
            return process.communicate(
                input, timeout=min(every, max(end - time.monotonic(), 0))
            )
        except subprocess.TimeoutExpired as expired:
            if time.monotonic() >= end:
                raise
            input = None
            if watch(_text(expired.stdout), _text(expired.stderr)):
                with suppress(ProcessLookupError):
                    os.killpg(process.pid, signal.SIGKILL)
                return process.communicate()


def run_in_group(
    command: list[str],
    *,
    timeout: float | None,
    cwd: os.PathLike[str] | str | None = None,
    env: dict[str, str] | None = None,
    stdin: int | IO[str] | None = None,
    input: str | None = None,
    stdout: int | IO[str] | None = None,
    stderr: int | IO[str] | None = None,
    watch: Callable[[str, str], bool] | None = None,
    every: float = 1.0,
    errors: str | None = None,
) -> subprocess.CompletedProcess[str]:
    """Like subprocess.run, but a timeout or interrupt kills the whole group first. `input` is written to the command on a pipe, in place of `stdin`. `watch` gets the output so far every `every` seconds and kills the group when it answers True."""
    process: subprocess.Popen[str] | None = None
    try:
        with STARTING:
            if STOPPED.is_set():
                raise KeyboardInterrupt
            main = threading.current_thread() is threading.main_thread()
            if main:
                DEFERRED_STOP.clear()
                MAIN_STARTING.set()
            try:
                process = subprocess.Popen(
                    command,
                    cwd=cwd,
                    env=env,
                    stdin=subprocess.PIPE if input is not None else stdin,
                    stdout=stdout,
                    stderr=stderr,
                    text=True,
                    errors=errors,
                    start_new_session=True,
                )
                RUNNING.add(process.pid)
                if (key := getattr(TRACKING, "key", None)) is not None:
                    from gate_memory import SAMPLER

                    SAMPLER.watch(process.pid, key)
            finally:
                MAIN_STARTING.clear()
                if DEFERRED_STOP.is_set():
                    raise SystemExit(128 + STOP_SIGNAL[0])
        if watch is None:
            out, err = process.communicate(input, timeout=timeout)
        else:
            out, err = watched_output(process, input, timeout, watch, every)
    except BaseException:
        if process is not None:
            with suppress(ProcessLookupError):
                os.killpg(process.pid, signal.SIGKILL)
            process.communicate()
        raise
    finally:
        if process is not None:
            RUNNING.discard(process.pid)
            if getattr(TRACKING, "key", None) is not None:
                from gate_memory import SAMPLER

                SAMPLER.unwatch(process.pid)
    return subprocess.CompletedProcess(command, process.returncode, out, err)


def exit_when_stopped() -> None:
    """SIGTERM and SIGHUP end the process through the exit path that stops its groups."""

    def stop(number: int, _frame: object) -> None:
        STOP_SIGNAL[:] = [number]
        if MAIN_STARTING.is_set():
            DEFERRED_STOP.set()
            return
        raise SystemExit(128 + number)

    for number in (signal.SIGTERM, signal.SIGHUP):
        if signal.getsignal(number) is not signal.SIG_IGN:
            signal.signal(number, stop)


def stop_groups() -> None:
    """An interrupt reaches only the main thread, not commands run by worker threads;
    they start no new command until `STOPPED` is cleared."""
    with STARTING:
        STOPPED.set()
        for group in RUNNING.copy():
            with suppress(ProcessLookupError, PermissionError):
                os.killpg(group, signal.SIGKILL)


def stopped_note(code: int) -> str:
    """The text for a gate ended by a stop or signal; a normal exit returns empty."""
    if code < 0 and STOPPED.is_set():
        cause = f" by {signal.Signals(STOP_SIGNAL[0]).name}" if STOP_SIGNAL else ""
        return f"\nThe check was stopped{cause}, so this gate was ended before it finished."
    if code < 0:
        sig = -code
    elif 128 < code < 128 + signal.NSIG:
        sig = code - 128
    else:
        return ""
    try:
        label = f"{signal.Signals(sig).name} (signal {sig})"
    except ValueError:
        label = f"signal {sig}"
    return f"\nThis gate was ended by {label} (exit {code})."


def judge_scanner_log(scanner: str | None, log: TextIO, code: int) -> None:
    """A gate that the stop killed left no complete log to judge."""
    from reports import validate_scanner_log

    if not (code < 0 and STOPPED.is_set()):
        validate_scanner_log(scanner, log)


def _qualified_gate(group: "Group", gate: "Gate") -> str:
    prefix = group.get("language") or ("shared" if _is_shared(group) else "workspace")
    return f"{prefix}:{group['path']}/{gate['name']}"


def gate_selector(
    group: "Group", gate: "Gate", groups: "Sequence[Group] | None" = None
) -> str:
    """Return `<path>/<name>`, or `<language|workspace|shared>:<path>/<name>` when two groups share `<path>/<name>`."""
    plain = f"{group['path']}/{gate['name']}"
    if groups and (
        sum(
            1
            for g in groups
            for c in g["checks"]
            if f"{g['path']}/{c['name']}" == plain
        )
        > 1
    ):
        return _qualified_gate(group, gate)
    return plain


def gate_status_line(
    owner: "tuple[Group, Gate]",
    outcome: tuple[int, bool],
    timing: tuple[float, float],
    run_info: tuple[bool, list[str], Path | None],
) -> str:
    """Format the PASS/FAIL summary line of one completed gate, including signal and parallel notes."""
    group, gate = owner
    code, unfixed = outcome
    elapsed, timeout = timing
    tests, command, report_path = run_info
    failed = code != 0 and not unfixed
    stop = stopped_note(code)
    hint = stop or parallel_hint(code, tests, command, report_path)
    return (
        f"{'FAIL' if failed else 'PASS'} {gate['name']} "
        f"(exit {code}; elapsed {elapsed:.3f}s; limit {timeout:g}s per command)"
        f" @ {group['path']}{hint}"
    )


def remembered_output(
    group: "Group",
    gate: "Gate",
    command: list[str],
    result: subprocess.CompletedProcess[bytes] | None,
    log: IO[str],
    remember: Callable[["Group", "Gate", str], str],
) -> str:
    """The text of a gate log, ended on a line boundary so the next status starts its own line, with the step to take first when a Dart analysis lacks generated files."""
    log.seek(0)
    text = log.read()
    note = generated_files_note(command, result.returncode, text) if result else ""
    text = note + remember(group, gate, text)
    return text if text.endswith("\n") or not text else f"{text}\n"


TEST_REPORTS = {"python-tests", "lcov-tests", "dart-tests", "xcode-tests"}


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
    coverage_path = None
    expected_sources: set[Path] = set()
    supported = TEST_REPORTS if tests else {scanner}
    names = ("tests", "coverage") if tests else ("path",)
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
        from suite_filters import reject_test_filters

        coverage_path = paths[1]
        expected_sources = production(directory, group)
        reject_test_filters(command, directory, group["language"])
    elif scanner == "import-linter" and any(
        argument.split("=", 1)[0] == "--contract" for argument in command
    ):
        raise ValueError("Import Linter must run all configured contracts")
    if scanner in {"performance-junit", "performance-dart", "performance-xcode"}:
        from performance_reports import prepare_performance_gate
        from suite_filters import reject_test_filters

        command = prepare_performance_gate(
            scanner, command, directory, group.get("language"), reject_test_filters
        )
    for path in paths:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.unlink(missing_ok=True)
    return report_path, coverage_path, directory, expected_sources, command


def gate_error_line(
    group: "Group",
    gate: "Gate",
    text: str,
    elapsed: float,
    timeout: float,
    note: str | None,
    code: int | None = None,
) -> str:
    """Format the FAIL summary line of a gate that raised an error or timed out, including any signal note."""
    extra = f"\n{note}" if note else ""
    sig = stopped_note(code) if code is not None else ""
    return (
        f"FAIL {gate['name']}: {text}; "
        f"elapsed {elapsed:.3f}s; limit {timeout:g}s per command @ {group['path']}"
        f"{extra}{sig}"
    )


def select_gate(
    groups: "list[Group]",
    name: str | None,
    shard: str | None = None,
    all_groups: "list[Group] | None" = None,
) -> "list[Group]":
    """Filter groups to one named gate (`<name>`, `<path>/<name>`, or `<language>:<path>/<name>`) plus prerequisite installs, then apply any shard filter."""
    selected = _pick_named_gate(groups, name, all_groups) if name else groups
    if shard:
        from shards import shard_groups

        return shard_groups(selected, shard)
    return selected


def _is_shared(group: "Group") -> bool:
    return (
        group.get("language") is None
        and group["path"] == "."
        and "depends_on" not in group
        and "sources" not in group
    )


PROJECT_FLAGS = {"--project", "--directory", "--cwd", "-C"}
LAUNCHER_SUBCOMMANDS = {"run", "x", "exec"}
LAUNCHER_VALUE_FLAGS = (
    {"--with", "--with-editable", "--with-requirements", "--python", "-p"}
    | {"--group", "--only-group", "--extra", "--package", "--upgrade-package"}
    | {"--refresh-package", "--from", "--env-file", "--config-file"}
)
NESTED_DART_ROLES = {"types", "dead-code-duplicates", "dead-code", "build", "generated"}


def _shared_project_path(hit_gate: "Gate") -> PurePosixPath:
    args, index, seen_sub = hit_gate["command"][1:], 0, False
    while index < len(args):
        arg = args[index]
        if arg == "--":
            break
        if not arg.startswith("-"):
            if not seen_sub and arg in LAUNCHER_SUBCOMMANDS:
                seen_sub, index = True, index + 1
                continue
            break
        flag, eq, value = arg.partition("=")
        if flag in PROJECT_FLAGS:
            if eq and value:
                return PurePosixPath(value)
            if not eq and index + 1 < len(args) and args[index + 1]:
                return PurePosixPath(args[index + 1])
            break
        index += 2 if not eq and flag in LAUNCHER_VALUE_FLAGS else 1
    return PurePosixPath(".")


def _transitive_deps(groups: "list[Group]", hit_group: "Group") -> set[str]:
    direct = hit_group.get("depends_on", ())
    if not direct:
        return set()
    from dependency_graph import reachable_from

    return reachable_from([g for g in groups if "depends_on" in g], direct)


def _shared_owner(
    groups: "list[Group]", tool: str, target: PurePosixPath
) -> PurePosixPath | None:
    if not tool:
        return None
    above = {target, *target.parents}
    found = [
        p
        for g in groups
        if not _is_shared(g)
        and (p := PurePosixPath(g["path"])) in above
        and any(
            c.get("role") == "lockfiles" and Path(c["command"][0]).name == tool
            for c in g["checks"]
        )
    ]
    return max(found, key=lambda p: len(p.parts)) if found else None


def _package_prereq(
    gate: "Gate",
    group: "Group",
    hit_group: "Group",
    hit_gate: "Gate",
    home: PurePosixPath,
    deps: set[str],
) -> bool:
    if _is_shared(group):
        return False
    here, role = PurePosixPath(group["path"]), gate.get("role")
    if here in home.parents:
        return role == "lockfiles" or (
            role == "generated"
            and hit_gate.get("role") != "lockfiles"
            and group["path"] in deps
        )
    return (
        role == "lockfiles"
        and hit_group.get("language") == "dart"
        and group.get("language") == "dart"
        and hit_gate.get("role") in NESTED_DART_ROLES
        and here.is_relative_to(home)
    )


def _pick_named_gate(
    groups: "list[Group]", name: str, all_groups: "list[Group] | None" = None
) -> "list[Group]":
    matches: list[tuple[int, Group, Gate]] = [
        (i, g, c)
        for i, g in enumerate(groups)
        for c in g["checks"]
        if name in {c["name"], f"{g['path']}/{c['name']}", _qualified_gate(g, c)}
    ]
    if not matches:
        all_names = ", ".join(
            gate_selector(g, c, groups) for g in groups for c in g["checks"]
        )
        raise ValueError(
            f"Unknown gate: {name}. Available gates: {all_names or 'none'}"
        )
    if len(matches) > 1:
        names = ", ".join(gate_selector(g, c, groups) for _, g, c in matches)
        raise ValueError(
            f"Gate {name} matches multiple gates: {names}; pass one of those selectors."
        )
    hit_i, hit_g, hit_c = matches[0]
    home, is_shared = PurePosixPath(hit_g["path"]), _is_shared(hit_g)
    tool = Path(hit_c["command"][0]).name if is_shared else ""
    tool = "" if tool in {"sh", "bash"} else tool
    owner = (
        _shared_owner(groups, tool, _shared_project_path(hit_c)) if is_shared else None
    )
    deps = (
        set()
        if is_shared or hit_c.get("role") == "lockfiles"
        else _transitive_deps(groups if all_groups is None else all_groups, hit_g)
    )
    result: list[Group] = []
    for i, g in enumerate(groups):
        kept: list[Gate]
        if i == hit_i:
            prereqs = () if hit_c.get("role") == "lockfiles" else INSTALL_ROLES
            kept = [c for c in g["checks"] if c is hit_c or c.get("role") in prereqs]
        elif is_shared:
            kept = (
                [
                    c
                    for c in g["checks"]
                    if c.get("role") == "lockfiles"
                    and Path(c["command"][0]).name == tool
                ]
                if owner is not None
                and not _is_shared(g)
                and PurePosixPath(g["path"]) == owner
                else []
            )
        else:
            kept = [
                c
                for c in g["checks"]
                if _package_prereq(c, g, hit_g, hit_c, home, deps)
            ]
        if kept:
            result.append({**g, "checks": kept})
    return result


def finish_check(
    lock: IO[str],
    root: Path,
    base: str | None,
    state: tuple[tuple[str, str, float] | None, frozenset[str], float, bool],
    outcome: tuple[bool, str | None, list[str], Sequence[str], Sequence[str]],
    scope: tuple[bool, bool, str | None, str | None, "list[Group]"],
) -> bool:
    """Finish post-gate bookkeeping, emit CI repro details and stage status, and write any pass record."""
    import change_size
    import plans

    start, installed, started, verify_plan = state
    failed, plan_stage, failed_gates, late, rules = outcome
    quick, static, shard, gate, groups = scope
    save_installed(lock, installed, root, allow_new=not gate)
    if verify_plan and not late:
        failed |= change_size.plan_skips(root, base, groups, int(started))
        if not (quick or static or gate or os.environ.get("HARD_ENG_PUSH_REF")):
            from regression_red import check_regressions as _red

            failed |= _red(root, base, groups, failed_gates, shard, started)
    failed |= not quick and ci_duties(root, base)
    if failed:
        ci_repro_note(root, base, shard, failed_gates, [*late, *rules])
    ran = sum(len(group["checks"]) for group in groups)
    plans.report_stage(failed, plan_stage, failed_gates, quick, static, ran)
    record_pass(lock, root, start, failed, groups)
    return failed


CHECK_CMD = "python3 .hooks/hard-eng.py check"
MERGE_TAIL = "  # requires downloaded shard artifacts under coverage/shards/"


def _shard_tail(shard: object, base_arg: str, default: str) -> str:
    if shard == "merge":
        return f" --shard merge{base_arg}{MERGE_TAIL}"
    if isinstance(shard, str) and shard.isdecimal():
        return f" --shard {shard}{base_arg}"
    return f"{base_arg}{default}"


def emit_rerun(
    output_lock: AbstractContextManager[object],
    group: "Group",
    gate: "Gate",
    groups: "Sequence[Group] | None" = None,
    note: str | None = None,
    *,
    static: bool = False,
) -> None:
    line = rerun_note(group, gate, groups=groups, static=static).lstrip("\n")
    with output_lock:
        print(line, flush=True)
        if note:
            print(note, flush=True)


def rerun_note(
    group: "Group",
    gate: "Gate",
    base: str = "",
    groups: "Sequence[Group] | None" = None,
    *,
    static: bool = False,
) -> str:
    """The exact rerun command for a failed gate, preserving gate/shard scope and quoting arguments."""
    import shlex

    ref = KEPT.get("references", {}).get(("freshness base",))
    resolved = base or (
        ref[1]
        if isinstance(ref, tuple) and len(ref) == 2 and isinstance(ref[1], str)
        else ""
    )
    suffix = f" --base {shlex.quote(resolved)}" if resolved else ""
    target = shlex.quote(gate_selector(group, gate, groups))
    part = gate.get("part")
    mode = " --static" if static and not part else ""
    return f"\nRerun: {CHECK_CMD}{mode} --gate {target}{_shard_tail(part, suffix, '')}"


def ci_repro_note(
    root: Path,
    base: str | None,
    shard: str | None,
    failed_gates: Sequence[str],
    refused: Sequence[str],
) -> None:
    """In CI, print one line with the resolved base SHA, rule set, and exact local repro command on failure."""
    if not is_ci_env():
        return
    if not (ref := base):
        from plans import default_branch_point

        ref = default_branch_point(root)
    resolved = ref or "none"
    if ref:
        cmd = ["git", "rev-parse", "--verify", "-q", ref + "^{commit}"]
        done = subprocess.run(
            cmd, cwd=root, capture_output=True, text=True, check=False
        )
        if done.returncode == 0 and done.stdout.strip():
            resolved = done.stdout.strip()
    base_arg = f" --base {resolved}" if resolved != "none" else ""
    keys = sorted(
        {
            t
            for s in refused
            for w in s.split()
            if (t := w.strip("()[]{}.,:;"))[:3] == "HE-" and len(t) > 3
        }
    ) + sorted(set(failed_gates))
    rules = f"full ({', '.join(keys)})" if keys else "full"
    tail = _shard_tail(shard, base_arg, " --full")
    print(
        f"Hard Eng CI repro: base={resolved}; rules={rules}; local: {CHECK_CMD}{tail}",
        flush=True,
    )


def complete_log(log: TextIO) -> bool:
    try:
        judge_scanner_log("semgrep", log, 0)
    except ValueError:
        return False
    return True


GENERATED_FILES_NOTE = (
    "Generated Dart files are missing in this checkout. Run the code generation of "
    "this package, then run the check again. Give the gate that runs it the role "
    "`generated` in hard-eng.gates.json: a new checkout then runs it one time before "
    "this gate.\n"
)


def generated_files_note(command: list[str], code: int, output: str) -> str:
    """The step to take when a failed Dart analysis reports generated files that do not exist."""
    analysis = command[:2] in (["dart", "analyze"], ["flutter", "analyze"])
    return (
        GENERATED_FILES_NOTE
        if code and analysis and "uri_has_not_been_generated" in output
        else ""
    )


def parallel_hint(
    code: int, tests: bool, command: list[str], report: Path | None = None
) -> str:
    """The advice for a failed parallel test run; none when its report holds no failed test."""
    if code in {0, 5} or not tests or "-n auto" not in " ".join(command):
        return ""
    if report is not None:
        from reports import junit_root

        with suppress(OSError, SyntaxError):
            tree = junit_root(report)
            if not (tree.findall(".//failure") or tree.findall(".//error")):
                return ""
    return (
        "\nThese tests ran in parallel (-n auto). If they pass serially, isolate "
        "the state they share, or set -n 0 in this gate's command."
    )


def process_table() -> list[Process]:
    output = subprocess.run(
        ["ps", "-Ao", "pid=,ppid=,command="],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    rows = []
    for line in output.splitlines():
        pid, parent, command = (line.split(None, 2) + [""])[:3]
        rows.append(Process(int(pid), int(parent), command))
    return rows


def state_path(root: Path, name: str) -> Path:
    """A file in this checkout's own Git folder, so a linked worktree keeps its own."""
    return (
        root
        / subprocess.check_output(
            ["git", "rev-parse", "--git-path", name], cwd=root, text=True
        ).strip()
    )


@contextmanager
def check_lock_file(root: Path, mark: bool = True) -> Generator[tuple[IO[str], bool]]:
    """Open this checkout's check lock and try to take it; the flag says another check holds it. A check marks the lock's change time as it opens it; a reader does not."""
    with state_path(root, "hard-eng-check.lock").open("w" if mark else "a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            held = True
        else:
            held = False
        yield lock, held


def lock_stamp(root: Path, key: str) -> str:
    """Size and change time of each lock file, and the install folders, in a package group's folder; its install mark holds only while they stay the same.

    A workspace root can hold the install and have no language, so the language does not pick the names."""
    from gate_config import LOCKFILES

    folder = root / key.partition(":")[2]
    found = []
    for name in sorted({name for names in LOCKFILES.values() for name in names}):
        with suppress(OSError):
            status = (folder / name).stat()
            found.append(f"{name} {status.st_size} {status.st_mtime_ns}")
    present = [name for name in INSTALL_FOLDERS if (folder / name).is_dir()]
    return "; ".join([*found, f"folders {' '.join(present)}"])


def read_installed(lock: IO[str], root: Path) -> frozenset[str]:
    """Package groups whose install passed in this checkout with the lock files of now; a bad state file counts as none."""
    INSTALLS.clear()
    try:
        saved = json.loads(Path(lock.name).with_name(INSTALLED_FILE).read_text())
    except (OSError, ValueError):
        return frozenset()
    if not isinstance(saved, dict):
        return frozenset()
    return frozenset(
        key for key, stamp in saved.items() if stamp == lock_stamp(root, key)
    )


# A new checkout needs its dependencies and its generated code before the quick gates can judge it.
INSTALL_ROLES = ("lockfiles", "generated")


def install_key(group: Mapping[str, object]) -> str:
    """One mark for each package group: two languages can share a folder, and each has its own install."""
    return f"{group.get('language', '')}:{group['path']}"


def note_install(key: str, role: object, failed: bool) -> None:
    if role in INSTALL_ROLES:
        INSTALLS[key] = INSTALLS.get(key, True) and not failed


def save_installed(
    lock: IO[str], before: frozenset[str], root: Path, *, allow_new: bool = True
) -> None:
    passed = {key for key, ok in INSTALLS.items() if ok}
    failed = {key for key, ok in INSTALLS.items() if not ok}
    after = (before | (passed if allow_new else set())) - failed
    path = Path(lock.name).with_name(INSTALLED_FILE)
    dirty = bool(failed or (not allow_new and passed - before))
    if after != before or (dirty and path.exists()):
        with suppress(OSError):
            path.write_text(
                json.dumps({key: lock_stamp(root, key) for key in sorted(after)})
            )


def clean_start(
    lock: IO[str], root: Path, base: str | None, plan_stage: str | None, partial: bool
) -> tuple[str, str, float] | None:
    """Remove the old pass record; give the start of a full check that may write a new one; a partial check or one in CI does no record work."""
    if partial or os.environ.get("CI") or plan_stage not in (None, "Complete"):
        return None
    if base is None:
        from change_size import judged_point
        from update import update_in_diff

        base = judged_point(root)
        if base is None or update_in_diff(root, base) is not None:
            return None
    with suppress(OSError):
        Path(lock.name).with_name(PASSED_FILE).unlink()
    commit = subprocess.run(
        ["git", "rev-parse", "--verify", "-q", base + "^{commit}"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    state = clean_tree(root)
    if commit.returncode or state is None or not state[1]:
        return None
    return state[0], commit.stdout.strip(), time.time()


def record_pass(
    lock: IO[str],
    root: Path,
    start: tuple[str, str, float] | None,
    failed: bool,
    groups: "list[Group]",
) -> None:
    """A full check that passed on a clean tree and left it clean is a pass of its commit, base and gates."""
    if (
        start is None
        or failed
        or not any(group["checks"] for group in groups)
        or clean_tree(root) != (start[0], True)
    ):
        return
    record = Path(lock.name).with_name(PASSED_FILE)
    with suppress(OSError):
        temporary = record.with_name(f"{PASSED_FILE}.tmp")
        temporary.write_text(
            json.dumps(
                {
                    "head": start[0],
                    "base": start[1],
                    "time": start[2],
                    "gates": [
                        [group["path"], gate["name"]]
                        for group in groups
                        for gate in group["checks"]
                    ],
                }
            )
        )
        temporary.replace(record)


def fresh_pass(record: Path) -> tuple[str, str, int] | None:
    """Commit, base and age in minutes of the full pass that this record holds while it is fresh; any doubt is None."""
    try:
        saved = json.loads(record.read_text())
        age = time.time() - saved["time"]
        head, base = saved["head"], saved["base"]
        if (
            isinstance(head, str)
            and isinstance(base, str)
            and not isinstance(saved["time"], bool)
            and 0 <= age <= PASSED_SECONDS
        ):
            return head, base, int(age // 60)
    except (OSError, ValueError, KeyError, TypeError):
        pass
    return None


def passed_note(minutes: int, earlier: bool = False) -> str:
    where = "commit from an earlier base" if earlier else "commit and base"
    return f"Hard Eng: the full check passed on this exact {where} {minutes} min ago; not repeating it."


def base_follows(root: Path, older: str, base: str) -> bool:
    return (
        subprocess.run(
            ["git", "merge-base", "--is-ancestor", "--end-of-options", older, base],
            cwd=root,
            check=False,
            capture_output=True,
        ).returncode
        == 0
    )


def passed_minutes(root: Path, revision: str, base: str) -> tuple[int, bool] | None:
    """Minutes since a full check passed on this commit, and whether its base is an earlier one than this base; any doubt is None."""
    try:
        found = fresh_pass(state_path(root, PASSED_FILE))
        if found is None or found[0] != revision:
            return None
        if found[1] == base:
            return found[2], False
        return (found[2], True) if base_follows(root, found[1], base) else None
    except (OSError, subprocess.SubprocessError):
        return None


def lock_and_pass(root: Path) -> tuple[bool, tuple[str, str, int] | None, str]:
    """Whether another check holds this checkout's lock, the fresh full pass of the record beside it, and the lock's path; each check opens the lock, which marks its change time."""
    with check_lock_file(root, mark=False) as (lock, held):
        return held, fresh_pass(Path(lock.name).with_name(PASSED_FILE)), lock.name


def lock_time(lock: object) -> int | None:
    """The check lock's change time; a check run since a kept Stop failure moves it."""
    try:
        return os.stat(lock).st_mtime_ns if isinstance(lock, str) else None
    except OSError:
        return None


def check_after_edits(root: Path, lock: str, names: list[str]) -> bool:
    """The check that holds the lock started after the last change of each changed file, its mode too; a deleted file's last change is its folder's."""
    started = lock_time(lock)
    edits = []
    for name in names:
        path = root / name
        while not path.exists(follow_symlinks=False) and path != root:
            path = path.parent
        edits.append(path.lstat().st_ctime_ns)
    return started is not None and all(edit < started for edit in edits)


def covering_minutes(
    root: Path, passed: tuple[str, str, int] | None, tip: str | None, base: str
) -> tuple[int, bool] | None:
    """Minutes since a full check passed on this commit with a clean tree, and whether its base is an earlier one; the Git starts come last."""
    if passed is None or passed[0] != tip:
        return None
    earlier = passed[1] != base
    if earlier and not base_follows(root, passed[1], base):
        return None
    return (passed[2], earlier) if clean_tree(root) == (tip, True) else None


def stop_idle_codex_brokers(table: list[Process] | None = None) -> tuple[int, int]:
    """SessionEnd alone misses killed sessions; a job's folder is not readable, so any job keeps live folders."""
    rows = process_table() if table is None else table
    children: dict[int, list[int]] = {}
    for row in rows:
        children.setdefault(row.parent, []).append(row.pid)
    jobs = any(COMPANION in row.command for row in rows)
    brokers = stopped = 0
    for row in rows:
        broker = BROKER.match(row.command)
        if broker is None:
            continue
        if jobs and Path(broker.group(1)).is_dir():
            continue
        tree: list[int] = []
        pending = [row.pid]
        while pending:
            pid = pending.pop()
            tree.append(pid)
            pending.extend(children.get(pid, []))
        for pid in tree:
            with suppress(ProcessLookupError, PermissionError):
                os.kill(pid, signal.SIGTERM)
        brokers += 1
        stopped += len(tree)
    return brokers, stopped


def report_gate_edits(root: Path, environment: dict[str, str] | None = None) -> bool:
    """Name the tracked files that the gates changed: such a result is not the commit that passed."""
    changed = subprocess.run(
        ["git", "status", "--porcelain", "--untracked-files=no"],
        cwd=root,
        env=environment,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.splitlines()
    changed = [line[3:] for line in changed]
    if changed:
        print(
            "Hard Eng: a gate changed pushed files: "
            + ", ".join(changed)
            + ". The push differs from what passed; apply the change, commit it and push again.",
            flush=True,
        )
    return bool(changed)


def policy_at(root: Path, revision: str) -> "ShippingPolicy | None":
    """The shipping policy committed at a revision; None when it has none or cannot be read."""
    from project_files import parse_project_text
    from shipping import ShippingError, _policy_block, git

    try:
        text = git(root, "cat-file", "blob", f"{revision}:hard-eng.gates.json")
        return _policy_block(parse_project_text(text, "hard-eng.gates.json"), False)
    except (ShippingError, ValueError):
        return None


def ci_owns_checks(root: Path, base: str | None) -> bool:
    """True in CI when the base commit's own policy leaves the push check to CI."""
    held = policy_at(root, base) if base and os.environ.get("CI") else None
    return held is not None and held["pre_push_checks"] == "ci"


def leaves_full_check_to_ci(
    root: Path,
    quick: bool,
    full: bool,
    shard: str | None,
    gate: str | None = None,
) -> bool:
    """True for a local whole check when the remote base tip says CI runs the full check; the lookup runs last."""
    from project_files import is_ci_env

    if quick or full or shard or gate or is_ci_env() or os.environ.get("CI"):
        return False
    from ship_actions import base_leaves_checks_to_ci
    from shipping import ShippingError, load_policy

    try:
        policy = load_policy(root, required=False)
    except ShippingError:
        return False
    return policy is not None and base_leaves_checks_to_ci(root, policy)


def ci_duties(root: Path, base: str | None) -> bool:
    """True when a project that leaves the push check to CI has a gate that edited files: CI has no other guard against it."""
    return ci_owns_checks(root, base) and report_gate_edits(root)
