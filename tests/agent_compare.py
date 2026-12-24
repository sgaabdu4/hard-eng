"""Compare arms with early pruning, the judge of a run, and fallback-model run reuse for agent_checks."""

import argparse
import json
from collections.abc import Callable, Sequence
from contextlib import ExitStack
from pathlib import Path
from typing import Protocol

from agent_clients import Client
from agent_results import (
    graded_itself,
    judge_program,
    matching_runs,
    other_client,
    same_runs,
    self_judge_note,
)
from judge_cache import Calibrated


class NamedCase(Protocol):
    @property
    def name(self) -> str: ...


class GradedOutcome(Protocol):
    @property
    def status(self) -> str: ...
    def _asdict(self) -> dict[str, object]: ...


def parse_options(
    description: str, clients: Sequence[str], case_names: Sequence[str]
) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--client", choices=sorted(clients), default="codex")
    parser.add_argument("--model", help="default: the client's model in CLIENTS")
    parser.add_argument("--effort", default="high")
    parser.add_argument("--timeout", type=int, default=1800)
    parser.add_argument("--case", action="append", choices=list(case_names))
    parser.add_argument("--repeat", type=int, default=1, help="runs per case")
    parser.add_argument(
        "--source", help="install this revision instead of the checkout"
    )
    parser.add_argument(
        "--bare",
        action="store_true",
        help="remove Hard Eng's instructions, skills and hooks; keep its checks",
    )
    parser.add_argument(
        "--judge", action="store_true", help="grade diagnoses with a judge run"
    )
    parser.add_argument(
        "--judge-agent",
        choices=sorted(clients),
        help="the program that grades; default: the other program than --client",
    )
    parser.add_argument(
        "--judge-model",
        help="the judge's model; default: the reasoning role of the judge's program in .agents/models.json",
    )
    parser.add_argument(
        "--feature-map",
        action="store_true",
        help="commit the case's feature map file, for cases that have one",
    )
    parser.add_argument(
        "--compare",
        help="compare this checkout against this baseline revision; requires --repeat >= 2 and --prune",
    )
    parser.add_argument(
        "--prune",
        type=float,
        help="stop a compare arm early once its pass rate cannot reach this threshold in (0, 1]",
    )
    parser.add_argument(
        "--fallback-model",
        help="reuse an earlier graded run on this clean tree from this fallback model",
    )
    options = parser.parse_args()
    if options.judge_agent and not options.judge:
        parser.error("--judge-agent requires --judge")
    if options.judge_model and not options.judge:
        parser.error("--judge-model requires --judge")
    if options.repeat < 1:
        parser.error("--repeat must be at least 1")
    if options.prune is not None and not options.compare:
        parser.error("--prune requires --compare")
    if options.prune is not None and not (0.0 < options.prune <= 1.0):
        parser.error("--prune must be in (0, 1]")
    if options.compare and options.source:
        parser.error("--compare cannot be combined with --source")
    if options.compare and options.repeat < 2:
        parser.error("--compare requires --repeat of at least 2")
    if options.compare and options.prune is None:
        parser.error("--compare requires --prune")
    return options


def cross_client_grader(
    options: argparse.Namespace,
    clients: dict[str, Client],
    source: Path,
    blocker_fn: Callable[[Path, str], str | None],
    evidence: Path,
    grade_fn: Callable[
        [Client, argparse.Namespace, Path, str, str], dict[str, object] | None
    ],
    calibration_fn: Callable[[argparse.Namespace, str], Calibrated],
    ungraded_exc: type[Exception],
) -> tuple[Callable[[str, str], dict[str, object] | None] | None, Calibrated | None]:
    """Build a grader that runs on the judge's program, or raises `ungraded_exc` when that program is blocked."""
    if not options.judge:
        return None, None
    judge_name = judge_program(options)
    judge_client = clients[judge_name]
    model = options.judge_model or judge_client.model
    # The usage-limit record is about the default model of the program only.
    blocker = judge_client.preflight().blocker or (
        blocker_fn(source, judge_name) if model == judge_client.model else None
    )
    if blocker is not None:

        def blocked_grade(_prompt: str, _name: str) -> dict[str, object] | None:
            raise ungraded_exc(f"judge client {judge_name}: {blocker}")

        return blocked_grade, None
    judge_opts = argparse.Namespace(
        client=judge_name,
        model=model,
        effort=options.effort,
        timeout=options.timeout,
    )

    def grade(prompt: str, name: str) -> dict[str, object] | None:
        return grade_fn(judge_client, judge_opts, evidence, prompt, name)

    # An alias can move to a new model, so controls of a name with no version are not kept; `[1m]` is a context size.
    versioned = any(map(str.isdigit, model.partition("[")[0]))
    return grade, calibration_fn(judge_opts, model) if versioned else None


def _matches_other_client(
    earlier: dict[str, object],
    key: dict[str, object],
    fallback_client: str,
) -> bool:
    for name, value in key.items():
        if name != "client" and earlier.get(name) != value:
            return False
    want = key.get("client")
    got = earlier.get("client")
    if not isinstance(want, dict) or not isinstance(got, dict):
        return False
    # A program that graded its own work does not stand in for the other, nor the other for it.
    if graded_itself(want) or graded_itself(got):
        return False
    return (
        got.get("name") == fallback_client
        and got.get("requested_effort") == want.get("requested_effort")
        and got.get("judge") == want.get("judge")
        and got.get("judge_model") == want.get("judge_model")
    )


