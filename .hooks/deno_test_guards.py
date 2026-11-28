"""Deno test call and switch-off scanners (Deno.test options, bracketed calls, and property skips)."""

import re
from pathlib import Path

from deno_guards import DENO_SUFFIXES
from source_scan import scanned_spans, unescape_js_string

DENO_TEST_CALL = re.compile(
    r"""\bDeno\s*(?:\??\.\s*test|(?:\?\.)?\s*\[\s*['"`]test['"`]\s*\])\s*\("""
)
DENO_TEST_PROP_OFF = re.compile(
    r"""\bDeno\s*(?:\??\.\s*test|(?:\?\.)?\s*\[\s*['"`]test['"`]\s*\])\s*"""
    r"""(?:\.\s*(?:ignore|only)|\[\s*['"`](?:ignore|only)['"`]\s*\])\s*\("""
)
DENO_TEST_OPT_OFF = re.compile(
    r"""(?:\b(?:skip|ignore)|(?:\[\s*)?['"`](?:skip|ignore)['"`](?:\s*\])?)\s*:\s*(?:true\b|['"`])"""
    r"""|(?:\bonly|(?:\[\s*)?['"`]only['"`](?:\s*\])?)\s*:\s*true\b"""
)
DENO_BRACKET_TEST_KEYS = frozenset({"test", "ignore", "only"})


def _blank_span(buf: list[str], start: int, end: int) -> None:
    for pos in range(start, end):
        if buf[pos] != "\n":
            buf[pos] = " "


def _is_preserved_literal(
    text: str, no_comments: list[str], start: int, end: int
) -> bool:
    length = len(no_comments)
    cursor = end
    while cursor < length and no_comments[cursor] in " \t\r\n":
        cursor += 1
    if cursor < length and no_comments[cursor] == "]":
        after = cursor + 1
        while after < length and no_comments[after] in " \t\r\n":
            after += 1
        if after < length and no_comments[after] == ":":
            return True
        before = start - 1
        while before >= 0 and no_comments[before] in " \t\r\n":
            before -= 1
        if before >= 0 and no_comments[before] == "[":
            inner = text[start + 1 : end - 1] if end >= start + 2 else ""
            return unescape_js_string(inner) in DENO_BRACKET_TEST_KEYS
        return False
    return cursor < length and no_comments[cursor] == ":"


def _mask_non_key_literals(text: str, suffix: str) -> str:
    spans = scanned_spans(text, suffix)
    no_comments = list(text)
    for is_comment, start, end, _ in spans:
        if is_comment:
            _blank_span(no_comments, start, end)
    out = list(no_comments)
    for is_comment, start, end, _ in spans:
        if not is_comment and not _is_preserved_literal(text, no_comments, start, end):
            _blank_span(out, start, end)
    return "".join(out)


def has_deno_test_call(path: Path) -> bool:
    """True when a JS/TS file invokes Deno.test(...) or Deno['test'](...) outside comments and strings."""
    if path.suffix not in DENO_SUFFIXES or not path.is_file():
        return False
    raw = path.read_text(errors="replace")
    if "Deno" not in raw:
        return False
    masked = _mask_non_key_literals(raw, path.suffix)
    return (
        DENO_TEST_CALL.search(masked) is not None
        or DENO_TEST_PROP_OFF.search(masked) is not None
    )


def _scan_deno_test_call(masked: str, start: int) -> list[tuple[int, str]]:
    blocks: list[tuple[int, str]] = []
    idx, paren, brace, last = start, 1, 0, "("
    opt_start: int | None = None
    buf: list[str] = []
    while idx < len(masked) and paren > 0:
        ch = masked[idx]
        if ch == "{":
            if paren == 1 and brace == 0 and last in "(,":
                opt_start, buf = idx, ["{"]
            elif opt_start is not None:
                buf.append(" ")
            brace += 1
        elif ch == "}":
            brace = max(0, brace - 1)
            if opt_start is not None:
                closing = paren == 1 and brace == 0
                buf.append("}" if closing else " ")
                if closing:
                    blocks.append((opt_start, "".join(buf)))
                    opt_start = None
        else:
            paren += (ch == "(") - (ch == ")")
            if opt_start is not None:
                buf.append(ch if (paren == 1 and brace == 1) or ch == "\n" else " ")
        if ch not in " \t\r\n":
            last = ch
        idx += 1
    return blocks


def deno_test_switch_offs(
    root: Path, name: str, added: list[tuple[int, str]], verb: str
) -> list[str]:
    """Catch skip/ignore/only options on Deno.test(...) calls across any JS/TS file, key form, or line split."""
    suffix = Path(name).suffix
    if suffix not in DENO_SUFFIXES:
        return []
    target = root / name
    if not target.is_file():
        return []
    raw = target.read_text(errors="replace")
    if "Deno" not in raw:
        return []
    masked = _mask_non_key_literals(raw, suffix)
    added_lines = {number for number, _ in added}
    found: list[str] = []
    for prop in DENO_TEST_PROP_OFF.finditer(masked):
        start_line = masked.count("\n", 0, prop.start()) + 1
        end_line = start_line + prop.group(0).count("\n")
        if any(line in added_lines for line in range(start_line, end_line + 1)):
            found.append(
                f"{name}:{start_line} {verb} {' '.join(prop.group(0).split())!r}"
            )
    for call in DENO_TEST_CALL.finditer(masked):
        for base_offset, block in _scan_deno_test_call(masked, call.end()):
            base_line = masked.count("\n", 0, base_offset) + 1
            for match in DENO_TEST_OPT_OFF.finditer(block):
                start_line = base_line + block.count("\n", 0, match.start())
                end_line = start_line + match.group(0).count("\n")
                if any(line in added_lines for line in range(start_line, end_line + 1)):
                    found.append(
                        f"{name}:{start_line} {verb} {' '.join(match.group(0).split())!r}"
                    )
    return found
