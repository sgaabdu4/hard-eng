"""Test-source inspection shared by plan_order and regression_red: grouped JS/Dart titles, loop-scoped template matching, inline Rust/Python boundaries, and Pin rows."""

from __future__ import annotations

import re
from collections.abc import Callable
from pathlib import Path, PurePosixPath
from typing import TYPE_CHECKING

from py_test_boundaries import (
    has_py_test,
    py_non_test_dump,
    splice_python_tests,
)
from requirement_registry import RUST_TEST_ATTR

if TYPE_CHECKING:
    from plan_order import Branch, OrderedRows

__all__ = ["has_py_test", "splice_python_tests"]

PIN_ROW = "- [ ] Pin:"
PIN_FORM = (
    f"that starts `{PIN_ROW}` and names, each in backticks, the test as "
    "`<test path>::<test>` and each file that the refactor changes"
)

RUST_CFG_TEST = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
RUST_OUTER_ATTR = re.compile(r"^\s*#\s*\[")
RUST_NOISE = re.compile(r'"(?:\\.|[^"\\])*"|//.*$')
INTERP_PART = re.compile(r"\$\{[^}\n]*\}")
JS_GROUPS = ("describe",)
DART_GROUPS = ("group",)
TEMPLATE_SUFFIXES = frozenset(
    {".dart", ".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts", ".cts"}
)
REGEX_PREV_CHARS = frozenset("([=,;:!?&|+-*~%^<>{}\n")
REGEX_PREV_WORDS = frozenset(
    {"return", "case", "throw", "typeof", "void", "delete", "in", "of", "new"}
    | {"await", "yield", "else", "do"}
)
_MOD = r"(?:\.(?:only|skip|todo|each|concurrent|serial|failing|if|skipIf))*"
_ARG_MODS = (".each", ".if", ".skipIf")
_SKIP = (
    r"//[^\n]*|/\*[\s\S]*?\*/|\"(?:\\.|[^\"\\])*\"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`"
)
TITLE_TOKENS: dict[tuple[str, ...], re.Pattern[str]] = {
    JS_GROUPS: re.compile(
        rf"(?:{_SKIP})|([{{}}])|(?<![\w.$])(describe|test|it)({_MOD})\b"
    ),
    DART_GROUPS: re.compile(
        rf"(?:{_SKIP})|([{{}}])|(?<![\w.$])(group|test|testWidgets)({_MOD})\b"
    ),
}
FOR_LOOP_EXPR = re.compile(r"\bfor\s*\([^()]*\b(?:of|in)\s+([^);]+)\)")
FOREACH_EXPR = re.compile(r"(\[[^\]]*\]|[A-Za-z_$][\w$.]*)\s*\.\s*forEach\s*\(")


def _scan_regex_end(text: str, start: int) -> int | None:
    i, n, in_class = start + 1, len(text), False
    while i < n:
        ch = text[i]
        if ch == "\n":
            return None
        if ch == "\\":
            i += 2
            continue
        if ch == "[":
            in_class = True
        elif ch == "]":
            in_class = False
        elif ch == "/" and not in_class:
            return i + 1
        i += 1
    return None


def _scan_quoted_end(text: str, start: int, quote: str) -> int:
    i, n = start + 1, len(text)
    while i < n:
        ch = text[i]
        if ch == "\\":
            i += 2
            continue
        if ch == quote:
            return i + 1
        i += 1
    return n


def _regex_allowed(text: str, pos: int) -> bool:
    j = pos - 1
    while j >= 0 and text[j] in " \t\r":
        j -= 1
    if j < 0 or text[j] in REGEX_PREV_CHARS:
        return True
    if text[j].isalnum() or text[j] in "_$":
        start = j
        while start > 0 and (text[start - 1].isalnum() or text[start - 1] in "_$"):
            start -= 1
        return text[start : j + 1] in REGEX_PREV_WORDS
    return False


