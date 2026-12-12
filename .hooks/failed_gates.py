"""The Stop hook's summary of a failed check: the failed gate names and the first failing gate's output; only a failing Stop loads it."""

import re

FAILED_COMMAND_LINE = re.compile(
    r"FAIL (\S+?)(?: \(exit \d+;|: [^\n]*; elapsed)(?:[^\n]*? @ (\S+))?"
)


def failure_summary(log: str) -> str:
    """Failed gate names, then the first failing gate's output from its start."""
    from debt import bounded, keep_debt_lines

    failures = FAILED_COMMAND_LINE.findall(log)
    failures = [f for f in failures if f"\nDEBT {f[0]} @ {f[1]}:" not in log]
    if not failures:
        return bounded(log, tail=True)
    named = {p for _, p in failures} - {".", ""}
    labels = [f"{n} @ {p}" if named else n for n, p in failures]
    heading = "Failed gates: " + ", ".join(dict.fromkeys(labels)) + "\n"
    name, package = failures[0]
    name = re.escape(name)
    owner = re.escape(f"{package}/" if package else "") or r"(?:\S*/)?"
    start = re.search(rf"OUTPUT {owner}{name}[^\n]*\n", log)
    if start is None:
        return heading + bounded(log, tail=True)
    body = log[start.end() :]
    where = f" @ {re.escape(package)}" if package else r"(?: @ \S+)?"
    finished = name + r"(?: \(exit|:)[^\n]*" + where + r"(?!\S)"
    end = re.search(rf"(?m)^(?:CHECK|OUTPUT) \S*/\S+|(?:PASS|FAIL) {finished}", body)
    cut = end.start() if end else len(body)
    beyond = rf"(?m)^(?:FAIL {name}{where}: (?:findings beyond|\d+ recorded lines are fixed).*\n(?:  .*\n)*|Hard Eng: {name} stopped at its limit;.*\n)"
    return (
        heading
        + bounded(keep_debt_lines(body[:cut], log))
        + "".join(re.findall(beyond, body[cut:])[:1])
    )
