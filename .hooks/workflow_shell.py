"""Shell-aware workflow runner inspection for CI mise token enforcement."""

from __future__ import annotations

import re
from collections import deque
from collections.abc import Mapping
from dataclasses import dataclass, field
from pathlib import PurePosixPath

MISE_TOKEN_HEADER = (
    "CI mise token: Each workflow `run:` step that invokes `mise` must set "
    "GITHUB_TOKEN, MISE_GITHUB_TOKEN or MISE_GITHUB_CREDENTIAL_COMMAND "
    "(in workflow, job or step `env:`, or inline) so runners do not hit "
    "GitHub's anonymous API rate limit."
)
MISE_TOKEN_VARS = frozenset(
    {"GITHUB_TOKEN", "MISE_GITHUB_TOKEN", "MISE_GITHUB_CREDENTIAL_COMMAND"}
)
MISE_SUBCOMMANDS = (
    frozenset({"install", "i", "exec", "x", "use", "u", "upgrade", "up", "env", "run"})
    | frozenset({"r", "ls-remote", "latest", "outdated", "plugins", "plugin"})
    | frozenset({"registry", "self-update", "sync", "tool", "trust", "reshim"})
)
MISE_FLAGS_WITH_VALUE = frozenset(
    {"-C", "--cd", "-E", "--env", "--profile", "-j", "--jobs"}
)
SHELL_OPERATORS = frozenset({"&&", "||", ";", "|", "&", "(", ")"})
BLOCK_OPENERS = frozenset({"if", "case", "for", "while", "until"})
BLOCK_BRANCHES = frozenset({"elif", "else"})
BLOCK_CLOSERS = frozenset({"fi", "esac", "done"})
SHELL_KEYWORDS = frozenset(
    {"if", "then", "elif", "else", "while", "until", "do", "fi", "!", "{"}
)
LAUNCHER_VALUE_FLAGS = frozenset({"-p", "--package", "-u", "--unset", "-C", "--cwd"})
TIME_NO_ARG_SHORT = frozenset({"a", "h", "l", "p", "q", "v"})
TIME_VALUE_LONG = frozenset({"--format", "--output"})
TWO_WORD_LAUNCHERS = frozenset({("bun", "x"), ("pnpm", "dlx")})
HEREDOC_DELIM_STOPS = frozenset({" ", "\t", ";", "&", "|", "(", ")", "<", ">", "#"})
GITHUB_ENV_TARGETS = frozenset({"$GITHUB_ENV", "${GITHUB_ENV}"})
GITHUB_ENV_SUFFIXES = (
    ">$GITHUB_ENV",
    ">>$GITHUB_ENV",
    ">${GITHUB_ENV}",
    ">>${GITHUB_ENV}",
)
IMMUTABLE_IF_CONTEXTS = ("github.", "matrix.", "runner.", "inputs.")
ENV_ASSIGN = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*=")
MISE_ARRAY_ASSIGN = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*)=\([^)]*\bmise\b[^)]*\)$")
GITHUB_ENV_LINE_ASSIGN = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*)=(.*)$")
GITHUB_ENV_HEREDOC_START = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*)<<(\S+)$")
PRINTF_SPEC = re.compile(r"%(?:%|[-+#0 ]*(?:\d+|\*)?(?:\.(?:\d+|\*))?[a-zA-Z])")
PRINTF_ESCAPE = re.compile(r"\\(\\|r\\n|n)")
SIMPLE_IF_CMP = re.compile(
    r"^\s*([A-Za-z_][A-Za-z0-9_.-]*)\s*(==|!=)\s*('(?:[^']|'')*'|true|false|-?\d+)\s*$",
    re.IGNORECASE,
)


def _has_line_continuation(line: str) -> bool:
    s = line.lstrip()
    return (
        bool(s)
        and not s.startswith("#")
        and (len(line) - len(line.rstrip("\\"))) % 2 == 1
    )


def _consume_quoted(
    line: str, index: int, quote: str, word: list[str], substs: list[str] | None = None
) -> int:
    index += 1
    while index < len(line):
        char = line[index]
        if quote == '"' and char == "$" and line[index : index + 2] == "$(":
            index = _consume_cmd_subst(line, index, word, substs)
            continue
        if char == "\\" and quote == '"' and index + 1 < len(line):
            word.append(line[index + 1])
            index += 2
            continue
        if char == quote:
            return index + 1
        word.append(char)
        index += 1
    return index