def _mask_js_regex(text: str) -> str:
    """Replace JS/TS regex literals with spaces so braces inside `/\\}/` do not skew group depth."""
    if "/" not in text:
        return text
    out: list[str] = []
    i, n = 0, len(text)
    while i < n:
        ch = text[i]
        if ch in "\"'`":
            end = _scan_quoted_end(text, i, ch)
            out.append(text[i:end])
            i = end
        elif ch == "/" and i + 1 < n and text[i + 1] == "/":
            end = text.find("\n", i)
            end = n if end < 0 else end
            out.append(text[i:end])
            i = end
        elif ch == "/" and i + 1 < n and text[i + 1] == "*":
            end = text.find("*/", i + 2)
            end = n if end < 0 else end + 2
            out.append(text[i:end])
            i = end
        elif ch == "/" and _regex_allowed(text, i):
            end = _scan_regex_end(text, i)
            if end is not None:
                out.append(" " * (end - i))
                i = end
            else:
                out.append(ch)
                i += 1
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def _skip_ws(text: str, pos: int) -> int:
    n = len(text)
    while pos < n and text[pos] in " \t\r\n":
        pos += 1
    return pos


def _skip_call_arg(text: str, pos: int) -> int | None:
    i, n = _skip_ws(text, pos), len(text)
    if i >= n:
        return None
    if text[i] == "`":
        return _scan_quoted_end(text, i, "`")
    if text[i] != "(":
        return None
    depth = 0
    while i < n:
        ch = text[i]
        if ch in "\"'`":
            i = _scan_quoted_end(text, i, ch)
            continue
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return None


def _read_call_title(text: str, pos: int) -> tuple[str, bool, int, int] | None:
    i, n = _skip_ws(text, pos), len(text)
    if i >= n or text[i] != "(":
        return None
    i = _skip_ws(text, i + 1)
    if i >= n or text[i] not in "\"'`":
        return None
    quote = text[i]
    end = _scan_quoted_end(text, i, quote)
    if end <= i + 2 or text[end - 1] != quote or "\n" in text[i + 1 : end - 1]:
        return None
    return text[i + 1 : end - 1], quote == "`", i, end


def _extract_declarations(
    text: str, group_calls: tuple[str, ...]
) -> list[tuple[tuple[str, ...], str, bool, tuple[int, int], str | None]]:
    scanned = text if group_calls == DART_GROUPS else _mask_js_regex(text)
    stack: list[tuple[int, str]] = []
    found: list[tuple[tuple[str, ...], str, bool, tuple[int, int], str | None]] = []
    depth = 0
    for match in TITLE_TOKENS[group_calls].finditer(scanned):
        brace, call, mods = match.group(1), match.group(2), match.group(3) or ""
        if brace == "{":
            depth += 1
            continue
        if brace == "}":
            depth = max(0, depth - 1)
            while stack and depth <= stack[-1][0]:
                stack.pop()
            continue
        if not call:
            continue
        table_arg: str | None = None
        parsed = _read_call_title(scanned, match.end())
        if (
            parsed is None
            and any(m in mods for m in _ARG_MODS)
            and (after := _skip_call_arg(scanned, match.end())) is not None
        ):
            table_arg = text[match.end() : after] if ".each" in mods else None
            parsed = _read_call_title(scanned, after)
        if parsed is None:
            continue
        title, is_backtick, t_start, t_end = parsed
        if call in group_calls:
            stack.append((depth, title))
        else:
            found.append(
                (
                    tuple(t for _, t in stack),
                    title,
                    is_backtick,
                    (t_start, t_end),
                    table_arg,
                )
            )
    return found


def _parts_match(parts: list[str], target: str) -> list[str] | None:
    if not target.startswith(parts[0]) or not target.endswith(parts[-1]):
        return None
    pos = len(parts[0])
    limit = len(target) - len(parts[-1])
    if pos > limit:
        return None
    caps: list[str] = []
    for middle in parts[1:-1]:
        found = target.find(middle, pos, limit)
        if found < 0:
            return None
        caps.append(target[pos:found])
        pos = found + len(middle)
    caps.append(target[pos:limit])
    return caps


def _resolve_var_init(prefix: str, var_name: str) -> str | None:
    pat = re.compile(
        rf"\b(?:const|let|var|final)\s+{re.escape(var_name)}\b[^=;\n]*=\s*"
    )
    matches = list(pat.finditer(prefix))
    if not matches:
        return None
    start = matches[-1].end()
    i, n, depth = start, len(prefix), 0
    while i < n:
        ch = prefix[i]
        if ch in "\"'`":
            i = _scan_quoted_end(prefix, i, ch)
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth = max(0, depth - 1)
        elif ch == ";" and depth == 0:
            return prefix[start:i]
        i += 1
    return prefix[start:]


