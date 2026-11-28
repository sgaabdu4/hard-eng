"""SQL lexer and uncorrelated-InitPlan analyzer for RLS auth.uid()/jwt()/role() policies."""

import re

DOLLAR_TAG = re.compile(r"\$(?:[A-Za-z_][A-Za-z0-9_]*)?\$")
SQL_WORD = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
RLS_AUTH_FUNCTIONS = frozenset({"uid", "jwt", "role"})
RLS_AUTH_HEADER = (
    "HE-HOT-PATH: Wrap auth.uid(), auth.jwt() and auth.role() in (SELECT ...) "
    "inside CREATE/ALTER POLICY so Postgres caches the result once per query instead of per row."
)
ALLOWED_SCHEMAS = frozenset({"auth", "pg_catalog"})
CLAUSE_KEYWORDS = frozenset(
    {
        "from",
        "where",
        "join",
        "inner",
        "left",
        "right",
        "full",
        "outer",
        "cross",
        "natural",
        "on",
        "using",
        "group",
        "order",
        "by",
        "asc",
        "desc",
        "nulls",
        "first",
        "last",
        "having",
        "limit",
        "offset",
        "fetch",
        "next",
        "rows",
        "only",
        "union",
        "intersect",
        "except",
        "all",
        "any",
        "some",
        "exists",
    }
)
ALIAS_STOP_WORDS = CLAUSE_KEYWORDS | frozenset({"set", "for", "window", "lateral"})
PLPGSQL_STMT_STARTS = frozenset({"begin", "then", "else", "loop", "declare"})
INITPLAN_SAFE_WORDS = frozenset(
    {
        "select",
        "null",
        "true",
        "false",
        "and",
        "or",
        "not",
        "is",
        "in",
        "like",
        "ilike",
        "between",
        "case",
        "when",
        "then",
        "else",
        "end",
        "as",
        "cast",
        "distinct",
        "array",
        "text",
        "uuid",
        "int",
        "int2",
        "int4",
        "int8",
        "integer",
        "bigint",
        "smallint",
        "numeric",
        "decimal",
        "real",
        "float",
        "float4",
        "float8",
        "boolean",
        "bool",
        "json",
        "jsonb",
        "varchar",
        "char",
        "character",
        "varying",
        "timestamptz",
        "timestamp",
        "date",
        "time",
        "interval",
        "regrole",
        "double",
        "precision",
        "with",
        "without",
        "zone",
        "current_user",
        "session_user",
        "current_role",
    }
)


def _skip_block_comment(text: str, index: int) -> tuple[int, int]:
    depth, newlines, position = 1, 0, index + 2
    while position < len(text) and depth:
        if text.startswith("/*", position):
            depth += 1
            position += 2
        elif text.startswith("*/", position):
            depth -= 1
            position += 2
        else:
            newlines += text[position] == "\n"
            position += 1
    return position, newlines


def _skip_quoted(
    text: str, index: int, quote: str, backslash: bool = False
) -> tuple[int, int]:
    newlines, position = 0, index + 1
    while position < len(text):
        char = text[position]
        if backslash and char == "\\" and position + 1 < len(text):
            newlines += text[position + 1] == "\n"
            position += 2
        elif char == quote:
            if position + 1 < len(text) and text[position + 1] == quote:
                position += 2
            else:
                return position + 1, newlines
        else:
            newlines += char == "\n"
            position += 1
    return position, newlines


def _skip_dollar_quote(text: str, index: int, tag: str) -> tuple[int, int]:
    close = text.find(tag, index + len(tag))
    end = len(text) if close < 0 else close + len(tag)
    return end, text.count("\n", index, end)


