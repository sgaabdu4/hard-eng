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
GITHUB_ENV_SUFFIXES = tuple(
    f"{r}{t}" for r in (">", ">>") for t in ("$GITHUB_ENV", "${GITHUB_ENV}")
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
    depth, cmd_start = 1, True
    cases: list[str] = []
    token: list[str] = []
    while index < len(line) and depth > 0:
        char = line[index]
        if char in {"'", '"'}:
            _finish_case_word(token, cases, cmd_start)
            index, cmd_start = _consume_quoted(line, index, char, []), False
            continue
        if char == "\\" and index + 1 < len(line):
            token.append(line[index + 1])
            index += 2
            continue
        if char == "#" and not token:
            nl = line.find("\n", index)
            index, cmd_start = len(line) if nl < 0 else nl + 1, True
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
    index, word_open = 0, False
    while index < len(line):
        char = line[index]
        if char in {"'", '"'}:
            index, word_open = _consume_quoted(line, index, char, []), True
            continue
        if char == "\\" and index + 1 < len(line):
            index, word_open = index + 2, True
            continue
        if char == "#" and not word_open:
            break
        if line[index : index + 3] == "<<<":
            index, word_open = index + 3, False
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
    raw = script.splitlines()
    out: list[tuple[int, str, list[str]]] = []
    pending: deque[tuple[str, bool, list[str]]] = deque()
    index = 0
    while index < len(raw):
        if pending:
            delim, strip_tabs, body = pending[0]
            cand = raw[index].lstrip("\t") if strip_tabs else raw[index]
            if cand == delim:
                pending.popleft()
            else:
                body.append(cand)
            index += 1
            continue
        start, parts = index, [raw[index]]
        while index + 1 < len(raw):
            if _has_line_continuation(parts[-1]):
                parts[-1] = parts[-1][:-1]
                index += 1
                parts.append(raw[index])
            elif _unclosed_cmd_subst_depth("".join(parts)) > 0:
                index += 1
                parts.append("\n" + raw[index])
            else:
                break
        joined = "".join(parts)
        if (stripped := joined.strip()) and not stripped.startswith("#"):
            heredoc_body: list[str] = []
            pending.extend((d, st, heredoc_body) for d, st in _find_heredocs(joined))
            out.append((start, stripped, heredoc_body))
        index += 1
    return out


def _read_shell_op(line: str, index: int) -> str:
    if line[index : index + 3] == ";;&":
        return ";;&"
    if line[index : index + 2] in {"&&", "||", ";;", ";&"}:
        return line[index : index + 2]
    return line[index]


def _push_shell_op(
    op: str,
    seg: list[str],
    substs: list[str],
    prev: str,
    redirs: bool,
    out: list[tuple[str, list[str], list[str], bool]],
) -> tuple[list[str], list[str], str, bool]:
    if seg or substs:
        out.append((prev, seg, substs, redirs))
    if op in {"(", ")", ";;", ";&", ";;&"}:
        out.append((op, [], [], False))
        return [], [], "", False
    return [], [], op, False


def _is_shell_op_at(line: str, i: int) -> bool:
    c = line[i]
    return c in SHELL_OPERATORS and (
        c != "&" or (line[i : i + 2] != "&>" and (i == 0 or line[i - 1] != ">"))
    )


def _track_unquoted_gt(
    char: str, word: list[str], saw_gt: bool, redirs: bool
) -> tuple[bool, bool]:
    if char != ">" or saw_gt:
        return saw_gt, redirs
    prefix = "".join(word)
    return True, redirs or prefix in {"", "1", "&"} or not prefix.isdigit()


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


def _split_shell_segments(line: str) -> list[tuple[str, list[str], list[str], bool]]:
    out: list[tuple[str, list[str], list[str], bool]] = []
    seg: list[str] = []
    substs: list[str] = []
    word: list[str] | None = None
    prev, index, saw_gt, redirs = "", 0, False, False
    while index < len(line):
        char = line[index]
        if char == "#" and word is None:
            break
        if char.isspace() or _is_shell_op_at(line, index):
            if word is not None:
                seg.append("".join(word))
                word, saw_gt = None, False
            if _is_shell_op_at(line, index):
                op = _read_shell_op(line, index)
                seg, substs, prev, redirs = _push_shell_op(
                    op, seg, substs, prev, redirs, out
                )
                index += len(op)
            else:
                index += 1
            continue
        word = [] if word is None else word
        if (next_index := _consume_shell_atom(line, index, word, substs)) is not None:
            index = next_index
            continue
        saw_gt, redirs = _track_unquoted_gt(char, word, saw_gt, redirs)
        word.append(char)
        index += 1
    if word is not None:
        seg.append("".join(word))
    if seg or substs:
        out.append((prev, seg, substs, redirs))
    return out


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
        elif (base := PurePosixPath(word).name) == "time":
            index = _skip_time_flags(tokens, index + 1)
        elif base in {"env", "command", "exec", "sudo", "nohup", "bunx", "npx"}:
            index = _skip_flags(tokens, index + 1)
        elif (
            index + 1 < len(tokens) and (base, tokens[index + 1]) in TWO_WORD_LAUNCHERS
        ):
            index = _skip_flags(tokens, index + 2)
        else:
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
            index += 1
        elif flag.startswith("--unset="):
            active.discard(flag.split("=", 1)[1])
        index += 1
    return index


def _effective_segment_tokens(segment: list[str], exported_vars: set[str]) -> set[str]:
    active, index = set(exported_vars), 0
    while index < len(segment):
        word = segment[index]
        if word in SHELL_KEYWORDS:
            index += 1
        elif ENV_ASSIGN.match(word):
            var, val = word.split("=", 1)
            if var in MISE_TOKEN_VARS:
                if val.strip() != "":
                    active.add(var)
                else:
                    active.discard(var)
            index += 1
        elif (base := PurePosixPath(word).name) == "time":
            index = _skip_time_flags(segment, index + 1)
        elif base == "env":
            index = _apply_env_flags(segment, index + 1, active)
        else:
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
            return bool(_first_unauthenticated_mise(args[pos + 1], effective_tokens))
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

    def discard(self, names: set[str]) -> None:
        self.assigned.difference_update(names)
        self.exported.difference_update(names)
        for scope in self.scopes:
            scope.difference_update(names)

    def step_block(self, head: str) -> bool:
        if head in BLOCK_OPENERS:
            self.scopes.append(set())
            if head == "case":
                self.cases.append("word")
        elif head in BLOCK_BRANCHES:
            self.clear_top_scope()
        elif head in BLOCK_CLOSERS:
            self.clear_top_scope(pop=True)
            if head == "esac" and self.cases:
                self.cases.pop()
        else:
            return head in SHELL_KEYWORDS
        return True


def _record_token_assignment(
    var: str, val: str, state: _ShellState, *, export: bool, cond: bool
) -> None:
    if var not in MISE_TOKEN_VARS:
        return
    if val.strip() == "":
        state.discard({var})
        return
    if cond:
        return
    is_new = var not in (state.exported if export else state.assigned)
    state.assigned.add(var)
    if export:
        state.exported.add(var)
    if state.scopes and is_new:
        state.scopes[-1].add(var)


def _apply_export_segment(args: list[str], state: _ShellState, *, cond: bool) -> None:
    for arg in args:
        if arg.startswith("-"):
            continue
        if "=" in arg:
            var, val = arg.split("=", 1)
            _record_token_assignment(var, val, state, export=True, cond=cond)
        elif not cond and arg in state.assigned:
            if state.scopes and arg not in state.exported:
                state.scopes[-1].add(arg)
            state.exported.add(arg)


def _consume_control_keywords(
    segment: list[str],
    state: _ShellState,
    op: str,
    braces: list[tuple[_ShellState, bool, bool]],
) -> tuple[list[str], bool]:
    opened_brace = False
    while segment:
        if state.cases and state.cases[-1] != "body":
            if state.cases[-1] == "pattern" and segment[0] == "esac":
                state.step_block("esac")
                segment = segment[1:]
                continue
            break
        if segment[0] == "time":
            segment = segment[_skip_time_flags(segment, 1) :]
        elif segment[0] == "{":
            is_cond = op in {"&&", "||"}
            braces.append((state.copy(), op == "|", is_cond))
            if is_cond:
                state.scopes.append(set())
            opened_brace, segment = True, segment[1:]
        elif state.step_block(segment[0]):
            segment = segment[1:]
        else:
            break
    if state.cases and state.cases[-1] == "word" and "in" in segment:
        state.cases[-1] = "pattern"
    return ([] if state.cases and state.cases[-1] != "body" else segment), opened_brace


def _update_shell_token_state(
    segment: list[str], state: _ShellState, *, cond: bool
) -> bool:
    """Track export/unset/set -a state; returns True when segment is state-only."""
    if segment[0] == "set":
        if not cond and not state.scopes:
            if "-a" in segment[1:] or segment[1:3] == ["-o", "allexport"]:
                state.allexport = True
            elif "+a" in segment[1:] or segment[1:3] == ["+o", "allexport"]:
                state.allexport = False
        return True
    if segment[0] == "unset":
        state.discard(set(segment[1:]))
        return True
    if segment[0] == "export":
        _apply_export_segment(segment[1:], state, cond=cond)
        return True
    if all(ENV_ASSIGN.match(word) for word in segment):
        for word in segment:
            var, val = word.split("=", 1)
            _record_token_assignment(var, val, state, export=state.allexport, cond=cond)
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


def _close_brace_scope(
    state: _ShellState, braces: list[tuple[_ShellState, bool, bool]], *, piped: bool
) -> _ShellState:
    if not braces:
        return state
    saved, pipe_brace, cond_brace = braces.pop()
    if pipe_brace or piped:
        return saved
    if cond_brace:
        state.clear_top_scope(pop=True)
    return state


def _first_unauthenticated_mise(
    script: str, base_tokens: set[str]
) -> tuple[int, str] | None:
    if "mise" not in script:
        return None
    mise_vars: set[str] = set()
    state = _ShellState(set(base_tokens), set(base_tokens))
    subshell_stack: list[_ShellState] = []
    braces: list[tuple[_ShellState, bool, bool]] = []
    for offset, logical, _ in _logical_shell_lines(script):
        if match := MISE_ARRAY_ASSIGN.match(logical):
            mise_vars.add(match[1])
            continue
        segments = _split_shell_segments(logical)
        for idx, (op, raw, substs, _) in enumerate(segments):
            if any(_first_unauthenticated_mise(s, set(state.exported)) for s in substs):
                return offset, logical
            if not raw:
                state = _apply_shell_boundary(op, state, subshell_stack)
                continue
            piped = idx + 1 < len(segments) and segments[idx + 1][0] == "|"
            segment, opened = _consume_control_keywords(raw, state, op, braces)
            if segment and segment[0] == "}":
                state = _close_brace_scope(state, braces, piped=piped)
                continue
            cond = (not opened and op in {"&&", "||", "|"}) or piped
            if not segment or _update_shell_token_state(segment, state, cond=cond):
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
        if (v := merged.get(n)) is not None and str(v).strip()
    }


