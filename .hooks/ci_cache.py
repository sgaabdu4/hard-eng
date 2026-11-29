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
BLOCK_OPENERS = frozenset({"if", "case", "for", "while", "until"})
BLOCK_BRANCHES = frozenset({"elif", "else"})
BLOCK_CLOSERS = frozenset({"fi", "esac", "done"})
SHELL_KEYWORDS = frozenset({"if", "then", "elif", "else", "do", "fi", "!", "{"})
LAUNCHER_VALUE_FLAGS = frozenset({"-p", "--package", "-u", "--unset", "-C", "--cwd"})
HEREDOC_DELIM_STOPS = frozenset({" ", "\t", ";", "&", "|", "(", ")", "<", ">", "#"})
GITHUB_ENV_TARGETS = frozenset({"$GITHUB_ENV", "${GITHUB_ENV}"})
ENV_ASSIGN = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*=")
MISE_ARRAY_ASSIGN = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*)=\([^)]*\bmise\b[^)]*\)$")
GITHUB_ENV_MISE_TOKEN = re.compile(
    r"\b(GITHUB_TOKEN|MISE_GITHUB_TOKEN|MISE_GITHUB_CREDENTIAL_COMMAND)=([^\s\"';&|]*)"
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
            "package installation even on a cache hit. Cache the browser directory keyed by "
            "Playwright version and browser set, guard only browser downloads (`playwright install`) "
            "on a cache miss (`steps.<cache-id>.outputs.cache-hit != 'true'`), and install OS "
            "libraries separately with `playwright install-deps` (or omit `--with-deps` when "
            "system libraries are already baked into the runner image)."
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
        if line[index : index + 3] == "<<<":
            word_open = False
            index += 3
            continue
        if line[index : index + 2] == "<<":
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


def _logical_shell_lines(script: str) -> list[tuple[int, str, list[str]]]:
    """Join backslash line continuations and separate heredoc bodies from commands."""
    raw_lines = script.splitlines()
    logical_lines: list[tuple[int, str, list[str]]] = []
    pending_heredocs: deque[tuple[str, bool, list[str]]] = deque()
    index = 0
    while index < len(raw_lines):
        if pending_heredocs:
            delim, strip_tabs, body = pending_heredocs[0]
            candidate = (
                raw_lines[index].lstrip("\t") if strip_tabs else raw_lines[index]
            )
            if candidate == delim:
                pending_heredocs.popleft()
            else:
                body.append(candidate)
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
            heredoc_body: list[str] = []
            for delim, strip_tabs in _find_heredocs(joined):
                pending_heredocs.append((delim, strip_tabs, heredoc_body))
            logical_lines.append((start, stripped, heredoc_body))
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


def _split_shell_segments(line: str) -> list[tuple[str, list[str]]]:
    segments: list[tuple[str, list[str]]] = []
    segment: list[str] = []
    word: list[str] = []
    preceding_op = ""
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
        if char.isspace():
            _flush_word(word, segment)
        elif char in SHELL_OPERATORS:
            _flush_word(word, segment)
            op = (
                line[index : index + 2]
                if line[index : index + 2] in {"&&", "||", ";;"}
                else char
            )
            if segment:
                segments.append((preceding_op, segment))
                segment = []
            if op in {"(", ")"}:
                segments.append((op, []))
                preceding_op = ""
            else:
                preceding_op = op
            index += len(op)
            continue
        else:
            word.append(char)
        index += 1
    _flush_word(word, segment)
    if segment:
        segments.append((preceding_op, segment))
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


def _apply_env_flags(segment: list[str], index: int, active: set[str]) -> int:
    while index < len(segment) and segment[index].startswith("-"):
        flag = segment[index]
        if flag in {"-i", "--ignore-environment", "-"}:
            active.clear()
        elif flag in {"-u", "--unset"} and index + 1 < len(segment):
            active.discard(segment[index + 1])
            index += 2
            continue
        elif flag.startswith("--unset="):
            active.discard(flag.split("=", 1)[1])
        index += 1
    return index


def _effective_segment_tokens(segment: list[str], exported_vars: set[str]) -> set[str]:
    active = set(exported_vars)
    index = 0
    while index < len(segment):
        word = segment[index]
        if word in SHELL_KEYWORDS:
            index += 1
            continue
        if ENV_ASSIGN.match(word):
            var, val = word.split("=", 1)
            if var in MISE_TOKEN_VARS:
                if val.strip() != "":
                    active.add(var)
                else:
                    active.discard(var)
            index += 1
            continue
        if PurePosixPath(word).name == "env":
            index = _apply_env_flags(segment, index + 1, active)
            continue
        break
    return active


def _segment_unauthenticated_mise(
    segment: list[str], mise_vars: set[str], effective_tokens: set[str]
) -> bool:
    args = _skip_launcher_prefix(segment)
    if not args:
        return False
    if PurePosixPath(args[0]).name in {"sh", "bash"} and "-c" in args[1:]:
        pos = args.index("-c")
        if pos + 1 < len(args):
            return (
                _first_unauthenticated_mise(args[pos + 1], effective_tokens) is not None
            )
    if effective_tokens or not _is_mise_head(args[0], mise_vars):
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
    scope_added: list[set[str]],
    *,
    export: bool,
    conditional: bool,
) -> None:
    if var not in MISE_TOKEN_VARS:
        return
    if val.strip() == "":
        assigned_vars.discard(var)
        exported_vars.discard(var)
        for scope in scope_added:
            scope.discard(var)
        return
    if conditional:
        return
    was_assigned = var in assigned_vars
    was_exported = var in exported_vars
    assigned_vars.add(var)
    if export:
        exported_vars.add(var)
    if scope_added and (
        (export and not was_exported) or (not export and not was_assigned)
    ):
        scope_added[-1].add(var)