def _finish_case_word(token: list[str], cases: list[str], cmd_start: bool) -> bool:
    if not token:
        return cmd_start
    word = "".join(token)
    token.clear()
    if word == "case" and cmd_start and (not cases or cases[-1] != "pattern"):
        cases.append("word")
        return False
    if word == "in" and cases and cases[-1] == "word":
        cases[-1] = "pattern"
        return False
    if word == "esac" and cases:
        cases.pop()
        return True
    return cmd_start and (word in SHELL_KEYWORDS or word in {"time", "-p", "--"})


def _scan_subst_operator(
    line: str, index: int, depth: int, cases: list[str], cmd_start: bool
) -> tuple[int, int, bool]:
    op = _read_shell_op(line, index)
    if op in {";;&", ";;", ";&"}:
        if cases:
            cases[-1] = "pattern"
        return index + len(op), depth, True
    if op == "(":
        if not (cases and cases[-1] == "pattern"):
            depth += 1
        return index + 1, depth, True
    if op == ")":
        if cases and cases[-1] == "pattern":
            cases[-1] = "body"
            return index + 1, depth, True
        return index + 1, depth - 1, False
    if op in {";", "&", "|", "&&", "||", "\n"}:
        return index + len(op), depth, True
    return index + 1, depth, cmd_start


def _scan_cmd_subst_end(line: str, index: int) -> tuple[int, bool]:
    depth = 1
    cases: list[str] = []
    token: list[str] = []
    cmd_start = True
    while index < len(line) and depth > 0:
        char = line[index]
        if char in {"'", '"'}:
            _finish_case_word(token, cases, cmd_start)
            index = _consume_quoted(line, index, char, [])
            cmd_start = False
            continue
        if char == "\\" and index + 1 < len(line):
            token.append(line[index + 1])
            index += 2
            continue
        if char == "#" and not token:
            nl = line.find("\n", index)
            index = len(line) if nl < 0 else nl + 1
            cmd_start = True
            continue
        if char == "$" and line[index : index + 2] == "$(":
            _finish_case_word(token, cases, cmd_start)
            index, closed = _scan_cmd_subst_end(line, index + 2)
            cmd_start = False
            if not closed:
                return index, False
            continue
        if char.isspace() or char in SHELL_OPERATORS:
            cmd_start = _finish_case_word(token, cases, cmd_start)
            index, depth, cmd_start = _scan_subst_operator(
                line, index, depth, cases, cmd_start
            )
            continue
        token.append(char)
        index += 1
    return index, depth == 0


def _consume_cmd_subst(
    line: str, index: int, word: list[str], substs: list[str] | None = None
) -> int:
    end, closed = _scan_cmd_subst_end(line, index + 2)
    word.append(line[index:end])
    if substs is not None and closed:
        substs.append(line[index + 2 : end - 1])
    return end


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


def _unclosed_cmd_subst_depth(line: str) -> int:
    in_double = False
    index = 0
    while index < len(line):
        char = line[index]
        if char == "'" and not in_double:
            index = _consume_quoted(line, index, "'", [])
            continue
        if char == "\\" and index + 1 < len(line):
            index += 2
            continue
        if char == '"':
            in_double = not in_double
        elif (
            char == "#" and not in_double and (index == 0 or line[index - 1].isspace())
        ):
            nl = line.find("\n", index)
            index = len(line) if nl < 0 else nl + 1
            continue
        elif char == "$" and line[index : index + 2] == "$(":
            index, closed = _scan_cmd_subst_end(line, index + 2)
            if not closed:
                return 1
            continue
        index += 1
    return 0


def _logical_shell_lines(script: str) -> list[tuple[int, str, list[str]]]:
    """Join backslash continuations and multiline $(...), separating heredoc bodies."""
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
        while index + 1 < len(raw_lines):
            if _has_line_continuation(parts[-1]):
                parts[-1] = parts[-1][:-1]
                index += 1
                parts.append(raw_lines[index])
            elif _unclosed_cmd_subst_depth("".join(parts)) > 0:
                index += 1
                parts.append("\n" + raw_lines[index])
            else:
                break
        joined = "".join(parts)
        stripped = joined.strip()
        if stripped and not stripped.startswith("#"):
            heredoc_body: list[str] = []
            for delim, strip_tabs in _find_heredocs(joined):
                pending_heredocs.append((delim, strip_tabs, heredoc_body))
            logical_lines.append((start, stripped, heredoc_body))
        index += 1
    return logical_lines


