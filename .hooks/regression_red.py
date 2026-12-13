"""Verify that each `Regression:` test fails on the code before the first fix commit (#1106)."""

import os
import re
import shlex
import shutil
import subprocess
import tempfile
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from change_size import judged_point
from gate_config import Gate, Group, changed_files, nonproduction_source
from plan_order import (
    Branch,
    _judged,
    _ordered_paths,
    _test_line,
    first,
    first_change,
    read_history,
)
from plans import CHECKBOX_REST, plan_sections
from process_group import GIT_ENV_STRIP, run_in_group
from tool_setup import command_uv_env, managed_command

DEFAULT_TIMEOUT = 120.0


@dataclass(frozen=True)
class Target:
    plan: str
    path: str
    name: str
    node: str
    files: frozenset[str]
    pre_fix: str
    group: Group
    gate: Gate


def _git_env() -> dict[str, str]:
    return {k: v for k, v in os.environ.items() if k not in GIT_ENV_STRIP}


def _git(root: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", *args],
        cwd=root,
        env=_git_env(),
        capture_output=True,
        text=True,
        errors="replace",
        check=False,
    )


def _parent_commit(root: Path, sha: str) -> str | None:
    done = _git(root, "rev-parse", "--verify", f"{sha}^")
    return done.stdout.strip() if done.returncode == 0 else None


def _node_targets(root: Path, plan: str) -> dict[tuple[str, str], str]:
    """Map `(path, leaf_name)` to the full raw target after `path::` on `Regression:` rows."""
    try:
        sections = plan_sections((root / plan).read_text(), allow_placeholders=True)
    except (OSError, ValueError, KeyError):
        return {}
    found: dict[tuple[str, str], str] = {}
    for rest in CHECKBOX_REST.findall(sections.get("Acceptance + steps", "")):
        if not rest.strip().startswith("Regression:"):
            continue
        for token in rest.split("`")[1::2]:
            if "::" not in token:
                continue
            path, _, raw_node = token.partition("::")
            leaf = raw_node.rsplit("::", 1)[-1].split("[", 1)[0]
            found[(path, leaf)] = raw_node
    return found


def _passing_test_groups(
    groups: list[Group], failed_gates: Sequence[str]
) -> list[tuple[Group, Gate]]:
    failed = set(failed_gates)
    found: list[tuple[Group, Gate]] = []
    for group in groups:
        for gate in group["checks"]:
            if gate.get("role") != "tests":
                continue
            key = f"{group['path']}/{gate['name']}"
            if key not in failed and f"{key}@related" not in failed:
                found.append((group, gate))
    return found


def _owner_for(
    test_path: str, test_groups: list[tuple[Group, Gate]]
) -> tuple[Group, Gate] | None:
    rel = PurePosixPath(test_path)
    best: tuple[int, Group, Gate] | None = None
    for group, gate in test_groups:
        pkg = PurePosixPath(group["path"])
        depth = 0 if pkg == PurePosixPath(".") else len(pkg.parts)
        if (depth == 0 or rel.is_relative_to(pkg)) and (
            best is None or depth > best[0]
        ):
            best = (depth, group, gate)
    return None if best is None else (best[1], best[2])


def _targets(
    root: Path, point: str, test_groups: list[tuple[Group, Gate]]
) -> list[Target]:
    changed = changed_files(root, point) or set()
    _, fixes, _ = _judged(root, changed)
    valid = {plan: entry for plan, entry in fixes.items() if entry[0] and not entry[1]}
    if not valid:
        return []
    branch = Branch(root, point, read_history(root, point, _ordered_paths(valid)))
    found: list[Target] = []
    for plan, (rows, _) in valid.items():
        nodes = _node_targets(root, plan)
        added = {
            test: first(branch.commits, test[0], _test_line(test[1]))
            for test, _ in rows
        }
        for test, files in rows:
            path, name = test
            here = {
                idx
                for (where, _), idx in added.items()
                if where == path and idx is not None
            }
            added_at = added[test]
            fixed = first_change(branch.commits, path, files, here)
            if (
                fixed is None
                or added_at is None
                or added_at >= fixed
                or branch.before_update(fixed)
            ):
                continue
            owner = _owner_for(path, test_groups)
            pre_fix = (
                None
                if owner is None
                else _parent_commit(root, branch.commits[fixed].sha)
            )
            if owner is None or pre_fix is None:
                continue
            found.append(
                Target(
                    plan,
                    path,
                    name,
                    nodes.get(test, name),
                    files,
                    pre_fix,
                    owner[0],
                    owner[1],
                )
            )
    return found


