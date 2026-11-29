"""Report workflow cache settings and enforce CI mise token configuration."""

import json
import re
import sys
from collections import deque
from collections.abc import Mapping
from dataclasses import dataclass, field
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
PRINTF_SPEC = re.compile(r"%(?:%|[-+#0 ]*(?:\d+|\*)?(?:\.(?:\d+|\*))?[a-zA-Z])")
SIMPLE_IF_CMP = re.compile(
    r"^\s*([A-Za-z_][A-Za-z0-9_.-]*)\s*(==|!=)\s*('(?:[^']|'')*'|true|false|-?\d+)\s*$",
    re.IGNORECASE,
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
    return (
        bool(stripped)
        and not stripped.startswith("#")
        and line.endswith("\\")
        and (len(line) - len(line.rstrip("\\"))) % 2 == 1
    )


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


def _read_shell_op(line: str, index: int) -> str:
    if line[index : index + 3] == ";;&":
        return ";;&"
    if line[index : index + 2] in {"&&", "||", ";;", ";&"}:
        return line[index : index + 2]
    return line[index]


def _push_shell_op(
    op: str,
    segment: list[str],
    preceding_op: str,
    segments: list[tuple[str, list[str]]],
) -> tuple[list[str], str]:
    if segment:
        segments.append((preceding_op, segment))
    if op in {"(", ")", ";;", ";&", ";;&"}:
        segments.append((op, []))
        return [], ""
    return [], op


def _consume_cmd_subst(line: str, index: int, word: list[str]) -> int:
    word.append("$(")
    index += 2
    depth = 1
    while index < len(line) and depth > 0:
        char = line[index]
        if char in {"'", '"'}:
            start = index
            index = _consume_quoted(line, index, char, [])
            word.append(line[start:index])
            continue
        if char == "\\" and index + 1 < len(line):
            word.append(line[index : index + 2])
            index += 2
            continue
        if char == "(":
            depth += 1
        elif char == ")":
            depth -= 1
        word.append(char)
        index += 1
    return index


def _consume_shell_atom(line: str, index: int, word: list[str]) -> int | None:
    char = line[index]
    if char in {"'", '"'}:
        return _consume_quoted(line, index, char, word)
    if char == "$" and line[index : index + 2] == "$(":
        return _consume_cmd_subst(line, index, word)
    if char == "\\" and index + 1 < len(line):
        word.append(line[index + 1])
        return index + 2
    return None


def _split_shell_segments(line: str) -> list[tuple[str, list[str]]]:
    segments: list[tuple[str, list[str]]] = []
    segment: list[str] = []
    word: list[str] | None = None
    preceding_op = ""
    index = 0
    while index < len(line):
        char = line[index]
        if char == "#" and word is None:
            break
        if char.isspace() or char in SHELL_OPERATORS:
            if word is not None:
                segment.append("".join(word))
                word = None
            if char in SHELL_OPERATORS:
                op = _read_shell_op(line, index)
                segment, preceding_op = _push_shell_op(
                    op, segment, preceding_op, segments
                )
                index += len(op)
                continue
            index += 1
            continue
        word = [] if word is None else word
        if (next_index := _consume_shell_atom(line, index, word)) is not None:
            index = next_index
            continue
        word.append(char)
        index += 1
    if word is not None:
        segment.append("".join(word))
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
    return PurePosixPath(word).name == "mise" or any(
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


@dataclass
class _ShellState:
    assigned: set[str]
    exported: set[str]
    scopes: list[set[str]] = field(default_factory=list)
    cases: list[str] = field(default_factory=list)
    allexport: bool = False

    def copy(self) -> "_ShellState":
        return _ShellState(
            set(self.assigned),
            set(self.exported),
            [set(scope) for scope in self.scopes],
            list(self.cases),
            self.allexport,
        )

    def clear_top_scope(self, *, pop: bool = False) -> None:
        if not self.scopes:
            return
        cleared = self.scopes.pop() if pop else self.scopes[-1]
        self.exported.difference_update(cleared)
        self.assigned.difference_update(cleared)
        if not pop:
            cleared.clear()


def _record_token_assignment(
    var: str, val: str, state: _ShellState, *, export: bool, conditional: bool
) -> None:
    if var not in MISE_TOKEN_VARS:
        return
    if val.strip() == "":
        state.assigned.discard(var)
        state.exported.discard(var)
        for scope in state.scopes:
            scope.discard(var)
        return
    if conditional:
        return
    was_assigned = var in state.assigned
    was_exported = var in state.exported
    state.assigned.add(var)
    if export:
        state.exported.add(var)
    if state.scopes and (
        (export and not was_exported) or (not export and not was_assigned)
    ):
        state.scopes[-1].add(var)


def _apply_export_segment(
    args: list[str], state: _ShellState, *, conditional: bool
) -> None:
    for arg in args:
        if arg.startswith("-"):
            continue
        if "=" in arg:
            var, val = arg.split("=", 1)
            _record_token_assignment(
                var, val, state, export=True, conditional=conditional
            )
        elif not conditional and arg in state.assigned:
            if state.scopes and arg not in state.exported:
                state.scopes[-1].add(arg)
            state.exported.add(arg)


def _consume_control_keywords(segment: list[str], state: _ShellState) -> list[str]:
    while segment:
        head = segment[0]
        if head in BLOCK_OPENERS:
            state.scopes.append(set())
            if head == "case":
                state.cases.append("word")
        elif head in BLOCK_BRANCHES:
            state.clear_top_scope()
        elif head in BLOCK_CLOSERS:
            state.clear_top_scope(pop=True)
            if head == "esac" and state.cases:
                state.cases.pop()
        elif head not in SHELL_KEYWORDS:
            break
        segment = segment[1:]
    if state.cases and state.cases[-1] == "word":
        if "in" in segment:
            state.cases[-1] = "pattern"
        return []
    return [] if state.cases and state.cases[-1] == "pattern" else segment


def _update_shell_token_state(
    segment: list[str], state: _ShellState, *, conditional: bool
) -> bool:
    """Track export/unset/set -a state; returns True when segment is state-only."""
    if segment[0] == "set":
        if not conditional and not state.scopes:
            if "-a" in segment[1:] or segment[1:3] == ["-o", "allexport"]:
                state.allexport = True
            elif "+a" in segment[1:] or segment[1:3] == ["+o", "allexport"]:
                state.allexport = False
        return True
    if segment[0] == "unset":
        targets = set(segment[1:])
        state.assigned.difference_update(targets)
        state.exported.difference_update(targets)
        for scope in state.scopes:
            scope.difference_update(targets)
        return True
    if segment[0] == "export":
        _apply_export_segment(segment[1:], state, conditional=conditional)
        return True
    if all(ENV_ASSIGN.match(word) for word in segment):
        for word in segment:
            var, val = word.split("=", 1)
            _record_token_assignment(
                var, val, state, export=state.allexport, conditional=conditional
            )
        return True
    return False


def _apply_shell_boundary(
    op: str, state: _ShellState, subshell_stack: list[_ShellState]
) -> _ShellState:
    if op in {";;", ";&", ";;&"}:
        state.clear_top_scope()
        if state.cases:
            state.cases[-1] = "pattern"
    elif state.cases and state.cases[-1] == "pattern":
        if op == ")":
            state.cases[-1] = "body"
    elif op == "(":
        subshell_stack.append(state.copy())
    elif op == ")" and subshell_stack:
        return subshell_stack.pop()
    return state


def _first_unauthenticated_mise(
    script: str, base_tokens: set[str]
) -> tuple[int, str] | None:
    if "mise" not in script:
        return None
    mise_vars: set[str] = set()
    state = _ShellState(set(base_tokens), set(base_tokens))
    subshell_stack: list[_ShellState] = []
    for offset, logical, _ in _logical_shell_lines(script):
        if match := MISE_ARRAY_ASSIGN.match(logical):
            mise_vars.add(match[1])
            continue
        for op, raw_segment in _split_shell_segments(logical):
            if not raw_segment:
                state = _apply_shell_boundary(op, state, subshell_stack)
                continue
            segment = _consume_control_keywords(raw_segment, state)
            if not segment or _update_shell_token_state(
                segment, state, conditional=op in {"&&", "||"}
            ):
                continue
            effective = _effective_segment_tokens(segment, state.exported)
            if _segment_unauthenticated_mise(segment, mise_vars, effective):
                return offset, logical
    return None


def _merged_env(*mappings: object) -> dict[str, object]:
    return {
        key: value
        for mapping in mappings
        if isinstance(mapping, Mapping)
        for key, value in mapping.items()
        if isinstance(key, str)
    }


def _env_mise_tokens(env: Mapping[str, object]) -> set[str]:
    return {
        name
        for name in MISE_TOKEN_VARS
        if env.get(name) is not None and str(env[name]).strip() != ""
    }


def _segment_redirects_to_github_env(segment: list[str]) -> bool:
    if any(
        (
            token in {">", ">>"}
            and index + 1 < len(segment)
            and segment[index + 1] in GITHUB_ENV_TARGETS
        )
        or token.endswith(
            (">$GITHUB_ENV", ">>$GITHUB_ENV", ">${GITHUB_ENV}", ">>${GITHUB_ENV}")
        )
        for index, token in enumerate(segment)
    ):
        return True
    args = _skip_launcher_prefix(segment)
    return (
        bool(args)
        and PurePosixPath(args[0]).name == "tee"
        and any(token in GITHUB_ENV_TARGETS for token in args[1:])
    )


def _render_printf_payload(tokens: list[str]) -> list[str]:
    if not tokens or tokens[0] == "-v":
        return []
    if tokens[0] == "--":
        tokens = tokens[1:]
    if not tokens:
        return []
    fmt, values, pos = tokens[0], tokens[1:], 0
    rendered: list[str] = []
    while True:
        consumed = False

        def replace(match: re.Match[str]) -> str:
            nonlocal pos, consumed
            if match[0] == "%%":
                return "%"
            consumed = True
            val = values[pos] if pos < len(values) else ""
            pos += 1
            return val

        rendered.append(PRINTF_SPEC.sub(replace, fmt))
        if not consumed or pos >= len(values):
            return rendered


def _segment_stdout_payloads(segment: list[str]) -> list[str]:
    args = _skip_launcher_prefix(segment)
    if not args:
        return []
    head = PurePosixPath(args[0]).name
    if head not in {"echo", "printf"}:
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
        payloads.append(token.split(">>", 1)[0].split(">", 1)[0])
        index += 1
    return _render_printf_payload(payloads) if head == "printf" else payloads


def _apply_github_env_texts(
    texts: list[str], added: set[str], cleared: set[str], *, unconditional: bool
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
    unconditional: bool,
    brace_state: tuple[bool, list[tuple[list[str], bool]]] | None,
    added: set[str],
    cleared: set[str],
) -> tuple[bool, list[tuple[list[str], bool]]] | None:
    if segment[0] == "}":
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
            if segment and segment[0] == "{":
                brace_state = (depth == 0 and op not in {"&&", "||"}, [])
                segment, depth = _update_control_depth(segment[1:], depth)
            if segment:
                uncond = depth == 0 and op not in {"&&", "||"}
                brace_state = _collect_github_env_segment(
                    segment, heredoc_body, uncond, brace_state, added, cleared
                )
    return added, cleared


def _parse_simple_comparison(
    cond: str | None,
) -> tuple[str, str, tuple[str, str]] | None:
    if not cond:
        return None
    text = cond.strip()
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2].strip()
    if not (match := SIMPLE_IF_CMP.match(text)):
        return None
    lhs, op, raw = match[1], match[2], match[3]
    if raw.startswith("'"):
        literal = ("str", raw[1:-1].replace("''", "'").lower())
    elif raw.lower() in {"true", "false"}:
        literal = ("bool", raw.lower())
    else:
        literal = ("int", str(int(raw)))
    return lhs, op, literal


def _conditions_disjoint(left: str | None, right: str | None) -> bool:
    first, second = _parse_simple_comparison(left), _parse_simple_comparison(right)
    if first is None or second is None or first[0] != second[0]:
        return False
    if first[1] == "==" and second[1] == "==":
        return first[2] != second[2]
    return first[1] != second[1] and first[2] == second[2]


def _inherited_github_env(
    events_by_var: dict[str, list[tuple[str | None, bool]]], cond: str | None
) -> dict[str, str]:
    env: dict[str, str] = {}
    for var, events in events_by_var.items():
        for event_cond, is_add in events:
            if is_add:
                if event_cond is None or (cond is not None and event_cond == cond):
                    env[var] = "<github_env>"
            elif not _conditions_disjoint(event_cond, cond):
                env[var] = ""
    return env


def _job_mise_token_hits(
    name: str, text: str, job_name: object, job: dict[str, object], workflow_env: object
) -> list[str]:
    steps = job.get("steps")
    if not isinstance(steps, list):
        return []
    hits: list[str] = []
    events_by_var: dict[str, list[tuple[str | None, bool]]] = {}
    for index, step in enumerate(steps, 1):
        if not isinstance(step, dict) or not isinstance(step.get("run"), str):
            continue
        run_text = step["run"]
        raw_if = step.get("if")
        cond = (str(raw_if).strip() or None) if raw_if is not None else None
        merged = _merged_env(
            workflow_env,
            job.get("env"),
            _inherited_github_env(events_by_var, cond),
            step.get("env"),
        )
        if found := _first_unauthenticated_mise(run_text, _env_mise_tokens(merged)):
            offset, hit_line = found
            raw_lines = run_text.splitlines()
            raw_hit = raw_lines[offset].strip() if offset < len(raw_lines) else hit_line
            first_line = next(iter(_non_comment_lines(run_text)), "")
            line_no = next(
                (
                    text.count("\n", 0, pos) + 1
                    for target in (raw_hit, first_line)
                    if target and (pos := text.find(target)) >= 0
                ),
                1,
            )
            label = step.get("name") or f"#{index}"
            hits.append(
                f"{name}:{line_no} job {job_name} step {label!r} invokes mise "
                "without GITHUB_TOKEN, MISE_GITHUB_TOKEN or MISE_GITHUB_CREDENTIAL_COMMAND"
            )
        step_added, step_cleared = _script_github_env_tokens(run_text)
        for var in step_cleared:
            events_by_var.setdefault(var, []).append((cond, False))
        for var in step_added:
            events_by_var.setdefault(var, []).append((cond, True))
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
