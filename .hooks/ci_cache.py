"""Report workflow cache settings and enforce CI mise token configuration."""

import json
import re
import sys
from collections import deque
from collections.abc import Mapping
from pathlib import Path, PurePosixPath

VARIABLE_OR_SELF_HOSTED_CONDITION = re.compile(r"vars\.|self-hosted")

TOOL_DIRECTORIES = (
    "MISE_DATA_DIR",
    "MISE_CACHE_DIR",
    "MISE_STATE_DIR",
    "BUN_INSTALL_CACHE_DIR",
)


UNKEPT_DIRECTORY = re.compile(
    rf"\b({'|'.join(TOOL_DIRECTORIES)})(?:=|: *)"
    r"[^\n]*(?:RUNNER_TEMP|runner\.temp)"
)
BROWSER_CACHE = "ms-playwright"

MISE_TOKEN_HEADER = (
    "CI mise token: Each workflow `run:` step that invokes `mise` must set "
    "GITHUB_TOKEN, MISE_GITHUB_TOKEN or MISE_GITHUB_CREDENTIAL_COMMAND "
    "(in workflow, job or step `env:`, or inline) so runners do not hit "
    "GitHub's anonymous API rate limit."
)
MISE_TOKEN_VARS = frozenset(
    {"GITHUB_TOKEN", "MISE_GITHUB_TOKEN", "MISE_GITHUB_CREDENTIAL_COMMAND"}
)
MISE_SUBCOMMANDS = frozenset(
    {
        "install",
        "i",
        "exec",
        "x",
        "use",
        "u",
        "upgrade",
        "up",
        "env",
        "run",
        "r",
        "ls-remote",
        "latest",
        "outdated",
        "plugins",
        "plugin",
        "registry",
        "self-update",
        "sync",
        "tool",
        "trust",
        "reshim",
    }
)
MISE_FLAGS_WITH_VALUE = frozenset(
    {"-C", "--cd", "-E", "--env", "--profile", "-j", "--jobs"}
)
SHELL_OPERATORS = frozenset({"&&", "||", ";", "|", "&", "(", ")"})
SHELL_KEYWORDS = frozenset({"if", "then", "elif", "else", "do", "fi", "!", "{"})
LAUNCHER_VALUE_FLAGS = frozenset({"-p", "--package", "-u", "--unset", "-C", "--cwd"})
HEREDOC_DELIM_STOPS = frozenset({" ", "\t", ";", "&", "|", "(", ")", "<", ">", "#"})
ENV_ASSIGN = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*=")
MISE_ARRAY_ASSIGN = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*)=\([^)]*\bmise\b[^)]*\)$")
GITHUB_ENV_MISE_TOKEN = re.compile(
    r"\b(GITHUB_TOKEN|MISE_GITHUB_TOKEN|MISE_GITHUB_CREDENTIAL_COMMAND)=([^\s\"';&|]+)"
)
PLAYWRIGHT_INSTALL_WITH_DEPS = re.compile(
    r"\bplaywright\s+install\b[^\n]*--with-deps\b"
    r"|--with-deps\b[^\n]*\bplaywright\s+install\b"
)
PLAYWRIGHT_SHELL_GUARD = re.compile(
    r"\bcache[-_]?hit\b"
    r"|\[\s*!?\s*-[defxs]\b"
    r"|\btest\s+!?\s*-[defxs]\b"
    r"|\bif\b[^\n]*(?:ms-playwright|PLAYWRIGHT_BROWSERS_PATH|chromium|firefox|webkit|cache[-_]?hit|-[defxsz]\b)"
    r"|\|\|\s*[^\n]*\bplaywright\s+install\b",
    re.IGNORECASE,
)


def tool_directory_messages(relative: str, text: str) -> list[str]:
    """One message for the lines that set a tool directory from the runner temp folder, ignoring the runner's own value."""
    found = [
        (str(number), match[1])
        for number, line in enumerate(text.splitlines(), 1)
        if (match := UNKEPT_DIRECTORY.search(line)) and f"${{{match[1]}:-" not in line
    ]
    if not found:
        return []
    names = list(dict.fromkeys(name for _, name in found))
    step = "; ".join(
        f'echo "{name}=${{{name}:-$RUNNER_TEMP/hard-eng-tools/...}}"' for name in names
    )
    # shellcheck, which actionlint runs, refuses one redirect for each line (SC2129).
    step = step if len(names) == 1 else f"{{ {step}; }}"
    sets, lines = ("sets", "that line") if len(found) == 1 else ("set", "those lines")
    message = (
        f"CI tool directories: {relative}:{','.join(number for number, _ in found)} "
        f"{sets} {', '.join(names)} from the runner temp folder, so a runner that "
        "exports its own value is ignored and every run downloads the tools again. "
        f'Replace {lines} with a step whose `run: |` block holds {step} >> "$GITHUB_ENV"; '
        "then remove an `env:` key that has no lines left; "
        "a job env mapping cannot read the runner's value."
    )
    return [message]