def _apply_export_segment(
    args: list[str],
    assigned_vars: set[str],
    exported_vars: set[str],
    scope_added: list[set[str]],
    *,
    conditional: bool,
) -> None:
    for arg in args:
        if arg.startswith("-"):
            continue
        if "=" in arg:
            var, val = arg.split("=", 1)
            _record_token_assignment(
                var,
                val,
                assigned_vars,
                exported_vars,
                scope_added,
                export=True,
                conditional=conditional,
            )
        elif not conditional and arg in assigned_vars:
            if scope_added and arg not in exported_vars:
                scope_added[-1].add(arg)
            exported_vars.add(arg)


def _consume_control_keywords(
    segment: list[str],
    assigned_vars: set[str],
    exported_vars: set[str],
    scope_added: list[set[str]],
) -> list[str]:
    while segment:
        head = segment[0]
        if head in BLOCK_OPENERS:
            scope_added.append(set())
        elif head in BLOCK_BRANCHES:
            if scope_added:
                exported_vars.difference_update(scope_added[-1])
                assigned_vars.difference_update(scope_added[-1])
                scope_added[-1].clear()
        elif head in BLOCK_CLOSERS:
            if scope_added:
                added = scope_added.pop()
                exported_vars.difference_update(added)
                assigned_vars.difference_update(added)
        elif head not in SHELL_KEYWORDS:
            break
        segment = segment[1:]
    return segment


def _update_shell_token_state(
    segment: list[str],
    assigned_vars: set[str],
    exported_vars: set[str],
    scope_added: list[set[str]],
    allexport: bool,
    *,
    conditional: bool,
) -> tuple[bool, bool]:
    """Track export/unset/set -a state; returns `(handled_as_state_only, new_allexport)`."""
    if segment[0] == "set":
        if not conditional and not scope_added:
            if "-a" in segment[1:] or segment[1:3] == ["-o", "allexport"]:
                return True, True
            if "+a" in segment[1:] or segment[1:3] == ["+o", "allexport"]:
                return True, False
        return True, allexport
    if segment[0] == "unset":
        targets = set(segment[1:])
        assigned_vars.difference_update(targets)
        exported_vars.difference_update(targets)
        for scope in scope_added:
            scope.difference_update(targets)
        return True, allexport
    if segment[0] == "export":
        _apply_export_segment(
            segment[1:],
            assigned_vars,
            exported_vars,
            scope_added,
            conditional=conditional,
        )
        return True, allexport
    if all(ENV_ASSIGN.match(word) for word in segment):
        for word in segment:
            var, val = word.split("=", 1)
            _record_token_assignment(
                var,
                val,
                assigned_vars,
                exported_vars,
                scope_added,
                export=allexport,
                conditional=conditional,
            )
        return True, allexport
    return False, allexport


