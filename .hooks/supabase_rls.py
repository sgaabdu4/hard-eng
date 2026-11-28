"""SQL lexer and uncorrelated-InitPlan analyzer for RLS auth.uid()/jwt()/role() policies."""

import re
from collections.abc import Iterable

TableKey = tuple[str, str]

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
PG_FORMAT_SPEC = re.compile(
    r"%(?:%|(?:(?P<pos>[1-9]\d*)\$)?-?(?:(?P<wstar>\*(?:(?P<wpos>[1-9]\d*)\$)?)|\d+)?(?P<conv>[sIL]))"
)
PG_E_SIMPLE_ESCAPES = {
    "n": "\n",
    "r": "\r",
    "t": "\t",
    "b": "\b",
    "f": "\f",
}
TABLE_CONSTRAINT_STARTS = frozenset(
    {"constraint", "primary", "unique", "foreign", "check", "exclude", "like"}
)
TYPE_KEYWORDS = frozenset(
    {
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
    }
)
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
        "current_user",
        "session_user",
        "current_role",
        "current_date",
        "current_time",
        "current_timestamp",
        "localtime",
        "localtimestamp",
        "user",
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


def _decode_pg_hex(raw: str, idx: int, max_digits: int) -> tuple[str, int] | None:
    end = idx
    while (
        end < len(raw)
        and end - idx < max_digits
        and raw[end] in "0123456789abcdefABCDEF"
    ):
        end += 1
    if end == idx:
        return None
    code = int(raw[idx:end], 16)
    return (chr(code), end) if 0 <= code <= 0x10FFFF else None


def _decode_pg_escape(raw: str, idx: int) -> tuple[str, int]:
    ch = raw[idx]
    if ch in PG_E_SIMPLE_ESCAPES:
        return PG_E_SIMPLE_ESCAPES[ch], idx + 1
    if ch == "x" and (res := _decode_pg_hex(raw, idx + 1, 2)) is not None:
        return res
    if ch in "uU":
        need = 4 if ch == "u" else 8
        if (
            idx + 1 + need <= len(raw)
            and (res := _decode_pg_hex(raw, idx + 1, need))
            and res[1] == idx + 1 + need
        ):
            return res
    if ch in "01234567":
        end = idx + 1
        while end < len(raw) and end - idx < 3 and raw[end] in "01234567":
            end += 1
        return chr(int(raw[idx:end], 8)), end
    return ch, idx + 1


def _unescape_pg_e_string(raw: str) -> str:
    text = raw.replace("''", "'")
    if "\\" not in text:
        return text
    out: list[str] = []
    idx, length = 0, len(text)
    while idx < length:
        if text[idx] == "\\" and idx + 1 < length:
            decoded, idx = _decode_pg_escape(text, idx + 1)
            out.append(decoded)
        else:
            out.append(text[idx])
            idx += 1
    return "".join(out)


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
            _unescape_pg_e_string(text[index + 2 : end - 1]) if end >= index + 3 else ""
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
    cursor = idx
    while (
        cursor > start
        and tokens[cursor][0] == "WORD"
        and tokens[cursor][1] in TYPE_KEYWORDS
        and tokens[cursor - 1][0] == "WORD"
        and tokens[cursor - 1][1] in TYPE_KEYWORDS
    ):
        cursor -= 1
    if (
        cursor >= start + 2
        and tokens[cursor - 1][:2] == ("PUNCT", ":")
        and tokens[cursor - 2][:2] == ("PUNCT", ":")
    ):
        return True
    if cursor >= start + 1 and tokens[cursor - 1][:2] == ("WORD", "as"):
        return True
    return (
        cursor >= start + 4
        and tokens[cursor - 1][:2] == ("PUNCT", ".")
        and tokens[cursor - 3][:2] == ("PUNCT", ":")
        and tokens[cursor - 4][:2] == ("PUNCT", ":")
    )


def _is_typed_literal_type(
    tokens: list[tuple[str, str, int]], idx: int, end: int
) -> bool:
    if tokens[idx][0] != "WORD" or tokens[idx][1] not in TYPE_KEYWORDS:
        return False
    cursor = idx + 1
    while (
        cursor < end
        and tokens[cursor][0] == "WORD"
        and tokens[cursor][1] in TYPE_KEYWORDS
    ):
        cursor += 1
    return cursor < end and tokens[cursor][0] == "LIT"


