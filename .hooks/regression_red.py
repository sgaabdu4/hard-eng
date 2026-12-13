"""Verify that each `Regression:` test fails on the code before the first fix commit (#1106)."""

import os
import re
import shlex
import shutil
import subprocess
import tempfile
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from change_size import judged_point
from gate_config import TEST_FOLDERS, Gate, Group
from gate_times import SETTLED, gate_budget, gate_key
from gitleaks_scan import ROLE_ENVIRONMENT
from plan_order import regression_candidates
from process_group import GIT_ENV_STRIP, run_in_group
from project_setup import package_script_arguments
from tool_setup import command_uv_env, managed_command

SUPPORTED_LANGUAGES = frozenset({"python", "javascript", "dart", "swift"})
BUN_VALUE_FLAGS = frozenset(
    {
        "--preload",
        "--env-file",
        "--tsconfig-override",
        "--conditions",
        "--define",
        "--loader",
        "--config",
        "-c",
        "--timeout",
    }
)
BUN_BARE_FLAGS = frozenset({"--smol", "--prefer-offline"})


@dataclass(frozen=True)
class Target:
    path: str
    name: str
    node: str
    files: frozenset[str]
    pre_fix: str
    group: Group
    gate: Gate


def _git_env() -> dict[str, str]:
    return {k: v for k, v in os.environ.items() if k not in GIT_ENV_STRIP}


def _test_env() -> dict[str, str]:
    return {**_git_env(), **ROLE_ENVIRONMENT.get("tests", {})}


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


def _all_test_groups(groups: list[Group]) -> list[tuple[Group, Gate]]:
    return [
        (group, gate)
        for group in groups
        for gate in group["checks"]
        if gate.get("role") == "tests"
    ]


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


def _gate_eligible(
    root: Path,
    group: Group,
    gate: Gate,
    failed: set[str],
    shard: str | None,
    ran: Mapping[str, bool] | None,
) -> bool:
    if group.get("language") not in SUPPORTED_LANGUAGES:
        return False
    part = gate.get("part")
    if (shard == "rest" and part) or (shard == "1" and part != "1"):
        return False
    key = gate_key(group, gate, None)
    if key in failed:
        return False
    if ran is not None and ran.get(key) is not False:
        return False
    return _supported_runner(root / group["path"], group, gate)


def _supported_runner(root_pkg: Path, group: Group, gate: Gate) -> bool:
    lang = group.get("language")
    cmd = gate["command"]
    if lang == "python":
        return any(Path(tok).name in {"pytest", "py.test"} for tok in cmd)
    if lang == "javascript":
        args = _bun_script_args(cmd, root_pkg)
        return bool(args and Path(args[0]).name == "bun" and "test" in args[1:])
    if lang == "dart":
        return True
    if lang == "swift":
        joined = " ".join(cmd)
        return (
            (root_pkg / "Package.swift").is_file()
            or Path(cmd[0]).name == "swift"
            or ("xcodebuild" in joined and "test" in joined.split())
        )
    return False


def _targets(
    root: Path,
    point: str,
    groups: list[Group],
    failed_gates: Sequence[str],
    shard: str | None,
    ran: Mapping[str, bool] | None,
) -> list[Target]:
    all_tests = _all_test_groups(groups)
    if not all_tests:
        return []
    failed = set(failed_gates)
    seen: set[tuple[str, str, str, str]] = set()
    found: list[Target] = []
    for path, leaf, node, files, fix_sha in regression_candidates(root, point):
        owner = _owner_for(path, all_tests)
        if owner is None or not _gate_eligible(
            root, owner[0], owner[1], failed, shard, ran
        ):
            continue
        pre_fix = _parent_commit(root, fix_sha)
        if pre_fix is None:
            continue
        dedup = (pre_fix, owner[0]["path"], path, node)
        if dedup in seen:
            continue
        seen.add(dedup)
        found.append(Target(path, leaf, node, files, pre_fix, owner[0], owner[1]))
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


def _safe_dest(tree_resolved: Path, dst: Path) -> bool:
    current = dst.parent
    while current != tree_resolved and current != current.parent:
        if current.is_symlink():
            return False
        current = current.parent
    try:
        return dst.parent.resolve().is_relative_to(tree_resolved)
    except OSError:
        return False


def _copy_if_regular(
    root: Path, root_resolved: Path, tree_resolved: Path, rel: str
) -> None:
    src = root / rel
    if src.is_symlink() or not src.is_file():
        return
    try:
        if not src.resolve().is_relative_to(root_resolved):
            return
    except OSError:
        return
    dst = tree_resolved / rel
    if not _safe_dest(tree_resolved, dst):
        return
    dst.parent.mkdir(parents=True, exist_ok=True)
    if dst.is_symlink():
        dst.unlink()
    shutil.copy2(src, dst)


