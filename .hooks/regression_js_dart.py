"""Bun and Dart/Flutter single-test command and overlay builders for pre-fix Regression red checks (#1106)."""

from __future__ import annotations

import os
import re
import shlex
import tomllib
from collections.abc import Callable, Mapping
from pathlib import Path, PurePosixPath

from gate_config import Gate
from project_setup import package_script_invocation
from test_boundaries import DART_GROUPS, JS_GROUPS, match_test_title
from tool_setup import managed_command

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
DART_FILE_FLAGS = frozenset({"--dart-define-from-file"})
DART_SETUP_VALUE = DART_FILE_FLAGS | {
    "--dart-define",
    "--flavor",
    "--enable-experiment",
    "-D",
}


def _resolve_grouped_title(
    file: Path, test_name: str, group_calls: tuple[str, ...]
) -> str:
    if file.is_file():
        matched = match_test_title(
            file.read_text(errors="replace"),
            test_name,
            is_dart=group_calls == DART_GROUPS,
            require_caps=False,
        )
        if matched is not None:
            return matched
    return test_name.replace(" › ", " ").replace(" > ", " ")


def _bunfig_overlays(
    base_dir: Path,
    root_pkg: Path,
    args: list[str],
    flag_values: Callable[[list[str], frozenset[str]], list[str]],
) -> list[tuple[Path, str]]:
    found: list[tuple[Path, str]] = []
    cfgs = [base_dir / p for p in flag_values(args, frozenset({"--config", "-c"}))]
    cfgs.extend(
        folder / "bunfig.toml" for folder in dict.fromkeys((base_dir, root_pkg))
    )
    for cfg in cfgs:
        if not cfg.is_file():
            continue
        found.append((cfg.parent, cfg.name))
        try:
            data = tomllib.loads(cfg.read_text(errors="replace"))
        except (OSError, tomllib.TOMLDecodeError):
            continue
        tbl = data.get("test")
        preload = tbl.get("preload") if isinstance(tbl, dict) else None
        if isinstance(preload, str) and preload:
            found.append((cfg.parent, preload))
        elif isinstance(preload, list):
            found.extend((cfg.parent, p) for p in preload if isinstance(p, str) and p)
    return found


def bun_parts(
    cmd: list[str],
    root_pkg: Path,
    base_env: Mapping[str, str] | None = None,
) -> tuple[dict[str, str], list[str], Path, list[list[str]]]:
    """Locate the Bun test invocation, resolved directory, env assignments, and setup segments."""
    from regression_commands import (
        _apply_shell_export,
        _assign_expanded,
        _is_shell_wrapper,
        _split_env_prefix,
        shell_segments,
    )

    env_base = base_env or os.environ
    if not _is_shell_wrapper(cmd):
        args, resolved = package_script_invocation(cmd, root_pkg, bun_only=True)
        bun_env, clean = _split_env_prefix(args)
        return bun_env, clean, resolved, []
    shell_env: dict[str, str] = {}
    exec_cwd = root_pkg
    pkg_res = root_pkg.resolve()
    prefix_segs: list[list[str]] = []
    for seg in shell_segments(cmd):
        pref, tokens = _split_env_prefix(seg)
        if not tokens:
            _assign_expanded(shell_env, pref, exec_cwd, env_base)
            continue
        if tokens[0] == "export":
            _apply_shell_export(shell_env, tokens, exec_cwd, env_base)
            continue
        if tokens[0] == "cd" and len(tokens) == 2:
            cand = (exec_cwd / tokens[1]).resolve()
            if cand.is_relative_to(pkg_res):
                exec_cwd = root_pkg / cand.relative_to(pkg_res)
            continue
        args, resolved = package_script_invocation(tokens, exec_cwd, bun_only=True)
        inv_env, clean = _split_env_prefix(args)
        if clean and Path(clean[0]).name == "bun" and "test" in clean[1:]:
            merged = dict(shell_env)
            _assign_expanded(merged, pref, exec_cwd, env_base)
            merged.update(inv_env)
            return merged, clean, resolved, prefix_segs
        prefix_segs.append(seg)
    return {}, [], root_pkg, []


def bun_overlay_entries(
    cmd: list[str],
    root_pkg: Path,
    flag_values: Callable[[list[str], frozenset[str]], list[str]],
    expand_env: Callable[[Mapping[str, str], Path, Mapping[str, str]], dict[str, str]],
    expand_val: Callable[[str, Path, Mapping[str, str]], str],
) -> list[tuple[Path, str]]:
    bun_env, args, base_dir, _ = bun_parts(cmd, root_pkg)
    exp_env = expand_env(bun_env, base_dir, os.environ)
    entries = [
        (base_dir, expand_val(p, base_dir, exp_env))
        for p in flag_values(args, BUN_FILE_FLAGS)
    ]
    entries.extend(_bunfig_overlays(base_dir, root_pkg, args, flag_values))
    return entries