def _parse_from_item(
    tokens: list[tuple[str, str, int]],
    idx: int,
    end: int,
    aliases: set[str],
    tables: set[TableKey],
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
    schema, table = "public", tokens[idx][1]
    refs.add(idx)
    idx += 1
    if (
        idx + 1 < end
        and tokens[idx][:2] == ("PUNCT", ".")
        and tokens[idx + 1][0] in {"WORD", "IDENT"}
    ):
        schema, table = table, tokens[idx + 1][1]
        refs.update({idx, idx + 1})
        idx += 2
    tables.add((schema, table))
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
) -> tuple[set[str], set[TableKey], set[int]] | None:
    aliases: set[str] = set()
    tables: set[TableKey] = set()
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
            idx, ok = _parse_from_item(tokens, idx + 1, end, aliases, tables, refs)
            if not ok:
                return None
            while depth == 0 and idx < end and tokens[idx][:2] == ("PUNCT", ","):
                idx, ok = _parse_from_item(tokens, idx + 1, end, aliases, tables, refs)
                if not ok:
                    return None
            continue
        idx += 1
    return aliases, tables, refs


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
    return _is_cast_type_position(tokens, idx, start) or _is_typed_literal_type(
        tokens, idx, end
    )


def _unqualified_from_col_allowed(
    col: str,
    local_tables: set[TableKey],
    outer_cols: set[str],
    table_columns: dict[TableKey, set[str]],
) -> bool:
    if not local_tables:
        return False
    if all(tbl in table_columns for tbl in local_tables):
        return any(col in table_columns[tbl] for tbl in local_tables)
    if any(col in table_columns.get(tbl, set()) for tbl in local_tables):
        return True
    return col not in outer_cols