def _enclosing_loop_expr(prefix: str) -> str | None:
    candidates: list[tuple[int, str]] = []
    for pat in (FOR_LOOP_EXPR, FOREACH_EXPR):
        for match in pat.finditer(prefix):
            tail = prefix[match.end() :]
            balance = tail.count("{") - tail.count("}")
            if balance >= 0 and not (balance == 0 and "}" in tail):
                candidates.append((match.start(), match.group(1).strip()))
    return max(candidates, key=lambda item: item[0])[1] if candidates else None


def _template_scope_text(
    text: str, span: tuple[int, int], table_arg: str | None
) -> str | None:
    prefix = text[: span[0]]
    expr = table_arg.strip() if table_arg else _enclosing_loop_expr(prefix)
    if not expr:
        return None
    inner = expr.strip("() ")
    if re.fullmatch(r"[A-Za-z_$][\w$]*", inner):
        return _resolve_var_init(prefix, inner)
    return expr


INTERP_EXPR = re.compile(r"\$\{([^}]+)\}")
PROP_ACCESS = re.compile(
    r"""(?:\.([A-Za-z_$][\w$]*)|\[['"]([A-Za-z_$][\w$]*)['"]\])$"""
)


def _object_blocks(scope: str) -> list[str]:
    blocks: list[str] = []
    i, n = 0, len(scope)
    while i < n:
        ch = scope[i]
        if ch in "\"'`":
            i = _scan_quoted_end(scope, i, ch)
            continue
        if ch == "{":
            start, depth, i = i, 1, i + 1
            while i < n and depth > 0:
                c = scope[i]
                if c in "\"'`":
                    i = _scan_quoted_end(scope, i, c)
                    continue
                if c == "{":
                    depth += 1
                elif c == "}":
                    depth -= 1
                i += 1
            blocks.append(scope[start:i])
            continue
        i += 1
    return blocks


def _prop_cap_matches(text: str, prop: str, cap: str) -> bool:
    ep, ec = re.escape(prop), re.escape(cap)
    pat = (
        rf"""(?:["']{ep}["']|\b{ep})\s*:\s*(?:["'`]{ec}["'`]|(?<![\w$]){ec}(?![\w$]))"""
    )
    return bool(re.search(pat, text))


def _prop_pairs_present(scope: str, prop_pairs: list[tuple[str, str]]) -> bool:
    blocks = _object_blocks(scope)
    if blocks:
        return any(
            all(_prop_cap_matches(blk, prop, cap) for prop, cap in prop_pairs)
            for blk in blocks
        )
    return all(_prop_cap_matches(scope, prop, cap) for prop, cap in prop_pairs)


def _caps_present(
    text: str,
    span: tuple[int, int],
    table_arg: str | None,
    exprs: list[str],
    caps: list[str],
) -> bool:
    scope = _template_scope_text(text, span, table_arg)
    if scope is None:
        return False
    prop_pairs: list[tuple[str, str]] = []
    plain_caps: list[str] = []
    for expr, cap in zip(exprs, caps, strict=False):
        if not cap:
            continue
        if (m := PROP_ACCESS.search(expr.strip())) is not None:
            prop_pairs.append((m.group(1) or m.group(2), cap))
        else:
            plain_caps.append(cap)
    if prop_pairs and not _prop_pairs_present(scope, prop_pairs):
        return False
    return all(
        re.search(
            rf"""(?:["'`]{re.escape(cap)}["'`]|(?<![\w$]){re.escape(cap)}(?![\w$]))""",
            scope,
        )
        for cap in plain_caps
    )


def _title_matches(
    text: str,
    raw_title: str,
    span: tuple[int, int],
    table_arg: str | None,
    wanted: str,
    *,
    allow_template: bool,
    require_caps: bool = True,
) -> bool:
    if raw_title == wanted:
        return True
    if not allow_template or "${" not in raw_title:
        return False
    parts = INTERP_PART.split(raw_title)
    if len(parts) <= 1 or not "".join(parts).strip():
        return False
    caps = _parts_match(parts, wanted)
    if caps is None:
        return False
    if not require_caps:
        return True
    exprs = INTERP_EXPR.findall(raw_title)
    return _caps_present(text, span, table_arg, exprs, caps)


