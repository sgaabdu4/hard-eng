"""Verify that each `Regression:` test fails on the code before the first fix commit (#1106)."""

import json
import shutil
import subprocess
import tempfile
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from change_size import judged_point
from dart_test_report import dart_event_lines
from gate_config import TEST_FOLDERS, Gate, Group, changed_files
from gate_times import gate_budget, gate_key
from plan_order import (
    Branch,
    RegressionCandidate,
    judged,
    ordered_paths,
    read_history,
    regression_first,
)
from process_group import SETTLED, run_in_group
from project_files import KEPT
from regression_commands import (
    XCODE_RESULT_BUNDLE,
    build_run,
    git_env,
    overlay_entry,
    poetry_venv,
    prepare_deps,
    safe_dest,
    setup_overlay_paths,
    supported_runner,
    test_env,
)
from test_boundaries import splice_python_tests

SUPPORTED_LANGUAGES = frozenset({"python", "javascript", "dart", "swift"})
JS_SUFFIXES = frozenset({".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts", ".cts"})

_test_env = test_env
_copy_if_regular = overlay_entry
_prepare_deps = prepare_deps
_setup_overlay_paths = setup_overlay_paths
_poetry_venv = poetry_venv


@dataclass(frozen=True)
class Target:
    path: str
    name: str
    node: str
    files: frozenset[str]
    pre_fix: str
    group: Group
    gate: Gate


def regression_candidates(root: Path, point: str) -> list[RegressionCandidate]:
    """Return eligible Regression candidates, reusing the history read from `order_problem` when cached."""
    cache = KEPT.get("references", {})
    cached = cache.get(("regression_targets", str(root), point))
    if isinstance(cached, list):
        return [item for item in cached if isinstance(item, RegressionCandidate)]
    changed = changed_files(root, point) or set()
    fixes = judged(root, changed, read_pins=False).fixes
    valid = {plan: entry for plan, entry in fixes.items() if entry[0] and not entry[1]}
    if not valid:
        return []
    branch = Branch(root, point, read_history(root, point, ordered_paths(valid)))
    _, candidates = regression_first(branch, valid)
    return candidates


def _git(root: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", *args],
        cwd=root,
        env=git_env(),
        capture_output=True,
        text=True,
        errors="replace",
        check=False,
    )


def _parent_commit(root: Path, sha: str) -> str | None:
    done = _git(root, "rev-parse", "--verify", f"{sha}^")
    return done.stdout.strip() if done.returncode == 0 else None


def _test_language(test_path: str) -> str | None:
    suffix = PurePosixPath(test_path).suffix.lower()
    if suffix == ".py":
        return "python"
    if suffix in JS_SUFFIXES:
        return "javascript"
    if suffix == ".dart":
        return "dart"
    if suffix == ".swift":
        return "swift"
    return None


def _all_test_groups(groups: list[Group]) -> list[tuple[Group, Gate]]:
    return [
        (group, gate)
        for group in groups
        for gate in group["checks"]
        if gate.get("role") == "tests"
    ]


def _full_groups(root: Path, groups: list[Group]) -> list[Group]:
    cached = KEPT.get("references", {}).get(("config_groups", str(root)))
    if isinstance(cached, list):
        return cached
    return groups


def _owner_for(
    test_path: str, test_groups: list[tuple[Group, Gate]]
) -> tuple[Group, Gate] | None:
    rel = PurePosixPath(test_path)
    wanted_lang = _test_language(test_path)
    best: tuple[int, Group, Gate] | None = None
    for group, gate in test_groups:
        if wanted_lang is not None and group.get("language") != wanted_lang:
            continue
        pkg = PurePosixPath(group["path"])
        depth = 0 if pkg == PurePosixPath(".") else len(pkg.parts)
        if (depth == 0 or rel.is_relative_to(pkg)) and (
            best is None or depth > best[0]
        ):
            best = (depth, group, gate)
    return None if best is None else (best[1], best[2])


def _shard_owns_test(
    root: Path, group: Group, gate: Gate, every: list[Group], test_path: str
) -> bool:
    part = gate.get("part")
    if not part or not part.isdecimal():
        return True
    count = gate.get("shards")
    if not isinstance(count, int):
        return part == "1"
    from shards import discover_files, shard_weights, split

    base, sizes, ambiguous = discover_files(root, group, every)
    if ambiguous or not sizes:
        return part == "1"
    pkg = group["path"]
    rel = (
        test_path
        if pkg == "."
        else PurePosixPath(test_path).relative_to(PurePosixPath(pkg)).as_posix()
    )
    rel_base = base.resolve().relative_to((root / pkg).resolve()).as_posix()
    target = rel if rel_base == "." else rel.removeprefix(f"{rel_base}/")
    if target not in sizes:
        return part == "1"
    assigned = split(shard_weights(root, group, base, sizes), count)[int(part) - 1]
    return target in assigned