def _is_fixed(rel: str, fixed: set[str]) -> bool:
    return rel in fixed or any(f.endswith("/") and rel.startswith(f) for f in fixed)


def _copy_if_regular(root: Path, root_resolved: Path, tree: Path, rel: str) -> None:
    src = root / rel
    if src.is_symlink() or not src.is_file():
        return
    try:
        if not src.resolve().is_relative_to(root_resolved):
            return
    except OSError:
        return
    dst = tree / rel
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst)


def _overlay_tests(root: Path, tree: Path, pre_fix: str, items: list[Target]) -> None:
    """Copy test files from the branch onto the pre-fix tree while keeping all fixed files at `pre_fix`."""
    all_fixed = {f for item in items for f in item.files}
    test_paths = {item.path for item in items}
    root_resolved = root.resolve()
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
    parts = done.stdout.split("\0") if done.returncode == 0 else []
    for index in range(0, len(parts) - 1, 2):
        status, rel = parts[index], parts[index + 1]
        if not rel or _is_fixed(rel, all_fixed):
            continue
        if rel not in test_paths and not nonproduction_source(Path(rel)):
            continue
        if status == "D":
            (tree / rel).unlink(missing_ok=True)
        else:
            _copy_if_regular(root, root_resolved, tree, rel)
    for rel in sorted(test_paths):
        if not _is_fixed(rel, all_fixed):
            _copy_if_regular(root, root_resolved, tree, rel)


def _link_dir(src: Path, dst: Path) -> None:
    if src.is_dir() and not dst.exists() and not dst.is_symlink():
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.symlink_to(src)


def _prepare_deps(root: Path, tree: Path, group: Group) -> None:
    lang = group.get("language")
    pkg = group["path"]
    root_pkg = root / pkg
    work_pkg = tree / pkg
    if lang == "javascript":
        _link_dir(root_pkg / "node_modules", work_pkg / "node_modules")
        if root_pkg != root:
            _link_dir(root / "node_modules", tree / "node_modules")
    elif lang == "dart":
        cfg = root_pkg / ".dart_tool/package_config.json"
        if cfg.is_file():
            dst = work_pkg / ".dart_tool/package_config.json"
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(cfg, dst)
    elif lang == "swift":
        _link_dir(root_pkg / "Pods", work_pkg / "Pods")


def _python_command(
    root: Path, root_pkg: Path, work_pkg: Path, gate: Gate, target: str
) -> tuple[list[str], dict[str, str]] | None:
    cmd = gate["command"]
    if "pytest" not in cmd:
        return None
    env = _git_env()
    env.pop("PYTEST_ADDOPTS", None)
    paths = [str(work_pkg / "src")] if (work_pkg / "src").is_dir() else []
    paths.append(str(work_pkg))
    if old := env.get("PYTHONPATH"):
        paths.append(old)
    env["PYTHONPATH"] = os.pathsep.join(paths)
    flags = ["-o", "addopts=", "-p", "no:cacheprovider", "-q", target]
    for base in (root_pkg, root):
        for rel_py in (".venv/bin/python", ".venv/Scripts/python.exe"):
            if (venv_py := base / rel_py).is_file():
                return [str(venv_py), "-m", "pytest", *flags], env
    idx = len(cmd) - 1 - cmd[::-1].index("pytest")
    prefix = managed_command(cmd[: idx + 1], root_pkg)
    if uv_env := command_uv_env(prefix):
        env.update(uv_env)
    return [*prefix, *flags], env


def _swift_command(
    root_pkg: Path, gate: Gate, rel_test: str, test_name: str
) -> list[str] | None:
    cmd = gate["command"]
    joined = " ".join(cmd)
    stem = PurePosixPath(rel_test).stem
    if (root_pkg / "Package.swift").is_file() or (
        Path(cmd[0]).name == "swift" and "xcodebuild" not in joined
    ):
        return [
            *managed_command(["swift"], root_pkg),
            "test",
            "--filter",
            f"{stem}/{test_name}",
        ]
    if "xcodebuild test" not in joined:
        return None
    target = PurePosixPath(rel_test).parts[0]
    selector = f"-only-testing:{target}/{stem}/{test_name}"
    if cmd[:2] == ["sh", "-c"] and len(cmd) >= 3:
        updated = cmd[2].replace(
            "xcodebuild test", f"xcodebuild test {shlex.quote(selector)}", 1
        )
        return [cmd[0], cmd[1], updated, *cmd[3:]]
    if "test" in cmd:
        at = cmd.index("test") + 1
        return [*cmd[:at], selector, *cmd[at:]]
    return None


