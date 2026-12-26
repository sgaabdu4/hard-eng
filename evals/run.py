#!/usr/bin/env python3
"""Measures what agent text and checks are worth: whole coding tasks, done by each arm.

    python3 evals/run.py plan                  what would run and what it would about cost
    python3 evals/run.py selftest              prove the graders, with no model
    python3 evals/run.py prepare --work DIR    build the base projects, with no model
    python3 evals/run.py starts --work DIR     prove that no task starts with a fault, with no model
    python3 evals/run.py start --work DIR --yes-this-costs-money --max-usd 20
    python3 evals/run.py report --work DIR
"""

from __future__ import annotations

import argparse
import json
import math
import os
import shutil
import signal
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import estimate  # noqa: E402
import report  # noqa: E402
import sandbox  # noqa: E402
import schedule  # noqa: E402
import selftest  # noqa: E402
import starts  # noqa: E402
from arms import ARMS  # noqa: E402
from tasks import all_tasks  # noqa: E402

PILOT_TASKS = ("t01-thousands", "t07-flaky", "h03-same-fault", "f3-sort-tickets")
PILOT_ARMS = ["released", "rebuild"]


def arguments() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    made = {name: commands.add_parser(name) for name in ("plan", "selftest", "prepare", "starts", "start", "report")}
    for name in ("plan", "prepare", "start"):
        made[name].add_argument("--arms", help=f"comma list of {', '.join(ARMS)}")
        made[name].add_argument("--pilot", action="store_true", help="4 tasks on 2 arms, one run each")
    for name in ("plan", "start"):
        made[name].add_argument("--runs", type=int, help="runs of each task and arm, 3 by default")
    for name in ("selftest", "starts", "start"):
        made[name].add_argument("--tasks", help="comma list of task ids")
        made[name].add_argument("--jobs", type=int, help="runs at the same time")
    for name in ("prepare", "starts", "start", "report"):
        made[name].add_argument("--work", type=Path, required=True)
    for name in ("selftest", "prepare", "starts", "start"):
        made[name].add_argument("--bun", default=os.environ.get("HARD_ENG_EVALS_BUN") or shutil.which("bun"))
    for name in ("prepare", "start"):
        made[name].add_argument("--rebuild-program", type=Path)
        made[name].add_argument("--released-source", type=Path, help="a checkout of the released version")
    made["start"].add_argument("--yes-this-costs-money", action="store_true")
    made["start"].add_argument("--max-usd", type=float, help="the most that all runs of the work folder may cost")
    made["start"].add_argument("--agent", type=Path, default=HERE / "agent.json")
    made["start"].add_argument("--redo-invalid", action="store_true", help="run invalid runs again")
    made["report"].add_argument("--held-back", action="store_true")
    made["report"].add_argument("--base", default="released")
    made["report"].add_argument("--candidate", default="rebuild")
    return parser


def chosen_tasks(names: str | None, pilot: bool) -> list:
    tasks = all_tasks()
    wanted = names.split(",") if names else list(PILOT_TASKS) if pilot else [task.id for task in tasks]
    unknown = sorted(set(wanted) - {task.id for task in tasks})
    if unknown:
        raise schedule.Refused(f"no such task: {', '.join(unknown)}")
    return [task for task in tasks if task.id in wanted]


def chosen_arms(names: str | None, pilot: bool) -> list[str]:
    arms = names.split(",") if names else PILOT_ARMS if pilot else list(ARMS)
    unknown = sorted(set(arms) - set(ARMS))
    if unknown:
        raise schedule.Refused(f"no such arm: {', '.join(unknown)}")
    if len(set(arms)) != len(arms):
        raise schedule.Refused(
            "an arm is named twice, and the second run would hide the first. For more runs give --runs"
        )
    if pilot and len(arms) != 2:
        raise schedule.Refused("a pilot takes two arms")
    return arms


def bun_of(args: argparse.Namespace) -> Path:
    if not args.bun or not Path(args.bun).is_file():
        raise schedule.Refused("Bun is needed: give --bun with the pinned Bun (`hard-eng tools path bun`)")
    return Path(args.bun).resolve()


def resolved(path: Path | None) -> Path | None:
    return path.resolve() if path else None


def command(args: argparse.Namespace) -> int:
    if args.command == "plan":
        tasks, arms = chosen_tasks(None, args.pilot), chosen_arms(args.arms, args.pilot)
        print(estimate.plan(len(tasks), arms, args.runs or (1 if args.pilot else 3)))
        return 0
    if args.command == "selftest":
        return selftest.run(chosen_tasks(args.tasks, False), bun_of(args), args.jobs or os.cpu_count() or 1)
    if args.command == "prepare":
        arms = chosen_arms(args.arms, args.pilot)
        with schedule.alone(args.work.resolve()):
            schedule.build_bases(args.work.resolve(), arms, bun_of(args), resolved(args.rebuild_program), resolved(args.released_source))
        print(f"ready: {', '.join(arms)}")
        return 0
    if args.command == "starts":
        with schedule.alone(args.work.resolve()):
            return starts.run(args.work.resolve(), chosen_tasks(args.tasks, False), bun_of(args), args.jobs or 1)
    if args.command == "report":
        meta, records, book = report.load(args.work)
        tasks = chosen_tasks(None, meta["pilot"])
        print(report.render(tasks, records, list(meta["arms"]), meta["reps"], held_back=args.held_back, base=args.base, candidate=args.candidate, book=book))
        return 0
    if not args.yes_this_costs_money:
        raise schedule.Refused("start runs a paid model. It needs the owner's yes: --yes-this-costs-money")
    if args.max_usd is None or not math.isfinite(args.max_usd) or args.max_usd <= 0:
        raise schedule.Refused("start needs --max-usd, a cap above zero")
    tasks, arms = chosen_tasks(args.tasks, args.pilot), chosen_arms(args.arms, args.pilot)
    reps = args.runs or (1 if args.pilot else 3)
    print(estimate.plan(len(tasks), arms, reps), flush=True)
    return schedule.start(
        args.work.resolve(),
        agent=json.loads(args.agent.read_text(encoding="utf-8")),
        arms=arms,
        tasks=tasks,
        reps=reps,
        pilot=args.pilot,
        cap=args.max_usd,
        jobs=max(1, args.jobs or 1),
        bun=bun_of(args),
        program=resolved(args.rebuild_program),
        source=resolved(args.released_source),
        redo_invalid=args.redo_invalid,
    )


def end(number: int, _frame: object) -> None:
    """An agent that goes on costs money that nobody counts."""
    print("stopped: the running agents and their children are ended", file=sys.stderr)
    sandbox.stop_all()
    raise SystemExit(128 + number)


def main() -> int:
    for number in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        # `nohup` and a job in the background ignore some, so that the program goes on.
        if signal.getsignal(number) is not signal.SIG_IGN:
            signal.signal(number, end)
    try:
        return command(arguments().parse_args())
    except schedule.Refused as why:
        print(f"refused: {why}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