def _gate_eligible(
    root: Path,
    group: Group,
    gate: Gate,
    failed: set[str],
    shard: str | None,
    ran: Mapping[str, bool],
) -> bool:
    if group.get("language") not in SUPPORTED_LANGUAGES:
        return False
    part = gate.get("part")
    if shard == "rest" and part:
        return False
    if shard is not None and shard.isdecimal() and part != shard:
        return False
    key = gate_key(group, gate, None)
    if key in failed or ran.get(key) is not False:
        return False
    return supported_runner(root / group["path"], group, gate)


def _targets(
    root: Path,
    point: str,
    groups: list[Group],
    failed_gates: Sequence[str],
    shard: str | None,
    ran: Mapping[str, bool],
) -> list[Target]:
    executed = _all_test_groups(groups)
    if not executed:
        return []
    candidates = regression_candidates(root, point)
    if not candidates:
        return []
    full = _full_groups(root, groups)
    full_tests = _all_test_groups(full)
    by_key = {(g["path"], g.get("language"), gt["name"]): (g, gt) for g, gt in executed}
    failed = set(failed_gates)
    seen: set[tuple[str, str, str, str, str]] = set()
    found: list[Target] = []
    for path, leaf, node, files, fix_sha in candidates:
        owner = _owner_for(path, full_tests)
        if owner is None:
            continue
        active = by_key.get(
            (owner[0]["path"], owner[0].get("language"), owner[1]["name"])
        )
        if active is None or not _gate_eligible(
            root, active[0], active[1], failed, shard, ran
        ):
            continue
        if not _shard_owns_test(root, active[0], active[1], full, path):
            continue
        pre_fix = _parent_commit(root, fix_sha)
        if pre_fix is None:
            continue
        dedup = (
            pre_fix,
            active[0]["path"],
            active[0].get("language") or "",
            path,
            node,
        )
        if dedup in seen:
            continue
        seen.add(dedup)
        found.append(Target(path, leaf, node, files, pre_fix, active[0], active[1]))
    return found


def _is_test_input(rel: str) -> bool:
    path = PurePosixPath(rel)
    if {"vendor", "node_modules"} & set(path.parts):
        return False
    return bool(
        TEST_FOLDERS & set(path.parts[:-1])
        or path.name == "conftest.py"
        or path.name.startswith("test_")
        or path.name.endswith("Tests.swift")
        or path.stem.endswith(("_test", ".test", ".spec"))
    )


def _splice_inline_targets(
    root: Path, root_resolved: Path, tree_resolved: Path, items: list[Target]
) -> None:
    by_path: dict[str, set[str]] = {}
    for item in items:
        if item.path in item.files and item.path.endswith(".py"):
            by_path.setdefault(item.path, set()).add(item.node)
    for rel, nodes in sorted(by_path.items()):
        src, dst = root / rel, tree_resolved / rel
        if (
            src.is_symlink()
            or not src.is_file()
            or dst.is_symlink()
            or not dst.is_file()
        ):
            continue
        try:
            if not src.resolve().is_relative_to(root_resolved):
                continue
        except OSError:
            continue
        if not safe_dest(tree_resolved, dst):
            continue
        spliced = splice_python_tests(
            dst.read_text(errors="replace"), src.read_text(errors="replace"), nodes
        )
        if spliced is not None:
            dst.write_text(spliced)


def _apply_diff_entry(
    root: Path, root_resolved: Path, tree_resolved: Path, status: str, rel: str
) -> None:
    if status == "D":
        dst = tree_resolved / rel
        if safe_dest(tree_resolved, dst) and (dst.is_symlink() or dst.is_file()):
            dst.unlink()
    else:
        overlay_entry(root, root_resolved, tree_resolved, rel)