def _next_sql_token(
    text: str, index: int, line: int
) -> tuple[int, int, tuple[str, str, int] | None]:
    char = text[index]
    if char.isspace():
        return index + 1, line + (char == "\n"), None
    if text.startswith("--", index):
        end = text.find("\n", index + 2)
        return (len(text), line, None) if end < 0 else (end + 1, line + 1, None)
    if text.startswith("/*", index):
        end, added = _skip_block_comment(text, index)
        return end, line + added, None
    if char in "eE" and text[index + 1 : index + 2] == "'":
        end, added = _skip_quoted(text, index + 1, "'", backslash=True)
        body = (
            text[index + 2 : end - 1].replace("''", "'").replace("\\'", "'")
            if end >= index + 3
            else ""
        )
        return end, line + added, ("LIT", body, line)
    if char == "'":
        end, added = _skip_quoted(text, index, "'")
        body = text[index + 1 : end - 1].replace("''", "'") if end >= index + 2 else ""
        return end, line + added, ("LIT", body, line)
    if char == '"':
        end, added = _skip_quoted(text, index, '"')
        ident = text[index + 1 : end - 1].replace('""', '"')
        return end, line + added, ("IDENT", ident, line)
    if char == "$" and (dollar := DOLLAR_TAG.match(text, index)):
        tag = dollar[0]
        end, added = _skip_dollar_quote(text, index, tag)
        body = (
            text[index + len(tag) : end - len(tag)]
            if end >= index + 2 * len(tag)
            else ""
        )
        return end, line + added, ("DOLLAR", body, line)
    if word := SQL_WORD.match(text, index):
        return word.end(), line, ("WORD", word[0].lower(), line)
    return index + 1, line, ("PUNCT", char, line)


def _sql_statements(text: str) -> list[list[tuple[str, str, int]]]:
    statements: list[list[tuple[str, str, int]]] = []
    current: list[tuple[str, str, int]] = []
    index, line = 0, 1
    while index < len(text):
        index, line, token = _next_sql_token(text, index, line)
        if token is None:
            continue
        if token[0] == "PUNCT" and token[1] == ";":
            if current:
                statements.append(current)
                current = []
        else:
            current.append(token)
    if current:
        statements.append(current)
    return statements


def _paren_pairs(tokens: list[tuple[str, str, int]]) -> dict[int, int]:
    stack: list[int] = []
    pairs: dict[int, int] = {}
    for index, (kind, value, _) in enumerate(tokens):
        if kind == "PUNCT" and value == "(":
            stack.append(index)
        elif kind == "PUNCT" and value == ")" and stack:
            pairs[stack.pop()] = index
    return pairs


def _is_cast_type_position(
    tokens: list[tuple[str, str, int]], idx: int, start: int
) -> bool:
    if (
        idx >= start + 2
        and tokens[idx - 1][:2] == ("PUNCT", ":")
        and tokens[idx - 2][:2] == ("PUNCT", ":")
    ):
        return True
    if idx >= start + 1 and tokens[idx - 1][:2] == ("WORD", "as"):
        return True
    return (
        idx >= start + 4
        and tokens[idx - 1][:2] == ("PUNCT", ".")
        and tokens[idx - 3][:2] == ("PUNCT", ":")
        and tokens[idx - 4][:2] == ("PUNCT", ":")
    )


def _parse_from_item(
    tokens: list[tuple[str, str, int]],
    idx: int,
    end: int,
    aliases: set[str],
    refs: set[int],
) -> tuple[int, bool]:
    if idx < end and tokens[idx][:2] == ("WORD", "only"):
        refs.add(idx)
        idx += 1
    if (
        idx >= end
        or tokens[idx][:2] == ("WORD", "lateral")
        or tokens[idx][:2] == ("PUNCT", "(")
    ):
        return idx, False
    if tokens[idx][0] not in {"WORD", "IDENT"}:
        return idx, False
    table = tokens[idx][1]
    refs.add(idx)
    idx += 1
    if (
        idx + 1 < end
        and tokens[idx][:2] == ("PUNCT", ".")
        and tokens[idx + 1][0] in {"WORD", "IDENT"}
    ):
        table = tokens[idx + 1][1]
        refs.update({idx, idx + 1})
        idx += 2
    if idx < end and tokens[idx][:2] == ("WORD", "as"):
        refs.add(idx)
        idx += 1
    if (
        idx < end
        and tokens[idx][0] in {"WORD", "IDENT"}
        and not (tokens[idx][0] == "WORD" and tokens[idx][1] in ALIAS_STOP_WORDS)
    ):
        aliases.add(tokens[idx][1])
        refs.add(idx)
        idx += 1
    else:
        aliases.add(table)
    return idx, True


