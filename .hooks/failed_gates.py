"""The Stop hook's summary of a failed check: the failed gate names, the first failing gate's output and the first lines of each other failing gate; only a failing Stop loads it."""

import re

FAILED_COMMAND_LINE = re.compile(
    r"FAIL (\S+?)(?: \(exit \d+;|: [^\n]*; elapsed)(?:[^\n]*? @ (\S+))?"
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
    failures = [
        f
        for f in dict.fromkeys(
            (m[1], m[2] or "") for m in sorted(found, key=lambda m: m.start())
        )
        if f"\nDEBT {f[0]} @ {f[1]}:" not in log
    ]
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
        if (gate, package) != failures[0] and (lines := first_lines(log, gate, package))
    ]
    return (
        heading
        + bounded(keep_debt_lines(shown[0], log))
        + "".join(re.findall(beyond, shown[1])[:1])
        + (OTHERS + "".join(others) if others else "")
    )


def first_lines(log: str, name: str, package: str) -> list[str]:
    """The gate's reason line, then its first output lines, each cut short."""
    where = rf" @ {re.escape(package)}" if package else ""
    reason = re.findall(
        rf"(?m)^FAIL {re.escape(name)}(?:{where}: .*|: .*{where})$", log
    )
    shown = gate_output(log, name, package)
    lines = shown[0].splitlines() if shown else []
    kept = [*reason[:1], *(line for line in lines if line.strip())]
    return [line[:LINE_LIMIT] for line in kept[:FIRST_LINES]]
