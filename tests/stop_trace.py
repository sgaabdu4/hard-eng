"""A trace of one real Stop: each file open, folder scan and process start of the hook and of its checks, with the Hard Eng functions that led to it."""

import json
import os
import subprocess
import sys
from pathlib import Path
from typing import NamedTuple

RECORDER = """
import json, os, sys

out, busy = os.environ.get("STOP_TRACE"), []


def functions():
    frame, found = sys._getframe(), []
    while frame:
        file = frame.f_code.co_filename
        if "/.hooks/" in file:
            name = os.path.basename(file).removesuffix(".py")
            found.append(f"{name}.{frame.f_code.co_name}")
        frame = frame.f_back
    return found


def record(kind, detail):
    busy.append(1)
    try:
        held = getattr(sys.modules.get("project_files"), "LEFT_OUT", None)
        row = [os.getpid(), kind, detail, sorted(held or ()), functions()]
        with open(out, "a") as trace:
            trace.write(json.dumps([sys.orig_argv, *row]) + "\\n")
    finally:
        busy.pop()


def hear(event, details):
    if busy:
        return
    if event == "open" and isinstance(details[0], (str, bytes, os.PathLike)):
        writes = isinstance(details[2], int) and details[2] & (os.O_WRONLY | os.O_RDWR)
        record("write" if writes else "open", os.fsdecode(details[0]))
    elif event in ("os.scandir", "os.listdir"):
        record("folder", str(details[0]))
    elif event == "subprocess.Popen":
        command = details[1] if isinstance(details[1], (list, tuple)) else [details[1]]
        record("start", [os.fsdecode(each) for each in command] + [str(details[2] or os.getcwd())])
    elif event == "import" and details[0] == "taken_plans":
        record("import", details[0])


if out and any(each.endswith(".hooks/hard-eng.py") for each in sys.orig_argv):
    sys.addaudithook(hear)
"""


class Event(NamedTuple):
    process: str
    """`hook`, `first check` or `second check`."""
    kind: str
    detail: str
    command: list[str]
    folder: str
    hidden: list[str]
    functions: list[str]

    @property
    def git(self) -> bool:
        return self.command[:1] == ["git"]


class Traced(NamedTuple):
    events: list[Event]
    verdict: str
    words: str

    def git_starts(self, process: str, added: bool = False) -> int:
        """The Git starts of this process; `added` counts only those of the search and of the second look."""
        return sum(
            event.git
            and event.process == process
            and (not added or by_the_search(event) or bool(event.hidden))
            for event in self.events
        )


def by_the_search(event: Event) -> bool:
    return any(name.startswith("taken_plans.") for name in event.functions)


def traced_stop(root: Path, session: str, folder: Path) -> Traced:
    """The Stop hook of `root` as its own process, with the trace of each Hard Eng process of the turn."""
    folder.mkdir()
    (folder / "sitecustomize.py").write_text(RECORDER)
    out = folder / "trace.jsonl"
    paths = [str(folder), *filter(None, [os.environ.get("PYTHONPATH")])]
    turn = subprocess.run(
        [sys.executable, ".hooks/hard-eng.py", "stop", "claude"],
        cwd=root,
        input=json.dumps({"session_id": session}),
        capture_output=True,
        text=True,
        check=True,
        env=os.environ | {"STOP_TRACE": str(out), "PYTHONPATH": os.pathsep.join(paths)},
    )
    names: dict[int, str] = {}
    events = []
    for line in out.read_text().splitlines():
        words, number, kind, detail, hidden, functions = json.loads(line)
        if number not in names:
            checks = sum(name != "hook" for name in names.values())
            order = ("first check", "second check", "third check")
            names[number] = "hook" if "stop" in words else order[checks]
        started = kind == "start"
        events.append(
            Event(
                names[number],
                kind,
                " ".join(detail[:-1]) if started else detail,
                detail[:-1] if started else [],
                detail[-1] if started else "",
                hidden,
                functions,
            )
        )
    shown = json.loads(turn.stdout)
    blocked = shown.get("decision") == "block"
    words = str(shown.get("reason") or shown.get("systemMessage"))
    return Traced(events, "blocks" if blocked else "passes", words)
