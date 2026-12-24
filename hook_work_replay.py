"""Time the changed functions of a head on the inputs that one run of the base hook gave them: the arguments are copied as each call starts, and both sides are timed in that process as it ends. A replay refuses each process start and file write that Python reports."""

import ast
import atexit
import contextlib
import copy
import gc
import importlib
import importlib.util
import inspect
import io
import json
import os
import re
import shutil
import subprocess
import sys
import time
from collections import Counter
from collections.abc import Callable, Sequence
from pathlib import Path
from types import CodeType, FrameType, ModuleType
from typing import NamedTuple

from hook_work_rules import MAX_CALLS, Calls, Counted, FunctionTime, side_runs

ROUNDS = 7
ROUND_NS = 5_000_000
MAX_ROUND_CALLS = 2000
NESTED = "it is inside another function"
NEW = "the base has no function of this name"
NO_COPY = "its arguments do not copy"
STARTS = "it starts a process"
WRITES = "it writes a file"
SIGNALS = "it signals a process"
CONNECTS = "it opens a connection"
NO_REPORT = "no process that called it ended normally"
FAILED = "the replay failed"
ASYNC = "it is async, and a call alone does not run it"
ASYNC_FLAGS = inspect.CO_COROUTINE | inspect.CO_ASYNC_GENERATOR
RAISED = (
    ArithmeticError,
    AssertionError,
    AttributeError,
    EOFError,
    ImportError,
    LookupError,
    NameError,
    OSError,
    RuntimeError,
    StopIteration,
    SystemExit,
    TypeError,
    ValueError,
    subprocess.SubprocessError,
)
ADDRESS = re.compile(r"0x[0-9a-f]+")
REFUSED = {
    **dict.fromkeys(
        (
            "subprocess.Popen",
            "os.system",
            "os.posix_spawn",
            "os.exec",
            "os.fork",
            "os.forkpty",
        ),
        STARTS,
    ),
    **dict.fromkeys(("os.kill", "os.killpg", "signal.pthread_kill"), SIGNALS),
    **dict.fromkeys(
        (
            "os.remove",
            "os.rename",
            "os.rmdir",
            "os.mkdir",
            "os.link",
            "os.symlink",
            "os.truncate",
            "os.chmod",
            "os.chown",
            "os.utime",
            "shutil.rmtree",
            "sqlite3.connect",
        ),
        WRITES,
    ),
    "socket.connect": CONNECTS,
}

Target = tuple[str, str]
Recorded = tuple[list[object], dict[str, object]]


def functions(source: str) -> dict[str, str]:
    """Each function of a module by its qualified name, as its syntax tree without the docstring."""
    found: dict[str, str] = {}
    pending: list[tuple[str, ast.AST]] = [("", ast.parse(source))]
    while pending:
        prefix, node = pending.pop()
        for child in ast.iter_child_nodes(node):
            if isinstance(child, ast.ClassDef):
                pending.append((f"{prefix}{child.name}.", child))
            elif isinstance(child, (ast.FunctionDef, ast.AsyncFunctionDef)):
                pending.append((f"{prefix}{child.name}.<locals>.", child))
                body = child.body
                if ast.get_docstring(child) is not None:
                    child.body = body[1:]
                name = prefix + child.name
                found[name] = found.get(name, "") + ast.dump(child)
                child.body = body
            else:
                pending.append((prefix, child))
    return found


def changed_functions(base_tree: Path, head_tree: Path) -> dict[Target, bool]:
    """Each function of the head's `.hooks` whose source differs from the base's, and whether the base has it."""
    changed: dict[Target, bool] = {}
    for path in sorted((head_tree / ".hooks").rglob("*.py")):
        name = path.relative_to(head_tree).as_posix()
        old = base_tree / name
        before = old.read_bytes() if old.is_file() else b""
        after = path.read_bytes()
        if before == after:
            continue
        base, head = functions(before.decode()), functions(after.decode())
        changed.update(
            ((name, function), function in base)
            for function, tree in head.items()
            if base.get(function) != tree
        )
    return changed


class Blocked(BaseException):
    pass


def refused(event: str, args: tuple[object, ...]) -> str:
    if reason := REFUSED.get(event):
        return reason
    flags = args[2] if event == "open" and len(args) > 2 else 0
    writing = os.O_WRONLY | os.O_RDWR | os.O_CREAT | os.O_APPEND
    return WRITES if isinstance(flags, int) and flags & writing else ""