def _segment_redirects_to_github_env(segment: list[str]) -> bool:
    for i, tok in enumerate(segment):
        if tok.endswith(GITHUB_ENV_SUFFIXES) or (
            tok in {">", ">>", "1>", "1>>", "&>", "&>>"}
            and i + 1 < len(segment)
            and segment[i + 1] in GITHUB_ENV_TARGETS
        ):
            return True
    args = _skip_launcher_prefix(segment)
    return (
        bool(args)
        and PurePosixPath(args[0]).name == "tee"
        and any(t in GITHUB_ENV_TARGETS for t in args[1:])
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
    tokens = tokens[1:] if tokens[:1] == ["--"] else tokens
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
    escapes = False
    while payloads and len(p := payloads[0]) >= 2 and p[0] == "-":
        if not (set(p[1:]) <= {"n", "e", "E"}):
            break
        for ch in payloads.pop(0)[1:]:
            if ch in {"e", "E"}:
                escapes = ch == "e"
    if not payloads:
        return []
    joined = " ".join(payloads)
    return [_unescape_printf_text(joined) if escapes else joined]


def _segment_stdout_payloads(segment: list[str]) -> list[str]:
    args = _skip_launcher_prefix(segment)
    head = PurePosixPath(args[0]).name if args else ""
    if head not in {"echo", "printf"}:
        return []
    payloads: list[str] = []
    index = 1
    while index < len(args):
        tok = args[index]
        if tok in {">", ">>", "1>", "1>>", "2>", "2>>", "&>", "&>>"}:
            index += 2
        elif tok.startswith((">", "1>", "2>", "&>")):
            index += 1
        else:
            payloads.append(tok.split(">>", 1)[0].split(">", 1)[0])
            index += 1
    fn = _render_printf_payload if head == "printf" else _render_echo_payload
    return fn(payloads)


def _pipe_preserves_stdout(
    segs: list[tuple[str, list[str], list[str], bool]], idx: int
) -> bool:
    if idx + 1 >= len(segs) or segs[idx + 1][0] != "|":
        return True
    if (idx + 2 < len(segs) and segs[idx + 2][0] == "|") or segs[idx + 1][3]:
        return False
    args = _skip_launcher_prefix(segs[idx + 1][1])
    return bool(args) and PurePosixPath(args[0]).name == "tee"


@dataclass
class _GithubEnvCollector:
    added: set[str] = field(default_factory=set)
    cleared: set[str] = field(default_factory=set)
    heredoc: tuple[str, str, bool, bool, bool] | None = None
    brace: tuple[bool, list[tuple[list[str], bool, bool]]] | None = None

    def apply(self, texts: list[str], *, uncond: bool) -> None:
        for text in texts:
            for line in text.splitlines() or ([""] if text == "" else []):
                self._apply_line(line, uncond=uncond)

    def _record_value(self, var: str, *, nonempty: bool, uncond: bool) -> None:
        if var not in MISE_TOKEN_VARS:
            return
        if not nonempty:
            self.added.discard(var)
            self.cleared.add(var)
        elif uncond:
            self.cleared.discard(var)
            self.added.add(var)

    def _apply_line(self, line: str, *, uncond: bool) -> None:
        if self.heredoc is not None:
            var, delim, uncond_ne, any_ne, open_uncond = self.heredoc
            if line == delim:
                self.heredoc = None
                if open_uncond and uncond and uncond_ne:
                    self._record_value(var, nonempty=True, uncond=True)
                elif not any_ne or (open_uncond and not uncond_ne):
                    self._record_value(var, nonempty=False, uncond=uncond)
                return
            if line.strip():
                self.heredoc = (var, delim, uncond_ne or uncond, True, open_uncond)
            return
        if hmatch := GITHUB_ENV_HEREDOC_START.match(line):
            self.heredoc = (hmatch[1], hmatch[2], False, False, uncond)
        elif amatch := GITHUB_ENV_LINE_ASSIGN.match(line):
            self._record_value(
                amatch[1], nonempty=bool(amatch[2].strip()), uncond=uncond
            )

    def collect_segment(
        self, seg: list[str], heredoc: list[str], *, uncond: bool, stdout_ok: bool
    ) -> None:
        if seg[0] == "}":
            if self.brace is not None:
                brace_uncond, entries = self.brace
                outer_gh = _segment_redirects_to_github_env(seg)
                for texts, ok, is_direct in entries:
                    if is_direct or outer_gh:
                        self.apply(texts, uncond=brace_uncond and ok)
            self.brace = None
            return
        payloads = _segment_stdout_payloads(seg)
        if _segment_redirects_to_github_env(seg):
            extra = heredoc if any("<<" in token for token in seg) else []
            texts = [*payloads, *extra]
            if self.brace is not None:
                self.brace[1].append((texts, uncond, True))
            else:
                self.apply(texts, uncond=uncond)
        elif self.brace is not None and stdout_ok:
            self.brace[1].append((payloads, uncond, False))


def _update_control_depth(segment: list[str], depth: int) -> tuple[list[str], int]:
    while segment:
        head = segment[0]
        if head == "time":
            after = _skip_time_flags(segment, 1)
            if after < len(segment) and segment[after] in (BLOCK_OPENERS | {"{", "!"}):
                segment = segment[after:]
                continue
            break
        if head in BLOCK_OPENERS:
            depth += 1
        elif head in BLOCK_CLOSERS:
            depth = max(0, depth - 1)
        elif head not in BLOCK_BRANCHES and head not in {"then", "do", "!"}:
            break
        segment = segment[1:]
    return segment, depth


def _script_github_env_tokens(script: str) -> tuple[set[str], set[str]]:
    if "GITHUB_ENV" not in script:
        return set(), set()
    collector = _GithubEnvCollector()
    depth = 0
    for _, logical, heredoc_body in _logical_shell_lines(script):
        segments = _split_shell_segments(logical)
        for idx, (op, raw_segment, _, redirs_stdout) in enumerate(segments):
            segment, depth = _update_control_depth(raw_segment, depth)
            if segment and segment[0] == "{":
                collector.brace = (depth == 0 and op not in {"&&", "||"}, [])
                segment, depth = _update_control_depth(segment[1:], depth)
            if segment:
                uncond = depth == 0 and op not in {"&&", "||"}
                stdout_ok = not redirs_stdout and _pipe_preserves_stdout(segments, idx)
                collector.collect_segment(
                    segment, heredoc_body, uncond=uncond, stdout_ok=stdout_ok
                )
    return collector.added, collector.cleared


def _parse_simple_comparison(
    cond: str | None,
) -> tuple[str, str, tuple[str, str]] | None:
    text = cond.strip() if cond else ""
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2].strip()
    if not (m := SIMPLE_IF_CMP.match(text)):
        return None
    lhs, op, raw = m[1].lower(), m[2], m[3]
    if not lhs.startswith(IMMUTABLE_IF_CONTEXTS):
        return None
    if raw.startswith("'"):
        lit = ("str", raw[1:-1].replace("''", "'").lower())
    elif raw.lower() in {"true", "false"}:
        lit = ("bool", raw.lower())
    else:
        lit = ("int", str(int(raw)))
    return lhs, op, lit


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
    name: str, text: str, job_name: object, job: dict[str, object], wf_env: object
) -> list[str]:
    if not isinstance(steps := job.get("steps"), list):
        return []
    hits: list[str] = []
    events_by_var: dict[str, list[tuple[str | None, bool]]] = {}
    for index, step in enumerate(steps, 1):
        if not isinstance(step, dict) or not isinstance(
            run_text := step.get("run"), str
        ):
            continue
        cond = (str(v).strip() or None) if (v := step.get("if")) is not None else None
        env = _inherited_github_env(events_by_var, cond)
        tokens = _effective_env_tokens(wf_env, job.get("env"), env, step.get("env"))
        if found := _first_unauthenticated_mise(run_text, tokens):
            offset, hit_line = found
            raw_lines = run_text.splitlines()
            raw_hit = raw_lines[offset].strip() if offset < len(raw_lines) else hit_line
            first = next((s for r in raw_lines if (s := r.strip()) and s[0] != "#"), "")
            targets = (raw_hit, first)
            pos = next((p for t in targets if t and (p := text.find(t)) >= 0), -1)
            line_no = text.count("\n", 0, pos) + 1 if pos >= 0 else 1
            label = step.get("name") or f"#{index}"
            hits.append(
                f"{name}:{line_no} job {job_name} step {label!r} invokes mise "
                "without GITHUB_TOKEN, MISE_GITHUB_TOKEN or MISE_GITHUB_CREDENTIAL_COMMAND"
            )
        step_added, step_cleared = _script_github_env_tokens(run_text)
        for is_add, names in ((False, step_cleared), (True, step_added)):
            for var in names:
                events_by_var.setdefault(var, []).append((cond, is_add))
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
