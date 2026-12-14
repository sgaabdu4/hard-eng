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
from regression_shell import (
    ENV_ASSIGN,
    apply_shell_export,
    assign_expanded,
    expand_shell_env,
    expand_shell_value,
    is_shell_wrapper,
    keep_flags,
    shell_quote_arg,
    shell_segments,
    split_env_prefix_full,
)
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
BUN_JUNIT_FILE = ".hard-eng-red-bun.xml"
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


def _render_bun_seg(seg: list[str]) -> str:
    if seg and seg[0] == "export":
        parts = ["export"]
        for tok in seg[1:]:
            if "=" in tok:
                k, _, v = tok.partition("=")
                parts.append(f"{k}={shell_quote_arg(v)}")
            else:
                parts.append(shlex.quote(tok))
        return " ".join(parts)
    parts = []
    leading = True
    for tok in seg:
        if leading and (m := ENV_ASSIGN.match(tok)):
            parts.append(f"{m.group(1)}={shell_quote_arg(m.group(2))}")
        else:
            leading = False
            parts.append(shell_quote_arg(tok))
    return " ".join(parts)


def _bun_invocation(
    cmd: list[str],
    root_pkg: Path,
    env_base: Mapping[str, str],
    exp_root: Path,
    repo_root: Path | None,
) -> tuple[dict[str, str], dict[str, str], set[str], list[str], Path, list[list[str]]]:
    if not is_shell_wrapper(cmd):
        args, resolved = package_script_invocation(cmd, root_pkg, bun_only=True)
        bun_env, unsets, clean = split_env_prefix_full(args)
        return bun_env, bun_env, unsets, clean, resolved, []
    shell_env: dict[str, str] = {}
    exec_cwd = root_pkg
    exp_cwd = exp_root
    exp_res = exp_root.resolve()
    ordered_segs: list[list[str]] = []
    has_cmd_setup = False
    for seg in shell_segments(cmd):
        pref, unsets, tokens = split_env_prefix_full(seg)
        if not tokens:
            assign_expanded(shell_env, pref, exp_cwd, env_base, repo_root)
            ordered_segs.append(seg)
            continue
        if tokens[0] == "export":
            apply_shell_export(shell_env, tokens, exp_cwd, env_base, repo_root)
            ordered_segs.append(seg)
            continue
        if tokens[0] == "cd" and len(tokens) == 2:
            raw_dir = expand_shell_value(
                tokens[1], exp_cwd, {**env_base, **shell_env}, repo_root
            )
            cand = (
                Path(raw_dir) if Path(raw_dir).is_absolute() else exp_cwd / raw_dir
            ).resolve()
            if cand.is_relative_to(exp_res):
                sub = cand.relative_to(exp_res)
                exec_cwd = root_pkg / sub
                exp_cwd = exp_root / sub
            ordered_segs.append(seg)
            continue
        args, resolved = package_script_invocation(tokens, exec_cwd, bun_only=True)
        inv_env, inv_unsets, clean = split_env_prefix_full(args)
        if clean and Path(clean[0]).name == "bun" and "test" in clean[1:]:
            all_unsets = unsets | inv_unsets
            merged = {k: v for k, v in shell_env.items() if k not in all_unsets}
            assign_expanded(merged, pref, exp_cwd, env_base, repo_root)
            merged.update(inv_env)
            inline: dict[str, str] = {}
            assign_expanded(inline, pref, exp_cwd, {**env_base, **shell_env}, repo_root)
            inline.update(inv_env)
            if (
                has_cmd_setup
                and resolved.resolve() != exec_cwd.resolve()
                and resolved.resolve().is_relative_to(exec_cwd.resolve())
            ):
                rel_sub = resolved.resolve().relative_to(exec_cwd.resolve()).as_posix()
                ordered_segs.append(["cd", rel_sub])
            return (
                merged,
                inline if has_cmd_setup else merged,
                all_unsets,
                clean,
                resolved,
                ordered_segs if has_cmd_setup else [],
            )
        has_cmd_setup = True
        ordered_segs.append(seg)
    return {}, {}, set(), [], root_pkg, []


def bun_parts(
    cmd: list[str],
    root_pkg: Path,
    base_env: Mapping[str, str] | None = None,
    *,
    expand_pkg: Path | None = None,
    repo_root: Path | None = None,
) -> tuple[dict[str, str], list[str], Path, list[list[str]]]:
    """Locate the Bun test invocation, resolved directory, env assignments, and setup segments."""
    merged, _, _, clean, resolved, prefix_segs = _bun_invocation(
        cmd, root_pkg, base_env or os.environ, expand_pkg or root_pkg, repo_root
    )
    return merged, clean, resolved, prefix_segs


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
    *,
    exact: str | None = None,
) -> tuple[list[str], dict[str, str], Path] | None:
    """Build a single-test `bun test` command, expanding dynamic env/flag values in the detached tree."""
    from regression_commands import _rel_to, test_env

    env = test_env()
    pkg_rel = root_pkg.resolve().relative_to(root.resolve())
    work_pkg = tree / pkg_rel
    bun_env, tail_env, unsets, args, resolved_dir, prefix_segs = _bun_invocation(
        gate["command"], root_pkg, env, work_pkg, tree
    )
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
    if exact is None:
        exact = _resolve_grouped_title(exec_cwd / js_rel, test_name, JS_GROUPS)
    exp_env = expand_shell_env(bun_env, exec_cwd, env, tree)
    lookup = {**env, **exp_env}
    pre_flags = [
        expand_shell_value(t, exec_cwd, lookup, tree)
        for t in keep_flags(args[1:test_idx], BUN_VALUE_FLAGS, BUN_BARE_FLAGS)
    ]
    post_flags = [
        expand_shell_value(t, exec_cwd, lookup, tree)
        for t in keep_flags(args[test_idx + 1 :], BUN_VALUE_FLAGS, BUN_BARE_FLAGS)
    ]
    bun_file = js_rel if js_rel.startswith(("./", "../", "/")) else f"./{js_rel}"
    bun_junit = str(tree.resolve().parent / BUN_JUNIT_FILE)
    cmd = [
        *managed_command(["bun"], resolved_dir),
        *pre_flags,
        "test",
        *post_flags,
        "--reporter=junit",
        f"--reporter-outfile={bun_junit}",
        bun_file,
        "-t",
        f"^{re.escape(exact)}$",
    ]
    if prefix_segs or any("`" in val or "$(" in val for val in exp_env.values()):
        assigns = " ".join(f"{k}={shell_quote_arg(v)}" for k, v in tail_env.items())
        unset_lead = (
            " ".join(f"-u {shlex.quote(u)}" for u in sorted(unsets)) if unsets else ""
        )
        run_cmd = (
            f"env {unset_lead} {shlex.join(cmd)}" if unset_lead else shlex.join(cmd)
        )
        lead = " && ".join(_render_bun_seg(s) for s in prefix_segs)
        tail = f"{assigns} {run_cmd}".strip()
        script = f"{lead} && {tail}" if lead else tail
        return ["sh", "-c", script], env, (work_pkg if prefix_segs else exec_cwd)
    for var in unsets:
        env.pop(var, None)
    env.update(exp_env)
    return cmd, env, exec_cwd


