"""Quote-aware POSIX shell splitting, `env` prefix parsing, and variable expansion for pre-fix red checks (#1106)."""

import re
import shlex
from collections.abc import Mapping
from pathlib import Path

GIT_TOPLEVEL_SUBST = re.compile(
    r"(?:\$\(\s*git\s+rev-parse\s+--show-toplevel\s*\)|`\s*git\s+rev-parse\s+--show-toplevel\s*`)"
)
ENV_ASSIGN = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*)=(.*)$")
ENV_OPT_VALUE = frozenset({"-u", "--unset", "-C", "--chdir", "-S", "--split-string"})
ENV_OPT_BARE = frozenset({"-i", "-0", "-v", "--ignore-environment", "--null", "--"})
SHELL_VAR_REF = re.compile(
    r"\$(?:\{([A-Za-z_][A-Za-z0-9_]*)(?:(:-|-(?!})|:\+|\+(?!}))([^}]*))?\}|([A-Za-z_][A-Za-z0-9_]*))"
)
SHELL_NAMES = frozenset({"sh", "bash", "zsh"})
SHELL_DYNAMIC = ("$", "`")


def is_shell_wrapper(cmd: list[str]) -> bool:
    return (
        len(cmd) >= 3 and Path(cmd[0]).name in SHELL_NAMES and cmd[1] in {"-c", "-lc"}
    )


def shell_quote_arg(tok: str) -> str:
    if any(ch in tok for ch in SHELL_DYNAMIC):
        return '"' + tok.replace("\\", "\\\\").replace('"', '\\"') + '"'
    return shlex.quote(tok)


def split_shell_script(script: str) -> list[tuple[str, str]]:
    """Split a POSIX shell script on unquoted `;` or `&&`, returning `(segment, trailing_sep)` pairs."""
    out: list[tuple[str, str]] = []
    i, n, start = 0, len(script), 0
    quote: str | None = None
    while i < n:
        ch = script[i]
        if quote == "'":
            if ch == "'":
                quote = None
            i += 1
            continue
        if quote == '"':
            i += 2 if ch == "\\" and i + 1 < n else 1
            if ch == '"':
                quote = None
            continue
        if ch == "\\" and i + 1 < n:
            i += 2
            continue
        if ch in {"'", '"'}:
            quote = ch
            i += 1
            continue
        if ch in {";", "\n"} or (ch == "&" and i + 1 < n and script[i + 1] == "&"):
            sep_len = 2 if ch == "&" else 1
            seg = script[start:i]
            end_sep = i + sep_len
            ws = {" ", "\t", "\n", "\r"} if ch == "&" else {" ", "\t"}
            while end_sep < n and script[end_sep] in ws:
                end_sep += 1
            out.append((seg, script[i:end_sep]))
            start = i = end_sep
            continue
        i += 1
    out.append((script[start:], ""))
    return out


def shell_segments(cmd: list[str]) -> list[list[str]]:
    if is_shell_wrapper(cmd):
        found: list[list[str]] = []
        for part, _ in split_shell_script(cmd[2]):
            try:
                tokens = shlex.split(part)
            except ValueError:
                continue
            if tokens:
                found.append(tokens)
        return found or [cmd]
    return [cmd]


def _scan_env_opts(tokens: list[str], start: int) -> tuple[int, set[str]]:
    j, unsets = start, set()
    while j < len(tokens):
        tok = tokens[j]
        if tok in ENV_OPT_VALUE:
            if tok in {"-u", "--unset"} and j + 1 < len(tokens):
                unsets.add(tokens[j + 1])
            j += 2
        elif tok in ENV_OPT_BARE or tok.split("=", 1)[0] in ENV_OPT_VALUE:
            if tok.startswith("--unset="):
                unsets.add(tok.partition("=")[2])
            j += 1
        else:
            break
    return j, unsets


def split_env_prefix_full(
    tokens: list[str],
) -> tuple[dict[str, str], set[str], list[str]]:
    assigned: dict[str, str] = {}
    i = 0
    while i < len(tokens) and (match := ENV_ASSIGN.match(tokens[i])):
        assigned[match.group(1)] = match.group(2)
        i += 1
    if i < len(tokens) and Path(tokens[i]).name == "env":
        j, unsets = _scan_env_opts(tokens, i + 1)
        env_vars: dict[str, str] = {}
        while j < len(tokens) and (match := ENV_ASSIGN.match(tokens[j])):
            env_vars[match.group(1)] = match.group(2)
            j += 1
        if (env_vars or j > i + 1) and j < len(tokens):
            assigned.update(env_vars)
            return assigned, unsets, tokens[j:]
    return assigned, set(), tokens[i:]


