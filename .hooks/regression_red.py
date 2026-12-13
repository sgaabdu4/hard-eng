"""Verify that each `Regression:` test fails on the code before the first fix commit (#1106)."""

import json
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
from gate_config import TEST_FOLDERS, Gate, Group, config_groups, parse_config
from gate_times import gate_budget, gate_key
from gitleaks_scan import ROLE_ENVIRONMENT
from plan_order import regression_candidates
from process_group import GIT_ENV_STRIP, SETTLED, run_in_group
from project_setup import package_script_arguments
from test_boundaries import (
    DART_GROUPS,
    JS_GROUPS,
    extract_test_titles,
    splice_python_tests,
)
from tool_setup import command_uv_env, managed_command

SUPPORTED_LANGUAGES = frozenset({"python", "javascript", "dart", "swift"})
SHELL_SPLIT = re.compile(r"\s*(?:&&|;)\s*")
XCODEBUILD_TEST = re.compile(r"\bxcodebuild\b([^;\n]*?)\btest\b")
XCODE_RESULT_BUNDLE = ".hard-eng-red.xcresult"
BUN_FILE_FLAGS = frozenset(
    {"--preload", "-r", "--env-file", "--tsconfig-override", "--config", "-c"}
)
BUN_VALUE_FLAGS = BUN_FILE_FLAGS | {
    "--conditions",
    "--define",
    "-d",
    "--loader",
    "--timeout",
    "--cwd",
}
BUN_BARE_FLAGS = frozenset(
    {"--smol", "--no-env-file", "--prefer-offline", "--prefer-latest"}
)
PYTEST_DROP_VALUE = frozenset(
    {
        "--cov",
        "--cov-report",
        "--cov-fail-under",
        "--cov-config",
        "-n",
        "--numprocesses",
    }
    | {"--dist", "--junitxml", "--junit-xml", "-k", "-m", "--ignore", "--ignore-glob"}
    | {"--deselect", "--maxfail", "--tb"}
)
PYTEST_DROP_BARE = frozenset(
    {"--cov-branch", "--cov-append", "--no-cov", "--no-cov-on-fail", "-q", "--quiet"}
    | {"-v", "--verbose", "--lf", "--last-failed", "--ff", "--failed-first"}
    | {"--sw", "--stepwise"}
)
PYTEST_KEEP_VALUE = frozenset(
    {"-c", "--config-file", "--rootdir", "-p", "--import-mode", "--confcutdir"}
    | {"--asyncio-mode", "-o", "--override-ini", "--basetemp", "--timeout"}
    | {"--timeout-method", "--pythonpath"}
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


def _full_test_groups(root: Path, groups: list[Group]) -> list[tuple[Group, Gate]]:
    cfg_path = root / "hard-eng.gates.json"
    if cfg_path.is_file():
        cfg = parse_config(cfg_path.read_text(), require_impact_review=False)
        return _all_test_groups(config_groups(cfg))
    return _all_test_groups(groups)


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


def _unwrap_shell(cmd: list[str]) -> list[str]:
    if (
        len(cmd) >= 3
        and Path(cmd[0]).name in {"sh", "bash", "zsh"}
        and cmd[1] in {"-c", "-lc"}
    ):
        head = SHELL_SPLIT.split(cmd[2], maxsplit=1)[0]
        try:
            return shlex.split(head)
        except ValueError:
            return cmd
    return cmd


def _pytest_index(tokens: list[str]) -> int | None:
    indices = [
        i for i, tok in enumerate(tokens) if Path(tok).name in {"pytest", "py.test"}
    ]
    return indices[-1] if indices else None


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
    if (shard == "rest" and part) or (shard == "1" and part != "1"):
        return False
    key = gate_key(group, gate, None)
    if key in failed or ran.get(key) is not False:
        return False
    return _supported_runner(root / group["path"], group, gate)


def _supported_runner(root_pkg: Path, group: Group, gate: Gate) -> bool:
    lang = group.get("language")
    cmd = gate["command"]
    if lang == "python":
        return _pytest_index(_unwrap_shell(cmd)) is not None
    if lang == "javascript":
        args = package_script_arguments(cmd, root_pkg, bun_only=True)
        return bool(args and Path(args[0]).name == "bun" and "test" in args[1:])
    if lang == "dart":
        return True
    if lang == "swift":
        joined = " ".join(cmd)
        tokens = _unwrap_shell(cmd)
        return ("xcodebuild" in joined and "test" in joined.split()) or (
            bool(tokens) and Path(tokens[0]).name == "swift"
        )
    return False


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
    full_tests = _full_test_groups(root, groups)
    by_key = {(g["path"], gt["name"]): (g, gt) for g, gt in executed}
    failed = set(failed_gates)
    seen: set[tuple[str, str, str, str]] = set()
    found: list[Target] = []
    for path, leaf, node, files, fix_sha in regression_candidates(root, point):
        owner = _owner_for(path, full_tests)
        if owner is None:
            continue
        active = by_key.get((owner[0]["path"], owner[1]["name"]))
        if active is None or not _gate_eligible(
            root, active[0], active[1], failed, shard, ran
        ):
            continue
        pre_fix = _parent_commit(root, fix_sha)
        if pre_fix is None:
            continue
        dedup = (pre_fix, active[0]["path"], path, node)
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


def _flag_values(args: list[str], flags: frozenset[str]) -> list[str]:
    values: list[str] = []
    take = False
    for tok in args:
        if take:
            values.append(tok)
            take = False
        elif tok in flags:
            take = True
        elif "=" in tok:
            flag, _, value = tok.partition("=")
            if flag in flags and value:
                values.append(value)
    return values


def _setup_overlay_paths(root: Path, group: Group, gate: Gate) -> set[str]:
    lang = group.get("language")
    pkg = group["path"]
    root_pkg = root / pkg
    raw_paths: list[str] = []
    if lang == "javascript":
        args = package_script_arguments(gate["command"], root_pkg, bun_only=True)
        raw_paths = _flag_values(args, BUN_FILE_FLAGS)
    elif lang == "python":
        tokens = _unwrap_shell(gate["command"])
        if (idx := _pytest_index(tokens)) is not None:
            raw_paths = _flag_values(
                tokens[idx + 1 :], frozenset({"-c", "--config-file"})
            )
    found: set[str] = set()
    root_resolved = root.resolve()
    for raw in raw_paths:
        if raw.startswith("/"):
            continue
        candidate = (root_pkg / raw).resolve()
        if candidate.is_relative_to(root_resolved):
            found.add(candidate.relative_to(root_resolved).as_posix())
    return found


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


def _splice_inline_targets(
    root: Path, root_resolved: Path, tree_resolved: Path, items: list[Target]
) -> None:
    by_path: dict[str, set[str]] = {}
    for item in items:
        if item.path in item.files and item.path.endswith(".py"):
            by_path.setdefault(item.path, set()).add(item.node)
    for rel, nodes in sorted(by_path.items()):
        src = root / rel
        dst = tree_resolved / rel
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
        if not _safe_dest(tree_resolved, dst):
            continue
        spliced = splice_python_tests(
            dst.read_text(errors="replace"), src.read_text(errors="replace"), nodes
        )
        if spliced is not None:
            dst.write_text(spliced)


def _apply_diff_entry(
    root: Path,
    root_resolved: Path,
    tree_resolved: Path,
    status: str,
    rel: str,
) -> None:
    if status == "D":
        dst = tree_resolved / rel
        if _safe_dest(tree_resolved, dst) and (dst.is_symlink() or dst.is_file()):
            dst.unlink()
    else:
        _copy_if_regular(root, root_resolved, tree_resolved, rel)


def _overlay_tests(root: Path, tree: Path, pre_fix: str, items: list[Target]) -> None:
    """Copy branch test inputs and setup files onto the pre-fix tree while keeping fixed files at `pre_fix`."""
    all_fixed = {f for item in items for f in item.files}
    explicit = {item.path for item in items}
    for item in items:
        explicit |= _setup_overlay_paths(root, item.group, item.gate)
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
            _copy_if_regular(root, root_resolved, tree_resolved, rel)
    _splice_inline_targets(root, root_resolved, tree_resolved, items)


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
    root_resolved, tree_resolved = root.resolve(), tree.resolve()
    current = root_pkg.resolve()
    while True:
        cfg = current / ".dart_tool/package_config.json"
        if cfg.is_file():
            rel = cfg.relative_to(root_resolved).as_posix()
            _copy_if_regular(root, root_resolved, tree_resolved, rel)
            return
        if current == root_resolved or current == current.parent:
            return
        current = current.parent


def _prepare_deps(root: Path, tree: Path, group: Group) -> None:
    lang = group.get("language")
    pkg = group["path"]
    root_pkg, work_pkg = root / pkg, tree / pkg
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


def _bun_setup_flags(args: list[str]) -> list[str]:
    kept: list[str] = []
    take = False
    for tok in args:
        if take:
            kept.append(tok)
            take = False
        elif tok in BUN_VALUE_FLAGS:
            kept.append(tok)
            take = True
        elif tok.split("=", 1)[0] in BUN_VALUE_FLAGS or tok in BUN_BARE_FLAGS:
            kept.append(tok)
    return kept


def _pytest_setup_args(args: list[str]) -> list[str]:
    kept: list[str] = []
    mode = ""
    for tok in args:
        if mode == "drop":
            mode = ""
        elif mode == "keep":
            kept.append(tok)
            mode = ""
        elif tok in PYTEST_DROP_VALUE:
            mode = "drop"
        elif tok in PYTEST_KEEP_VALUE:
            kept.append(tok)
            mode = "keep"
        elif tok.startswith("-") and tok not in PYTEST_DROP_BARE:
            head = tok.split("=", 1)[0]
            if not head.startswith("--cov") and head not in PYTEST_DROP_VALUE:
                kept.append(tok)
    return kept


def _resolve_grouped_title(
    file: Path, test_name: str, group_calls: tuple[str, ...]
) -> str:
    """Resolve full space-joined group + test title, matching literal titles before splitting ` > `."""
    if file.is_file():
        titles = extract_test_titles(file.read_text(errors="replace"), group_calls)
        for groups, title in titles:
            if title == test_name:
                return " ".join([*groups, title])
        if " > " in test_name or " › " in test_name:
            parts = tuple(
                p.strip() for p in test_name.replace(" › ", " > ").split(" > ")
            )
            for groups, title in titles:
                if (*groups, title)[-len(parts) :] == parts:
                    return " ".join([*groups, title])
    return test_name.replace(" › ", " ").replace(" > ", " ")


def _ensure_uv_no_sync(prefix: list[str]) -> list[str]:
    if (
        prefix
        and Path(prefix[0]).name == "uv"
        and "run" in prefix
        and "--no-sync" not in prefix
        and "--frozen" not in prefix
    ):
        at = prefix.index("run") + 1
        return [*prefix[:at], "--no-sync", *prefix[at:]]
    return prefix


def _python_command(
    root: Path, root_pkg: Path, work_pkg: Path, gate: Gate, target: str
) -> tuple[list[str], dict[str, str]] | None:
    tokens = _unwrap_shell(gate["command"])
    idx = _pytest_index(tokens)
    if idx is None:
        return None
    env = _test_env()
    env.pop("PYTEST_ADDOPTS", None)
    paths = [str(work_pkg / "src")] if (work_pkg / "src").is_dir() else []
    paths.append(str(work_pkg))
    if old := env.get("PYTHONPATH"):
        paths.append(old)
    env["PYTHONPATH"] = os.pathsep.join(paths)
    prefix = _ensure_uv_no_sync(managed_command(tokens[: idx + 1], root_pkg))
    setup = _pytest_setup_args(tokens[idx + 1 :])
    env.update(command_uv_env(prefix) or {})
    if prefix and Path(prefix[0]).name == "uv":
        for base in (root_pkg, root):
            if (venv := base / ".venv").is_dir():
                env.setdefault("UV_PROJECT_ENVIRONMENT", str(venv))
                break
    return [*prefix, *setup, "-o", "addopts=", "-q", target], env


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
    exact = _resolve_grouped_title(work_pkg / rel, test_name, DART_GROUPS)
    pattern = f"^{re.escape(exact)}$"
    joined = " ".join(gate["command"])
    if "--platform=chrome" in joined and _dart_is_browser(work_pkg / rel):
        return [
            *managed_command(["dart"], root_pkg),
            "test",
            "--platform=chrome",
            "--reporter=json",
            rel,
            "--name",
            pattern,
        ]
    if "flutter" in joined:
        return [
            *managed_command(["flutter"], root_pkg),
            "test",
            "--no-pub",
            "--reporter=json",
            rel,
            "--name",
            pattern,
        ]
    return [
        *managed_command(["dart"], root_pkg),
        "test",
        "--reporter=json",
        rel,
        "--name",
        pattern,
    ]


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


def _xcode_command(cmd: list[str], selector: str) -> list[str] | None:
    bundle_args = ["-resultBundlePath", XCODE_RESULT_BUNDLE]
    if cmd[:2] == ["sh", "-c"] and len(cmd) >= 3:
        script = cmd[2]
        for cut in ("; xcrun xcresulttool", "; xcrun xccov"):
            script = script.split(cut, 1)[0]
        script = script.replace("-enableCodeCoverage YES", "").replace(
            "-resultBundlePath coverage/tests.xcresult", ""
        )
        added = f"-resultBundlePath {XCODE_RESULT_BUNDLE} {shlex.quote(selector)}"
        script = XCODEBUILD_TEST.sub(
            lambda m: f"xcodebuild{m.group(1)}test {added}", script, count=1
        )
        return [cmd[0], cmd[1], script, *cmd[3:]]
    cleaned = _strip_xcode_coverage(cmd)
    if "test" in cleaned:
        at = cleaned.index("test") + 1
        return [*cleaned[:at], *bundle_args, selector, *cleaned[at:]]
    return None


def _swift_command(
    root_pkg: Path, work_pkg: Path, gate: Gate, rel_test: str, test_name: str
) -> list[str] | None:
    cmd = gate["command"]
    joined = " ".join(cmd)
    src = (
        work_pkg / rel_test if (work_pkg / rel_test).is_file() else root_pkg / rel_test
    )
    cls = _swift_declaring_class(src, test_name, PurePosixPath(rel_test).stem)
    if "xcodebuild" in joined:
        target = PurePosixPath(rel_test).parts[0]
        return _xcode_command(cmd, f"-only-testing:{target}/{cls}/{test_name}")
    tokens = _unwrap_shell(cmd)
    if tokens and Path(tokens[0]).name == "swift":
        return [
            *managed_command(["swift"], root_pkg),
            "test",
            "--filter",
            f"{cls}/{test_name}",
        ]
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
        args = package_script_arguments(gate["command"], root_pkg, bun_only=True)
        if not args or Path(args[0]).name != "bun" or "test" not in args[1:]:
            return None
        test_idx = args.index("test", 1)
        pre_setup = _bun_setup_flags(args[1:test_idx])
        post_setup = _bun_setup_flags(args[test_idx + 1 :])
        exact = _resolve_grouped_title(work_pkg / rel, test_name, JS_GROUPS)
        cmd = [
            *managed_command(["bun"], root_pkg),
            *pre_setup,
            "test",
            *post_setup,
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
    done = _git(root, "worktree", "remove", "--force", str(tree))
    if done.returncode != 0:
        detail = (done.stderr or done.stdout).strip()
        raise RuntimeError(f"git worktree remove failed for {tree}: {detail}")


def _json_events(output: str) -> list[dict[str, object]]:
    events: list[dict[str, object]] = []
    for line in output.splitlines():
        if not line.startswith("{"):
            continue
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(event, dict):
            events.append(event)
    return events


def _dart_json_verdict(output: str) -> str | None:
    names: dict[int, str] = {}
    passed = failed = 0
    for event in _json_events(output):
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
        return "executed 0 tests" not in low and (
            ("test case " in low and " passed" in low)
            or "✔ test " in low
            or "executed " in low
        )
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
        return (
            ("test case " in low and " failed" in low)
            or "✘ test " in low
            or (
                "executed " in low
                and "0 failures" not in low
                and "executed 0 tests" not in low
            )
        )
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
    built = single_test_command(
        root, tree, item.group, item.gate, item.path, item.name, item.node
    )
    if built is None:
        return None
    cmd, env = built
    work_pkg = tree / item.group["path"]
    is_xcode = item.group.get("language") == "swift" and "xcodebuild" in " ".join(cmd)
    bundle = work_pkg / XCODE_RESULT_BUNDLE
    if is_xcode and bundle.exists():
        shutil.rmtree(bundle)
    try:
        ran = run_in_group(
            cmd,
            cwd=work_pkg,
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
            cwd=work_pkg,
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
            prepared: set[str] = set()
            for item in items:
                if item.group["path"] not in prepared:
                    _prepare_deps(root, tree, item.group)
                    prepared.add(item.group["path"])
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