def _is_playwright_cache_step(step: dict[str, object]) -> bool:
    uses = str(step.get("uses", ""))
    if not uses.startswith(("actions/cache@", "actions/cache/restore@")):
        return False
    raw_with = step.get("with")
    path = str(raw_with.get("path", "")) if isinstance(raw_with, dict) else ""
    return BROWSER_CACHE in path or "PLAYWRIGHT_BROWSERS_PATH" in path


def browser_cache_messages(relative: str, text: str) -> list[str]:
    """Playwright cache steps whose default folder is missing when the runner sets its own browser path."""
    import yaml

    if "PLAYWRIGHT_BROWSERS_PATH" in text:
        return []
    try:
        jobs = yaml.safe_load(text).get("jobs")
    except (yaml.YAMLError, AttributeError):
        return []
    messages = []
    for job_name, job in (jobs if isinstance(jobs, dict) else {}).items():
        if not isinstance(job, dict) or not VARIABLE_OR_SELF_HOSTED_CONDITION.search(
            json.dumps(job.get("runs-on"))
        ):
            continue
        for step in job.get("steps") or []:
            if not isinstance(step, dict):
                continue
            path = str((step.get("with") or {}).get("path", ""))
            if (
                str(step.get("uses", "")).startswith("actions/cache@")
                and BROWSER_CACHE in path
            ):
                messages.append(
                    f"CI browser cache: {relative} job {job_name} caches {path.strip()}, "
                    "which does not exist when the runner sets PLAYWRIGHT_BROWSERS_PATH, so "
                    "the cache is never saved. Add a step before it with echo "
                    '"PLAYWRIGHT_BROWSERS_PATH=${PLAYWRIGHT_BROWSERS_PATH:-$HOME/.cache/'
                    'ms-playwright}" >> "$GITHUB_ENV" and cache ${{ env.PLAYWRIGHT_BROWSERS_PATH }}.'
                )
    return messages


def _non_comment_lines(script: str) -> list[str]:
    return [
        stripped
        for raw in script.splitlines()
        if (stripped := raw.strip()) and not stripped.startswith("#")
    ]


def _playwright_step_guarded(
    step: dict[str, object], cache_ids: set[str], active_text: str
) -> bool:
    condition = str(step.get("if", ""))
    if "cache-hit" in condition.lower():
        return True
    if any(f"steps.{cache_id}.outputs" in condition for cache_id in cache_ids):
        return True
    return bool(PLAYWRIGHT_SHELL_GUARD.search(active_text))


def _job_playwright_install_messages(
    relative: str, job_name: object, job: dict[str, object]
) -> list[str]:
    steps = job.get("steps")
    if not isinstance(steps, list):
        return []
    cache_steps = [
        step
        for step in steps
        if isinstance(step, dict) and _is_playwright_cache_step(step)
    ]
    if not cache_steps:
        return []
    cache_ids = {str(step["id"]) for step in cache_steps if step.get("id")}
    messages: list[str] = []
    for step in steps:
        if not isinstance(step, dict) or not isinstance(step.get("run"), str):
            continue
        active = "\n".join(_non_comment_lines(step["run"]))
        if not PLAYWRIGHT_INSTALL_WITH_DEPS.search(active):
            continue
        if _playwright_step_guarded(step, cache_ids, active):
            continue
        messages.append(
            f"CI Playwright install: {relative} job {job_name} runs `playwright install --with-deps` "
            "unconditionally alongside a Playwright browser cache step, so every run repeats OS "
            "package installation even on a cache hit. Key the cache by Playwright version and "
            "browser set, guard `playwright install --with-deps` on "
            "`steps.<cache-id>.outputs.cache-hit != 'true'`, or separate `playwright install-deps` "
            "(omitting `--with-deps` when system libraries are already baked into the runner image)."
        )
    return messages