def _check_initplan_ident(
    tokens: list[tuple[str, str, int]],
    idx: int,
    start: int,
    end: int,
    local_aliases: set[str],
    local_tables: set[TableKey],
    outer_cols: set[str],
    table_columns: dict[TableKey, set[str]],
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
    if _is_allowed_initplan_ident(
        tokens, idx, start, end, has_from=bool(local_aliases)
    ):
        return True
    return _unqualified_from_col_allowed(
        col=value,
        local_tables=local_tables,
        outer_cols=outer_cols,
        table_columns=table_columns,
    )


def _subquery_is_uncorrelated_initplan(
    tokens: list[tuple[str, str, int]],
    start: int,
    end: int,
    outer_cols: set[str],
    table_columns: dict[TableKey, set[str]],
) -> bool:
    collected = _collect_subquery_aliases(tokens, start, end)
    if collected is None:
        return False
    local_aliases, local_tables, ref_positions = collected
    skip = set(ref_positions)
    for idx in range(start + 2, end):
        if idx in skip or tokens[idx][0] not in {"WORD", "IDENT"}:
            continue
        if not _check_initplan_ident(
            tokens,
            idx,
            start,
            end,
            local_aliases,
            local_tables,
            outer_cols,
            table_columns,
            skip,
        ):
            return False
    return True


def _is_cached_scalar_select(
    tokens: list[tuple[str, str, int]],
    pairs: dict[int, int],
    pos: int,
    outer_cols: set[str],
    table_columns: dict[TableKey, set[str]],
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
    return _subquery_is_uncorrelated_initplan(
        tokens, open_idx, close_idx, outer_cols, table_columns
    )


def _policy_table_name(
    tokens: list[tuple[str, str, int]], start: int
) -> TableKey | None:
    idx = start + 2
    while idx + 1 < len(tokens):
        if tokens[idx][:2] == ("WORD", "on") and tokens[idx + 1][0] in {
            "WORD",
            "IDENT",
        }:
            if (
                idx + 3 < len(tokens)
                and tokens[idx + 2][:2] == ("PUNCT", ".")
                and tokens[idx + 3][0] in {"WORD", "IDENT"}
            ):
                return tokens[idx + 1][1], tokens[idx + 3][1]
            return "public", tokens[idx + 1][1]
        idx += 1
    return None


def _scan_outer_expr_cols(
    tokens: list[tuple[str, str, int]],
    start: int,
    end: int,
    pairs: dict[int, int],
    policy_table_short: str | None,
    out: set[str],
) -> None:
    idx = start
    while idx < end:
        if (
            tokens[idx][:2] == ("PUNCT", "(")
            and idx + 1 < end
            and tokens[idx + 1][:2] == ("WORD", "select")
            and (close := pairs.get(idx)) is not None
        ):
            idx = close + 1
            continue
        kind, value, _ = tokens[idx]
        if kind in {"WORD", "IDENT"}:
            prev_dot = idx > start and tokens[idx - 1][:2] == ("PUNCT", ".")
            next_dot = idx + 1 < end and tokens[idx + 1][:2] == ("PUNCT", ".")
            if prev_dot:
                if (
                    policy_table_short
                    and idx >= start + 2
                    and tokens[idx - 2][1] == policy_table_short
                    and not (idx + 1 < end and tokens[idx + 1][:2] == ("PUNCT", "("))
                ):
                    out.add(value)
            elif not next_dot and not _is_allowed_initplan_ident(
                tokens, idx, start, end, has_from=True
            ):
                out.add(value)
        idx += 1


def _policy_outer_columns(
    tokens: list[tuple[str, str, int]],
    start: int,
    pairs: dict[int, int],
    policy_table: TableKey | None,
) -> set[str]:
    found: set[str] = set()
    short = policy_table[1] if policy_table else None
    idx = start + 2
    while idx < len(tokens):
        open_idx: int | None = None
        if (
            tokens[idx][:2] == ("WORD", "using")
            and idx + 1 < len(tokens)
            and tokens[idx + 1][:2] == ("PUNCT", "(")
        ):
            open_idx = idx + 1
        elif (
            tokens[idx][:2] == ("WORD", "with")
            and idx + 2 < len(tokens)
            and tokens[idx + 1][:2] == ("WORD", "check")
            and tokens[idx + 2][:2] == ("PUNCT", "(")
        ):
            open_idx = idx + 2
        if open_idx is not None and (close := pairs.get(open_idx)) is not None:
            _scan_outer_expr_cols(tokens, open_idx + 1, close, pairs, short, found)
            idx = close + 1
            continue
        idx += 1
    return found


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
    table_columns: dict[TableKey, set[str]],
) -> list[tuple[int, str]]:
    start = _policy_start_index(tokens)
    if start is None:
        return []
    policy_table = _policy_table_name(tokens, start)
    pairs = _paren_pairs(tokens)
    outer_cols = set(table_columns.get(policy_table, set())) if policy_table else set()
    outer_cols |= _policy_outer_columns(tokens, start, pairs, policy_table)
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
            and not _is_cached_scalar_select(
                tokens, pairs, pos, outer_cols, table_columns
            )
        ):
            hits.append((line, f"auth.{tokens[pos + 2][1]}()"))
    return hits


def _step_depth(tok: tuple[str, str, int], depth: int) -> int:
    if tok[:2] == ("PUNCT", "("):
        return depth + 1
    if tok[:2] == ("PUNCT", ")"):
        return max(0, depth - 1)
    return depth


def _split_top_level(
    tokens: list[tuple[str, str, int]],
    delim: tuple[tuple[str, str], ...],
    *,
    drop_empty: bool = False,
) -> list[list[tuple[str, str, int]]]:
    parts: list[list[tuple[str, str, int]]] = []
    current: list[tuple[str, str, int]] = []
    depth, idx, step = 0, 0, len(delim)
    while idx < len(tokens):
        if depth == 0 and tuple(t[:2] for t in tokens[idx : idx + step]) == delim:
            if current or not drop_empty:
                parts.append(current)
            current = []
            idx += step
            continue
        depth = _step_depth(tokens[idx], depth)
        current.append(tokens[idx])
        idx += 1
    if current or not drop_empty:
        parts.append(current)
    return parts


def _parse_qualified_table(
    stmt: list[tuple[str, str, int]], idx: int
) -> tuple[TableKey, int] | None:
    if idx >= len(stmt) or stmt[idx][0] not in {"WORD", "IDENT"}:
        return None
    schema, table = "public", stmt[idx][1]
    idx += 1
    if (
        idx + 1 < len(stmt)
        and stmt[idx][:2] == ("PUNCT", ".")
        and stmt[idx + 1][0] in {"WORD", "IDENT"}
    ):
        schema, table = table, stmt[idx + 1][1]
        idx += 2
    return (schema, table), idx


