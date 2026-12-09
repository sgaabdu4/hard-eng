"""Run one hook entry once, as a hook process does, and write its exit code and the work it did. Started by `hook_work`, never by a hook."""

import importlib
import json
import os
import re._compiler as pattern_compiler
import sys
import threading
import traceback
from pathlib import Path
from types import FrameType
from typing import Any

PROCESS_EVENTS = ("subprocess.Popen", "os.system", "os.posix_spawn", "os.spawn")
EXIT_AFTER_CRASH = 70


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
            first = command[0] if isinstance(command, list | tuple) else command
            if Path(str(first).split(" ")[0]).name == "git":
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


def run_entry(spec: dict[str, Any]) -> int:
    hooks, case = Path(spec["hooks"]), Path(spec["case"])
    script = hooks / spec["script"]
    code = compile(script.read_text(), str(script), "exec")
    sys.path.insert(0, str(hooks))
    sys.argv = [str(case / ".hooks" / script.name), *spec["words"]]
    os.chdir(case)
    work = dict.fromkeys(
        ("calls", "process starts", "git starts", "imports", "file opens", "regex compiles"),
        0,
    )
    if spec["count"]:
        start_counting(work)
    outcome = 0
    try:
        if spec["root_module"]:
            importlib.import_module(spec["root_module"]).ROOT = case
        exec(code, {"__name__": "__main__", "__file__": sys.argv[0]})
    except SystemExit as stop:
        outcome = exit_code(stop)
    except Exception:
        traceback.print_exc()
        outcome = EXIT_AFTER_CRASH
    for thread in threading.enumerate():
        if thread is not threading.main_thread() and not thread.daemon:
            thread.join()
    sys.setprofile(None)
    threading.setprofile(None)
    Path(spec["out"]).write_text(json.dumps({"exit": outcome, **work}))
    return outcome


if __name__ == "__main__":
    run_entry(json.loads(sys.argv[1]))