def _overlay_tests(root: Path, tree: Path, pre_fix: str, items: list[Target]) -> None:
    """Copy test inputs from the branch onto the pre-fix tree while keeping all fixed files at `pre_fix`."""
    all_fixed = {f for item in items for f in item.files}
    test_paths = {item.path for item in items}
    root_resolved = root.resolve()
    tree_resolved = tree.resolve()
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
        if not rel or rel in all_fixed:
            continue
        if rel not in test_paths and not _is_test_input(rel):
            continue
        if status == "D":
            dst = tree_resolved / rel
            if _safe_dest(tree_resolved, dst) and (dst.is_symlink() or dst.is_file()):
                dst.unlink()
        else:
            _copy_if_regular(root, root_resolved, tree_resolved, rel)
    for rel in sorted(test_paths):
        if rel not in all_fixed:
            _copy_if_regular(root, root_resolved, tree_resolved, rel)


def _link_dir(src: Path, dst: Path) -> None:
    if src.is_dir() and not dst.exists() and not dst.is_symlink():
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.symlink_to(src)


def _link_node_modules(
    src_dir: Path, dst_dir: Path, root_resolved: Path, tree_resolved: Path
) -> None:
    """Populate `dst_dir` symlinking third-party packages to `src_dir` and local workspace symlinks into `tree`."""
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
                mapped = tree_resolved / resolved.relative_to(root_resolved)
                target.symlink_to(mapped)
            else:
                target.symlink_to(entry)
        elif entry.name.startswith("@") and entry.is_dir():
            _link_node_modules(entry, target, root_resolved, tree_resolved)
        else:
            target.symlink_to(entry)


def _copy_dart_package_config(root: Path, tree: Path, root_pkg: Path) -> None:
    root_resolved = root.resolve()
    current = root_pkg.resolve()
    while True:
        cfg = current / ".dart_tool/package_config.json"
        if cfg.is_file():
            rel = cfg.relative_to(root_resolved)
            dst = tree / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(cfg, dst)
            return
        if current == root_resolved or current == current.parent:
            return
        current = current.parent


def _prepare_deps(root: Path, tree: Path, group: Group) -> None:
    lang = group.get("language")
    pkg = group["path"]
    root_pkg = root / pkg
    work_pkg = tree / pkg
    if lang == "javascript":
        root_resolved, tree_resolved = root.resolve(), tree.resolve()
        _link_node_modules(
            root_pkg / "node_modules",
            work_pkg / "node_modules",
            root_resolved,
            tree_resolved,
        )
        if root_pkg.resolve() != root_resolved:
            _link_node_modules(
                root / "node_modules",
                tree / "node_modules",
                root_resolved,
                tree_resolved,
            )
    elif lang == "dart":
        _copy_dart_package_config(root, tree, root_pkg)
    elif lang == "swift":
        _link_dir(root_pkg / "Pods", work_pkg / "Pods")


def _bun_script_args(cmd: list[str], root_pkg: Path) -> list[str]:
    try:
        return package_script_arguments(cmd, root_pkg, bun_only=True)
    except (OSError, TypeError, ValueError):
        return cmd


def _bun_setup_flags(args: list[str]) -> list[str]:
    kept: list[str] = []
    skip = False
    for tok in args:
        if skip:
            kept.append(tok)
            skip = False
        elif tok in BUN_VALUE_FLAGS:
            kept.append(tok)
            skip = True
        elif tok.split("=", 1)[0] in BUN_VALUE_FLAGS or tok in BUN_BARE_FLAGS:
            kept.append(tok)
    return kept


def _resolve_grouped_title(
    file: Path,
    test_name: str,
    group_calls: tuple[str, ...],
    test_calls: tuple[str, ...],
) -> str:
    """Resolve full space-joined group + test title from `file` when `test_name` omits its enclosing group."""
    if " > " in test_name or " › " in test_name:
        return test_name.replace(" › ", " ").replace(" > ", " ")
    if not file.is_file():
        return test_name
    names = "|".join(re.escape(call) for call in (*group_calls, *test_calls))
    token = re.compile(
        rf"([{{}}])|(?<![\w.$])({names})\s*\(\s*(?:\"([^\"\n]+)\"|'([^'\n]+)'|`([^`\n]+)`)"
    )
    stack: list[tuple[int, str]] = []
    depth = 0
    for match in token.finditer(file.read_text(errors="replace")):
        brace, call = match.group(1), match.group(2)
        title = match.group(3) or match.group(4) or match.group(5) or ""
        if brace == "{":
            depth += 1
        elif brace == "}":
            depth = max(0, depth - 1)
            while stack and depth <= stack[-1][0]:
                stack.pop()
        elif call in group_calls:
            stack.append((depth, title))
        elif title == test_name:
            return " ".join([*(t for _, t in stack), test_name])
    return test_name