def _read_shell_op(line: str, index: int) -> str:
    if line[index : index + 3] == ";;&":
        return ";;&"
    if line[index : index + 2] in {"&&", "||", ";;", ";&"}:
        return line[index : index + 2]
    return line[index]


def _push_shell_op(
    op: str,
    segment: list[str],
    substs: list[str],
    preceding_op: str,
    segments: list[tuple[str, list[str], list[str]]],
) -> tuple[list[str], list[str], str]:
    if segment or substs:
        segments.append((preceding_op, segment, substs))
    if op in {"(", ")", ";;", ";&", ";;&"}:
        segments.append((op, [], []))
        return [], [], ""
    return [], [], op


def _consume_shell_atom(
    line: str, index: int, word: list[str], substs: list[str]
) -> int | None:
    char = line[index]
    if char in {"'", '"'}:
        return _consume_quoted(line, index, char, word, substs)
    if char == "$" and line[index : index + 2] == "$(":
        return _consume_cmd_subst(line, index, word, substs)
    if char == "\\" and index + 1 < len(line):
        word.append(line[index + 1])
        return index + 2
    return None


def _split_shell_segments(line: str) -> list[tuple[str, list[str], list[str]]]:
    segments: list[tuple[str, list[str], list[str]]] = []
    segment: list[str] = []
    substs: list[str] = []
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
                segment, substs, preceding_op = _push_shell_op(
                    op, segment, substs, preceding_op, segments
                )
                index += len(op)
                continue
            index += 1
            continue
        word = [] if word is None else word
        if (next_index := _consume_shell_atom(line, index, word, substs)) is not None:
            index = next_index
            continue
        word.append(char)
        index += 1
    if word is not None:
        segment.append("".join(word))
    if segment or substs:
        segments.append((preceding_op, segment, substs))
    return segments


def _skip_flags(tokens: list[str], index: int) -> int:
    while index < len(tokens) and tokens[index].startswith("-"):
        flag = tokens[index]
        if flag == "--":
            return index + 1
        index += 2 if flag in LAUNCHER_VALUE_FLAGS else 1
    return index


def _skip_time_flags(tokens: list[str], index: int) -> int:
    while index < len(tokens) and tokens[index].startswith("-"):
        flag = tokens[index]
        if flag == "--":
            return index + 1
        takes_value = flag in TIME_VALUE_LONG or (
            len(flag) >= 2
            and flag[1] != "-"
            and flag[-1] in {"f", "o"}
            and all(ch in TIME_NO_ARG_SHORT for ch in flag[1:-1])
        )
        index += 2 if takes_value else 1
    return index


def _skip_launcher_prefix(tokens: list[str]) -> list[str]:
    index = 0
    while index < len(tokens):
        word = tokens[index]
        if word in SHELL_KEYWORDS or ENV_ASSIGN.match(word):
            index += 1
            continue
        base = PurePosixPath(word).name
        if base == "time":
            index = _skip_time_flags(tokens, index + 1)
            continue
        if base in {"env", "command", "exec", "sudo", "nohup", "bunx", "npx"}:
            index = _skip_flags(tokens, index + 1)
            continue
        if index + 1 < len(tokens) and (base, tokens[index + 1]) in TWO_WORD_LAUNCHERS:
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
        if flag == "--":
            return index + 1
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
        base = PurePosixPath(word).name
        if base == "time":
            index = _skip_time_flags(segment, index + 1)
            continue
        if base == "env":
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

    def copy(self) -> _ShellState:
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

    def step_block(self, head: str) -> bool:
        if head in BLOCK_OPENERS:
            self.scopes.append(set())
            if head == "case":
                self.cases.append("word")
            return True
        if head in BLOCK_BRANCHES:
            self.clear_top_scope()
            return True
        if head in BLOCK_CLOSERS:
            self.clear_top_scope(pop=True)
            if head == "esac" and self.cases:
                self.cases.pop()
            return True
        return head in SHELL_KEYWORDS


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
    is_new = var not in (state.exported if export else state.assigned)
    state.assigned.add(var)
    if export:
        state.exported.add(var)
    if state.scopes and is_new:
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
        if state.cases and state.cases[-1] != "body":
            if state.cases[-1] == "pattern" and segment[0] == "esac":
                state.step_block("esac")
                segment = segment[1:]
                continue
            break
        if segment[0] == "time":
            segment = segment[_skip_time_flags(segment, 1) :]
        elif state.step_block(segment[0]):
            segment = segment[1:]
        else:
            break
    if state.cases and state.cases[-1] == "word" and "in" in segment:
        state.cases[-1] = "pattern"
    return [] if state.cases and state.cases[-1] != "body" else segment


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
        for op, raw_segment, substs in _split_shell_segments(logical):
            if any(_first_unauthenticated_mise(s, set(state.exported)) for s in substs):
                return offset, logical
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