def reused_runs(
    results: Path,
    key: dict[str, object],
    cases: list[str],
    options: argparse.Namespace,
    quota: str | None,
) -> dict[str, dict[str, object]]:
    """Earlier graded runs to reuse on a clean checkout: exact match first, then fallback model or partner client when quota-blocked."""
    if options.repeat != 1:
        return {}
    found = same_runs(results, key, cases)
    missing = [name for name in cases if name not in found]
    if not missing or (not options.fallback_model and not quota):
        return found
    return {
        **found,
        **fallback_runs(
            results,
            key,
            missing,
            options.fallback_model,
            other_client(options.client) if quota else None,
        ),
    }


def fallback_runs(
    results: Path,
    key: dict[str, object],
    cases: list[str],
    fallback_model: str | None,
    fallback_client: str | None,
) -> dict[str, dict[str, object]]:
    """Reuse an earlier graded run on the same clean tree from `--fallback-model` or the partner client when quota-blocked."""
    if key.get("uncommitted_changes") or key.get("source") != "checkout":
        return {}
    found: dict[str, dict[str, object]] = {}
    client_info = key.get("client")
    if fallback_model and isinstance(client_info, dict):
        alt_key = {**key, "client": {**client_info, "requested_model": fallback_model}}
        found.update(same_runs(results, alt_key, cases))
    remaining = [name for name in cases if name not in found]
    if not remaining or not fallback_client:
        return found

    def matches_partner(earlier: dict[str, object]) -> bool:
        return _matches_other_client(earlier, key, fallback_client)

    found.update(matching_runs(results, matches_partner, remaining))
    return found


def _pruned_rows(
    arm: str, case_name: str, start: int, repeat: int, passes: int, prune: float
) -> list[dict[str, object]]:
    reason = f"cannot reach prune threshold {prune} ({passes}/{start - 1} passed)"
    return [
        {
            "arm": arm,
            "case": case_name,
            "run": run_index,
            "status": "pruned",
            "reasons": [reason],
            "evidence": "",
        }
        for run_index in range(start, repeat + 1)
    ]


def _run_arm_case[C: NamedCase, O: GradedOutcome](
    arm: str,
    case: C,
    client: Client,
    arm_opts: argparse.Namespace,
    output: Path,
    blocker: str | None,
    execute_fn: Callable[[C, Client, argparse.Namespace, Path], O],
    blocked_outcome: Callable[[str], O],
) -> tuple[list[dict[str, object]], int]:
    rows: list[dict[str, object]] = []
    passes = 0
    for n in range(1, arm_opts.repeat + 1):
        remaining = arm_opts.repeat - (n - 1)
        if (passes + remaining) / arm_opts.repeat < arm_opts.prune:
            rows.extend(
                _pruned_rows(arm, case.name, n, arm_opts.repeat, passes, arm_opts.prune)
            )
            break
        folder = output / arm / case.name / f"run-{n}"
        outcome = (
            execute_fn(case, client, arm_opts, folder)
            if blocker is None
            else blocked_outcome(blocker)
        )
        if outcome.status == "pass":
            passes += 1
        rows.append(
            {
                "arm": arm,
                "case": case.name,
                "run": n,
                **outcome._asdict(),
                "evidence": str(folder),
            }
        )
    return rows, passes


def run_compare[C: NamedCase, O: GradedOutcome](
    output: Path,
    key: dict[str, object],
    cases: Sequence[C],
    client: Client,
    options: argparse.Namespace,
    blocker: str | None,
    install_fn: Callable[[ExitStack, str | None], Path],
    execute_fn: Callable[[C, Client, argparse.Namespace, Path], O],
    blocked_outcome: Callable[[str], O],
) -> int:
    """Run baseline (`--compare`) and candidate arms, pruning each arm once it cannot reach `--prune`."""
    rows: list[dict[str, object]] = []
    candidate_passed: list[bool] = []
    for arm, rev in (("baseline", options.compare), ("candidate", options.source)):
        with ExitStack() as stack:
            installed = install_fn(stack, rev)
            arm_opts = argparse.Namespace(
                **{**vars(options), "source": rev, "installed": installed}
            )
            for case in cases:
                arm_rows, passes = _run_arm_case(
                    arm,
                    case,
                    client,
                    arm_opts,
                    output,
                    blocker,
                    execute_fn,
                    blocked_outcome,
                )
                rows.extend(arm_rows)
                if arm == "candidate":
                    candidate_passed.append(passes / options.repeat >= options.prune)
    output.mkdir(parents=True, exist_ok=True)
    doc = {
        **key,
        "compare": options.compare,
        "prune_threshold": options.prune,
        "runs": rows,
    }
    (output / "results.json").write_text(json.dumps(doc, indent=2) + "\n")
    note = self_judge_note(key)
    for row in rows:
        found = row["reasons"]
        reasons = "; ".join(map(str, found)) if isinstance(found, list) else ""
        print(
            f"{str(row['status']).upper():8} {row['arm']} {row['case']} #{row['run']}  {reasons}{note}"
        )
    print(f"Results: {output / 'results.json'}")
    return 0 if all(candidate_passed) else 1