def _python_command(
    root: Path, root_pkg: Path, work_pkg: Path, gate: Gate, target: str
) -> tuple[list[str], dict[str, str]] | None:
    cmd = gate["command"]
    indices = [
        i for i, tok in enumerate(cmd) if Path(tok).name in {"pytest", "py.test"}
    ]
    if not indices:
        return None
    idx = indices[-1]
    env = _test_env()
    env.pop("PYTEST_ADDOPTS", None)
    paths = [str(work_pkg / "src")] if (work_pkg / "src").is_dir() else []
    paths.append(str(work_pkg))
    if old := env.get("PYTHONPATH"):
        paths.append(old)
    env["PYTHONPATH"] = os.pathsep.join(paths)
    prefix = managed_command(cmd[: idx + 1], root_pkg)
    env.update(command_uv_env(prefix) or {})
    if prefix and Path(prefix[0]).name == "uv":
        for base in (root_pkg, root):
            if (venv := base / ".venv").is_dir():
                env.setdefault("UV_PROJECT_ENVIRONMENT", str(venv))
                break
    return [*prefix, "-o", "addopts=", "-q", target], env


def _dart_is_browser(file: Path) -> bool:
    if not file.is_file():
        return False
    for line in file.read_text(errors="replace").splitlines():
        stripped = line.strip()
        if stripped.startswith("@TestOn(") and (
            "browser" in stripped or "chrome" in stripped
        ):
            return True
    return False


def _dart_command(
    root_pkg: Path, work_pkg: Path, gate: Gate, rel: str, test_name: str
) -> list[str]:
    exact = _resolve_grouped_title(
        work_pkg / rel, test_name, ("group",), ("test", "testWidgets")
    )
    pattern = f"^{re.escape(exact)}$"
    joined = " ".join(gate["command"])
    if "--platform=chrome" in joined and _dart_is_browser(work_pkg / rel):
        return [
            *managed_command(["dart"], root_pkg),
            "test",
            "--platform=chrome",
            rel,
            "--name",
            pattern,
        ]
    if "flutter" in joined:
        return [
            *managed_command(["flutter"], root_pkg),
            "test",
            "--no-pub",
            rel,
            "--name",
            pattern,
        ]
    return [*managed_command(["dart"], root_pkg), "test", rel, "--name", pattern]


def _swift_declaring_class(file: Path, test_name: str, fallback: str) -> str:
    if not file.is_file():
        return fallback
    current = fallback
    for line in file.read_text(errors="replace").splitlines():
        stripped = line.strip()
        for kw in ("class ", "struct "):
            if kw in stripped:
                after = stripped.partition(kw)[2].strip()
                ident = after.split(":", 1)[0].split("{", 1)[0].split("(", 1)[0].strip()
                if ident.isidentifier():
                    current = ident
        if f"func {test_name}(" in stripped or f"func {test_name} (" in stripped:
            return current
    return fallback


def _strip_xcode_coverage(tokens: list[str]) -> list[str]:
    out: list[str] = []
    skip = False
    for tok in tokens:
        if skip:
            skip = False
        elif tok in {"-enableCodeCoverage", "-resultBundlePath"}:
            skip = True
        else:
            out.append(tok)
    return out