class Recorder:
    def __init__(self, targets: list[Target]) -> None:
        self.targets = targets
        self.calls: dict[Target, list[Recorded]] = {}
        self.seen: Counter[Target] = Counter()
        self.codes: dict[Target, CodeType] = {}
        self.reasons: dict[Target, str] = {}
        self.live: dict[CodeType, Target] = {}
        self.blocked = ""
        self.replaying = False
        self.copying = False

    def target_of(self, code: CodeType) -> Target | None:
        for target in self.targets:
            path, name = target
            if code.co_qualname == name and code.co_filename.endswith("/" + path):
                return target
        return None

    def entered(self, code: CodeType, _offset: int) -> object:
        """Called as a function starts, not as a generator resumes."""
        target = self.target_of(code)
        if target is None:
            return sys.monitoring.DISABLE
        self.live[code], self.codes[target] = target, code
        calls = self.calls.setdefault(target, [])
        self.seen[target] += not self.copying
        if self.copying or len(calls) >= MAX_CALLS or target in self.reasons:
            return None
        self.copying = True
        values = sys._getframe(1).f_locals
        copied = len(calls)
        with contextlib.suppress(Exception):
            calls.append(copy.deepcopy(arguments(code, values)))
        if len(calls) == copied:
            self.reasons[target] = NO_COPY
        self.copying = False
        return None

    def watch(self) -> None:
        monitoring = sys.monitoring
        monitoring.use_tool_id(monitoring.PROFILER_ID, "hook-work")
        monitoring.register_callback(
            monitoring.PROFILER_ID, monitoring.events.PY_START, self.entered
        )
        monitoring.set_events(monitoring.PROFILER_ID, monitoring.events.PY_START)

    def audit(self, event: str, args: tuple[object, ...]) -> None:
        reason = refused(event, args)
        if not reason:
            return
        if self.replaying:
            self.blocked = reason
            raise Blocked(reason)
        frame: FrameType | None = sys._getframe()
        while frame is not None:
            if target := self.live.get(frame.f_code):
                self.reasons.setdefault(target, reason)
            frame = frame.f_back


def arguments(code: CodeType, values: dict[str, object]) -> Recorded:
    names = code.co_varnames
    positional, keywords = code.co_argcount, code.co_kwonlyargcount
    given = [values[name] for name in names[:positional]]
    named = {name: values[name] for name in names[positional : positional + keywords]}
    index = positional + keywords
    if code.co_flags & inspect.CO_VARARGS:
        rest = values[names[index]]
        given.extend(rest if isinstance(rest, tuple) else ())
        index += 1
    if code.co_flags & inspect.CO_VARKEYWORDS:
        rest = values[names[index]]
        if isinstance(rest, dict):
            named.update((str(key), value) for key, value in rest.items())
    return given, named


def function_of(module: ModuleType, name: str) -> Callable[..., object] | None:
    """The plain function behind a name, or None for a context manager, which a call alone does not run."""
    found: object = module
    for part in name.split("."):
        found = inspect.getattr_static(found, part)
    if isinstance(found, (classmethod, staticmethod)):
        found = found.__func__
    elif isinstance(found, property):
        found = found.fget
    elif not callable(found):
        found = getattr(found, "func", None)
    if not callable(found):
        return None
    plain = inspect.unwrap(found)
    wraps_generator = inspect.isgeneratorfunction(plain) and plain is not found
    return None if wraps_generator else plain


class Sides:
    """The module sets in one process: the ones the hook loaded, and a fresh set for each side, so neither side starts with filled caches."""

    def __init__(self, loaded: str, base: str, head: str) -> None:
        self.folders = {"hook": loaded, "base": base, "head": head}
        self.modules: dict[str, dict[str, ModuleType]] = {
            side: {} for side in self.folders
        }
        self.active = "hook"

    def activate(self, side: str) -> None:
        mine, folder = self.modules[self.active], self.folders[self.active]
        for name, module in list(sys.modules.items()):
            if str(getattr(module, "__file__", "")).startswith(folder + "/"):
                mine[name] = module
                del sys.modules[name]
        sys.modules.update(self.modules[side])
        sys.path[:] = [p for p in sys.path if p not in self.folders.values()]
        sys.path.insert(0, self.folders[side])
        self.active = side

    def load(self, module: ModuleType) -> ModuleType:
        """The active side's own copy of one module that the hook loaded."""
        name = module.__name__
        if name != "__main__":
            return importlib.import_module(name)
        path = Path(self.folders[self.active]) / Path(str(module.__file__)).name
        spec = importlib.util.spec_from_file_location(f"hook_work_{self.active}", path)
        if spec is None or spec.loader is None:
            raise ImportError(f"no module at {path.name}")
        loaded = importlib.util.module_from_spec(spec)
        sys.modules[spec.name] = loaded
        spec.loader.exec_module(loaded)
        return loaded