def split_env_prefix(tokens: list[str]) -> tuple[dict[str, str], list[str]]:
    assigned, _, rest = split_env_prefix_full(tokens)
    return assigned, rest


def _sub_shell_var(
    match: re.Match[str],
    lookup: Mapping[str, str],
    base_cwd: Path,
    repo_root: Path | None,
) -> str:
    braced, op, arg, bare = match.groups()
    name = braced or bare or ""
    if op is None:
        return lookup.get(name, match.group(0))
    val = lookup.get(name)
    is_set = val is not None and (val != "" if op.startswith(":") else True)
    if op in {":-", "-"}:
        return (
            val
            if is_set and val is not None
            else expand_shell_value(arg or "", base_cwd, lookup, repo_root)
        )
    return expand_shell_value(arg or "", base_cwd, lookup, repo_root) if is_set else ""


def expand_shell_value(
    raw: str,
    base_cwd: Path,
    env: Mapping[str, str],
    repo_root: Path | None = None,
) -> str:
    text = raw
    if repo_root is not None and "git" in text and ("$" in text or "`" in text):
        top = str(repo_root.resolve())
        text = GIT_TOPLEVEL_SUBST.sub(lambda _: top, text)
    if "$" not in text:
        return text
    lookup = {**env, "PWD": str(base_cwd.resolve())}
    return SHELL_VAR_REF.sub(
        lambda m: _sub_shell_var(m, lookup, base_cwd, repo_root), text
    )


def expand_shell_env(
    raw_env: Mapping[str, str],
    base_cwd: Path,
    base_env: Mapping[str, str],
    repo_root: Path | None = None,
) -> dict[str, str]:
    merged = dict(base_env)
    expanded: dict[str, str] = {}
    for key, val in raw_env.items():
        val_exp = expand_shell_value(val, base_cwd, merged, repo_root)
        expanded[key] = val_exp
        merged[key] = val_exp
    return expanded


def assign_expanded(
    target: dict[str, str],
    raw_vars: Mapping[str, str],
    cwd: Path,
    base_env: Mapping[str, str],
    repo_root: Path | None = None,
) -> None:
    for key, val in raw_vars.items():
        target[key] = expand_shell_value(val, cwd, {**base_env, **target}, repo_root)


def apply_shell_export(
    shell_env: dict[str, str],
    tokens: list[str],
    exec_cwd: Path,
    env_base: Mapping[str, str],
    repo_root: Path | None = None,
) -> None:
    exports = {m.group(1): m.group(2) for t in tokens[1:] if (m := ENV_ASSIGN.match(t))}
    assign_expanded(shell_env, exports, exec_cwd, env_base, repo_root)


def flag_values(args: list[str], flags: frozenset[str]) -> list[str]:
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


def keep_flags(
    args: list[str],
    value_flags: frozenset[str],
    bare_flags: frozenset[str] = frozenset(),
) -> list[str]:
    kept: list[str] = []
    take = False
    for tok in args:
        if take:
            kept.append(tok)
            take = False
        elif tok in value_flags:
            kept.append(tok)
            take = True
        elif tok.split("=", 1)[0] in value_flags or tok in bare_flags:
            kept.append(tok)
    return kept


def shell_post_setup_guard(guard_str: str) -> str:
    """Emit POSIX shell statements re-sanitizing PYTEST_ADDOPTS and prepending `guard_str` to PYTHONPATH."""
    import sys as _sys

    hooks_dir = str(Path(__file__).resolve().parent)
    py_code = (
        f"import shlex,sys;sys.path.insert(0,{hooks_dir!r});"
        "from regression_commands import pytest_split_args;"
        "print(shlex.join(pytest_split_args(shlex.split(sys.argv[1]))[0]))"
    )
    py_exe = shlex.quote(_sys.executable)
    return (
        f'if [ -n "${{PYTEST_ADDOPTS:-}}" ]; then '
        f'PYTEST_ADDOPTS="$({py_exe} -c {shlex.quote(py_code)} "$PYTEST_ADDOPTS")"; '
        f"export PYTEST_ADDOPTS; fi; "
        f'PYTHONPATH="{guard_str}"${{PYTHONPATH:+":$PYTHONPATH"}}; export PYTHONPATH; '
    )