def match_test_title(
    text: str, name: str, *, is_dart: bool, require_caps: bool = True
) -> str | None:
    """Resolve `name` (exact literal, grouped `a > b`, or loop-scoped template) to the full runner title declared in `text`."""
    decls = _extract_declarations(text, DART_GROUPS if is_dart else JS_GROUPS)
    for groups, title, _, _, _ in decls:
        if title == name:
            return " ".join([*groups, name])
    if " > " in name or " › " in name:
        parts = tuple(p.strip() for p in name.replace(" › ", " > ").split(" > "))
        need_groups, leaf = parts[:-1], parts[-1]
        for groups, title, is_bt, span, table_arg in decls:
            if (
                len(groups) >= len(need_groups)
                and groups[-len(need_groups) :] == need_groups
                and _title_matches(
                    text,
                    title,
                    span,
                    table_arg,
                    leaf,
                    allow_template=is_dart or is_bt,
                    require_caps=require_caps,
                )
            ):
                return " ".join([*groups, leaf])
        return None
    for groups, title, is_bt, span, table_arg in decls:
        if _title_matches(
            text,
            title,
            span,
            table_arg,
            name,
            allow_template=is_dart or is_bt,
            require_caps=require_caps,
        ):
            return " ".join([*groups, name])
    return None


def _strip_rust_tests(source: str) -> str:
    kept: list[str] = []
    pending: list[str] = []
    in_test, saw_brace, depth = False, False, 0
    for line in source.splitlines():
        clean = RUST_NOISE.sub("", line)
        if not in_test:
            if RUST_CFG_TEST.search(clean) or RUST_TEST_ATTR.match(clean):
                pending.clear()
                in_test, saw_brace, depth = True, False, 0
            elif RUST_OUTER_ATTR.match(clean) or (
                pending and (not clean.strip() or clean.strip().startswith("///"))
            ):
                pending.append(line)
                continue
            else:
                kept.extend(pending)
                pending.clear()
                kept.append(line)
                continue
        if "{" in clean:
            saw_brace = True
        depth += clean.count("{") - clean.count("}")
        if (saw_brace and depth <= 0) or (
            not saw_brace and clean.rstrip().endswith(";")
        ):
            in_test = False
    kept.extend(pending)
    return "\n".join(kept).strip()


def same_non_test_code(path: str, before: str, after: str, names: set[str]) -> bool:
    """True when `before` and `after` hold identical non-test code in an inline-test file."""
    if path.endswith(".rs"):
        return _strip_rust_tests(before) == _strip_rust_tests(after)
    if not names:
        return False
    if path.endswith(".py"):
        left = py_non_test_dump(before, names)
        return left is not None and left == py_non_test_dump(after, names)
    return False


def _first_blob_match(
    branch: Branch,
    path: str,
    token: str | None,
    matches: Callable[[str], bool],
) -> int | None:
    import plan_order

    added_tok = plan_order._test_line(token) if token is not None else None
    for index, commit in enumerate(branch.commits):
        touch = commit.files.get(path)
        if touch is None:
            continue
        if added_tok is not None:
            if not added_tok(touch):
                continue
        elif not any(line[:1] == "+" for line in touch.patch):
            continue
        after = plan_order._held(branch.root, commit.sha, path) or ""
        if not matches(after):
            continue
        before = plan_order._held(branch.root, f"{commit.sha}^", path) or ""
        if not matches(before):
            return index
    return None


def first_test_commit(
    branch: Branch, path: str, name: str, raw_node: str = ""
) -> int | None:
    """First branch commit introducing `path::name` (full pytest nodes, exact JS/Dart titles, grouped chains, and loop-scoped templates)."""
    import plan_order

    if path.endswith(".py") and ("::" in raw_node or "[" in raw_node):
        return _first_blob_match(branch, path, None, lambda s: has_py_test(s, raw_node))
    suffix = PurePosixPath(path).suffix.lower()
    if suffix in TEMPLATE_SUFFIXES:
        is_dart = suffix == ".dart"
        found = _first_blob_match(
            branch,
            path,
            None,
            lambda s: match_test_title(s, name, is_dart=is_dart) is not None,
        )
        return (
            found
            if found is not None
            else plan_order.first(branch.commits, path, plan_order._test_line(name))
        )
    return plan_order.first(branch.commits, path, plan_order._test_line(name))


