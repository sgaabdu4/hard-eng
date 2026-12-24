"""The closed tables of `hook-work` beyond its totals, from recorded number series, and what its replay of changed functions refuses."""

import subprocess
import sys
from collections import Counter
from pathlib import Path
from unittest import mock

import pytest
from conftest import commit, init
from test_hook_work import (
    case_repository,
    logged_run,
    run_command,
    write_hooks,
)

import hook_work
import hook_work_probes
import hook_work_replay
import hook_work_rules

Series = dict[str, list[tuple[int, int, int]]]


def calls_of(series: Series, side: int) -> list[hook_work_rules.Calls]:
    pairs = len(next(iter(series.values())))
    return [
        Counter({("m.py", name, ""): runs[at][side] for name, runs in series.items()})
        for at in range(pairs)
    ]


def steady_of(series: Series) -> list[str]:
    counted = hook_work_rules.SideRuns(hook_work.SIDES)
    counted.functions = {
        side: calls_of(series, at) for at, side in enumerate(hook_work.SIDES)
    }
    return hook_work_rules.steady_lines("session", [counted])


@pytest.mark.parametrize(
    ("series", "said", "named"),
    [
        ({"f": [(10, 14, 10), (10, 14, 10)]}, "no (net +4)", ["f"]),
        (
            {"f": [(10, 14, 10)] * 2, "g": [(20, 16, 20)] * 2},
            "yes (net +0)",
            ["f", "g"],
        ),
        (
            {"f": [(10, 14, 10)] * 2, "g": [(20, 10, 20), (20, 24, 20)]},
            "no (net +4)",
            ["f"],
        ),
        ({"f": [(10, 14, 10), (10, 7, 10)]}, "yes (net +0)", []),
        ({"f": [(10, 14, 10), (10, 10, 10)]}, "yes (net +0)", []),
        ({"f": [(10, 14, 10), (10, 14, 11)]}, "yes (net +0)", []),
        (
            {"old": [(9, 0, 9)] * 2, "new": [(0, 9, 0)] * 2},
            "yes (net +0)",
            ["new", "old"],
        ),
        (
            {"f": [(9, 5, 9)] * 2, "helper": [(0, 5, 0)] * 2},
            "no (net +1)",
            ["f", "helper"],
        ),
        ({"f": [(10, 12, 10), (10, 15, 10)]}, "no (net +5)", ["f"]),
        (
            {"old": [(12, 0, 12), (16, 0, 16)], "new": [(0, 12, 0), (0, 16, 0)]},
            "yes (net +0)",
            ["new", "old"],
        ),
        (
            {"f": [(10, 15, 10)] * 2, "g": [(20, 11, 20), (20, 17, 20)]},
            "no (net +2)",
            ["f", "g"],
        ),
    ],
)
def test_the_steady_call_table(series: Series, said: str, named: list[str]) -> None:
    first, *rows = steady_of(series)
    assert first == f"session: steady calls head <= base: {said}"
    assert [row.split("m.py:")[1].split(":")[0] for row in rows] == named
    assert steady_of(series) == [first, *rows]


def test_a_steady_row_holds_the_counts_of_each_pair_and_one_pair_is_no_verdict() -> (
    None
):
    rows = steady_of({"f": [(10, 12, 10), (11, 15, 11)]})
    assert rows[1] == "  session steady m.py:f: base 10/11 head 12/15"
    assert steady_of({"f": [(10, 12, 10)]}) == [
        "session: steady calls head <= base: no verdict, fewer than 2 counted pairs"
    ]


@pytest.mark.parametrize(
    ("base", "head", "said"),
    [
        ((1.0, 1.2, 1.1), (1.3, 1.4, 1.25), "no"),
        ((1.0, 1.2, 1.1), (1.2, 1.4, 1.25), "yes"),
        ((1.0, 1.2, 1.1), (0.5, 9.0, 9.0), "yes"),
    ],
)
def test_the_changed_function_table(
    base: tuple[float, ...], head: tuple[float, ...], said: str
) -> None:
    rows = hook_work_rules.time_lines(
        "session",
        [
            hook_work_rules.FunctionTime("m.py:f", base, head, same=False),
            hook_work_rules.FunctionTime("m.py:g", reason="it writes a file"),
        ],
    )
    assert rows == [
        f"session: changed function time head <= base: {said}",
        f"  session changed m.py:f: base worst 1200.0 us, head best {min(head) * 1000:.1f} us, results differ",
        "  session not timed m.py:g: it writes a file",
    ]


@pytest.mark.parametrize(
    ("heads", "said"),
    [
        ([50.0, 50.4], "yes"),
        ([50.9, 50.4], "yes"),
        ([50.4, 52.0], "no"),
        ([550.0, 551.0], "no"),
    ],
)
def test_the_hook_cpu_table(heads: list[float], said: str) -> None:
    passes: list[dict[str, list[float | None]]] = [
        {"base": [50.0, 50.6], "head": [head, head + 1], "control": [50.2, 50.9]}
        for head in heads
    ]
    rows = hook_work_rules.hook_cpu_lines("guard", passes, 2)
    assert rows[0] == (
        f"guard: hook CPU without gate children inside the control band: {said}"
    )
    assert rows[-1] == "  guard hook CPU band: 0.900 ms"


