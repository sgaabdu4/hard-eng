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
from gate_config import (
    TEST_FOLDERS,
    Gate,
    Group,
    changed_files,
    config_groups,
    parse_config,
)
from gate_times import gate_budget, gate_key
from plan_order import (
    Branch,
    RegressionCandidate,
    judged,
    ordered_paths,
    read_history,
    regression_first,
)
from process_group import INSTALLS, install_key, run_in_group
from project_files import KEPT
from py_test_boundaries import splice_python_tests
from regression_commands import (
    PY_JUNIT_FILE,
    _expand_shell_value,
    _python_shell_contexts,
    _rel_to,
    build_run,
    git_env,
    pytest_selects_test,
    pytest_split_args,
    setup_overlay_paths,
    supported_runner,
    test_env,
)
from regression_js_dart import bun_parts
from regression_swift import XCODE_RESULT_BUNDLE, sync_xcode_test_sources
from reports import junit_root
from shards import shard_folder
from tool_setup import managed_command

SUPPORTED_LANGUAGES = frozenset({"python", "javascript", "dart", "swift"})
JS_SUFFIXES = frozenset({".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts", ".cts"})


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
    import gate_runner

    if gate_runner.CONFIGURED:
        return gate_runner.every_group(groups)
    text = (root / "hard-eng.gates.json").read_text()
    return config_groups(parse_config(text, require_impact_review=False))


def _gate_positional_paths(
    root: Path | None, group: Group, gate: Gate
) -> list[PurePosixPath]:
    if group.get("language") != "python":
        return []
    pkg_dir = (root / group["path"]) if root is not None else Path(group["path"])
    pkg = PurePosixPath(group["path"])
    root_res = root.resolve() if root is not None else None
    paths: list[PurePosixPath] = []
    for shell_env, exec_cwd, tokens, idx, _, _ in _python_shell_contexts(
        gate["command"], pkg_dir
    ):
        raw_paths = pytest_split_args(tokens[idx + 1 :], exec_cwd)[1]
        if not raw_paths:
            return []
        for raw in raw_paths:
            exp = _expand_shell_value(raw, exec_cwd, shell_env)
            if root_res is not None:
                cand = (
                    Path(exp) if Path(exp).is_absolute() else exec_cwd / exp
                ).resolve()
                if cand.is_relative_to(root_res):
                    paths.append(PurePosixPath(cand.relative_to(root_res).as_posix()))
                    continue
            paths.append(PurePosixPath(exp) if pkg == PurePosixPath(".") else pkg / exp)
    return paths


def _bun_gate_sub(root: Path | None, group: Group, gate: Gate) -> PurePosixPath | None:
    if group.get("language") != "javascript" or root is None:
        return None
    _, args, resolved_dir, _ = bun_parts(gate["command"], root / group["path"])
    if not args:
        return None
    root_res = root.resolve()
    res_dir = resolved_dir.resolve()
    if res_dir.is_relative_to(root_res):
        return PurePosixPath(res_dir.relative_to(root_res).as_posix())
    return None


def _gate_path_score(
    root: Path | None, group: Group, gate: Gate, rel: PurePosixPath
) -> int:
    if (bun_sub := _bun_gate_sub(root, group, gate)) is not None:
        if bun_sub == PurePosixPath("."):
            return 1
        return (
            2 + len(bun_sub.parts)
            if (rel == bun_sub or rel.is_relative_to(bun_sub))
            else -1
        )
    pos_paths = _gate_positional_paths(root, group, gate)
    if not pos_paths:
        return 1
    best = 0
    for target in pos_paths:
        if rel == target or rel.is_relative_to(target):
            best = max(best, 2 + len(target.parts))
    return best


def _break_python_tie(
    tied: list[tuple[Group, Gate]], root: Path, test_path: str, node: str
) -> tuple[Group, Gate]:
    fallback: tuple[Group, Gate] | None = None
    for group, gate in tied:
        selected = pytest_selects_test(root, group, gate, test_path, node)
        if selected is True:
            return group, gate
        if selected is None and fallback is None:
            fallback = (group, gate)
    return fallback if fallback is not None else tied[0]