def _effective_env_tokens(*mappings: object) -> set[str]:
    merged: dict[str, object] = {}
    for mapping in mappings:
        if isinstance(mapping, Mapping):
            merged.update({k: v for k, v in mapping.items() if isinstance(k, str)})
    return {
        n
        for n in MISE_TOKEN_VARS
        if merged.get(n) is not None and str(merged[n]).strip() != ""
    }


def _segment_redirects_to_github_env(segment: list[str]) -> bool:
    for i, tok in enumerate(segment):
        is_redir = tok in {">", ">>"} and i + 1 < len(segment)
        if tok.endswith(GITHUB_ENV_SUFFIXES) or (
            is_redir and segment[i + 1] in GITHUB_ENV_TARGETS
        ):
            return True
    args = _skip_launcher_prefix(segment)
    return (
        bool(args)
        and PurePosixPath(args[0]).name == "tee"
        and any(tok in GITHUB_ENV_TARGETS for tok in args[1:])
    )


def _unescape_printf_text(text: str) -> str:
    def replace(match: re.Match[str]) -> str:
        return "\\" if match[1] == "\\" else "\n"

    return PRINTF_ESCAPE.sub(replace, text)


def _render_printf_pass(fmt: str, values: list[str], pos: int) -> tuple[str, int, bool]:
    parts: list[str] = []
    cursor, consumed = 0, False
    for match in PRINTF_SPEC.finditer(fmt):
        parts.append(_unescape_printf_text(fmt[cursor : match.start()]))
        spec = match[0]
        if spec == "%%":
            parts.append("%")
        else:
            consumed = True
            val = values[pos] if pos < len(values) else ""
            pos += 1
            parts.append(_unescape_printf_text(val) if spec.endswith("b") else val)
        cursor = match.end()
    parts.append(_unescape_printf_text(fmt[cursor:]))
    return "".join(parts), pos, consumed


def _render_printf_payload(tokens: list[str]) -> list[str]:
    if tokens[:1] == ["-v"]:
        return []
    if tokens[:1] == ["--"]:
        tokens = tokens[1:]
    if not tokens:
        return []
    fmt, values, pos = tokens[0], tokens[1:], 0
    rendered: list[str] = []
    while True:
        chunk, pos, consumed = _render_printf_pass(fmt, values, pos)
        rendered.append(chunk)
        if not consumed or pos >= len(values):
            return rendered


def _render_echo_payload(payloads: list[str]) -> list[str]:
    interpret_escapes = False
    while (
        payloads
        and len(payloads[0]) >= 2
        and payloads[0][0] == "-"
        and set(payloads[0][1:]) <= {"n", "e", "E"}
    ):
        for ch in payloads.pop(0)[1:]:
            if ch == "e":
                interpret_escapes = True
            elif ch == "E":
                interpret_escapes = False
    if not payloads:
        return []
    joined = " ".join(payloads)
    return [_unescape_printf_text(joined) if interpret_escapes else joined]


def _segment_stdout_payloads(segment: list[str]) -> list[str]:
    args = _skip_launcher_prefix(segment)
    head = PurePosixPath(args[0]).name if args else ""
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
    return (
        _render_printf_payload(payloads)
        if head == "printf"
        else _render_echo_payload(payloads)
    )