def playwright_install_messages(relative: str, text: str) -> list[str]:
    """Warn when a job caches Playwright browsers yet runs `playwright install --with-deps` unconditionally."""
    import yaml

    lowered = text.lower()
    if "playwright" not in lowered or "cache" not in lowered:
        return []
    try:
        loaded = yaml.safe_load(text)
    except yaml.YAMLError:
        return []
    jobs = loaded.get("jobs") if isinstance(loaded, dict) else None
    if not isinstance(jobs, dict):
        return []
    return [
        message
        for job_name, job in jobs.items()
        if isinstance(job, dict)
        for message in _job_playwright_install_messages(relative, job_name, job)
    ]


def _has_line_continuation(line: str) -> bool:
    stripped = line.lstrip()
    if not stripped or stripped.startswith("#") or not line.endswith("\\"):
        return False
    return (len(line) - len(line.rstrip("\\"))) % 2 == 1


def _read_heredoc_delimiter(line: str, index: int) -> tuple[str, int]:
    delim: list[str] = []
    while index < len(line) and line[index] not in HEREDOC_DELIM_STOPS:
        char = line[index]
        if char in {"'", '"'}:
            index = _consume_quoted(line, index, char, delim)
            continue
        if char == "\\" and index + 1 < len(line):
            delim.append(line[index + 1])
            index += 2
            continue
        delim.append(char)
        index += 1
    return "".join(delim), index


def _find_heredocs(line: str) -> list[tuple[str, bool]]:
    found: list[tuple[str, bool]] = []
    index = 0
    word_open = False
    while index < len(line):
        char = line[index]
        if char in {"'", '"'}:
            index = _consume_quoted(line, index, char, [])
            word_open = True
            continue
        if char == "\\" and index + 1 < len(line):
            index += 2
            word_open = True
            continue
        if char == "#" and not word_open:
            break
        if (
            char == "<"
            and line[index : index + 2] == "<<"
            and line[index : index + 3] != "<<<"
        ):
            pos = index + 2
            strip_tabs = pos < len(line) and line[pos] == "-"
            pos += int(strip_tabs)
            while pos < len(line) and line[pos] in {" ", "\t"}:
                pos += 1
            delim, index = _read_heredoc_delimiter(line, pos)
            if delim:
                found.append((delim, strip_tabs))
            word_open = False
            continue
        word_open = not char.isspace()
        index += 1
    return found


def _logical_shell_lines(script: str) -> list[tuple[int, str]]:
    """Join backslash line continuations and skip heredoc bodies and comment lines."""
    raw_lines = script.splitlines()
    logical_lines: list[tuple[int, str]] = []
    pending_heredocs: deque[tuple[str, bool]] = deque()
    index = 0
    while index < len(raw_lines):
        if pending_heredocs:
            delim, strip_tabs = pending_heredocs[0]
            candidate = (
                raw_lines[index].lstrip("\t") if strip_tabs else raw_lines[index]
            )
            if candidate == delim:
                pending_heredocs.popleft()
            index += 1
            continue
        start = index
        parts = [raw_lines[index]]
        while _has_line_continuation(parts[-1]) and index + 1 < len(raw_lines):
            parts[-1] = parts[-1][:-1]
            index += 1
            parts.append(raw_lines[index])
        joined = "".join(parts)
        stripped = joined.strip()
        if stripped and not stripped.startswith("#"):
            pending_heredocs.extend(_find_heredocs(joined))
            logical_lines.append((start, stripped))
        index += 1
    return logical_lines


def _flush_word(word: list[str], segment: list[str]) -> None:
    if word:
        segment.append("".join(word))
        word.clear()


def _consume_quoted(line: str, index: int, quote: str, word: list[str]) -> int:
    index += 1
    while index < len(line):
        char = line[index]
        if char == "\\" and quote == '"' and index + 1 < len(line):
            word.append(line[index + 1])
            index += 2
            continue
        if char == quote:
            return index + 1
        word.append(char)
        index += 1
    return index


def _split_shell_segments(line: str) -> list[list[str]]:
    segments: list[list[str]] = []
    segment: list[str] = []
    word: list[str] = []
    index = 0
    while index < len(line):
        char = line[index]
        if char in {"'", '"'}:
            index = _consume_quoted(line, index, char, word)
            continue
        if char == "\\" and index + 1 < len(line):
            word.append(line[index + 1])
            index += 2
            continue
        if char == "#" and not word:
            break
        if char.isspace() or char in SHELL_OPERATORS:
            _flush_word(word, segment)
            if char in SHELL_OPERATORS and segment:
                segments.append(segment)
                segment = []
        else:
            word.append(char)
        index += 1
    _flush_word(word, segment)
    if segment:
        segments.append(segment)
    return segments


