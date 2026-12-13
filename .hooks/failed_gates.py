"""Failure formatting for Stop summaries, per-gate rerun commands, and CI repro headers; loaded only when a check or gate fails."""

import re
from collections.abc import Sequence
from contextlib import AbstractContextManager
from itertools import islice
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from gate_config import Gate, Group

FAILED_COMMAND_LINE = re.compile(
    r"FAIL (\S+?)(?: \(exit \d+;|: (?:[^\n]|\n(?!(?:PASS|FAIL|OUTPUT|CHECK) ))*?; elapsed)"
    r"(?:[^\n]*? @ (\S+))?"
)
DEBT_FAILED = re.compile(r"(?m)^FAIL (\S+) @ (\S+): ")


FIRST_LINES = 5
LINE_LIMIT = 200
OTHERS = "First lines of the other failing gates; run the check again for all:\n"


def gate_output(log: str, name: str, package: str) -> tuple[str, str] | None:
    """What a gate printed, from its OUTPUT line to its result line, and the log after it."""
    owner = re.escape(f"{package}/" if package else "") or r"(?:\S*/)?"
    start = re.search(rf"OUTPUT {owner}{re.escape(name)}(?=[ \n])[^\n]*\n", log)
    if start is None:
        return None
    body = log[start.end() :]
    finished = re.escape(name) + r"(?: \(exit|:)[^\n]*" + place(package) + r"(?!\S)"
    end = re.search(rf"(?m)^(?:CHECK|OUTPUT) \S*/\S+|(?:PASS|FAIL) {finished}", body)
    cut = end.start() if end else len(body)
    return body[:cut], body[cut:]


def place(package: str) -> str:
    return f" @ {re.escape(package)}" if package else r"(?: @ \S+)?"


def failure_summary(log: str) -> str:
    """Failed gate names, then the first failing gate's output from its start, then the first lines of each other failing gate."""
    from debt import bounded, keep_debt_lines

    found = [*FAILED_COMMAND_LINE.finditer(log), *DEBT_FAILED.finditer(log)]
    results: dict[tuple[str, str], str] = {}
    for result in sorted(found, key=lambda m: m.start()):
        key = (result[1], result[2] or "")
        results[key] = results.get(key) or reason(log, result)
    failures = [f for f in results if f"\nDEBT {f[0]} @ {f[1]}:" not in log]
    if not failures:
        return bounded(log, tail=True)
    named = {p for _, p in failures} - {".", ""}
    labels = [f"{n} @ {p}" if named else n for n, p in failures]
    heading = "Failed gates: " + ", ".join(dict.fromkeys(labels)) + "\n"
    shown = gate_output(log, *failures[0])
    if shown is None:
        return heading + bounded(log, tail=True)
    name, where = re.escape(failures[0][0]), place(failures[0][1])
    beyond = rf"(?m)^(?:FAIL {name}{where}: (?:findings beyond|\d+ recorded lines are fixed).*\n(?:  .*\n)*|Hard Eng: {name} stopped at its limit;.*\n)"
    others = [
        f"{label}:\n" + "".join(f"  {line}\n" for line in lines)
        for (gate, package), label in dict(zip(failures, labels, strict=True)).items()
        if (gate, package) != failures[0]
        and (lines := first_lines(log, gate, package, results[gate, package]))
    ]
    return (
        heading
        + bounded(keep_debt_lines(shown[0], log))
        + "".join(re.findall(beyond, shown[1])[:1])
        + (OTHERS + "".join(others) if others else "")
    )


def reason(log: str, result: re.Match[str]) -> str:
    """A result that gives its reason in words, to the end of its line; an exit code gives none."""
    if result[0].startswith(f"FAIL {result[1]} (exit"):
        return ""
    end = log.find("\n", result.end())
    return log[result.start() : end if end >= 0 else len(log)]


def first_lines(log: str, name: str, package: str, why: str) -> list[str]:
    """The gate's reason, then its first output lines, without terminal codes and each cut short."""
    from debt import ANSI

    shown = gate_output(log, name, package)
    lines = ANSI.sub("", f"{why}\n{shown[0] if shown else ''}").splitlines()
    kept = islice((line for line in lines if line.strip()), FIRST_LINES)
    return [line[:LINE_LIMIT] for line in kept]


def _active_base() -> str:
    from project_files import KEPT

    ref = KEPT.get("references", {}).get(("freshness base",))
    return (
        ref[1]
        if isinstance(ref, tuple) and len(ref) == 2 and isinstance(ref[1], str)
        else ""
    )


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

    from process_group import gate_selector

    resolved = base or _active_base()
    suffix = f" --base {shlex.quote(resolved)}" if resolved else ""
    target = shlex.quote(gate_selector(group, gate, groups))
    part = gate.get("part")
    if part == "merge":
        return (
            f"\nRerun: python3 .hooks/hard-eng.py check --gate {target} --shard merge{suffix}"
            "  # requires downloaded shard artifacts under coverage/shards/"
        )
    if isinstance(part, str) and part.isdecimal():
        return f"\nRerun: python3 .hooks/hard-eng.py check --gate {target} --shard {part}{suffix}"
    mode = " --static" if static else ""
    return f"\nRerun: python3 .hooks/hard-eng.py check{mode} --gate {target}{suffix}"


def ci_repro_note(
    root: Path,
    base: str | None,
    failed: bool,
    shard: str | None,
    failed_gates: Sequence[str],
    refused: Sequence[str],
) -> None:
    """In CI, print one line with the resolved base SHA, rule set, and exact local repro command on failure."""
    from project_files import is_ci_env

    if not failed or not is_ci_env():
        return
    import subprocess

    ref = base
    if not ref:
        from plans import default_branch_point

        ref = default_branch_point(root)
    resolved = ref or "none"
    if ref:
        done = subprocess.run(
            ["git", "rev-parse", "--verify", "-q", ref + "^{commit}"],
            cwd=root,
            capture_output=True,
            text=True,
            check=False,
        )
        if done.returncode == 0 and done.stdout.strip():
            resolved = done.stdout.strip()
    base_arg = f" --base {resolved}" if resolved != "none" else ""
    keys = sorted(
        {
            token
            for text in refused
            for word in text.split()
            if (token := word.strip("()[]{}.,:;"))[:3] == "HE-" and len(token) > 3
        }
    ) + sorted(set(failed_gates))
    rules = f"full ({', '.join(keys)})" if keys else "full"
    if shard == "merge":
        command = (
            f"python3 .hooks/hard-eng.py check --shard merge{base_arg}"
            "  # requires downloaded shard artifacts under coverage/shards/"
        )
    elif shard and shard.isdecimal():
        command = f"python3 .hooks/hard-eng.py check --shard {shard}{base_arg}"
    else:
        command = f"python3 .hooks/hard-eng.py check{base_arg} --full"
    print(
        f"Hard Eng CI repro: base={resolved}; rules={rules}; local: {command}",
        flush=True,
    )