def _overlay_tests(root: Path, tree: Path, pre_fix: str, items: list[Target]) -> None:
    """Copy branch test inputs, symlinks, and setup files onto the pre-fix tree while keeping fixed files at `pre_fix`."""
    all_fixed = {f for item in items for f in item.files}
    explicit = {item.path for item in items}
    for item in items:
        explicit |= setup_overlay_paths(root, item.group, item.gate)
    root_resolved, tree_resolved = root.resolve(), tree.resolve()
    done = _git(
        root,
        "-c",
        "core.quotepath=off",
        "diff",
        "--name-status",
        "--no-renames",
        "-z",
        pre_fix,
    )
    parts: list[str] = done.stdout.split("\0") if done.returncode == 0 else []
    for index in range(0, len(parts) - 1, 2):
        status, rel = parts[index], parts[index + 1]
        if rel and rel not in all_fixed and (rel in explicit or _is_test_input(rel)):
            _apply_diff_entry(root, root_resolved, tree_resolved, status, rel)
    untracked = _git(
        root,
        "-c",
        "core.quotepath=off",
        "ls-files",
        "--others",
        "--exclude-standard",
        "-z",
    )
    extra_files = (
        set(untracked.stdout.split("\0")) if untracked.returncode == 0 else set()
    )
    for rel in sorted(explicit | {r for r in extra_files if r and _is_test_input(r)}):
        if rel not in all_fixed:
            overlay_entry(root, root_resolved, tree_resolved, rel)
    _splice_inline_targets(root, root_resolved, tree_resolved, items)


def _build_run(
    root: Path,
    tree: Path,
    group: Group,
    gate: Gate,
    test_path: str,
    test_name: str,
    node_target: str,
) -> tuple[list[str], dict[str, str], Path] | None:
    return build_run(
        root,
        tree,
        group,
        gate,
        test_path,
        test_name,
        node_target,
        poetry_venv_fn=_poetry_venv,
    )


def single_test_command(
    root: Path,
    tree: Path,
    group: Group,
    gate: Gate,
    test_path: str,
    test_name: str,
    node_target: str,
) -> tuple[list[str], dict[str, str]] | None:
    """Build `(command, env)` for a single pre-fix test across Python, Bun, Flutter/Dart, or Swift."""
    built = _build_run(root, tree, group, gate, test_path, test_name, node_target)
    return None if built is None else (built[0], built[1])


def _remove_worktree(root: Path, tree: Path) -> None:
    done = _git(root, "worktree", "remove", "--force", str(tree))
    if done.returncode != 0:
        detail = (done.stderr or done.stdout).strip()
        raise RuntimeError(f"git worktree remove failed for {tree}: {detail}")


def _dart_json_verdict(output: str) -> str | None:
    names: dict[int, str] = {}
    passed = failed = 0
    for event in dart_event_lines(output):
        kind = event.get("type")
        if kind == "testStart" and isinstance(t := event.get("test"), dict):
            if isinstance(tid := t.get("id"), int):
                names[tid] = str(t.get("name") or "")
        elif kind == "testDone":
            tid = event.get("testID")
            name = names.get(tid, "") if isinstance(tid, int) else ""
            if (
                event.get("hidden")
                or event.get("skipped")
                or name.startswith("loading ")
            ):
                continue
            result = event.get("result")
            passed += int(result == "success")
            failed += int(result in {"failure", "error"})
    return "fail" if failed > 0 else ("pass" if passed > 0 else None)


def _judge_xcode_summary(summary_text: str, item: Target) -> str | None:
    short = item.pre_fix[:12]
    try:
        summary = json.loads(summary_text)
    except json.JSONDecodeError:
        summary = None
    if isinstance(summary, dict):
        passed, failed = summary.get("passedTests"), summary.get("failedTests")
        if type(failed) is int and failed > 0:
            return None
        if type(passed) is int and passed > 0 and failed == 0:
            return (
                f"`{item.path}::{item.name}` passes on the code before the fix at "
                f"`{short}`; it does not reproduce the bug."
            )
    return (
        f"`{item.path}::{item.name}` did not run and fail on the pre-fix tree at "
        f"`{short}`: no completed test verdict in Xcode result bundle"
    )


def _passed_output(lang: str | None, output: str) -> bool:
    padded = output + "\n"
    low = output.lower()
    if lang == "python":
        return " passed" in output
    if lang == "javascript":
        return " pass\n" in padded and " 0 pass\n" not in padded
    if lang == "swift":
        return "✔ test " in low or ("test case " in low and " passed" in low)
    return False


def _failed_output(lang: str | None, returncode: int, output: str) -> bool:
    padded = output + "\n"
    low = output.lower()
    if lang == "python":
        return returncode == 1 and (" failed" in output or "FAILED " in output)
    if lang == "javascript":
        return "(fail) " in output or (
            " fail\n" in padded and " 0 fail\n" not in padded
        )
    if lang == "swift":
        return "✘ test " in low or ("test case " in low and " failed" in low)
    return False