def _parse_create_table_cols(
    stmt: list[tuple[str, str, int]], out: dict[TableKey, set[str]]
) -> None:
    idx = 1
    while idx < len(stmt) and stmt[idx][:2] in {
        ("WORD", "temp"),
        ("WORD", "temporary"),
        ("WORD", "unlogged"),
        ("WORD", "global"),
        ("WORD", "local"),
    }:
        idx += 1
    if idx >= len(stmt) or stmt[idx][:2] != ("WORD", "table"):
        return
    idx += 1
    if [t[:2] for t in stmt[idx : idx + 3]] == [
        ("WORD", "if"),
        ("WORD", "not"),
        ("WORD", "exists"),
    ]:
        idx += 3
    parsed = _parse_qualified_table(stmt, idx)
    if parsed is None:
        return
    key, idx = parsed
    if idx >= len(stmt) or stmt[idx][:2] != ("PUNCT", "("):
        return
    close = _paren_pairs(stmt).get(idx)
    if close is None:
        return
    cols = out.setdefault(key, set())
    for item in _split_top_level(
        stmt[idx + 1 : close], (("PUNCT", ","),), drop_empty=True
    ):
        if item[0][0] in {"WORD", "IDENT"} and not (
            item[0][0] == "WORD" and item[0][1] in TABLE_CONSTRAINT_STARTS
        ):
            cols.add(item[0][1])


def _parse_alter_table_cols(
    stmt: list[tuple[str, str, int]], out: dict[TableKey, set[str]]
) -> None:
    if len(stmt) < 5 or stmt[1][:2] != ("WORD", "table"):
        return
    idx = 2
    if [t[:2] for t in stmt[idx : idx + 2]] == [("WORD", "if"), ("WORD", "exists")]:
        idx += 2
    if idx < len(stmt) and stmt[idx][:2] == ("WORD", "only"):
        idx += 1
    parsed = _parse_qualified_table(stmt, idx)
    if parsed is None:
        return
    key, idx = parsed
    cols = out.setdefault(key, set())
    for part in _split_top_level(stmt[idx:], (("PUNCT", ","),), drop_empty=True):
        if part[0][:2] != ("WORD", "add"):
            continue
        pos = 1 + (1 if part[1:2] and part[1][:2] == ("WORD", "column") else 0)
        if [t[:2] for t in part[pos : pos + 3]] == [
            ("WORD", "if"),
            ("WORD", "not"),
            ("WORD", "exists"),
        ]:
            pos += 3
        if (
            pos < len(part)
            and part[pos][0] in {"WORD", "IDENT"}
            and not (part[pos][0] == "WORD" and part[pos][1] in TABLE_CONSTRAINT_STARTS)
        ):
            cols.add(part[pos][1])


def _collect_table_columns(
    statements: list[list[tuple[str, str, int]]],
) -> dict[TableKey, set[str]]:
    out: dict[TableKey, set[str]] = {}
    for stmt in statements:
        if stmt and stmt[0][:2] == ("WORD", "create"):
            _parse_create_table_cols(stmt, out)
        elif stmt and stmt[0][:2] == ("WORD", "alter"):
            _parse_alter_table_cols(stmt, out)
    return out


def collect_sql_table_columns(texts: Iterable[str]) -> dict[TableKey, set[str]]:
    """Collect schema-qualified table columns across a sequence of SQL migration files."""
    known: dict[TableKey, set[str]] = {}
    for text in texts:
        lowered = text.lower()
        if "table" not in lowered:
            continue
        for key, cols in _collect_table_columns(_sql_statements(text)).items():
            known.setdefault(key, set()).update(cols)
    return known


def _eval_pg_format(fmt: str, args: list[str | None]) -> str:
    next_idx = 0

    def repl(match: re.Match[str]) -> str:
        nonlocal next_idx
        if match.group(0) == "%%":
            return "%"
        if pos := match.group("pos"):
            arg_idx = int(pos) - 1
            next_idx = arg_idx + 1
        else:
            arg_idx = next_idx
            next_idx += 1
        if match.group("wstar") and not match.group("wpos"):
            next_idx += 1
        val = args[arg_idx] if 0 <= arg_idx < len(args) else None
        conv = match.group("conv")
        if conv == "I":
            return '"' + (val or "dyn_ident").replace('"', '""') + '"'
        if conv == "L":
            return "'" + (val or "dyn_lit").replace("'", "''") + "'"
        return val if val is not None else "dyn_expr"

    return PG_FORMAT_SPEC.sub(repl, fmt)