def side_classes(
    loaded: ModuleType, side: ModuleType, held: list[ModuleType]
) -> dict[int, object]:
    """A `deepcopy` memo that turns each class of the hook's modules into the side's class of that name."""
    pairs = [(loaded, side)] + [
        (module, sys.modules[module.__name__])
        for module in held
        if module is not loaded and module.__name__ in sys.modules
    ]
    return {
        id(value): getattr(other, name)
        for module, other in pairs
        for name, value in vars(module).items()
        if isinstance(value, type)
        and value.__module__ == module.__name__
        and isinstance(getattr(other, name, None), type)
    }


class Side(NamedTuple):
    name: str
    function: Callable[..., object]
    classes: dict[int, object]


def copies(recorder: Recorder, target: Target, side: Side) -> list[Recorded]:
    return [copy.deepcopy(call, dict(side.classes)) for call in recorder.calls[target]]


def outcome(function: Callable[..., object], call: Recorded) -> tuple[bool, str]:
    """Whether one call raised, and what it gave with its arguments after it."""
    given, named = call
    try:
        result = function(*given, **named)
        if inspect.isgenerator(result):
            result = list(result)
    except RAISED as error:
        return True, f"raised {type(error).__name__}: {error}"
    return False, repr((result, given, named))


def pass_ns(function: Callable[..., object], calls: list[Recorded]) -> int:
    started = time.process_time_ns()
    for given, named in calls:
        with contextlib.suppress(*RAISED):
            result = function(*given, **named)
            if inspect.isgenerator(result):
                list(result)
    return time.process_time_ns() - started