def _skip_flags(tokens: list[str], index: int) -> int:
    while index < len(tokens) and tokens[index].startswith("-"):
        flag = tokens[index]
        index += 2 if flag in LAUNCHER_VALUE_FLAGS else 1
    return index


def _skip_launcher_prefix(tokens: list[str]) -> list[str]:
    index = 0
    while index < len(tokens):
        word = tokens[index]
        if word in SHELL_KEYWORDS or ENV_ASSIGN.match(word):
            index += 1
            continue
        base = PurePosixPath(word).name
        if base in {"env", "command", "exec", "time", "sudo", "nohup", "bunx", "npx"}:
            index = _skip_flags(tokens, index + 1)
            continue
        if index + 1 < len(tokens) and (base, tokens[index + 1]) in {
            ("bun", "x"),
            ("pnpm", "dlx"),
        }:
            index = _skip_flags(tokens, index + 2)
            continue
        break
    return tokens[index:]


def _is_mise_head(word: str, mise_vars: set[str]) -> bool:
    if PurePosixPath(word).name == "mise":
        return True
    return any(
        word in {f"${var}", f"${{{var}}}", f"${{{var}[@]}}"} for var in mise_vars
    )


def _segment_inline_token(segment: list[str]) -> bool:
    index = 0
    while index < len(segment):
        word = segment[index]
        if word in SHELL_KEYWORDS:
            index += 1
            continue
        if ENV_ASSIGN.match(word):
            var, val = word.split("=", 1)
            if var in MISE_TOKEN_VARS and val.strip() != "":
                return True
            index += 1
            continue
        if PurePosixPath(word).name == "env":
            index = _skip_flags(segment, index + 1)
            continue
        break
    return False


def _segment_invokes_mise(segment: list[str], mise_vars: set[str]) -> bool:
    args = _skip_launcher_prefix(segment)
    if not args:
        return False
    if PurePosixPath(args[0]).name in {"sh", "bash"} and "-c" in args[1:]:
        pos = args.index("-c")
        if pos + 1 < len(args):
            return _first_unauthenticated_mise(args[pos + 1], False) is not None
    if not _is_mise_head(args[0], mise_vars):
        return False
    index = 1
    while index < len(args) and args[index].startswith("-"):
        flag = args[index]
        index += 2 if flag in MISE_FLAGS_WITH_VALUE else 1
    return index < len(args) and args[index] in MISE_SUBCOMMANDS


def _record_token_assignment(
    var: str,
    val: str,
    assigned_vars: set[str],
    exported_vars: set[str],
    *,
    export: bool,
) -> None:
    if var not in MISE_TOKEN_VARS:
        return
    if val.strip() != "":
        assigned_vars.add(var)
        if export:
            exported_vars.add(var)
    else:
        assigned_vars.discard(var)
        exported_vars.discard(var)


def _apply_export_segment(
    args: list[str], assigned_vars: set[str], exported_vars: set[str]
) -> None:
    for arg in args:
        if arg.startswith("-"):
            continue
        if "=" in arg:
            var, val = arg.split("=", 1)
            _record_token_assignment(
                var, val, assigned_vars, exported_vars, export=True
            )
        elif arg in assigned_vars:
            exported_vars.add(arg)


def _update_shell_token_state(
    segment: list[str],
    assigned_vars: set[str],
    exported_vars: set[str],
    allexport: bool,
) -> tuple[bool, bool]:
    """Track export/unset/set -a state; returns `(handled_as_state_only, new_allexport)`."""
    if segment[0] == "set":
        if "-a" in segment[1:] or segment[1:3] == ["-o", "allexport"]:
            return True, True
        if "+a" in segment[1:] or segment[1:3] == ["+o", "allexport"]:
            return True, False
        return True, allexport
    if segment[0] == "unset":
        assigned_vars.difference_update(segment[1:])
        exported_vars.difference_update(segment[1:])
        return True, allexport
    if segment[0] == "export":
        _apply_export_segment(segment[1:], assigned_vars, exported_vars)
        return True, allexport
    if all(ENV_ASSIGN.match(word) for word in segment):
        for word in segment:
            var, val = word.split("=", 1)
            _record_token_assignment(
                var, val, assigned_vars, exported_vars, export=allexport
            )
        return True, allexport
    return False, allexport