def test_only_commit(root: Path, sha: str, path: str, names: set[str]) -> bool:
    """True when `sha` changes only inline test code in `path` (Rust `#[cfg(test)]`/`#[test]` or Python named tests and fixtures)."""
    if not names and not path.endswith(".rs"):
        return False
    import plan_order

    before = plan_order._held(root, f"{sha}^", path) or ""
    after = plan_order._held(root, sha, path) or ""
    return same_non_test_code(path, before, after, names)


def _is_repo_file(root: Path, changed: set[str], raw: str) -> str | None:
    if not raw or raw.startswith("/") or ".." in PurePosixPath(raw).parts:
        return None
    norm = PurePosixPath(raw).as_posix()
    return norm if (norm in changed or (root / norm).is_file()) else None


def full_ordered_rows(
    sections: dict[str, str],
    label: str,
    keep_file: Callable[[str], str | None] | None = None,
) -> tuple[list[tuple[str, str, str, frozenset[str]]], bool]:
    """Parse full `Regression:`/`Pin:` rows preserving class/param nodeids and normalized paths."""
    import plan_order

    found: list[tuple[str, str, str, frozenset[str]]] = []
    bad = False
    keep = keep_file or (
        lambda w: plan_order._norm_path(w) if w and not w.isspace() else None
    )
    for rest in plan_order.CHECKBOX_REST.findall(
        sections.get("Acceptance + steps", "")
    ):
        if not rest.strip().startswith(label):
            continue
        tests = row_references(rest)
        files = frozenset(
            norm
            for word in rest.split("`")[1::2]
            if "::" not in word and (norm := keep(word)) is not None
        )
        if not tests or not files:
            bad = True
            continue
        found += [(path, leaf, node, files) for path, leaf, node in tests]
    return found, bad


def pins(sections: dict[str, str], root: Path, changed: set[str]) -> OrderedRows | None:
    """Each `Pin:` row's test and refactored repository files; None when the plan has no `Pin:` row."""
    import plan_order

    rows, bad = plan_order.ordered_rows(
        sections, "Pin:", keep_file=lambda raw: _is_repo_file(root, changed, raw)
    )
    return (rows, bad) if rows or bad else None


def row_references(rest: str) -> list[tuple[str, str, str]]:
    """Normalized `(path, leaf_name, raw_node)` for each backticked `path::...` reference on one row."""
    import plan_order

    by_pair: dict[tuple[str, str], list[str]] = {}
    for token in rest.split("`")[1::2]:
        raw_path, sep, raw_node = token.partition("::")
        if sep and raw_path and not any(ch.isspace() for ch in raw_path):
            leaf = raw_node.rsplit("::", 1)[-1].split("[", 1)[0]
            by_pair.setdefault((plan_order._norm_path(raw_path), leaf), []).append(
                raw_node
            )
    return [
        (
            norm := plan_order._norm_path(path),
            leaf,
            (by_pair.get((norm, leaf)) or [leaf]).pop(0),
        )
        for path, leaf in plan_order.line_references(rest)
    ]


def unresolved_param_problem(
    root: Path, plan: str, kind: str, path: str, node: str
) -> str | None:
    """Refusal when a Python parametrized test node uses dynamic parametrization that history cannot prove."""
    if not (path.endswith(".py") and "[" in node):
        return None
    from py_test_boundaries import py_case_unresolvable

    head_file = root / path
    if head_file.is_file() and py_case_unresolvable(
        head_file.read_text(errors="replace"), node
    ):
        return (
            f"{plan}: {kind} first — `{path}::{node}` uses dynamic parametrization "
            "that cannot be resolved from history; use static values or explicit ids"
        )
    return None


def pin_first(branch: Branch, pin_rows: dict[str, OrderedRows]) -> list[str]:
    """A Pin row names a pin test that lands before the first commit changing any file the row names."""
    import plan_order

    problems: list[str] = []
    for plan, (rows, bad) in pin_rows.items():
        if bad:
            problems.append(f"{plan}: a Pin row needs an acceptance row {PIN_FORM}")
            continue
        problems += plan_order.row_order_problems(branch, plan, rows, "pin")[0]
    return problems
