"""Select regression proofs for a check and collect their results."""

import json
import os
import subprocess
import sys
import tempfile
from collections.abc import Sequence
from pathlib import Path, PurePosixPath

import run_recap
from change_size import judged_point
from gate_config import Gate, Group, config_groups, parse_config
from gate_schedule import CI_LEAVES, Check
from gate_times import gate_budget, gate_key
from plan_order import RegressionCandidate
from process_group import INSTALLS, STOPPED, install_key
from project_files import KEPT, is_ci_env
from regression_commands import PY_JUNIT_FILE, build_run
from regression_js_dart import BUN_JUNIT_FILE
from regression_red import (
    SUPPORTED_LANGUAGES,
    NoResult,
    Target,
    _all_test_groups,
    _parent_commit,
    _test_language,
    regression_candidates,
    regression_red_problems,
    run_proof,
    run_targets,
    swift_lock,
    xcode_summary,
)
from regression_reports import (
    UNNAMED,
    UnnamedTest,
    py_source_selector,
    report_names_file,
    resolve_head_node,
)
from regression_swift import XCODE_RESULT_BUNDLE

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
) -> tuple[list[RegressionCandidate], list[str] | None]:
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
        with keeping("references"):
            try:
                order_problem(root, point)
            except ValueError as error:
                from plan_parent import fault_entries

                return regression_candidates(root, point), fault_entries(error)
            cands = regression_candidates(root, point)
            held = kept(root, plain)
        if held is not None:
            _save_full_cache(held, cands)
        return cands, None
    return [], None


class NeedsXcode(Exception):
    """Only macOS can run an Xcode test."""


def _head_node(
    root: Path,
    group: Group,
    gate: Gate,
    cand: RegressionCandidate,
    scratch: Path,
    timeout: float,
) -> str | None:
    lang = group.get("language")
    node = cand.node
    if lang == "python":
        selector = py_source_selector(root / cand.path, node)
        if selector is None:
            return None
        node = selector
    built = build_run(
        root, root, group, gate, cand.path, cand.leaf, node, scratch=scratch
    )
    if built is None:
        return None
    cmd, env, cwd = built
    report = scratch / (BUN_JUNIT_FILE if lang == "javascript" else PY_JUNIT_FILE)
    xcode = lang == "swift" and "xcodebuild" in " ".join(cmd)
    if xcode and sys.platform != "darwin":
        raise NeedsXcode
    if lang == "swift" and not xcode:
        cmd.extend(["--xunit-output", str(report)])
    ran = run_proof(
        cmd, cwd, env, timeout, scratch / XCODE_RESULT_BUNDLE if xcode else report, lang
    )
    check: Gate = {
        **gate,
        "command": cmd,
        "report": {**gate.get("report", {}), "tests": str(report)},
    }
    if lang == "dart":
        report.write_text(ran.stdout)
    if xcode:
        summary = xcode_summary(scratch / XCODE_RESULT_BUNDLE, cwd, env, timeout)
        if summary.returncode:
            raise UnnamedTest
        check["report"]["type"] = "xcode-tests"
        report.write_text(summary.stdout)
    resolved = resolve_head_node(root, group, check, cand.path, node, cwd=cwd)
    return None if ran.returncode else resolved


def _head_target(
    root: Path,
    owner: Check,
    cand: RegressionCandidate,
    timeout: float,
    tally: run_recap.Tally,
) -> Target | str:
    group, gate = owner
    name = f"`{cand.path}::{cand.node}`"
    if swift_lock(group, cand.files):
        return f"{name}: {run_recap.SWIFT_LOCK}."
    try:
        with tempfile.TemporaryDirectory(prefix="hard-eng-head-") as directory:
            node = _head_node(root, group, gate, cand, Path(directory), timeout)
    except (subprocess.TimeoutExpired, OSError):
        node = None
    if node is None:
        return (
            f"{name} fails at the head, so it cannot prove the fix; "
            "make it pass at the head first."
        )
    parent = _parent_commit(root, cand.fix_sha)
    if parent is None:
        return f"{name}: {run_recap.no_parent(cand.fix_sha)}."

    def missing(detail: str) -> None:
        tally.owe(f"its tests gate {gate_key(group, gate, None)} {detail}", cand)
        tally.ran -= 1

    return Target(
        cand.path,
        cand.leaf,
        node,
        cand.files,
        parent,
        group,
        gate,
        cand.fix_sha,
        missing,
    )


