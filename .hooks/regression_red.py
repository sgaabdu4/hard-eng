"""Verify that each `Regression:` test fails on the code before the first fix commit (#1106)."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from functools import partial
from pathlib import Path, PurePosixPath

import run_recap
from change_size import judged_point
from gate_config import TEST_FOLDERS, Gate, Group
from gate_times import gate_budget, gate_key
from plan_order import RegressionCandidate
from process_group import INSTALLS, STOPPED, install_key, run_in_group
from project_files import KEPT, is_ci_env
from py_test_splice import splice_python_tests
from regression_commands import (
    PY_JUNIT_FILE,
    _python_shell_contexts,
    _uv_exec_dir,
    build_run,
    git_env,
    pytest_split_args,
    setup_overlay_paths,
    supported_runner,
    test_env,
)
from regression_js_dart import BUN_JUNIT_FILE, _resolve_grouped_title, bun_parts
from regression_reports import (
    copied_files,
    judge_junit,
    judge_outcome,
    judge_xcode_summary,
    resolve_head_node,
)
from regression_shell import expand_shell_value as _expand_shell_value
from regression_shell import shell_segments
from regression_swift import (
    XCODE_RESULT_BUNDLE,
    prepare_swiftpm,
    swift_package_rel,
    sync_xcode_test_sources,
    xcode_pbx_paths,
)
from test_boundaries import JS_GROUPS
from tool_setup import managed_command

SUPPORTED_LANGUAGES = frozenset({"python", "javascript", "dart", "swift"})
JS_SUFFIXES = frozenset({".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts", ".cts"})
NARROW_FLAGS = (
    "--without-dependents",
    "--related-tests",
    "--only-language",
    "--skip-language",
)


@dataclass(frozen=True)
class Target:
    path: str
    name: str
    node: str
    files: frozenset[str]
    pre_fix: str
    group: Group
    gate: Gate
    fix_sha: str = ""


def regression_candidates(root: Path, point: str) -> list[RegressionCandidate]:
    """Return cached Regression candidates populated by `order_problem` or `branch_cache.load_full`."""
    cache = KEPT.get("references", {})
    cached = cache.get(("regression_targets", str(root), point))
    if isinstance(cached, list):
        return [item for item in cached if isinstance(item, RegressionCandidate)]
    return []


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


def _gate_positional_paths(root: Path, group: Group, gate: Gate) -> list[PurePosixPath]:
    if group.get("language") != "python":
        return []
    pkg_dir = root / group["path"]
    pkg = PurePosixPath(group["path"])
    root_res = root.resolve()
    paths: list[PurePosixPath] = []
    for shell_env, _, exec_cwd, tokens, idx, _, _ in _python_shell_contexts(
        gate["command"], pkg_dir, os.environ, repo_root=root
    ):
        lookup = {**os.environ, **shell_env}
        eff_cwd = _uv_exec_dir(tokens[: idx + 1], exec_cwd, lookup, root)
        raw_paths = pytest_split_args(tokens[idx + 1 :], eff_cwd)[1]
        if not raw_paths:
            return []
        for raw in raw_paths:
            exp = _expand_shell_value(raw, eff_cwd, lookup, root)
            cand = (Path(exp) if Path(exp).is_absolute() else eff_cwd / exp).resolve()
            if cand.is_relative_to(root_res):
                paths.append(PurePosixPath(cand.relative_to(root_res).as_posix()))
                continue
            paths.append(PurePosixPath(exp) if pkg == PurePosixPath(".") else pkg / exp)
    return paths


def _bun_gate_sub(root: Path, group: Group, gate: Gate) -> PurePosixPath | None:
    if group.get("language") != "javascript":
        return None
    _, args, resolved_dir, _ = bun_parts(gate["command"], root / group["path"])
    if not args:
        return None
    root_res = root.resolve()
    res_dir = resolved_dir.resolve()
    if res_dir.is_relative_to(root_res):
        return PurePosixPath(res_dir.relative_to(root_res).as_posix())
    return None


def _gate_path_score(root: Path, group: Group, gate: Gate, rel: PurePosixPath) -> int:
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
    best = -1
    for target in pos_paths:
        if rel == target or rel.is_relative_to(target):
            best = max(best, 2 + len(target.parts))
    return best


def _ranked_owners(
    test_path: str, test_groups: list[tuple[Group, Gate]], root: Path
) -> list[tuple[Group, Gate]]:
    rel = PurePosixPath(test_path)
    wanted_lang = _test_language(test_path)
    scored: list[tuple[tuple[int, int], int, Group, Gate]] = []
    for idx, (group, gate) in enumerate(test_groups):
        if wanted_lang is not None and group.get("language") != wanted_lang:
            continue
        pkg = PurePosixPath(group["path"])
        depth = 0 if pkg == PurePosixPath(".") else len(pkg.parts)
        if depth != 0 and not rel.is_relative_to(pkg):
            continue
        p_score = _gate_path_score(root, group, gate, rel)
        if p_score < 0:
            continue
        scored.append(((depth, p_score), -idx, group, gate))
    scored.sort(key=lambda item: (item[0], item[1]), reverse=True)
    return [(g, gt) for _, _, g, gt in scored]


def _gate_block(
    root: Path,
    group: Group,
    gate: Gate,
    failed: set[str],
    installs: Mapping[str, bool] | None,
) -> str | None:
    if group.get("language") not in SUPPORTED_LANGUAGES:
        return "language"
    if installs is not None and installs.get(install_key(group)) is False:
        return "install"
    if gate_key(group, gate, None) in failed:
        return "gate"
    return None if supported_runner(root / group["path"], group, gate) else "runner"


def _pick_owner(
    root: Path,
    owners: list[tuple[Group, Gate]],
    path: str,
    node: str,
    since: float | None,
) -> tuple[Group, Gate, str] | None:
    for og, ogt in owners:
        resolved = resolve_head_node(root, og, ogt, path, node, since=since)
        if resolved is not None:
            return og, ogt, resolved
    return None


def _targets(
    root: Path,
    point: str,
    groups: list[Group],
    failed_gates: Sequence[str],
    shard: str | None,
    installs: Mapping[str, bool] | None,
    *,
    candidates: Sequence[RegressionCandidate] | None = None,
    since: float | None = None,
    tally: run_recap.Tally | None = None,
) -> list[Target]:
    cands = (
        list(candidates)
        if candidates is not None
        else regression_candidates(root, point)
    )
    if not cands:
        return []
    tally = tally or run_recap.Tally()
    executed = _all_test_groups(groups)
    failed = set(failed_gates)
    blocks = [_gate_block(root, g, gt, failed, installs) for g, gt in executed]
    eligible = [pair for pair, why in zip(executed, blocks, strict=True) if not why]
    seen: set[tuple[str, str, str, str, str]] = set()
    found: list[Target] = []
    for cand in cands:
        path, leaf, node, files, fix_sha = cand
        owners = _ranked_owners(path, eligible, root)
        if (
            owners
            and owners[0][0].get("language") == "swift"
            and any(
                PurePosixPath(f).name in {"Podfile.lock", "Package.resolved"}
                for f in files
            )
        ):
            tally.owe(run_recap.SWIFT_LOCK, cand)
            continue
        if (
            not owners
            or (chosen := _pick_owner(root, owners, path, node, since)) is None
        ):
            _no_owner(root, cand, (executed, blocks, owners), shard, tally)
            continue
        if (pre_fix := _parent_commit(root, fix_sha)) is None:
            tally.owe(run_recap.no_parent(fix_sha), cand)
            continue
        dedup = (
            pre_fix,
            chosen[0]["path"],
            chosen[0].get("language") or "",
            path,
            chosen[2],
        )
        if dedup in seen:
            continue
        seen.add(dedup)
        found.append(
            Target(path, leaf, chosen[2], files, pre_fix, chosen[0], chosen[1], fix_sha)
        )
    tally.ran = len(found)
    return found


def _no_owner(
    root: Path,
    cand: RegressionCandidate,
    gates: tuple[list[tuple[Group, Gate]], list[str | None], list[tuple[Group, Gate]]],
    shard: str | None,
    tally: run_recap.Tally,
) -> None:
    executed, blocks, owners = gates
    if not executed:
        tally.owe(run_recap.no_gate(), cand)
    elif not (ranked := _ranked_owners(cand.path, executed, root)):
        tally.owe(run_recap.NO_OWNER, cand)
    elif not (why := blocks[executed.index(ranked[0])]):
        tally.missing(root, owners, cand, shard)
    elif not tally.other_job(root, ranked[0], cand, shard):
        tally.owe(run_recap.blocked(why, *ranked[0]), cand)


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


def _blob_at(root: Path, sha: str, rel: str) -> str | None:
    if not sha:
        return None
    done = _git(root, "show", f"{sha}:{rel}")
    return done.stdout if done.returncode == 0 else None


def _splice_inline_targets(
    root: Path, root_resolved: Path, tree_resolved: Path, items: list[Target]
) -> None:
    by_path: dict[str, set[str]] = {}
    shas_by_path: dict[str, set[str]] = {}
    for item in items:
        if item.path in item.files and item.path.endswith(".py"):
            by_path.setdefault(item.path, set()).add(item.node)
            if item.fix_sha:
                shas_by_path.setdefault(item.path, set()).add(item.fix_sha)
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
        fix_shas = sorted(shas_by_path.get(rel, ()))
        fix_source = _blob_at(root, fix_shas[0], rel) if len(fix_shas) == 1 else None
        spliced = splice_python_tests(
            dst.read_text(errors="replace"),
            src.read_text(errors="replace"),
            nodes,
            fix_source=fix_source,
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


def _tree_copy(root: Path, tree: Path) -> Callable[[str], None]:
    return partial(overlay_entry, root, root.resolve(), tree.resolve())


def _prepare_flutter_ios(
    root: Path, tree: Path, root_pkg: Path, work_pkg: Path, timeout: float
) -> None:
    if work_pkg.name != "ios":
        return
    if not (
        (root_pkg.parent / "pubspec.yaml").is_file() and (root_pkg / "Flutter").is_dir()
    ):
        return
    from regression_dart_tree import copy_package_config

    copy_package_config(
        root, root_pkg.parent, _tree_copy(root, tree), ("package_config.json",)
    )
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
    root: Path,
    tree: Path,
    group: Group,
    gate: Gate,
    timeout: float,
    copies: tuple[list[str], list[str]] | None = None,
    deferred: list[str] | None = None,
) -> str | None:
    """Give the pre-fix tree what the test run needs from the checkout; return why it cannot be made. `copies` gets each copied output, then each one that may hold fixed code; `deferred` gets each Dart file that waits for a test that needs it."""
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
        from regression_dart_tree import copy_package_config, prepare_generated

        copy = _tree_copy(root, tree)
        copy_package_config(root, root_pkg, copy)
        return prepare_generated(
            root,
            tree,
            pkg,
            timeout,
            copy,
            ([], []) if copies is None else copies,
            [] if deferred is None else deferred,
        )
    elif lang == "swift":
        if "xcodebuild" in " ".join(gate["command"]):
            _prepare_cocoapods(root_pkg, work_pkg)
            _prepare_flutter_ios(root, tree, root_pkg, work_pkg, timeout)
        else:
            prepare_swiftpm(
                root_pkg,
                work_pkg,
                swift_package_rel(
                    gate, shell_segments, root_pkg=root_pkg, repo_root=root
                ),
            )
    return None


def _apply_diff_entry(
    root: Path, root_resolved: Path, tree_resolved: Path, status: str, rel: str
) -> None:
    if status == "D":
        dst = tree_resolved / rel
        if safe_dest(tree_resolved, dst) and (dst.is_symlink() or dst.is_file()):
            dst.unlink()
    else:
        overlay_entry(root, root_resolved, tree_resolved, rel)


def _sync_xcode_for_items(
    root: Path, tree: Path, overlaid: set[str], all_fixed: set[str], items: list[Target]
) -> None:
    xcode_pbxs: set[Path] = set()
    for item in items:
        if item.group.get("language") == "swift" and "xcodebuild" in " ".join(
            item.gate["command"]
        ):
            xcode_pbxs.update(
                xcode_pbx_paths(
                    tree / item.group["path"],
                    item.gate,
                    shell_segments,
                    repo_root=tree,
                )
            )
    if xcode_pbxs:
        sync_xcode_test_sources(root, tree, overlaid, all_fixed, xcode_pbxs)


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
    _sync_xcode_for_items(root, tree, overlaid, all_fixed, items)
    _splice_inline_targets(root, root_resolved, tree_resolved, items)


def _remove_worktree(root: Path, tree: Path) -> None:
    done = _git(root, "worktree", "remove", "--force", str(tree))
    if done.returncode != 0:
        detail = (done.stderr or done.stdout).strip()
        raise RuntimeError(f"git worktree remove failed for {tree}: {detail}")


def _run_one_target(
    root: Path,
    tree: Path,
    item: Target,
    timeout: float,
    copies: tuple[Sequence[str], Sequence[str]] = ((), ()),
) -> str | None:
    lang = item.group.get("language")
    exact = (
        _resolve_grouped_title(tree / item.path, item.name, JS_GROUPS)
        if lang == "javascript"
        else None
    )
    built = build_run(
        root, tree, item.group, item.gate, item.path, item.name, item.node, exact=exact
    )
    if built is None:
        return (
            f"`{item.path}::{item.name}` could not build a pre-fix red test command "
            f"at `{item.pre_fix[:12]}`"
        )
    cmd, env, work_cwd = built
    is_xcode = lang == "swift" and "xcodebuild" in " ".join(cmd)
    bundle = tree.resolve().parent / XCODE_RESULT_BUNDLE
    junit_path = tree.resolve().parent / (
        BUN_JUNIT_FILE if lang == "javascript" else PY_JUNIT_FILE
    )
    if is_xcode and bundle.exists():
        shutil.rmtree(bundle)
    if lang in {"python", "javascript"}:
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
        launch = lang == "dart" and isinstance(error, OSError)
        verb = "could not start" if launch else "did not run and fail"
        return (
            f"`{item.path}::{item.name}` {verb} on the "
            f"pre-fix tree at `{item.pre_fix[:12]}`: {error}"
            f"{copied_files(copies[0]) if launch else ''}"
        )
    if is_xcode:
        if not bundle.exists():
            return judge_xcode_summary("", item.path, item.name, item.pre_fix)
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
        return judge_xcode_summary(
            summary.stdout or "", item.path, item.name, item.pre_fix
        )
    if lang == "python":
        return judge_junit(
            junit_path,
            ran.returncode,
            ran.stdout or "",
            item.path,
            item.name,
            item.pre_fix,
        )
    if lang == "javascript":
        return judge_junit(
            junit_path,
            ran.returncode,
            ran.stdout or "",
            item.path,
            item.name,
            item.pre_fix,
            lang="javascript",
            exact=exact,
        )
    return judge_outcome(
        lang,
        ran.returncode,
        ran.stdout or "",
        item.path,
        item.name,
        item.pre_fix,
        copies[1],
    )


def _prep_key(root: Path, group: Group, gate: Gate) -> tuple[str, str | None, str]:
    lang = group.get("language")
    pkg = group["path"]
    if lang == "javascript":
        _, _, resolved_dir, _ = bun_parts(gate["command"], root / pkg)
        return (pkg, lang, str(resolved_dir.resolve()))
    if lang == "swift" and "xcodebuild" not in " ".join(gate["command"]):
        return (
            pkg,
            lang,
            swift_package_rel(gate, shell_segments, root_pkg=root / pkg, repo_root=root)
            or "",
        )
    return (pkg, lang, "")


def _lockfile_failed(groups: list[Group], failed: set[str]) -> bool:
    return any(
        gate_key(g, gt, None) in failed
        for g in groups
        for gt in g["checks"]
        if gt.get("role") == "lockfiles"
    )


def _start_after_build(
    root: Path,
    tree: Path,
    item: Target,
    timeout: float,
    kept: tuple[tuple[list[str], list[str]], list[str]],
) -> str | None:
    """Start the test; when it cannot start for a Dart file that waits for a build, run that build once for the tree, copy what it leaves missing and start the test again."""
    copies, deferred = kept
    problem = _run_one_target(root, tree, item, timeout, copies)
    pkg = item.group["path"]
    if not (problem and deferred and "could not start on the pre-fix tree" in problem):
        return problem
    from regression_dart_tree import build_deferred, named

    if not named(problem, pkg, deferred):
        return problem
    waiting = deferred.copy()
    deferred.clear()
    failed = build_deferred(
        root, tree, pkg, waiting, timeout, copies, _tree_copy(root, tree)
    )
    if failed:
        files = ", ".join(f"`{rel}`" for rel in waiting)
        return f"{problem} The build that would make or copy {files} failed: {failed}"
    return _run_one_target(root, tree, item, timeout, copies)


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
            prepared: dict[tuple[str, str | None, str], str | None] = {}
            copies: dict[tuple[str, str | None, str], tuple[list[str], list[str]]] = {}
            deferred: dict[tuple[str, str | None, str], list[str]] = {}
            for item in items:
                dep_key = _prep_key(root, item.group, item.gate)
                if dep_key not in prepared:
                    copies[dep_key] = ([], [])
                    deferred[dep_key] = []
                    prepared[dep_key] = prepare_deps(
                        root,
                        tree,
                        item.group,
                        item.gate,
                        timeout,
                        copies[dep_key],
                        deferred[dep_key],
                    )
                if (cause := prepared[dep_key]) is not None:
                    problem = (
                        f"`{item.path}::{item.name}` could not start on the "
                        f"pre-fix tree at `{pre_fix[:12]}`: {cause}"
                    )
                else:
                    problem = _start_after_build(
                        root,
                        tree,
                        item,
                        timeout,
                        (copies[dep_key], deferred[dep_key]),
                    )
                if problem:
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
    installs: Mapping[str, bool] | None = None,
    candidates: Sequence[RegressionCandidate] | None = None,
    since: float | None = None,
    tally: run_recap.Tally | None = None,
) -> list[str]:
    """Run each eligible `Regression:` test on its pre-fix tree and return failures for any that pass or fail to run."""
    point = base or judged_point(root)
    if point is None or point == "HEAD":
        return []
    by_env: dict[tuple[str, frozenset[str]], list[Target]] = {}
    for target in _targets(
        root,
        point,
        groups,
        failed_gates,
        shard,
        installs,
        candidates=candidates,
        since=since,
        tally=tally,
    ):
        by_env.setdefault((target.pre_fix, target.files), []).append(target)
    if not by_env:
        return []
    timeout = gate_budget(root)
    problems: list[str] = []
    for (pre_fix, _), items in by_env.items():
        problems += _run_group(root, pre_fix, items, timeout)
    return problems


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