def _judge_outcome(
    lang: str | None, returncode: int, output: str, item: Target
) -> str | None:
    """Return None when the test ran and failed; else the refusal explaining pass or incomplete run."""
    short = item.pre_fix[:12]
    if lang == "dart":
        verdict = _dart_json_verdict(output)
        if verdict == "fail":
            return None
        if verdict == "pass":
            return (
                f"`{item.path}::{item.name}` passes on the code before the fix at "
                f"`{short}`; it does not reproduce the bug."
            )
    elif returncode == 0 and _passed_output(lang, output):
        return (
            f"`{item.path}::{item.name}` passes on the code before the fix at "
            f"`{short}`; it does not reproduce the bug."
        )
    elif returncode != 0 and _failed_output(lang, returncode, output):
        return None
    tail = " ".join(output.strip().splitlines()[-3:])[:200]
    return (
        f"`{item.path}::{item.name}` did not run and fail on the pre-fix tree at "
        f"`{short}` (exit {returncode}): {tail}"
    )


def _run_one_target(root: Path, tree: Path, item: Target, timeout: float) -> str | None:
    built = _build_run(
        root, tree, item.group, item.gate, item.path, item.name, item.node
    )
    if built is None:
        return None
    cmd, env, work_cwd = built
    is_xcode = item.group.get("language") == "swift" and "xcodebuild" in " ".join(cmd)
    bundle = work_cwd / XCODE_RESULT_BUNDLE
    if is_xcode and bundle.exists():
        shutil.rmtree(bundle)
    try:
        ran = run_in_group(
            cmd,
            cwd=work_cwd,
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=timeout,
            errors="replace",
        )
    except (subprocess.TimeoutExpired, OSError) as error:
        return (
            f"`{item.path}::{item.name}` did not run and fail on the "
            f"pre-fix tree at `{item.pre_fix[:12]}`: {error}"
        )
    if is_xcode:
        if not bundle.exists():
            return _judge_xcode_summary("", item)
        summary = run_in_group(
            [
                "xcrun",
                "xcresulttool",
                "get",
                "test-results",
                "summary",
                "--path",
                str(bundle),
            ],
            cwd=work_cwd,
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=timeout,
            errors="replace",
        )
        return _judge_xcode_summary(summary.stdout or "", item)
    return _judge_outcome(
        item.group.get("language"), ran.returncode, ran.stdout or "", item
    )


def _run_group(
    root: Path, pre_fix: str, items: list[Target], timeout: float
) -> list[str]:
    problems: list[str] = []
    with tempfile.TemporaryDirectory(prefix="hard-eng-red-") as tmp:
        tree = Path(tmp) / "tree"
        added = _git(
            root,
            "-c",
            "core.hooksPath=/dev/null",
            "worktree",
            "add",
            "--detach",
            "--quiet",
            str(tree),
            pre_fix,
        )
        if added.returncode != 0:
            detail = (added.stderr or added.stdout).strip()[:200]
            for item in items:
                problem = (
                    f"`{item.path}::{item.name}` could not prepare the pre-fix tree "
                    f"at `{pre_fix[:12]}`: {detail}"
                )
                print(f"FAIL {problem}", flush=True)
                problems.append(problem)
            return problems
        try:
            _overlay_tests(root, tree, pre_fix, items)
            prepared: set[tuple[str, str | None]] = set()
            for item in items:
                dep_key = (item.group["path"], item.group.get("language"))
                if dep_key not in prepared:
                    prepare_deps(root, tree, item.group, item.gate, timeout)
                    prepared.add(dep_key)
                if problem := _run_one_target(root, tree, item, timeout):
                    print(f"FAIL {problem}", flush=True)
                    problems.append(problem)
        finally:
            _remove_worktree(root, tree)
    return problems


def regression_red_problems(
    root: Path,
    base: str | None,
    groups: list[Group],
    failed_gates: Sequence[str] = (),
    *,
    shard: str | None = None,
    ran: Mapping[str, bool],
) -> list[str]:
    """Run each eligible `Regression:` test on its pre-fix tree and return failures for any that pass or fail to run."""
    point = base or judged_point(root)
    if point is None or point == "HEAD":
        return []
    by_commit: dict[str, list[Target]] = {}
    for target in _targets(root, point, groups, failed_gates, shard, ran):
        by_commit.setdefault(target.pre_fix, []).append(target)
    if not by_commit:
        return []
    timeout = gate_budget(root)
    problems: list[str] = []
    for pre_fix, items in by_commit.items():
        problems += _run_group(root, pre_fix, items, timeout)
    return problems


def check_regressions(
    root: Path,
    base: str | None,
    groups: list[Group],
    failed_gates: Sequence[str],
    shard: str | None,
) -> bool:
    """Full-check/CI entry point called from `process_group.finish_check` after scope gating."""
    return bool(
        regression_red_problems(
            root, base, groups, failed_gates, shard=shard, ran=dict(SETTLED)
        )
    )