def _collect_subquery_aliases(
    tokens: list[tuple[str, str, int]], start: int, end: int
) -> tuple[set[str], set[int]] | None:
    aliases: set[str] = set()
    refs: set[int] = set()
    depth, idx = 0, start + 2
    while idx < end:
        kind, value, _ = tokens[idx]
        if kind == "PUNCT" and value == "(":
            depth += 1
            idx += 1
            continue
        if kind == "PUNCT" and value == ")":
            depth = max(0, depth - 1)
            idx += 1
            continue
        if depth == 0 and kind == "WORD" and value in {"from", "join"}:
            idx, ok = _parse_from_item(tokens, idx + 1, end, aliases, refs)
            if not ok:
                return None
            while depth == 0 and idx < end and tokens[idx][:2] == ("PUNCT", ","):
                idx, ok = _parse_from_item(tokens, idx + 1, end, aliases, refs)
                if not ok:
                    return None
            continue
        idx += 1
    return aliases, refs


def _is_allowed_initplan_ident(
    tokens: list[tuple[str, str, int]],
    idx: int,
    start: int,
    end: int,
    *,
    has_from: bool = False,
) -> bool:
    kind, value, _ = tokens[idx]
    if kind == "WORD" and (
        value in INITPLAN_SAFE_WORDS or (has_from and value in CLAUSE_KEYWORDS)
    ):
        return True
    if idx + 1 < end and tokens[idx + 1][:2] == ("PUNCT", "("):
        return True
    return _is_cast_type_position(tokens, idx, start)


def _check_initplan_ident(
    tokens: list[tuple[str, str, int]],
    idx: int,
    start: int,
    end: int,
    local_aliases: set[str],
    skip: set[int],
) -> bool:
    kind, value, _ = tokens[idx]
    if kind == "WORD" and value == "lateral":
        return False
    has_dot_rhs = (
        idx + 2 < end
        and tokens[idx + 1][:2] == ("PUNCT", ".")
        and tokens[idx + 2][0] in {"WORD", "IDENT"}
    )
    if _is_cast_type_position(tokens, idx, start):
        if has_dot_rhs:
            skip.add(idx + 2)
        return True
    if has_dot_rhs:
        is_func = idx + 3 < end and tokens[idx + 3][:2] == ("PUNCT", "(")
        if (is_func and value in ALLOWED_SCHEMAS) or (
            not is_func and value in local_aliases
        ):
            skip.add(idx + 2)
            return True
        return False
    return _is_allowed_initplan_ident(
        tokens, idx, start, end, has_from=bool(local_aliases)
    )


def _subquery_is_uncorrelated_initplan(
    tokens: list[tuple[str, str, int]], start: int, end: int
) -> bool:
    collected = _collect_subquery_aliases(tokens, start, end)
    if collected is None:
        return False
    local_aliases, ref_positions = collected
    skip = set(ref_positions)
    for idx in range(start + 2, end):
        if idx in skip or tokens[idx][0] not in {"WORD", "IDENT"}:
            continue
        if not _check_initplan_ident(tokens, idx, start, end, local_aliases, skip):
            return False
    return True


def _is_cached_scalar_select(
    tokens: list[tuple[str, str, int]], pairs: dict[int, int], pos: int
) -> bool:
    enclosing = [
        (open_idx, close_idx)
        for open_idx, close_idx in pairs.items()
        if open_idx < pos < close_idx
        and open_idx + 1 < close_idx
        and tokens[open_idx + 1][:2] == ("WORD", "select")
    ]
    if not enclosing:
        return False
    open_idx, close_idx = max(enclosing, key=lambda span: span[0])
    return _subquery_is_uncorrelated_initplan(tokens, open_idx, close_idx)