@dataclass
class _GithubEnvCollector:
    added: set[str] = field(default_factory=set)
    cleared: set[str] = field(default_factory=set)
    heredoc: tuple[str, str, bool, bool, bool] | None = None

    def apply(self, texts: list[str], *, unconditional: bool) -> None:
        for text in texts:
            for line in text.splitlines() or ([""] if text == "" else []):
                self._apply_line(line, unconditional=unconditional)

    def _record_value(self, var: str, *, nonempty: bool, unconditional: bool) -> None:
        if var not in MISE_TOKEN_VARS:
            return
        if not nonempty:
            self.added.discard(var)
            self.cleared.add(var)
        elif unconditional:
            self.cleared.discard(var)
            self.added.add(var)

    def _apply_line(self, line: str, *, unconditional: bool) -> None:
        if self.heredoc is not None:
            var, delim, uncond_ne, any_ne, open_uncond = self.heredoc
            if line == delim:
                self.heredoc = None
                if open_uncond and unconditional and uncond_ne:
                    self._record_value(var, nonempty=True, unconditional=True)
                elif not any_ne or (open_uncond and not uncond_ne):
                    self._record_value(var, nonempty=False, unconditional=unconditional)
                return
            if line.strip():
                self.heredoc = (
                    var,
                    delim,
                    uncond_ne or unconditional,
                    True,
                    open_uncond,
                )
            return
        if hmatch := GITHUB_ENV_HEREDOC_START.match(line):
            self.heredoc = (hmatch[1], hmatch[2], False, False, unconditional)
        elif amatch := GITHUB_ENV_LINE_ASSIGN.match(line):
            self._record_value(
                amatch[1], nonempty=bool(amatch[2].strip()), unconditional=unconditional
            )


def _update_control_depth(segment: list[str], depth: int) -> tuple[list[str], int]:
    while segment:
        head = segment[0]
        if head == "time":
            segment = segment[_skip_time_flags(segment, 1) :]
            continue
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
    collector: _GithubEnvCollector,
) -> tuple[bool, list[tuple[list[str], bool]]] | None:
    if segment[0] == "}":
        if brace_state is not None and _segment_redirects_to_github_env(segment):
            brace_uncond, entries = brace_state
            for texts, ok in entries:
                collector.apply(texts, unconditional=brace_uncond and ok)
        return None
    payloads = _segment_stdout_payloads(segment)
    if brace_state is not None:
        brace_state[1].append((payloads, unconditional))
    elif _segment_redirects_to_github_env(segment):
        extra = heredoc_body if any("<<" in token for token in segment) else []
        collector.apply([*payloads, *extra], unconditional=unconditional)
    return brace_state


def _script_github_env_tokens(script: str) -> tuple[set[str], set[str]]:
    if "GITHUB_ENV" not in script:
        return set(), set()
    collector = _GithubEnvCollector()
    depth = 0
    brace_state: tuple[bool, list[tuple[list[str], bool]]] | None = None
    for _, logical, heredoc_body in _logical_shell_lines(script):
        for op, raw_segment, _ in _split_shell_segments(logical):
            segment, depth = _update_control_depth(raw_segment, depth)
            if segment and segment[0] == "{":
                brace_state = (depth == 0 and op not in {"&&", "||"}, [])
                segment, depth = _update_control_depth(segment[1:], depth)
            if segment:
                uncond = depth == 0 and op not in {"&&", "||"}
                brace_state = _collect_github_env_segment(
                    segment, heredoc_body, uncond, brace_state, collector
                )
    return collector.added, collector.cleared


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
    lhs, op, raw = match[1].lower(), match[2], match[3]
    if not lhs.startswith(IMMUTABLE_IF_CONTEXTS):
        return None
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
        gh_env = _inherited_github_env(events_by_var, cond)
        base_tokens = _effective_env_tokens(
            workflow_env, job.get("env"), gh_env, step.get("env")
        )
        if found := _first_unauthenticated_mise(run_text, base_tokens):
            offset, hit_line = found
            raw_lines = run_text.splitlines()
            raw_hit = raw_lines[offset].strip() if offset < len(raw_lines) else hit_line
            first = next(
                (s for r in raw_lines if (s := r.strip()) and not s.startswith("#")), ""
            )
            line_no = next(
                (
                    text.count("\n", 0, pos) + 1
                    for target in (raw_hit, first)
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
    jobs = data.get("jobs") if isinstance(data, dict) else None
    if not isinstance(jobs, dict):
        return []
    return [
        hit
        for job_name, job in jobs.items()
        if isinstance(job, dict)
        for hit in _job_mise_token_hits(name, text, job_name, job, data.get("env"))
    ]