def timed(
    recorder: Recorder, target: Target, sides: Sides, pair: dict[str, Side]
) -> FunctionTime:
    label = ":".join(target)
    cwd = os.getcwd()
    said: dict[str, list[str]] = {}
    once: dict[str, int] = {}
    for name, side in pair.items():
        sides.activate(name)
        calls = copies(recorder, target, side)
        results = [outcome(side.function, call) for call in calls]
        if recorder.blocked:
            return FunctionTime(label, reason=recorder.blocked)
        if name == "base" and all(raised for raised, _ in results):
            return FunctionTime(
                label, reason=f"each replay on the base {results[0][1]}"
            )
        said[name] = [
            ADDRESS.sub("0x", text)
            .replace(sides.folders[name], "<hooks>")
            .replace(f"hook_work_{name}", "__main__")
            for _, text in results
        ]
        once[name] = pass_ns(side.function, copies(recorder, target, side))
        os.chdir(cwd)
    most = max(1, MAX_ROUND_CALLS // len(recorder.calls[target]))
    repeats = min(most, max(1, ROUND_NS // max(*once.values(), 1)))
    rounds: dict[str, list[float]] = {name: [] for name in pair}
    for number in range(ROUNDS):
        for name in list(pair)[:: -1 if number % 2 else 1]:
            sides.activate(name)
            prepared = [copies(recorder, target, pair[name]) for _ in range(repeats)]
            gc.disable()
            total = sum(pass_ns(pair[name].function, calls) for calls in prepared)
            gc.enable()
            os.chdir(cwd)
            rounds[name].append(total / repeats / 1e6)
    if recorder.blocked:
        return FunctionTime(label, reason=recorder.blocked)
    return FunctionTime(
        label,
        tuple(rounds["base"]),
        tuple(rounds["head"]),
        said["base"] == said["head"],
        calls=recorder.seen[target],
    )


def replay_one(
    recorder: Recorder, target: Target, trees: dict[str, str]
) -> FunctionTime:
    label = ":".join(target)
    if reason := recorder.reasons.get(target):
        return FunctionTime(label, reason=reason)
    if recorder.codes[target].co_flags & ASYNC_FLAGS:
        return FunctionTime(label, reason=ASYNC)
    filename = recorder.codes[target].co_filename
    module = next(
        module
        for module in list(sys.modules.values())
        if getattr(module, "__file__", None) == filename
    )
    hooks = filename[: -len(target[0])] + ".hooks"
    sides = Sides(hooks, trees["base"], trees["head"])
    held = [
        one
        for one in list(sys.modules.values())
        if str(getattr(one, "__file__", "")).startswith(hooks + "/")
    ]
    recorder.replaying, recorder.blocked = True, ""
    try:
        pair: dict[str, Side] = {}
        for name in ("base", "head"):
            sides.activate(name)
            own = sides.load(module)
            function = function_of(own, target[1])
            if function is None:
                return FunctionTime(label, reason="it is a context manager")
            pair[name] = Side(name, function, side_classes(module, own, held))
        return timed(recorder, target, sides, pair)
    except Blocked as error:
        return FunctionTime(label, reason=str(error))
    finally:
        sides.activate("hook")
        recorder.replaying = False


def report(recorder: Recorder, trees: dict[str, str], marker: Path) -> None:
    sys.monitoring.set_events(sys.monitoring.PROFILER_ID, 0)
    quiet = io.StringIO()
    with contextlib.redirect_stdout(quiet), contextlib.redirect_stderr(quiet):
        found: list[FunctionTime] = []
        for target in list(recorder.calls):
            row = FunctionTime(":".join(target), reason=FAILED)
            with contextlib.suppress(Exception):
                row = replay_one(recorder, target, trees)
            found.append(row)
    if found:
        marker.with_suffix(".json").write_text(
            json.dumps([one._asdict() for one in found])
        )
    marker.unlink(missing_ok=True)


def start(path: str) -> None:
    """Called by the recorder's start file in each Python process of the one recording run."""
    spec = json.loads(Path(path).read_text())
    recorder = Recorder([(one[0], one[1]) for one in spec["targets"]])
    marker = Path(spec["out"]) / f"{os.getpid()}.live"
    marker.touch()
    atexit.register(report, recorder, spec["trees"], marker)
    sys.addaudithook(recorder.audit)
    recorder.watch()


def read_reports(folder: Path, targets: list[Target]) -> list[FunctionTime]:
    """One row for each reached function; a slower or a refused row of any process wins over a faster one."""
    found: dict[str, FunctionTime] = {}
    for path in sorted(folder.glob("*.json")):
        for row in json.loads(path.read_text()):
            one = FunctionTime(
                row["name"],
                tuple(row["base"]),
                tuple(row["head"]),
                row["same"],
                row["reason"],
                row["calls"],
            )
            held = found.get(one.name)
            if held is None or (
                not one.reason and (held.reason or min(one.head) > max(one.base))
            ):
                found[one.name] = one
    return [
        found.get(":".join(target), FunctionTime(":".join(target), reason=NO_REPORT))
        for target in targets
    ]


def ran(calls: list[Calls], target: Target) -> bool:
    """Whether a counted run entered the function, in its clone or in a temporary copy of it."""
    path, name = target
    return any(
        key[1] == name
        and not key[2]
        and (key[0] == path or key[0].endswith(f"/project/{path}"))
        for run in calls
        for key in run
    )


def changed_times(
    changed: dict[Target, bool],
    calls: list[Calls],
    record: Callable[[list[Target]], Path],
) -> list[FunctionTime]:
    """A row for each changed function that the counted runs reached; with none, no run starts."""
    reached = [target for target in changed if ran(calls, target)]
    rows = [
        FunctionTime(":".join(target), reason=NEW if not changed[target] else NESTED)
        for target in reached
        if not changed[target] or "<locals>" in target[1]
    ]
    targets = [t for t in reached if changed[t] and "<locals>" not in t[1]]
    if not targets:
        return rows
    return read_reports(record(targets), targets) + rows


def form_times(
    changed: dict[Target, bool],
    forms: Sequence[tuple[Counted, Callable[[list[Target]], Path]]],
) -> list[FunctionTime]:
    """Each changed function is timed in the first form of checkout whose counted runs reach it."""
    rows: list[FunctionTime] = []
    for counted, record in forms:
        runs = side_runs(counted).functions
        calls = runs["base"] + runs["head"]
        rows.extend(changed_times(changed, calls, record))
        changed = {one: had for one, had in changed.items() if not ran(calls, one)}
    return rows


def record_run(
    command: list[str],
    cwd: Path,
    stdin: str,
    env: dict[str, str],
    scratch: Path,
    out: Path,
    targets: list[Target],
) -> None:
    """Run the hook once, not counted and not timed, so that its processes time the head's `targets`; their reports go into `out`."""
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir()
    spec = out / "spec"
    trees = {side: str(scratch / f"{side}-tree/.hooks") for side in ("base", "head")}
    spec.write_text(json.dumps({"targets": targets, "out": str(out), "trees": trees}))
    path = [str(scratch / "recorder"), *filter(None, [env.get("PYTHONPATH")])]
    subprocess.run(
        command,
        cwd=cwd,
        input=stdin,
        text=True,
        capture_output=True,
        env={
            **env,
            "PYTHONPATH": os.pathsep.join(path),
            "PYTHONDONTWRITEBYTECODE": "1",
            "HOOK_WORK_REPLAY": str(spec),
            "HOOK_WORK_MODULE": __file__,
        },
        check=False,
    )