def _apply_subshell_boundary(
    op: str,
    assigned_vars: set[str],
    exported_vars: set[str],
    scope_added: list[set[str]],
    allexport: bool,
    subshell_stack: list[tuple[set[str], set[str], list[set[str]], bool]],
) -> tuple[set[str], set[str], list[set[str]], bool]:
    if op == "(":
        subshell_stack.append(
            (
                set(assigned_vars),
                set(exported_vars),
                [set(scope) for scope in scope_added],
                allexport,
            )
        )
    elif op == ")" and subshell_stack:
        return subshell_stack.pop()
    return assigned_vars, exported_vars, scope_added, allexport


def _first_unauthenticated_mise(
    script: str, base_tokens: set[str]
) -> tuple[int, str] | None:
    if "mise" not in script:
        return None
    mise_vars: set[str] = set()
    assigned_vars = set(base_tokens)
    exported_vars = set(base_tokens)
    scope_added: list[set[str]] = []
    subshell_stack: list[tuple[set[str], set[str], list[set[str]], bool]] = []
    allexport = False
    for offset, logical, _ in _logical_shell_lines(script):
        if match := MISE_ARRAY_ASSIGN.match(logical):
            mise_vars.add(match[1])
            continue
        for op, raw_segment in _split_shell_segments(logical):
            if not raw_segment:
                assigned_vars, exported_vars, scope_added, allexport = (
                    _apply_subshell_boundary(
                        op,
                        assigned_vars,
                        exported_vars,
                        scope_added,
                        allexport,
                        subshell_stack,
                    )
                )
                continue
            segment = _consume_control_keywords(
                raw_segment, assigned_vars, exported_vars, scope_added
            )
            if not segment:
                continue
            handled, allexport = _update_shell_token_state(
                segment,
                assigned_vars,
                exported_vars,
                scope_added,
                allexport,
                conditional=op in {"&&", "||"},
            )
            if handled:
                continue
            effective = _effective_segment_tokens(segment, exported_vars)
            if _segment_unauthenticated_mise(segment, mise_vars, effective):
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


def _env_mise_tokens(env: Mapping[str, object]) -> set[str]:
    return {
        name
        for name in MISE_TOKEN_VARS
        if (value := env.get(name)) is not None and str(value).strip() != ""
    }


def _step_condition(step: dict[str, object]) -> str | None:
    raw = step.get("if")
    if raw is None:
        return None
    text = str(raw).strip()
    return text or None


def _segment_redirects_to_github_env(segment: list[str]) -> bool:
    for index, token in enumerate(segment):
        if (
            token in {">", ">>"}
            and index + 1 < len(segment)
            and segment[index + 1] in GITHUB_ENV_TARGETS
        ):
            return True
        if token.endswith(
            (">$GITHUB_ENV", ">>$GITHUB_ENV", ">${GITHUB_ENV}", ">>${GITHUB_ENV}")
        ):
            return True
    args = _skip_launcher_prefix(segment)
    return (
        bool(args)
        and PurePosixPath(args[0]).name == "tee"
        and any(token in GITHUB_ENV_TARGETS for token in args[1:])
    )


def _segment_stdout_payloads(segment: list[str]) -> list[str]:
    args = _skip_launcher_prefix(segment)
    if not args or PurePosixPath(args[0]).name not in {"echo", "printf"}:
        return []
    payloads: list[str] = []
    index = 1
    while index < len(args):
        token = args[index]
        if token in {">", ">>"}:
            index += 2
            continue
        if token.startswith((">", ">>")):
            index += 1
            continue
        cleaned = token.split(">>", 1)[0].split(">", 1)[0]
        if cleaned:
            payloads.append(cleaned)
        index += 1
    return payloads


def _apply_github_env_texts(
    texts: list[str],
    added: set[str],
    cleared: set[str],
    *,
    unconditional: bool,
) -> None:
    for text in texts:
        for match in GITHUB_ENV_MISE_TOKEN.finditer(text):
            var, val = match[1], match[2].strip()
            if val in {"", "\\n", "\\r\\n"}:
                added.discard(var)
                cleared.add(var)
            elif unconditional:
                cleared.discard(var)
                added.add(var)