def _format_call_open_paren(tokens: list[tuple[str, str, int]]) -> int | None:
    if (
        len(tokens) >= 3
        and tokens[0][0] in {"WORD", "IDENT"}
        and tokens[0][1] == "format"
        and tokens[1][:2] == ("PUNCT", "(")
    ):
        return 1
    if (
        len(tokens) >= 5
        and tokens[0][0] in {"WORD", "IDENT"}
        and tokens[0][1] == "pg_catalog"
        and tokens[1][:2] == ("PUNCT", ".")
        and tokens[2][0] in {"WORD", "IDENT"}
        and tokens[2][1] == "format"
        and tokens[3][:2] == ("PUNCT", "(")
    ):
        return 3
    return None


def _eval_sql_atom(tokens: list[tuple[str, str, int]]) -> str | None:
    if not tokens:
        return None
    if (
        tokens[0][:2] == ("PUNCT", "(")
        and _paren_pairs(tokens).get(0) == len(tokens) - 1
    ):
        return _eval_sql_expr(tokens[1:-1])[0]
    if len(tokens) == 1 and tokens[0][0] in {"LIT", "DOLLAR"}:
        return tokens[0][1]
    open_idx = _format_call_open_paren(tokens)
    if open_idx is not None and _paren_pairs(tokens).get(open_idx) == len(tokens) - 1:
        arg_lists = _split_top_level(
            tokens[open_idx + 1 : -1], (("PUNCT", ","),), drop_empty=True
        )
        evaluated = [_eval_sql_expr(arg)[0] for arg in arg_lists]
        if evaluated and isinstance(evaluated[0], str):
            return _eval_pg_format(evaluated[0], evaluated[1:])
    return None


def _eval_sql_expr(tokens: list[tuple[str, str, int]]) -> tuple[str | None, int]:
    if not tokens:
        return None, 1
    line = tokens[0][2]
    parts = _split_top_level(tokens, (("PUNCT", "|"), ("PUNCT", "|")))
    evaluated = [_eval_sql_atom(part) for part in parts]
    if not any(isinstance(val, str) for val in evaluated):
        return None, line
    return "".join(val if val is not None else "dyn_expr" for val in evaluated), line


def _execute_clause_bodies(
    tokens: list[tuple[str, str, int]],
) -> list[tuple[str, int]]:
    expr: list[tuple[str, str, int]] = []
    depth = 0
    for tok in tokens:
        if depth == 0 and tok[0] == "WORD" and tok[1] in {"into", "using"}:
            break
        depth = _step_depth(tok, depth)
        expr.append(tok)
    body, line = _eval_sql_expr(expr)
    return [(body, line)] if body else []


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


def uncached_rls_auth_lines(
    text: str,
    line_offset: int = 0,
    table_columns: dict[TableKey, set[str]] | None = None,
) -> list[tuple[int, str]]:
    """Return (1-based line, call) for each unwrapped auth.uid/jwt/role() inside CREATE/ALTER POLICY (including DO/EXECUTE)."""
    lowered = text.lower()
    if "policy" not in lowered or "auth" not in lowered:
        return []
    statements = _sql_statements(text)
    known: dict[TableKey, set[str]] = (
        {key: set(cols) for key, cols in table_columns.items()} if table_columns else {}
    )
    for tbl, cols in _collect_table_columns(statements).items():
        known.setdefault(tbl, set()).update(cols)
    hits: list[tuple[int, str]] = []
    for stmt in statements:
        hits.extend(
            (line + line_offset, call)
            for line, call in _policy_uncached_calls(stmt, known)
        )
        for body, body_line in _executed_sql_bodies(stmt):
            hits.extend(
                uncached_rls_auth_lines(body, line_offset + body_line - 1, known)
            )
    return hits


def uncached_rls_auth_hits(name: str, text: str) -> list[str]:
    return [
        f"{name}:{line} calls {call} inside CREATE/ALTER POLICY without (SELECT {call})"
        for line, call in uncached_rls_auth_lines(text)
    ]