def _swift_command(
    root_pkg: Path, work_pkg: Path, gate: Gate, rel_test: str, test_name: str
) -> list[str] | None:
    cmd = gate["command"]
    joined = " ".join(cmd)
    src = (
        work_pkg / rel_test if (work_pkg / rel_test).is_file() else root_pkg / rel_test
    )
    cls = _swift_declaring_class(src, test_name, PurePosixPath(rel_test).stem)
    if (root_pkg / "Package.swift").is_file() or (
        Path(cmd[0]).name == "swift" and "xcodebuild" not in joined
    ):
        return [
            *managed_command(["swift"], root_pkg),
            "test",
            "--filter",
            f"{cls}/{test_name}",
        ]
    if "xcodebuild" not in joined:
        return None
    target = PurePosixPath(rel_test).parts[0]
    selector = f"-only-testing:{target}/{cls}/{test_name}"
    if cmd[:2] == ["sh", "-c"] and len(cmd) >= 3:
        script = cmd[2]
        for cut in ("; xcrun xcresulttool", "; xcrun xccov"):
            script = script.split(cut, 1)[0]
        script = script.replace("-enableCodeCoverage YES", "").replace(
            "-resultBundlePath coverage/tests.xcresult", ""
        )
        script = re.sub(
            r"\bxcodebuild\b([^;\n]*?)\btest\b",
            lambda m: f"xcodebuild{m.group(1)}test {shlex.quote(selector)}",
            script,
            count=1,
        )
        return [cmd[0], cmd[1], script, *cmd[3:]]
    cleaned = _strip_xcode_coverage(cmd)
    if "test" in cleaned:
        at = cleaned.index("test") + 1
        return [*cleaned[:at], selector, *cleaned[at:]]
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
    root_pkg, work_pkg = root / pkg, tree / pkg
    rel = (
        test_path
        if pkg == "."
        else PurePosixPath(test_path).relative_to(PurePosixPath(pkg)).as_posix()
    )
    lang = group.get("language")
    if lang == "python":
        return _python_command(root, root_pkg, work_pkg, gate, f"{rel}::{node_target}")
    if lang == "javascript":
        args = _bun_script_args(gate["command"], root_pkg)
        if not args or Path(args[0]).name != "bun" or "test" not in args[1:]:
            return None
        test_idx = args.index("test", 1)
        setup = _bun_setup_flags(args[test_idx + 1 :])
        exact = _resolve_grouped_title(
            work_pkg / rel, test_name, ("describe",), ("test", "it")
        )
        cmd = [
            *managed_command(["bun"], root_pkg),
            "test",
            *setup,
            rel,
            "-t",
            f"^{re.escape(exact)}$",
        ]
        return cmd, _test_env()
    if lang == "dart":
        return _dart_command(root_pkg, work_pkg, gate, rel, test_name), _test_env()
    if lang == "swift":
        built = _swift_command(root_pkg, work_pkg, gate, rel, test_name)
        return None if built is None else (built, _test_env())
    return None


def _remove_worktree(root: Path, tree: Path) -> None:
    _git(root, "worktree", "remove", "--force", str(tree))
    if tree.exists():
        shutil.rmtree(tree, ignore_errors=True)


def _passed_output(lang: str | None, output: str) -> bool:
    padded = output + "\n"
    low = output.lower()
    if lang == "python":
        return " passed" in output
    if lang == "javascript":
        return " pass\n" in padded and " 0 pass\n" not in padded
    if lang == "dart":
        return "All tests passed!" in output and "No tests" not in output
    if lang == "swift":
        return "0 tests" not in low and ("executed " in low or "passed" in low)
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
    if lang == "dart":
        return "Some tests failed" in output or "[E]" in output
    if lang == "swift":
        return "failed" in low and ("test " in low or "executed " in low)
    return True


def _judge_outcome(
    lang: str | None, returncode: int, output: str, item: Target
) -> str | None:
    """Return None when the test ran and failed; else the refusal explaining pass or incomplete run."""
    short = item.pre_fix[:12]
    if returncode == 0 and _passed_output(lang, output):
        return (
            f"`{item.path}::{item.name}` passes on the code before the fix at "
            f"`{short}`; it does not reproduce the bug."
        )
    if returncode != 0 and _failed_output(lang, returncode, output):
        return None
    tail = " ".join(output.strip().splitlines()[-3:])[:200]
    return (
        f"`{item.path}::{item.name}` did not run and fail on the pre-fix tree at "
        f"`{short}` (exit {returncode}): {tail}"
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
                        timeout=timeout,
                        errors="replace",
                    )
                except (subprocess.TimeoutExpired, OSError) as error:
                    problem = (
                        f"`{item.path}::{item.name}` did not run and fail on the "
                        f"pre-fix tree at `{pre_fix[:12]}`: {error}"
                    )
                    print(f"FAIL {problem}", flush=True)
                    problems.append(problem)
                    continue
                out = ran.stdout or ""
                if problem := _judge_outcome(
                    item.group.get("language"), ran.returncode, out, item
                ):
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
    ran: Mapping[str, bool] | None = None,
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
    """Full-check/CI entry point called from `process_group.finish_check`, skipping partial runs and one-commit checks."""
    if (
        shard not in {None, "rest", "1"}
        or "HARD_ENG_ONE_COMMIT" in os.environ
        or any(k.endswith("@related") for k in (*failed_gates, *SETTLED))
    ):
        return False
    return bool(
        regression_red_problems(
            root, base, groups, failed_gates, shard=shard, ran=dict(SETTLED)
        )
    )
