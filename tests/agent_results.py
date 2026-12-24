"""The results.json of agent case runs: the settings that key it, the runs it lets a later call skip (a client that `challenge` saw fail moments ago, a case that already ran on the same tree with the same settings) and the report."""

import argparse
import json
from collections.abc import Callable
from pathlib import Path

from agent_clients import CLIENTS
from challenge import common_dir, delayed_reviewers
from models import local_override_path, role_config, trusted_base_ref


def other_client(name: str) -> str:
    """The cross-client partner used for judging or quota fallback."""
    partner = {"codex": "claude", "claude": "codex"}.get(name)
    if partner is None:
        raise ValueError(f"Unknown client: {name}")
    return partner


def judge_program(options: argparse.Namespace) -> str:
    """The program that grades: the one `--judge-agent` names, or else the other one."""
    return options.judge_agent or other_client(options.client)


def judge_model_key(options: argparse.Namespace) -> dict[str, str]:
    """The judge's model in a run's key: the named one, or the default, which the local overlay can move on the same tree."""
    if options.judge_model:
        return {"judge_model": options.judge_model}
    if options.judge:
        return {"judge_default_model": CLIENTS[judge_program(options)].model}
    return {}


def graded_itself(client: object) -> bool:
    """Whether the run of this client record is graded by the program of its own agent."""
    return isinstance(client, dict) and client.get("judge_client") == client.get("name")


def self_judge_note(key: dict[str, object]) -> str:
    """What each result line adds when the agent and the judge are the same program."""
    client = key.get("client")
    if not isinstance(client, dict) or not graded_itself(client):
        return ""
    return f"  agent and judge are both {client['name']}"


def quota_blocker(root: Path, client: str) -> str | None:
    """Why the client cannot run now: the live usage-limit record that `challenge` keeps for the same program and the profile it records."""
    trusted = trusted_base_ref(root)
    try:
        profiles = {client: role_config(client, "reasoning", root, trusted_ref=trusted)}
    except (ValueError, TypeError):
        if client == "claude" and local_override_path().exists():
            return None
        raise
    if delayed_reviewers(common_dir(root), (client,), profiles).get(client) == "quota":
        return f"challenge saw {client} at its usage limit in the last 10 minutes; run the case on the other client"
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
        "timeout": options.timeout,
        "client": {
            "name": options.client,
            "version": client[0],
            "requested_model": options.model,
            "requested_effort": options.effort,
            "isolation": client[1],
            "judge": options.judge,
            "judge_client": judge_program(options) if options.judge else None,
            **judge_model_key(options),
        },
    }


def matching_runs(
    results: Path,
    matcher: Callable[[dict[str, object]], bool],
    cases: list[str],
) -> dict[str, dict[str, object]]:
    """For each case, the newest originally executed graded standalone or candidate run matching `matcher`."""
    found: dict[str, dict[str, object]] = {}
    for path in sorted(
        results.glob("*/results.json"), key=lambda p: p.stat().st_mtime, reverse=True
    ):
        try:
            earlier = json.loads(path.read_text())
        except (OSError, ValueError):
            continue
        if not isinstance(earlier, dict) or not matcher(earlier):
            continue
        for row in reversed(earlier.get("runs", [])):
            name = row.get("case")
            if (
                name in cases
                and name not in found
                and "same_run" not in row
                and row.get("arm") in (None, "candidate")
                and row.get("status") in {"pass", "fail"}
            ):
                found[name] = row
    return found


def same_runs(
    results: Path, key: dict[str, object], cases: list[str]
) -> dict[str, dict[str, object]]:
    """For each case, the newest earlier graded run with this key on a clean checkout; a blocked, pruned, baseline, reused or other-revision run is never reused."""
    if key["uncommitted_changes"] or key["source"] != "checkout":
        return {}

    def exact(earlier: dict[str, object]) -> bool:
        return all(earlier.get(name) == value for name, value in key.items())

    return matching_runs(results, exact, cases)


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
    note = self_judge_note(key)
    for row in rows:
        found = row["reasons"]
        reasons = "; ".join(map(str, found)) if isinstance(found, list) else ""
        same_as = f"  same run as {row['same_run']}" if "same_run" in row else ""
        print(
            f"{str(row['status']).upper():8} {row['case']} #{row['run']}  {reasons}{same_as}{note}"
        )
    print(f"Results: {output / 'results.json'}")
    return 0 if all(row["status"] == "pass" for row in rows) else 1