def _dart_is_browser(file: Path) -> bool:
    if not file.is_file():
        return False
    return any(
        (s := ln.strip()).startswith("@TestOn(") and ("browser" in s or "chrome" in s)
        for ln in file.read_text(errors="replace").splitlines()
    )


def _seg_uses_chrome(seg: list[str]) -> bool:
    for i, tok in enumerate(seg):
        if tok in {"--platform", "-p"} and i + 1 < len(seg) and "chrome" in seg[i + 1]:
            return True
        if tok.startswith(("--platform=", "-p=")) and "chrome" in tok.partition("=")[2]:
            return True
    return False


def _dart_selected_segs(
    segs: list[list[str]], *, mixed: bool, is_browser: bool, has_flutter: bool
) -> list[list[str]]:
    if not mixed:
        return segs
    if is_browser:
        picked = [
            s
            for s in segs
            if _seg_uses_chrome(s) and any(Path(t).name == "dart" for t in s)
        ]
        return picked or segs
    tool = "flutter" if has_flutter else "dart"
    picked = [
        s
        for s in segs
        if any(Path(t).name == tool for t in s) and not _seg_uses_chrome(s)
    ]
    return picked or segs


def dart_command(
    root_pkg: Path,
    work_pkg: Path,
    gate: Gate,
    rel: str,
    test_name: str,
    *,
    tree: Path | None = None,
) -> tuple[list[str], dict[str, str], Path]:
    """Build a single-test `dart test` or `flutter test` command while preserving gate env exports."""
    from regression_commands import test_env

    exact = _resolve_grouped_title(work_pkg / rel, test_name, DART_GROUPS)
    pattern = f"^{re.escape(exact)}$"
    wrapped = is_shell_wrapper(gate["command"])
    segs = shell_segments(gate["command"])
    env = test_env()
    shell_env: dict[str, str] = {}
    exp_segs: list[tuple[list[str], dict[str, str], set[str]]] = []
    for seg in segs:
        pref, unsets, tokens = split_env_prefix_full(seg)
        if not tokens:
            assign_expanded(shell_env, pref, work_pkg, env, tree)
            continue
        if tokens[0] == "export":
            apply_shell_export(shell_env, tokens, work_pkg, env, tree)
            continue
        seg_env = {k: v for k, v in shell_env.items() if k not in unsets}
        assign_expanded(seg_env, pref, work_pkg, env, tree)
        lookup = {**env, **seg_env}
        exp_toks = (
            [expand_shell_value(tok, work_pkg, lookup, tree) for tok in tokens]
            if wrapped
            else tokens
        )
        exp_segs.append((exp_toks, seg_env, unsets))
    test_segs = [
        item
        for item in exp_segs
        if any(Path(t).name in {"dart", "flutter"} for t in item[0])
        and "test" in item[0]
    ] or exp_segs
    has_flutter = any(
        Path(t).name == "flutter" for toks, _, _ in test_segs for t in toks
    )
    has_chrome = any(_seg_uses_chrome(toks) for toks, _, _ in test_segs)
    has_non_chrome = any(not _seg_uses_chrome(toks) for toks, _, _ in test_segs)
    mixed = has_chrome and has_non_chrome
    is_browser = mixed and _dart_is_browser(work_pkg / rel)
    selected = _dart_selected_segs(
        [toks for toks, _, _ in test_segs],
        mixed=mixed,
        is_browser=is_browser,
        has_flutter=has_flutter,
    )
    selected_ids = {id(s) for s in selected}
    for toks, seg_env, unsets in test_segs:
        if id(toks) in selected_ids:
            for var in unsets:
                env.pop(var, None)
            env.update(seg_env)
    flags = DART_SETUP_VALUE | ({"--platform", "-p"} if not mixed else set())
    setup = [tok for seg in selected for tok in keep_flags(seg, flags)]
    if is_browser:
        runner = [*managed_command(["dart"], root_pkg), "test", "--platform=chrome"]
    else:
        runner = (
            [*managed_command(["flutter"], root_pkg), "test", "--no-pub"]
            if has_flutter
            else [*managed_command(["dart"], root_pkg), "test"]
        )
    return [*runner, *setup, "--reporter=json", rel, "--name", pattern], env, work_pkg
