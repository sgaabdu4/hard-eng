"""The results.json of agent case runs: the settings that key it, the runs it lets a later call skip (a client that `challenge` saw at its usage limit, a case that already ran on the same tree with the same settings) and the report."""

import argparse
import json
import time
from pathlib import Path

from challenge import DELAY_SECONDS, delay_path, program_identity


def quota_blocker(common: Path, client: str) -> str | None:
    """Why the client cannot run now: a live usage-limit record that `challenge` wrote for the same program."""
    try:
        held = json.loads(delay_path(common).read_text()).get(client)
    except (OSError, ValueError, AttributeError):
        return None
    if not isinstance(held, dict) or held.get("kind") != "quota":
        return None
    age = time.time() - held["time"] if isinstance(held.get("time"), float) else -1
    if 0 <= age <= DELAY_SECONDS["quota"] and held.get("program") == program_identity(
        client
    ):
        return f"challenge saw {client} at its usage limit {int(age // 60)} min ago; run the case on the other client"
    return None


def run_key(
    options: argparse.Namespace,
    tested: str,
    dirty: bool,
    client: tuple[str | None, str],
) -> dict[str, object]:
    """The settings that decide a run's result, with the client's version and isolation; results.json starts with them."""
    return {
        "tested_commit": tested,
        "uncommitted_changes": dirty,
        "source": options.source or "checkout",
        "bare": options.bare,
        "feature_map": options.feature_map,
        "read": options.read,
        "client": {
            "name": options.client,
            "version": client[0],
            "requested_model": options.model,
            "requested_effort": options.effort,
            "isolation": client[1],
            "judge": options.judge,
        },
    }


def same_runs(
    results: Path, key: dict[str, object], cases: list[str]
) -> dict[str, dict[str, object]]:
    """For each case, the newest earlier graded run with this key on a clean checkout; a blocked run, and a run of another revision, whose cases and judges still come from the checkout, are never reused."""
    found: dict[str, dict[str, object]] = {}
    if key["uncommitted_changes"] or key["source"] != "checkout":
        return found
    for path in sorted(
        results.glob("*/results.json"), key=lambda p: p.stat().st_mtime, reverse=True
    ):
        try:
            earlier = json.loads(path.read_text())
        except (OSError, ValueError):
            continue
        if not isinstance(earlier, dict) or any(
            earlier.get(name) != value for name, value in key.items()
        ):
            continue
        for row in earlier.get("runs", []):
            name = row.get("case")
            if name in cases and name not in found and row.get("status") != "blocked":
                found[name] = row
    return found


def report(
    output: Path,
    key: dict[str, object],
    runs: list[tuple[str, int]],
    done: dict[int, dict[str, object]],
    same: dict[str, dict[str, object]],
) -> int:
    """Write results.json with a row for each run, done now or the same run as an earlier one, print one line each, and return the exit code."""
    rows = [
        {"case": case, "run": n, **done[index]}
        if index in done
        else {**same[case], "same_run": same[case]["evidence"]}
        for index, (case, n) in enumerate(runs)
    ]
    output.mkdir(parents=True, exist_ok=True)
    (output / "results.json").write_text(
        json.dumps({**key, "runs": rows}, indent=2) + "\n"
    )
    for row in rows:
        found = row["reasons"]
        reasons = "; ".join(map(str, found)) if isinstance(found, list) else ""
        same_as = f"  same run as {row['same_run']}" if "same_run" in row else ""
        print(
            f"{str(row['status']).upper():8} {row['case']} #{row['run']}  {reasons}{same_as}"
        )
    print(f"Results: {output / 'results.json'}")
    return 0 if all(row["status"] == "pass" for row in rows) else 1