def _owner_for(
    test_path: str,
    test_groups: list[tuple[Group, Gate]],
    root: Path | None = None,
    node: str = "",
    eligible_ids: set[tuple[str, str | None, str]] | None = None,
) -> tuple[Group, Gate] | None:
    rel = PurePosixPath(test_path)
    wanted_lang = _test_language(test_path)
    best_score: tuple[int, int] | None = None
    tied: list[tuple[Group, Gate]] = []
    for group, gate in test_groups:
        if wanted_lang is not None and group.get("language") != wanted_lang:
            continue
        pkg = PurePosixPath(group["path"])
        depth = 0 if pkg == PurePosixPath(".") else len(pkg.parts)
        if depth != 0 and not rel.is_relative_to(pkg):
            continue
        p_score = _gate_path_score(root, group, gate, rel)
        if p_score < 0:
            continue
        score = (depth, p_score)
        if best_score is None or score > best_score:
            best_score, tied = score, [(group, gate)]
        elif score == best_score:
            tied.append((group, gate))
    if not tied:
        return None
    if (
        len(tied) > 1
        and root is not None
        and node
        and tied[0][0].get("language") == "python"
        and (
            eligible_ids is None
            or any(
                (g["path"], g.get("language"), gt["name"]) in eligible_ids
                for g, gt in tied
            )
        )
    ):
        return _break_python_tie(tied, root, test_path, node)
    return tied[0]


def _gate_eligible(
    root: Path,
    group: Group,
    gate: Gate,
    failed: set[str],
    shard: str | None,
    ran: Mapping[str, bool],
    installs: Mapping[str, bool] | None,
) -> bool:
    if group.get("language") not in SUPPORTED_LANGUAGES or shard == "merge":
        return False
    part = gate.get("part")
    if shard == "rest" and part:
        return False
    if shard is not None and shard != "rest":
        if part:
            if part != shard:
                return False
        elif shard != "1":
            return False
    if installs is not None and installs.get(install_key(group)) is False:
        return False
    key = gate_key(group, gate, None)
    if key in failed or ran.get(key) is not False:
        return False
    return supported_runner(root / group["path"], group, gate)


def _head_test_proven(
    root: Path, group: Group, gate: Gate, test_path: str, node: str
) -> bool:
    part = gate.get("part")
    rel = _rel_to(test_path, group["path"])
    if isinstance(part, str) and part.isdecimal():
        shard_file = shard_folder(root, part, group) / "shard-files.txt"
        if not shard_file.is_file():
            return False
        assigned = {
            ln.strip()
            for ln in shard_file.read_text(errors="replace").splitlines()
            if ln.strip()
        }
        if rel not in assigned:
            return False
    report = gate.get("report")
    tests_rel = report.get("tests") if isinstance(report, dict) else None
    if not isinstance(tests_rel, str) or not tests_rel:
        return True
    candidates = [root / group["path"] / tests_rel]
    if isinstance(part, str) and part.isdecimal():
        candidates.insert(0, shard_folder(root, part, group) / tests_rel)
    xml_path = next((p for p in candidates if p.is_file()), None)
    if xml_path is None:
        return True
    try:
        xml_root = junit_root(xml_path)
    except (OSError, ValueError):
        return True
    leaf = node.rsplit("::", 1)[-1]
    base_leaf = leaf.split("[", 1)[0]
    matched = [
        c
        for c in xml_root.findall(".//testcase")
        if (nm := c.get("name") or "") == leaf
        or nm == base_leaf
        or nm.startswith(f"{base_leaf}[")
    ]
    if not matched:
        return False
    return any(
        c.find("failure") is None
        and c.find("error") is None
        and c.find("skipped") is None
        for c in matched
    )