def bun_command(
    root: Path,
    tree: Path,
    root_pkg: Path,
    gate: Gate,
    test_path: str,
    test_name: str,
) -> tuple[list[str], dict[str, str], Path] | None:
    """Build a single-test `bun test` command, expanding dynamic env/flag values in the detached tree."""
    from regression_commands import (
        _expand_shell_env,
        _expand_shell_value,
        _keep_flags,
        _rel_to,
        _shell_quote_arg,
        test_env,
    )

    env = test_env()
    bun_env, args, resolved_dir, prefix_segs = bun_parts(gate["command"], root_pkg, env)
    if not args or Path(args[0]).name != "bun" or "test" not in args[1:]:
        return None
    sub_rel = resolved_dir.resolve().relative_to(root.resolve())
    sub_posix = sub_rel.as_posix()
    if sub_posix != "." and not PurePosixPath(test_path).is_relative_to(
        PurePosixPath(sub_posix)
    ):
        return None
    exec_cwd = tree / sub_rel
    js_rel = _rel_to(test_path, sub_posix)
    test_idx = args.index("test", 1)
    exact = _resolve_grouped_title(exec_cwd / js_rel, test_name, JS_GROUPS)
    exp_env = _expand_shell_env(bun_env, exec_cwd, env)
    lookup = {**env, **exp_env}
    pre_flags = [
        _expand_shell_value(t, exec_cwd, lookup)
        for t in _keep_flags(args[1:test_idx], BUN_VALUE_FLAGS, BUN_BARE_FLAGS)
    ]
    post_flags = [
        _expand_shell_value(t, exec_cwd, lookup)
        for t in _keep_flags(args[test_idx + 1 :], BUN_VALUE_FLAGS, BUN_BARE_FLAGS)
    ]
    cmd = [
        *managed_command(["bun"], resolved_dir),
        *pre_flags,
        "test",
        *post_flags,
        js_rel,
        "-t",
        f"^{re.escape(exact)}$",
    ]
    if prefix_segs or any("`" in val or "$(" in val for val in exp_env.values()):
        assigns = " ".join(f"{k}={_shell_quote_arg(v)}" for k, v in bun_env.items())
        lead = " && ".join(shlex.join(s) for s in prefix_segs)
        tail = f"{assigns} {shlex.join(cmd)}".strip()
        script = f"{lead} && {tail}" if lead else tail
        return ["sh", "-c", script], env, exec_cwd
    env.update(exp_env)
    return cmd, env, exec_cwd


def _dart_is_browser(file: Path) -> bool:
    if not file.is_file():
        return False
    return any(
        (s := ln.strip()).startswith("@TestOn(") and ("browser" in s or "chrome" in s)
        for ln in file.read_text(errors="replace").splitlines()
    )


def dart_command(
    root_pkg: Path, work_pkg: Path, gate: Gate, rel: str, test_name: str
) -> tuple[list[str], dict[str, str], Path]:
    """Build a single-test `dart test` or `flutter test` command while preserving gate env exports."""
    from regression_commands import (
        _apply_shell_export,
        _assign_expanded,
        _keep_flags,
        _split_env_prefix,
        shell_segments,
        test_env,
    )

    exact = _resolve_grouped_title(work_pkg / rel, test_name, DART_GROUPS)
    pattern = f"^{re.escape(exact)}$"
    segs = shell_segments(gate["command"])
    env = test_env()
    shell_env: dict[str, str] = {}
    for seg in segs:
        pref, tokens = _split_env_prefix(seg)
        _assign_expanded(shell_env, pref, work_pkg, env)
        if tokens and tokens[0] == "export":
            _apply_shell_export(shell_env, tokens, work_pkg, env)
    env.update(shell_env)
    joined = " ".join(gate["command"])
    has_flutter = "flutter" in joined
    has_chrome = "--platform=chrome" in joined or "-p chrome" in joined
    mixed = has_chrome and len(segs) > 1
    include_plat = not (mixed and _dart_is_browser(work_pkg / rel)) and not mixed
    flags = DART_SETUP_VALUE | ({"--platform", "-p"} if include_plat else set())
    setup = [tok for seg in segs for tok in _keep_flags(seg, flags)]
    if mixed and _dart_is_browser(work_pkg / rel):
        runner = [*managed_command(["dart"], root_pkg), "test", "--platform=chrome"]
    else:
        runner = (
            [*managed_command(["flutter"], root_pkg), "test", "--no-pub"]
            if has_flutter
            else [*managed_command(["dart"], root_pkg), "test"]
        )
    return [*runner, *setup, "--reporter=json", rel, "--name", pattern], env, work_pkg