def _first_unauthenticated_mise(
    script: str, base_has_token: bool
) -> tuple[int, str] | None:
    if base_has_token:
        return None
    mise_vars: set[str] = set()
    assigned_vars: set[str] = set()
    exported_vars: set[str] = set()
    allexport = False
    for offset, logical in _logical_shell_lines(script):
        if match := MISE_ARRAY_ASSIGN.match(logical):
            mise_vars.add(match[1])
            continue
        for segment in _split_shell_segments(logical):
            handled, allexport = _update_shell_token_state(
                segment, assigned_vars, exported_vars, allexport
            )
            if handled:
                continue
            if _segment_invokes_mise(segment, mise_vars) and not (
                exported_vars or _segment_inline_token(segment)
            ):
                return offset, logical
    return None


def _merged_env(*mappings: object) -> dict[str, object]:
    merged: dict[str, object] = {}
    for mapping in mappings:
        if isinstance(mapping, Mapping):
            for key, value in mapping.items():
                if isinstance(key, str):
                    merged[key] = value
    return merged


def _env_has_mise_token(env: Mapping[str, object]) -> bool:
    return any(
        (value := env.get(name)) is not None and str(value).strip() != ""
        for name in MISE_TOKEN_VARS
    )


def _step_condition(step: dict[str, object]) -> str | None:
    raw = step.get("if")
    if raw is None:
        return None
    text = str(raw).strip()
    return text or None


def _script_github_env_tokens(script: str) -> set[str]:
    lines = [logical for _, logical in _logical_shell_lines(script)]
    if not any("GITHUB_ENV" in line for line in lines):
        return set()
    return {
        match[1]
        for line in lines
        for match in GITHUB_ENV_MISE_TOKEN.finditer(line)
        if match[2].strip() != ""
    }


def _step_line_number(text: str, needle: str, fallback: str) -> int:
    for target in (needle, fallback):
        if target and (pos := text.find(target)) >= 0:
            return text.count("\n", 0, pos) + 1
    return 1


def _job_mise_token_hits(
    name: str,
    text: str,
    job_name: object,
    job: dict[str, object],
    workflow_env: object,
) -> list[str]:
    steps = job.get("steps")
    if not isinstance(steps, list):
        return []
    hits: list[str] = []
    github_env_vars: dict[str, set[str | None]] = {}
    for index, step in enumerate(steps, 1):
        if not isinstance(step, dict) or not isinstance(step.get("run"), str):
            continue
        run_text = step["run"]
        cond = _step_condition(step)
        inherited_github_env = {
            var: "<github_env>"
            for var, conds in github_env_vars.items()
            if None in conds or (cond is not None and cond in conds)
        }
        merged = _merged_env(
            workflow_env, job.get("env"), inherited_github_env, step.get("env")
        )
        if found := _first_unauthenticated_mise(run_text, _env_has_mise_token(merged)):
            offset, hit_line = found
            raw_lines = run_text.splitlines()
            raw_hit = raw_lines[offset].strip() if offset < len(raw_lines) else hit_line
            first_line = next(iter(_non_comment_lines(run_text)), "")
            line_no = _step_line_number(text, raw_hit, first_line)
            label = step.get("name") or f"#{index}"
            hits.append(
                f"{name}:{line_no} job {job_name} step {label!r} invokes mise "
                "without GITHUB_TOKEN, MISE_GITHUB_TOKEN or MISE_GITHUB_CREDENTIAL_COMMAND"
            )
        for exported_var in _script_github_env_tokens(run_text):
            github_env_vars.setdefault(exported_var, set()).add(cond)
    return hits


def mise_token_hits(name: str, text: str) -> list[str]:
    """Refuse workflow `run:` steps invoking `mise` without a GitHub token mise reads."""
    if "mise" not in text:
        return []
    try:
        import yaml
    except ImportError:
        return []
    try:
        data = yaml.safe_load(text)
    except yaml.YAMLError:
        return []
    if not isinstance(data, dict):
        return []
    jobs = data.get("jobs")
    if not isinstance(jobs, dict):
        return []
    workflow_env = data.get("env")
    return [
        hit
        for job_name, job in jobs.items()
        if isinstance(job, dict)
        for hit in _job_mise_token_hits(name, text, job_name, job, workflow_env)
    ]


def report_cache_problems(root: Path, changes: dict[str, str]) -> None:
    for path in sorted((root / ".github/workflows").glob("*")):
        if path.is_file() and path.suffix in {".yml", ".yaml"}:
            relative = path.relative_to(root).as_posix()
            text = changes.get(relative, path.read_text())
            for message in (
                *tool_directory_messages(relative, text),
                *browser_cache_messages(relative, text),
                *playwright_install_messages(relative, text),
            ):
                print(message, file=sys.stderr)
