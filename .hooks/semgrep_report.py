"""The checks of a Semgrep report. A scan that ran out of time on named files runs again, unchanged; a file fails the gate only when no scan analysed it in full."""

import json
from pathlib import Path

from hot_paths import require_parsed

SCANS = 3


def named(entries: list[object]) -> list[str]:
    """The file that each timeout entry names; an empty name for an entry that names none."""
    return [
        path
        if isinstance(entry, dict)
        and isinstance(location := entry.get("location"), dict)
        and isinstance(path := location.get("path"), str)
        else ""
        for entry in entries
    ]


def semgrep_complete(
    path: Path, directory: Path | None = None
) -> tuple[set[str], list[object]]:
    """The files that this Semgrep report scanned and its entries for the files that it ran out of time on. Any other fault in the report raises ValueError."""
    try:
        report = json.loads(path.read_text())
        if results := report["results"]:
            raise ValueError(
                f"Semgrep reports {len(results)} findings; fix each as its message says: "
                + "; ".join(
                    f"{item['path']}:{item['start']['line']} {item['extra']['message']}"
                    for item in results[:30]
                )
            )
        require_parsed(report["errors"], directory)
        if report["skipped_rules"] != [] or report["paths"].get("skipped", []) != []:
            raise ValueError("Semgrep reports skipped analysis")
        scanned, timing = report["paths"]["scanned"], report["time"]
        for values in (scanned, timing["rules"]):
            if (
                not isinstance(values, list)
                or not values
                or not all(isinstance(value, str) and value.strip() for value in values)
            ):
                raise ValueError(
                    "Semgrep requires scanned files and executed rules (--time)"
                )
        targets = timing["targets"]
        if not isinstance(targets, list) or {t["path"] for t in targets} != set(
            scanned
        ):
            raise ValueError("Semgrep timing scope does not match scanned files")
        sizes = [target["num_bytes"] for target in targets]
        if not all(type(size) is int and size >= 0 for size in sizes) or not sum(sizes):
            raise ValueError("Semgrep report contains no source content")
        if not isinstance(timeouts := timing.get("fixpoint_timeouts", []), list):
            raise TypeError
    except (KeyError, TypeError, AttributeError) as error:
        raise ValueError(
            "Semgrep report is incomplete or malformed; use --time"
        ) from error
    return set(scanned), timeouts


def validate_semgrep(path: Path, directory: Path | None = None) -> None:
    if timeouts := semgrep_complete(path, directory)[1]:
        names = ", ".join(sorted({name for name in named(timeouts) if name}))
        raise ValueError(
            f"Semgrep ran out of time on {names}. If a file holds big tables of "
            "text constants, move them to a data module, then run the same check again"
            if names
            else "Semgrep ran out of time and named no file; run the same check again"
        )


def timed_out(path: Path, directory: Path) -> tuple[set[str], set[str]] | None:
    """The files that the scan behind this report ran out of time on, and the files that it analysed in full. None when the report has no timeout, or one more scan cannot settle it: it has any other fault, or a timeout names no file."""
    try:
        scanned, entries = semgrep_complete(path, directory)
    except (OSError, ValueError):
        return None
    names = set(named(entries))
    if not names or "" in names:
        return None
    return names, scanned - names


def settle(path: Path, left: set[str]) -> None:
    """Keep in this report only the timeouts of the files that no scan analysed in full."""
    report = json.loads(path.read_text())
    entries = report["time"]["fixpoint_timeouts"]
    report["time"]["fixpoint_timeouts"] = [
        entry
        for entry, name in zip(entries, named(entries), strict=True)
        if name in left
    ]
    path.write_text(json.dumps(report))
