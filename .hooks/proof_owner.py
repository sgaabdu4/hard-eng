"""Select regression proofs for a check and collect their results."""

import json
import os
import sys
from collections.abc import Sequence
from pathlib import Path

import run_recap
from change_size import judged_point
from gate_config import Group
from plan_order import RegressionCandidate
from process_group import INSTALLS, STOPPED
from project_files import KEPT, is_ci_env
from regression_red import _lockfile_failed, regression_red_problems

NARROW_FLAGS = (
    "--without-dependents",
    "--related-tests",
    "--only-language",
    "--skip-language",
)


def _load_full_cache(key: tuple[Path, str]) -> list[RegressionCandidate] | None:
    try:
        raw = json.loads(key[0].with_name(key[1] + ".full").read_text())
    except (OSError, ValueError):
        return None
    if not isinstance(raw, list):
        return None
    return [
        RegressionCandidate(
            str(p), str(leaf), str(node), frozenset(str(f) for f in files), str(sha)
        )
        for p, leaf, node, files, sha in raw
    ]


def _save_full_cache(
    key: tuple[Path, str], candidates: Sequence[RegressionCandidate]
) -> None:
    path = key[0].with_name(key[1] + ".full")
    path.parent.mkdir(parents=True, exist_ok=True)
    rows = [[c.path, c.leaf, c.node, sorted(c.files), c.fix_sha] for c in candidates]
    path.write_text(json.dumps(rows) + "\n")


def _full_order_candidates(
    root: Path, point: str | None
) -> tuple[list[RegressionCandidate] | None, str | None]:
    if point is None or point == "HEAD":
        return [], None
    held = KEPT.get("references", {}).get(("regression_targets", str(root), point))
    if isinstance(held, list):
        return [c for c in held if isinstance(c, RegressionCandidate)], None
    from branch_cache import kept, passed, scoped, state_key
    from plan_order import order_problem
    from plans import plan_files
    from project_files import keeping

    plain = state_key(root, point, plan_files(root))
    key = plain if passed(plain) else scoped(root, plain)
    if key is not None and passed(key):
        if (cached := _load_full_cache(key)) is not None:
            return cached, None
        try:
            with keeping("references"):
                order_problem(root, point)
                loaded = KEPT.get("references", {}).get(
                    ("regression_targets", str(root), point)
                )
                held = kept(root, plain)
        except ValueError as error:
            return None, str(error)
        cands = (
            [c for c in loaded if isinstance(c, RegressionCandidate)]
            if isinstance(loaded, list)
            else []
        )
        if held is not None:
            _save_full_cache(held, cands)
        return cands, None
    return [], None


def check_regressions(
    root: Path,
    base: str | None,
    groups: list[Group],
    failed_gates: Sequence[str],
    shard: str | None,
    since: float | None = None,
) -> list[str]:
    """Full-check/CI entry point called from `process_group.finish_check` after scope gating."""
    if shard == "merge" or STOPPED.is_set():
        return []
    cut = 2 if os.environ.get("CI") or is_ci_env() else 4
    if any(arg.startswith(NARROW_FLAGS[:cut]) for arg in sys.argv[1:]):
        return []
    point = base or judged_point(root)
    cands, order_err = _full_order_candidates(root, point)
    if order_err is not None:
        print(f"FAIL {order_err}", flush=True)
        return [order_err]
    tally = run_recap.Tally()
    if _lockfile_failed(groups, set(failed_gates)):
        for cand in cands or []:
            tally.owe(run_recap.LOCKFILE, cand)
        tally.report(0)
        return []
    problems = regression_red_problems(
        root,
        point,
        groups,
        failed_gates,
        shard=shard,
        installs=INSTALLS,
        candidates=cands,
        since=since,
        tally=tally,
    )
    tally.report(len(problems))
    return problems