def _update_control_depth(segment: list[str], depth: int) -> tuple[list[str], int]:
    while segment:
        head = segment[0]
        if head in BLOCK_OPENERS:
            depth += 1
        elif head in BLOCK_CLOSERS:
            depth = max(0, depth - 1)
        elif head not in BLOCK_BRANCHES and head not in {"then", "do", "!"}:
            break
        segment = segment[1:]
    return segment, depth


def _collect_github_env_segment(
    segment: list[str],
    heredoc_body: list[str],
    *,
    unconditional: bool,
    brace_state: tuple[bool, list[tuple[list[str], bool]]] | None,
    added: set[str],
    cleared: set[str],
) -> tuple[bool, list[tuple[list[str], bool]]] | None:
    if segment[0] == "{":
        brace_state = (unconditional, [])
        segment = segment[1:]
    if segment and segment[0] == "}":
        if brace_state is not None and _segment_redirects_to_github_env(segment):
            brace_uncond, entries = brace_state
            for entry_payloads, entry_uncond in entries:
                _apply_github_env_texts(
                    entry_payloads,
                    added,
                    cleared,
                    unconditional=brace_uncond and entry_uncond,
                )
        return None
    if not segment:
        return brace_state
    payloads = _segment_stdout_payloads(segment)
    if brace_state is not None:
        brace_state[1].append((payloads, unconditional))
    elif _segment_redirects_to_github_env(segment):
        extra = heredoc_body if any("<<" in token for token in segment) else []
        _apply_github_env_texts(
            [*payloads, *extra], added, cleared, unconditional=unconditional
        )
    return brace_state


def _script_github_env_tokens(script: str) -> tuple[set[str], set[str]]:
    if "GITHUB_ENV" not in script:
        return set(), set()
    added: set[str] = set()
    cleared: set[str] = set()
    depth = 0
    brace_state: tuple[bool, list[tuple[list[str], bool]]] | None = None
    for _, logical, heredoc_body in _logical_shell_lines(script):
        for op, raw_segment in _split_shell_segments(logical):
            segment, depth = _update_control_depth(raw_segment, depth)
            if not segment:
                continue
            brace_state = _collect_github_env_segment(
                segment,
                heredoc_body,
                unconditional=depth == 0 and op not in {"&&", "||"},
                brace_state=brace_state,
                added=added,
                cleared=cleared,
            )
    return added, cleared


def _inherited_github_env(
    added: dict[str, set[str | None]],
    cleared: dict[str, set[str | None]],
    cond: str | None,
) -> dict[str, str]:
    env: dict[str, str] = {}
    for var, conds in added.items():
        if None in conds or (cond is not None and cond in conds):
            env[var] = "<github_env>"
    for var, conds in cleared.items():
        if None in conds or cond is None or cond in conds:
            env[var] = ""
    return env


def _record_step_github_env(
    run_text: str,
    cond: str | None,
    added_by_var: dict[str, set[str | None]],
    cleared_by_var: dict[str, set[str | None]],
) -> None:
    step_added, step_cleared = _script_github_env_tokens(run_text)
    for var in step_cleared:
        if cond is None:
            added_by_var.pop(var, None)
        elif var in added_by_var:
            added_by_var[var].discard(cond)
        cleared_by_var.setdefault(var, set()).add(cond)
    for var in step_added:
        if cond is None:
            cleared_by_var.pop(var, None)
        elif var in cleared_by_var:
            cleared_by_var[var].discard(cond)
        added_by_var.setdefault(var, set()).add(cond)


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
    added_by_var: dict[str, set[str | None]] = {}
    cleared_by_var: dict[str, set[str | None]] = {}
    for index, step in enumerate(steps, 1):
        if not isinstance(step, dict) or not isinstance(step.get("run"), str):
            continue
        run_text = step["run"]
        cond = _step_condition(step)
        inherited_github_env = _inherited_github_env(added_by_var, cleared_by_var, cond)
        merged = _merged_env(
            workflow_env, job.get("env"), inherited_github_env, step.get("env")
        )
        if found := _first_unauthenticated_mise(run_text, _env_mise_tokens(merged)):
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
        _record_step_github_env(run_text, cond, added_by_var, cleared_by_var)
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