def single_test_command(
    root: Path,
    tree: Path,
    group: Group,
    gate: Gate,
    test_path: str,
    test_name: str,
    node_target: str,
) -> tuple[list[str], dict[str, str]] | None:
    """Build the single-test runner command and env for pytest, Bun, Flutter/Dart, or Swift."""
    pkg = group["path"]
    root_pkg = root / pkg
    work_pkg = tree / pkg
    rel = (
        test_path
        if pkg == "."
        else PurePosixPath(test_path).relative_to(PurePosixPath(pkg)).as_posix()
    )
    lang = group.get("language")
    if lang == "python":
        return _python_command(root, root_pkg, work_pkg, gate, f"{rel}::{node_target}")
    if lang == "javascript":
        if not any(Path(tok).name == "bun" for tok in gate["command"]):
            return None
        normalized = test_name.replace(" › ", " ").replace(" > ", " ")
        cmd = [
            *managed_command(["bun"], root_pkg),
            "test",
            rel,
            "-t",
            f"{re.escape(normalized)}$",
        ]
        return cmd, _git_env()
    if lang == "dart":
        if "flutter" in " ".join(gate["command"]):
            cmd = [
                *managed_command(["flutter"], root_pkg),
                "test",
                "--no-pub",
                rel,
                "--plain-name",
                test_name,
            ]
        else:
            cmd = [
                *managed_command(["dart"], root_pkg),
                "test",
                rel,
                "--plain-name",
                test_name,
            ]
        return cmd, _git_env()
    if lang == "swift":
        built = _swift_command(root_pkg, gate, rel, test_name)
        return None if built is None else (built, _git_env())
    return None


def _remove_worktree(root: Path, tree: Path) -> None:
    _git(root, "worktree", "remove", "--force", str(tree))
    if tree.exists():
        shutil.rmtree(tree, ignore_errors=True)
        _git(root, "worktree", "prune")


def _run_group(root: Path, pre_fix: str, items: list[Target]) -> list[str]:
    problems: list[str] = []
    with tempfile.TemporaryDirectory(prefix="hard-eng-red-") as tmp:
        tree = Path(tmp) / "tree"
        added = _git(root, "worktree", "add", "--detach", "--quiet", str(tree), pre_fix)
        if added.returncode != 0:
            return []
        try:
            _overlay_tests(root, tree, pre_fix, items)
            prepared: set[str] = set()
            for item in items:
                if item.group["path"] not in prepared:
                    _prepare_deps(root, tree, item.group)
                    prepared.add(item.group["path"])
                built = single_test_command(
                    root, tree, item.group, item.gate, item.path, item.name, item.node
                )
                if built is None:
                    continue
                cmd, env = built
                try:
                    ran = run_in_group(
                        cmd,
                        cwd=tree / item.group["path"],
                        env=env,
                        stdout=subprocess.PIPE,
                        stderr=subprocess.STDOUT,
                        timeout=DEFAULT_TIMEOUT,
                    )
                except (subprocess.TimeoutExpired, OSError):
                    continue
                if ran.returncode == 0:
                    problem = (
                        f"`{item.path}::{item.name}` passes on the code before the "
                        f"fix at `{pre_fix[:12]}`; it does not reproduce the bug."
                    )
                    print(f"FAIL {problem}", flush=True)
                    problems.append(problem)
                elif item.group.get("language") == "python" and ran.returncode == 5:
                    problem = (
                        f"`{item.path}::{item.name}` matched no test on the pre-fix "
                        f"tree at `{pre_fix[:12]}`; check the test path and name."
                    )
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
) -> list[str]:
    """Run each eligible `Regression:` test on its pre-fix tree and return failures for any that pass."""
    point = base or judged_point(root)
    if point is None or point == "HEAD":
        return []
    test_groups = _passing_test_groups(groups, failed_gates)
    if not test_groups:
        return []
    by_commit: dict[str, list[Target]] = {}
    for target in _targets(root, point, test_groups):
        by_commit.setdefault(target.pre_fix, []).append(target)
    problems: list[str] = []
    for pre_fix, items in by_commit.items():
        problems += _run_group(root, pre_fix, items)
    return problems