def test_a_timed_run_without_hook_cpu_gives_no_verdict_on_that_line() -> None:
    passes: list[dict[str, list[float | None]]] = [
        {"base": [50.0], "head": [None], "control": [50.0]}
    ]
    assert hook_work_rules.hook_cpu_lines("guard", passes, 1) == [
        "guard: hook CPU without gate children: no verdict, a timed run wrote no hook CPU"
    ]


def module_run(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    base_module: str,
    head_module: str,
    body: str = "import extra\n    extra.run()",
) -> list[str]:
    """The session lines of fake hooks whose `work` runs `extra.run`, with another `extra` module on each side."""
    source = tmp_path / "hooks-repository"
    init(source)
    (source / ".hooks").mkdir()
    (source / ".hooks/extra.py").write_text(base_module)
    base = write_hooks(source, "base", body)
    (source / ".hooks/extra.py").write_text(head_module)
    head = commit(source, "head module")
    lines = run_command(
        capsys,
        source,
        case_repository(tmp_path),
        base,
        head,
        "--entry",
        "session",
    )
    return [
        line
        for line in lines
        if line.startswith(("session: changed", "  session changed", "  session not"))
    ]


@pytest.mark.parametrize(
    ("work", "reason"),
    [
        ("open('made', 'w').close()", "it writes a file"),
        ("os.makedirs('made', exist_ok=True)", "it writes a file"),
        (
            "subprocess.run(['git', '--version'], capture_output=True)",
            "it starts a process",
        ),
        ("os.kill(os.getpid(), 0)", "it signals a process"),
    ],
)
@pytest.mark.parametrize("sides", ["both", "head only"])
def test_a_replay_that_would_start_a_process_or_write_is_not_run(
    work: str,
    reason: str,
    sides: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    head = f"import os\nimport subprocess\n\n\ndef run():\n    {work}\n"
    quiet = "import os\nimport subprocess\n\n\ndef run():\n    pass\n"
    base = head.replace("def run():\n", "def run():\n    int()\n")
    lines = module_run(tmp_path, capsys, base if sides == "both" else quiet, head)
    assert lines == [
        "session: changed function time head <= base: yes",
        f"  session not timed .hooks/extra.py:run: {reason}",
    ]


SHAPES = """import contextlib
import threading
from typing import NamedTuple


class Pair(NamedTuple):
    left: int
    right: int


class Reader:
    def total(self, pair, *more, scale=1, **named):
        return (isinstance(pair, Pair), pair.left * scale + sum(more) + len(named))


def items(names):
    for name in names:
        yield name.upper()


def locked(lock):
    return lock.locked()


@contextlib.contextmanager
def held():
    yield 1


def answer():
    return 1


def run():
    def inner():
        return 1

    Reader().total(Pair(1, 2), 3, scale=2, extra=4)
    list(items(['a', 'b']))
    locked(threading.Lock())
    with held():
        inner()
    answer()
"""


def test_each_kind_of_changed_function_is_timed_or_says_why_not(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    head = (
        SHAPES.replace("scale=1, **named):\n", "scale=1, **named):\n        int()\n")
        .replace("    for name in names:", "    int()\n    for name in names:")
        .replace("return lock.locked()", "return bool(lock.locked())")
        .replace("    yield 1", "    yield 2")
        .replace("def answer():\n    return 1", "def answer():\n    return fresh()")
        .replace(
            "    def inner():\n        return 1", "    def inner():\n        return 2"
        )
        + "\n\ndef fresh():\n    return 1\n"
    )
    first, *rows = module_run(tmp_path, capsys, SHAPES, head)
    assert first.startswith("session: changed function time head <= base: ")
    said = {
        row.split("extra.py:")[1].split(": ")[0]: row.split("extra.py:")[1].split(
            ": ", 1
        )[1]
        for row in rows
    }
    assert set(said) == {
        "Reader.total",
        "items",
        "locked",
        "held",
        "answer",
        "fresh",
        "run",
        "run.<locals>.inner",
    }
    for name in ("Reader.total", "items", "answer"):
        assert said[name].startswith("base worst "), said
        assert "results differ" not in said[name], said
    assert said["locked"] == "its arguments do not copy"
    assert said["held"] == "it is a context manager"
    assert said["fresh"] == "the base has no function of this name"
    assert said["run.<locals>.inner"] == "it is inside another function"


def test_a_changed_function_with_another_result_is_timed_and_says_so(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lines = module_run(
        tmp_path,
        capsys,
        "def run():\n    return 1\n",
        "def run():\n    return 2\n",
    )
    assert lines[1].startswith("  session changed .hooks/extra.py:run: base worst ")
    assert lines[1].endswith(" us, results differ"), lines


@pytest.mark.parametrize("calls", [100, 101])
def test_a_function_with_more_calls_than_are_timed_says_so(
    calls: int, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lines = module_run(
        tmp_path,
        capsys,
        "def run():\n    return 1\n",
        "def run():\n    int()\n    return 1\n",
        body=f"import extra\n    for _ in range({calls}):\n        extra.run()",
    )
    assert lines[1].endswith(" us, first 100 of 101 calls") == (calls > 100), lines


def test_an_async_function_is_not_timed(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base = """import asyncio


async def one():
    return 1


async def each():
    yield await one()


async def every():
    async for _ in each():
        pass


def run():
    asyncio.run(every())
"""
    head = base.replace("return 1", "return int(1)").replace(
        "yield", "int()\n    yield"
    )
    reason = "it is async, and a call alone does not run it"
    assert module_run(tmp_path, capsys, base, head) == [
        "session: changed function time head <= base: yes",
        f"  session not timed .hooks/extra.py:one: {reason}",
        f"  session not timed .hooks/extra.py:each: {reason}",
    ]


def test_an_older_python_that_a_hook_starts_still_runs_and_counts(
    tmp_path: Path,
) -> None:
    for name, text in (
        ("counter", hook_work_probes.COUNTER.replace("co_qualname", "co_missing")),
        ("recorder", hook_work_probes.RECORDER.replace("monitoring", "missing")),
    ):
        folder = tmp_path / name
        folder.mkdir()
        (folder / "sitecustomize.py").write_text(text)
        done = subprocess.run(
            [sys.executable, "-c", "def f():\n    return 1\nprint(f())"],
            env={
                "PYTHONPATH": str(folder),
                "HOOK_WORK_OUT": str(folder),
                "HOOK_WORK_REPLAY": "none",
            },
            capture_output=True,
            text=True,
            check=False,
        )
        assert (done.returncode, done.stdout, done.stderr) == (0, "1\n", ""), name
    [counted] = [p for p in (tmp_path / "counter").iterdir() if p.name.isdecimal()]
    assert f" {b'f'.hex()} " in counted.read_text()


def test_no_reached_change_starts_no_extra_run(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    record = mock.Mock(side_effect=AssertionError("a run started"))
    monkeypatch.setattr(hook_work.Clone, "record", record)
    lines = module_run(
        tmp_path,
        capsys,
        "def unused():\n    return 1\n",
        "def unused():\n    return 2\n",
        body="pass",
    )
    assert lines == ["session: changed function time head <= base: yes"]
    record.assert_not_called()
    assert hook_work_replay.changed_times({}, [], record) == []


def test_a_docstring_is_no_change_of_a_function() -> None:
    plain = "class A:\n    def f(self):\n        return 1\n"
    told = plain.replace("self):\n", 'self):\n        """Said."""\n')
    assert hook_work_replay.functions(plain) == hook_work_replay.functions(told)
    assert set(hook_work_replay.functions(plain)) == {"A.f"}


def test_a_counted_run_loads_no_start_file(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    body = (
        "log(f\"env {'HOOK_WORK_OUT' in os.environ} {'HOOK_WORK_CPU' in os.environ}\")"
    )
    lines = logged_run(tmp_path, capsys, monkeypatch, "session", body=body)
    assert {line for line in lines if line.startswith("env ")} == {
        "env True False",
        "env False True",
    }


RAISING = """import contextlib
import socket


class Own(Exception):
    pass


def refuses():
    raise ValueError('no')


def own():
    raise Own()


def calls():
    with contextlib.suppress(OSError), socket.socket() as link:
        link.connect(('127.0.0.1', 9))


def run():
    with contextlib.suppress(ValueError):
        refuses()
    with contextlib.suppress(Own):
        own()
    calls()
"""


def test_a_replay_that_cannot_be_timed_says_why(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    head = (
        RAISING.replace("raise ValueError('no')", "int()\n    raise ValueError('no')")
        .replace("raise Own()", "int()\n    raise Own()")
        .replace(
            "    with contextlib.suppress(OSError),",
            "    int()\n    with contextlib.suppress(OSError),",
        )
    )
    first, *rows = module_run(tmp_path, capsys, RAISING, head)
    assert first == "session: changed function time head <= base: yes"
    assert sorted(rows) == [
        "  session not timed .hooks/extra.py:calls: it opens a connection",
        "  session not timed .hooks/extra.py:own: the replay failed",
        "  session not timed .hooks/extra.py:refuses: each replay on the base raised ValueError: no",
    ]


def test_a_function_that_no_recording_process_reports_says_so(tmp_path: Path) -> None:
    assert hook_work_replay.read_reports(tmp_path, [("m.py", "f")]) == [
        hook_work_rules.FunctionTime(
            "m.py:f", reason="no process that called it ended normally"
        )
    ]