def _targets(
    root: Path,
    point: str,
    groups: list[Group],
    failed_gates: Sequence[str],
    shard: str | None,
    ran: Mapping[str, bool],
    installs: Mapping[str, bool] | None,
) -> list[Target]:
    executed = _all_test_groups(groups)
    if not executed:
        return []
    failed = set(failed_gates)
    eligible = {
        (g["path"], g.get("language"), gt["name"]): (g, gt)
        for g, gt in executed
        if _gate_eligible(root, g, gt, failed, shard, ran, installs)
    }
    if not eligible:
        return []
    candidates = regression_candidates(root, point)
    if not candidates:
        return []
    full_tests = _all_test_groups(_full_groups(root, groups))
    eligible_ids = set(eligible)
    seen: set[tuple[str, str, str, str, str]] = set()
    found: list[Target] = []
    for path, leaf, node, files, fix_sha in candidates:
        owner = _owner_for(path, full_tests, root, node, eligible_ids)
        if owner is None:
            continue
        if owner[0].get("language") == "swift" and any(
            PurePosixPath(f).name == "Podfile.lock" for f in files
        ):
            continue
        active = eligible.get(
            (owner[0]["path"], owner[0].get("language"), owner[1]["name"])
        )
        if active is None or not _head_test_proven(
            root, active[0], active[1], path, node
        ):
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
    return (
        any(p.lower() in TEST_FOLDERS or p.endswith("Tests") for p in path.parts[:-1])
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


def safe_dest(tree_resolved: Path, dst: Path) -> bool:
    current = dst.parent
    while current != tree_resolved and current != current.parent:
        if current.is_symlink():
            return False
        current = current.parent
    try:
        return dst.parent.resolve().is_relative_to(tree_resolved)
    except OSError:
        return False


def overlay_entry(
    root: Path, root_resolved: Path, tree_resolved: Path, rel: str
) -> None:
    """Copy a regular file or remap an in-tree symlink onto `tree_resolved` without escaping it."""
    src = root / rel
    dst = tree_resolved / rel
    if not safe_dest(tree_resolved, dst):
        return
    if src.is_symlink():
        try:
            resolved = src.resolve()
        except OSError:
            return
        if not resolved.is_relative_to(root_resolved):
            return
        mapped = tree_resolved / resolved.relative_to(root_resolved)
        dst.parent.mkdir(parents=True, exist_ok=True)
        if dst.is_symlink() or dst.is_file():
            dst.unlink()
        dst.symlink_to(mapped)
        return
    if not src.is_file():
        return
    try:
        if not src.resolve().is_relative_to(root_resolved):
            return
    except OSError:
        return
    dst.parent.mkdir(parents=True, exist_ok=True)
    if dst.is_symlink():
        dst.unlink()
    shutil.copy2(src, dst)


def _link_dir(src: Path, dst: Path) -> None:
    if src.is_dir() and not dst.exists() and not dst.is_symlink():
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.symlink_to(src)


def _link_node_modules(
    src_dir: Path, dst_dir: Path, root_resolved: Path, tree_resolved: Path
) -> None:
    if not src_dir.is_dir() or dst_dir.exists() or dst_dir.is_symlink():
        return
    dst_dir.mkdir(parents=True, exist_ok=True)
    for entry in src_dir.iterdir():
        target = dst_dir / entry.name
        if entry.is_symlink():
            try:
                resolved = entry.resolve()
            except OSError:
                continue
            if resolved.is_relative_to(root_resolved):
                target.symlink_to(tree_resolved / resolved.relative_to(root_resolved))
            else:
                target.symlink_to(entry)
        elif entry.name.startswith("@") and entry.is_dir():
            _link_node_modules(entry, target, root_resolved, tree_resolved)
        else:
            target.symlink_to(entry)


def _copy_dart_package_config(root: Path, tree: Path, root_pkg: Path) -> None:
    root_resolved, tree_resolved = root.resolve(), tree.resolve()
    current = root_pkg.resolve()
    while True:
        cfg = current / ".dart_tool/package_config.json"
        if cfg.is_file():
            rel = cfg.relative_to(root_resolved).as_posix()
            overlay_entry(root, root_resolved, tree_resolved, rel)
            return
        if current == root_resolved or current == current.parent:
            return
        current = current.parent


def _prepare_flutter_ios(
    root: Path, tree: Path, root_pkg: Path, work_pkg: Path, timeout: float
) -> None:
    if work_pkg.name != "ios":
        return
    if not (
        (root_pkg.parent / "pubspec.yaml").is_file() and (root_pkg / "Flutter").is_dir()
    ):
        return
    _copy_dart_package_config(root, tree, root_pkg.parent)
    cmd = [
        *managed_command(["flutter"], root_pkg.parent),
        "build",
        "ios",
        "--config-only",
        "--no-pub",
        "--simulator",
    ]
    run_in_group(
        cmd,
        cwd=work_pkg.parent,
        env=test_env(),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        timeout=timeout,
        errors="replace",
    )


def _prepare_cocoapods(root_pkg: Path, work_pkg: Path) -> None:
    _link_dir(root_pkg / "Pods", work_pkg / "Pods")
    root_lock, work_lock = root_pkg / "Podfile.lock", work_pkg / "Podfile.lock"
    if (
        root_lock.is_file()
        and work_lock.is_file()
        and root_lock.read_bytes() != work_lock.read_bytes()
    ):
        shutil.copy2(root_lock, work_lock)


def prepare_deps(
    root: Path, tree: Path, group: Group, gate: Gate, timeout: float
) -> None:
    lang = group.get("language")
    pkg = group["path"]
    root_pkg, work_pkg = root / pkg, tree / pkg
    if lang == "javascript":
        root_resolved, tree_resolved = root.resolve(), tree.resolve()
        _, _, resolved_dir, _ = bun_parts(gate["command"], root_pkg)
        for folder in (resolved_dir, root_pkg, root):
            resolved_folder = folder.resolve()
            if not resolved_folder.is_relative_to(root_resolved):
                continue
            rel = resolved_folder.relative_to(root_resolved)
            _link_node_modules(
                resolved_folder / "node_modules",
                tree_resolved / rel / "node_modules",
                root_resolved,
                tree_resolved,
            )
    elif lang == "dart":
        _copy_dart_package_config(root, tree, root_pkg)
    elif lang == "swift" and "xcodebuild" in " ".join(gate["command"]):
        _prepare_cocoapods(root_pkg, work_pkg)
        _prepare_flutter_ios(root, tree, root_pkg, work_pkg, timeout)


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
    """Copy committed branch test inputs, symlinks, and setup files onto the pre-fix tree while keeping fixed files at `pre_fix`."""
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
    overlaid: set[str] = set()
    for index in range(0, len(parts) - 1, 2):
        status, rel = parts[index], parts[index + 1]
        if rel and rel not in all_fixed and (rel in explicit or _is_test_input(rel)):
            _apply_diff_entry(root, root_resolved, tree_resolved, status, rel)
            if status != "D":
                overlaid.add(rel)
    tracked: set[str] = set()
    if explicit:
        ls = _git(
            root, "-c", "core.quotepath=off", "ls-files", "-z", "--", *sorted(explicit)
        )
        if ls.returncode == 0:
            tracked = {p for p in ls.stdout.split("\0") if p}
    for rel in sorted(explicit & tracked):
        if rel not in all_fixed:
            overlay_entry(root, root_resolved, tree_resolved, rel)
            overlaid.add(rel)
    sync_xcode_test_sources(root, tree, overlaid, all_fixed)
    _splice_inline_targets(root, root_resolved, tree_resolved, items)


def _remove_worktree(root: Path, tree: Path) -> None:
    done = _git(root, "worktree", "remove", "--force", str(tree))
    if done.returncode != 0:
        detail = (done.stderr or done.stdout).strip()
        raise RuntimeError(f"git worktree remove failed for {tree}: {detail}")


def _dart_json_verdict(output: str) -> str | None:
    loader_ids: set[int] = set()
    passed = failed = 0
    for event in dart_event_lines(output):
        kind = event.get("type")
        if kind == "testStart" and isinstance(t := event.get("test"), dict):
            if (
                isinstance(tid := t.get("id"), int)
                and t.get("line") is None
                and t.get("root_line") is None
                and not t.get("groupIDs")
                and str(t.get("name") or "").startswith("loading ")
            ):
                loader_ids.add(tid)
        elif kind == "testDone":
            tid = event.get("testID")
            if (
                event.get("hidden")
                or event.get("skipped")
                or (isinstance(tid, int) and tid in loader_ids)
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
    if lang == "javascript":
        return " pass\n" in padded and " 0 pass\n" not in padded
    if lang == "swift":
        return "✔ test " in low or ("test case " in low and " passed" in low)
    return False


def _failed_output(lang: str | None, output: str) -> bool:
    padded = output + "\n"
    low = output.lower()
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
    elif returncode != 0 and _failed_output(lang, output):
        return None
    tail = " ".join(output.strip().splitlines()[-3:])[:200]
    return (
        f"`{item.path}::{item.name}` did not run and fail on the pre-fix tree at "
        f"`{short}` (exit {returncode}): {tail}"
    )


def _judge_junit(
    junit_path: Path, returncode: int, output: str, item: Target
) -> str | None:
    short = item.pre_fix[:12]
    try:
        xml_root = junit_root(junit_path)
    except (OSError, ValueError):
        xml_root = None
    if xml_root is not None:
        cases = xml_root.findall(".//testcase")
        failed = sum(1 for case in cases if case.find("failure") is not None)
        errored = sum(1 for case in cases if case.find("error") is not None)
        skipped = sum(1 for case in cases if case.find("skipped") is not None)
        if failed > 0 and returncode == 1:
            return None
        if (
            len(cases) > 0
            and failed == 0
            and errored == 0
            and skipped == 0
            and returncode == 0
        ):
            return (
                f"`{item.path}::{item.name}` passes on the code before the fix at "
                f"`{short}`; it does not reproduce the bug."
            )
    tail = " ".join(output.strip().splitlines()[-3:])[:200]
    return (
        f"`{item.path}::{item.name}` did not run and fail on the pre-fix tree at "
        f"`{short}` (exit {returncode}): {tail}"
    )


def _run_one_target(root: Path, tree: Path, item: Target, timeout: float) -> str | None:
    built = build_run(
        root, tree, item.group, item.gate, item.path, item.name, item.node
    )
    if built is None:
        return (
            f"`{item.path}::{item.name}` could not build a pre-fix red test command "
            f"at `{item.pre_fix[:12]}`"
        )
    cmd, env, work_cwd = built
    lang = item.group.get("language")
    is_xcode = lang == "swift" and "xcodebuild" in " ".join(cmd)
    bundle = work_cwd / XCODE_RESULT_BUNDLE
    junit_path = tree.resolve().parent / PY_JUNIT_FILE
    if is_xcode and bundle.exists():
        shutil.rmtree(bundle)
    if lang == "python":
        junit_path.unlink(missing_ok=True)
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
    if lang == "python":
        return _judge_junit(junit_path, ran.returncode, ran.stdout or "", item)
    return _judge_outcome(lang, ran.returncode, ran.stdout or "", item)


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
            if (tree / ".gitmodules").is_file():
                from submodules import reuse_submodules

                reuse_submodules(tree, root, git_env(), timeout)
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
            from ship_actions import drop_derived_data

            drop_derived_data(tree)
    return problems


def regression_red_problems(
    root: Path,
    base: str | None,
    groups: list[Group],
    failed_gates: Sequence[str] = (),
    *,
    shard: str | None = None,
    ran: Mapping[str, bool],
    installs: Mapping[str, bool] | None = None,
) -> list[str]:
    """Run each eligible `Regression:` test on its pre-fix tree and return failures for any that pass or fail to run."""
    point = base or judged_point(root)
    if point is None or point == "HEAD":
        return []
    by_env: dict[tuple[str, frozenset[str]], list[Target]] = {}
    for target in _targets(root, point, groups, failed_gates, shard, ran, installs):
        by_env.setdefault((target.pre_fix, target.files), []).append(target)
    if not by_env:
        return []
    timeout = gate_budget(root)
    problems: list[str] = []
    for (pre_fix, _), items in by_env.items():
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
    if shard == "merge":
        return False
    from gate_schedule import PASSED_TESTS

    passed_set = {(g["path"], g.get("language"), gt["name"]) for g, gt in PASSED_TESTS}
    ran = {
        gate_key(g, gt, None): False
        for g, gt in _all_test_groups(groups)
        if (g["path"], g.get("language"), gt["name"]) in passed_set
    }
    return bool(
        regression_red_problems(
            root, base, groups, failed_gates, shard=shard, ran=ran, installs=INSTALLS
        )
    )
