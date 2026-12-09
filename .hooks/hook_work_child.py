"""Run one hook entry once, as a hook process does, and write its exit code and the work it did. Started by `hook_work`, never by a hook."""

import importlib
import json
import os
import re._compiler as pattern_compiler
import runpy
import sys
import threading
from collections.abc import Sequence
from pathlib import Path
from types import FrameType
from typing import TypedDict, cast

PROCESS_EVENTS = ("subprocess.Popen", "os.system", "os.posix_spawn", "os.spawn")
COUNTS = (
    "calls",
    "process starts",
    "git starts",
    "imports",
    "file opens",
    "regex compiles",
)


class Spec(TypedDict):
    hooks: str
    case: str
    script: str
    call: str
    root: str
    words: list[str]
    count: bool
    out: str


def exit_code(stop: SystemExit) -> int:
    if stop.code is None:
        return 0
    return stop.code if isinstance(stop.code, int) else 1


def start_counting(work: dict[str, int]) -> None:
    def audit(event: str, arguments: tuple[object, ...]) -> None:
        if event == "import":
            work["imports"] += 1
        elif event == "open":
            work["file opens"] += 1
        elif event in PROCESS_EVENTS:
            work["process starts"] += 1
            command = arguments[1] if event == "subprocess.Popen" else arguments[0]
            program = (
                command
                if isinstance(command, str)
                else cast("Sequence[str]", command)[0]
            )
            if Path(program.split(" ")[0]).name == "git":
                work["git starts"] += 1

    def profile(frame: FrameType, event: str, _argument: object) -> None:
        # The import system lists the folder of each module, so one more file in `.hooks` would add a call per entry; imports have their own count.
        if event in ("call", "c_call") and not frame.f_code.co_filename.startswith(
            "<frozen importlib"
        ):
            work["calls"] += 1

    compile_pattern = pattern_compiler.compile

    def counted(*arguments: object, **options: object) -> object:
        work["regex compiles"] += 1
        return compile_pattern(*arguments, **options)

    pattern_compiler.compile = counted
    sys.addaudithook(audit)
    sys.setprofile(profile)
    threading.setprofile(profile)


def call_function(spec: Spec, case: Path) -> int:
    """`root` says where the entry reads the project folder: as its first argument, or from the `ROOT` of its module."""
    name, _, function = spec["call"].partition(":")
    module = importlib.import_module(name)
    if spec["root"] == "module":
        module.__dict__["ROOT"] = case
        return int(getattr(module, function)() or 0)
    return int(getattr(module, function)(case, *spec["words"]) or 0)


def run_entry(spec: Spec) -> int:
    hooks, case = Path(spec["hooks"]), Path(spec["case"])
    sys.path.insert(0, str(hooks))
    sys.argv = [str(hooks / (spec["script"] or "hard-eng.py")), *spec["words"]]
    os.chdir(case)
    work = dict.fromkeys(COUNTS, 0)
    if spec["count"]:
        start_counting(work)
    outcome = 0
    try:
        if spec["script"]:
            runpy.run_path(str(hooks / spec["script"]), run_name="__main__")
        else:
            outcome = call_function(spec, case)
    except SystemExit as stop:
        outcome = exit_code(stop)
    for thread in threading.enumerate():
        if thread is not threading.main_thread() and not thread.daemon:
            thread.join()
    sys.setprofile(None)
    threading.setprofile(None)
    Path(spec["out"]).write_text(json.dumps({"exit": outcome, **work}))
    return outcome


if __name__ == "__main__":
    run_entry(cast("Spec", json.loads(sys.argv[1])))