def _policy_start_index(tokens: list[tuple[str, str, int]]) -> int | None:
    if (
        len(tokens) >= 7
        and tokens[0][0] == "WORD"
        and tokens[0][1] in {"create", "alter"}
        and tokens[1][:2] == ("WORD", "policy")
    ):
        return 0
    for idx in range(1, len(tokens) - 6):
        if (
            tokens[idx - 1][0] == "WORD"
            and tokens[idx - 1][1] in PLPGSQL_STMT_STARTS
            and tokens[idx][0] == "WORD"
            and tokens[idx][1] in {"create", "alter"}
            and tokens[idx + 1][:2] == ("WORD", "policy")
        ):
            return idx
    return None


def _policy_uncached_calls(
    tokens: list[tuple[str, str, int]],
) -> list[tuple[int, str]]:
    start = _policy_start_index(tokens)
    if start is None:
        return []
    pairs = _paren_pairs(tokens)
    hits: list[tuple[int, str]] = []
    for pos in range(start + 2, len(tokens) - 4):
        kind, value, line = tokens[pos]
        if (
            kind in {"WORD", "IDENT"}
            and value == "auth"
            and tokens[pos + 1][:2] == ("PUNCT", ".")
            and tokens[pos + 2][0] in {"WORD", "IDENT"}
            and tokens[pos + 2][1] in RLS_AUTH_FUNCTIONS
            and tokens[pos + 3][:2] == ("PUNCT", "(")
            and tokens[pos + 4][:2] == ("PUNCT", ")")
            and not _is_cached_scalar_select(tokens, pairs, pos)
        ):
            hits.append((line, f"auth.{tokens[pos + 2][1]}()"))
    return hits


def _execute_clause_bodies(
    tokens: list[tuple[str, str, int]],
) -> list[tuple[str, int]]:
    bodies: list[tuple[str, int]] = []
    depth = 0
    for kind, val, tok_line in tokens:
        if (kind, val) == ("PUNCT", "("):
            depth += 1
        elif (kind, val) == ("PUNCT", ")"):
            depth = max(0, depth - 1)
        elif depth == 0 and kind == "WORD" and val in {"into", "using"}:
            break
        elif kind in {"DOLLAR", "LIT"} and val:
            bodies.append((val, tok_line))
    return bodies


def _executed_sql_bodies(
    stmt: list[tuple[str, str, int]],
) -> list[tuple[str, int]]:
    if stmt and stmt[0][:2] == ("WORD", "do"):
        return [
            (body, body_line)
            for kind, body, body_line in stmt[1:]
            if kind in {"DOLLAR", "LIT"} and body
        ]
    bodies: list[tuple[str, int]] = []
    for idx, token in enumerate(stmt):
        if token[:2] == ("WORD", "execute"):
            bodies.extend(_execute_clause_bodies(stmt[idx + 1 :]))
    return bodies


def uncached_rls_auth_lines(text: str, line_offset: int = 0) -> list[tuple[int, str]]:
    """Return (1-based line, call) for each unwrapped auth.uid/jwt/role() inside CREATE/ALTER POLICY (including DO/EXECUTE)."""
    lowered = text.lower()
    if "policy" not in lowered or "auth" not in lowered:
        return []
    hits: list[tuple[int, str]] = []
    for stmt in _sql_statements(text):
        hits.extend(
            (line + line_offset, call) for line, call in _policy_uncached_calls(stmt)
        )
        for body, body_line in _executed_sql_bodies(stmt):
            hits.extend(uncached_rls_auth_lines(body, line_offset + body_line - 1))
    return hits


def uncached_rls_auth_hits(name: str, text: str) -> list[str]:
    return [
        f"{name}:{line} calls {call} inside CREATE/ALTER POLICY without (SELECT {call})"
        for line, call in uncached_rls_auth_lines(text)
    ]