def _ci_owners(
    root: Path, gates: list[Check], path: str, since: float | None
) -> list[Check]:
    language = _test_language(path)
    if language is None:
        return []
    languages = {"javascript", "deno"} if language == "javascript" else {language}
    rel = PurePosixPath(path)
    candidates = [
        (group, gate)
        for group, gate in gates
        if group.get("language") in languages and rel.is_relative_to(group["path"])
    ]
    depth = max((len(PurePosixPath(g["path"]).parts) for g, _ in candidates), default=0)
    nearest = [
        (g, t) for g, t in candidates if len(PurePosixPath(g["path"]).parts) == depth
    ]
    if len(nearest) > 1 and since is not None:
        found: list[Check] = []
        for group, gate in nearest:
            match = report_names_file(root, group, gate, path, since)
            if match is None:
                return nearest
            if match:
                found.append((group, gate))
        if len(found) == 1:
            return found
    return nearest


def _ci_target(
    root: Path,
    gates: list[Check],
    cand: RegressionCandidate,
    timeout: float,
    tally: run_recap.Tally,
    since: float | None,
) -> Target | str | None:
    owners = _ci_owners(root, gates, cand.path, since)
    name = f"`{cand.path}::{cand.node}`"
    if not owners:
        return f"{name}: {run_recap.NO_OWNER}."
    if len(owners) > 1:
        keys = ", ".join(gate_key(g, t, None) for g, t in owners)
        tally.owe(
            f"no single report from this check identifies its tests gate among {keys}",
            cand,
        )
        return None
    group, gate = owners[0]
    if group.get("language") not in SUPPORTED_LANGUAGES:
        tally.owe(run_recap.blocked("language", group, gate), cand)
        return None
    if INSTALLS.get(install_key(group)) is False:
        return f"{name}: {run_recap.blocked('install', group, gate)}."
    key = gate_key(group, gate, None)
    try:
        return _head_target(root, owners[0], cand, timeout, tally)
    except NeedsXcode:
        tally.owe(f"its tests gate {key} needs Xcode on macOS", cand)
    except UnnamedTest:
        tally.owe(f"its tests gate {key} at the head: {UNNAMED}", cand)
    except NoResult as error:
        tally.owe(f"its tests gate {key} gave no result at the head {error}", cand)
    return None


def _ci_proofs(
    root: Path,
    candidates: list[RegressionCandidate],
    tally: run_recap.Tally,
    since: float | None,
) -> list[str]:
    config = root / "hard-eng.gates.json"
    gates = _all_test_groups(config_groups(parse_config(config.read_text())))
    timeout = gate_budget(root)
    targets: list[Target] = []
    problems: list[str] = []
    for cand in dict.fromkeys(candidates):
        result = _ci_target(root, gates, cand, timeout, tally, since)
        if isinstance(result, str):
            print(f"FAIL {result}", flush=True)
            problems.append(result)
        elif result is not None:
            targets.append(result)
    tally.ran = len(targets) + len(problems)
    return problems + run_targets(root, targets)


def _lockfile_failed(groups: list[Group], failed: set[str]) -> bool:
    return any(
        gate_key(g, gt, None) in failed
        for g in groups
        for gt in g["checks"]
        if gt.get("role") == "lockfiles"
    )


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
    cands, faults = _full_order_candidates(root, point)
    if faults and CI_LEAVES.is_set():
        order_err = "; ".join(faults)
        print(f"FAIL {order_err}", flush=True)
        return [order_err]
    for fault in faults or ():
        print(f"FAIL {fault}", flush=True)
    tally = run_recap.Tally()
    if cands and CI_LEAVES.is_set():
        if _lockfile_failed(groups, set(failed_gates)):
            for cand in cands:
                tally.owe(run_recap.LOCKFILE, cand)
            tally.report(0)
            return []
        problems = _ci_proofs(root, cands, tally, since)
    else:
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
    return [*faults, *problems] if faults else problems
