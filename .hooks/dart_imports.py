"""Detect Dart patches whose only non-comment changes are import/export path rewrites."""

import re
from collections import Counter
from dataclasses import dataclass

_TOKEN_RE = re.compile(r"[A-Za-z_$][A-Za-z0-9_$]*|==|\S")
_PKG_NAME = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")
_BRACKETS = {"(": ")", "<": ">"}

_Token = tuple[str, str, int, int]
_CondKey = tuple[str, str | None]
_Combinator = tuple[str, tuple[str, ...]]
_DirectiveKey = tuple[
    str,
    tuple[tuple[str, ...], ...],
    bool,
    str,
    tuple[_Combinator, ...],
    tuple[_CondKey, ...],
    tuple[str, ...],
]


@dataclass(frozen=True)
class _Directive:
    kind: str
    metadata: tuple[tuple[str, ...], ...]
    uris: tuple[str, ...]
    conds: tuple[_CondKey, ...]
    deferred: bool
    prefix: str
    combinators: tuple[_Combinator, ...]

    def key(self) -> _DirectiveKey:
        return (
            self.kind,
            self.metadata,
            self.deferred,
            self.prefix,
            self.combinators,
            self.conds,
            tuple(_uri_key(uri) for uri in self.uris),
        )


def _decode_string(raw: str) -> str | None:
    is_raw = raw.startswith(("r'", 'r"'))
    body = raw[1:] if is_raw else raw
    if body.startswith(("'''", '"""')) or len(body) < 2:
        return None
    quote = body[0]
    if quote not in {"'", '"'} or body[-1] != quote:
        return None
    inner = body[1:-1]
    if "\n" in inner or "\r" in inner or "\\" in inner:
        return None
    if not is_raw and "$" in inner:
        return None
    return inner


def _uri_parts(uri: str) -> tuple[str | None, str] | None:
    if not uri or any(ch.isspace() or ch in "?#\\" for ch in uri):
        return None
    if uri.startswith("package:"):
        parts = uri.removeprefix("package:").split("/")
        if len(parts) < 2 or not _PKG_NAME.match(parts[0]):
            return None
        sub = parts[1:]
        if any(seg in {"", ".", ".."} for seg in sub):
            return None
        name = sub[-1]
        return (parts[0], name) if name.endswith(".dart") and name != ".dart" else None
    if ":" in uri:
        return None
    parts = uri.split("/")
    if any(not seg for seg in parts):
        return None
    name = parts[-1]
    if name in {".", "..", ".dart"} or not name.endswith(".dart"):
        return None
    return None, name


def _uri_key(uri: str) -> str:
    parts = _uri_parts(uri)
    return f"file:{parts[1]}" if parts is not None else f"raw:{uri}"


def _compatible_uris(old_uris: tuple[str, ...], new_uris: tuple[str, ...]) -> bool:
    if len(old_uris) != len(new_uris):
        return False
    for old_uri, new_uri in zip(old_uris, new_uris, strict=True):
        if old_uri == new_uri:
            continue
        old_parts = _uri_parts(old_uri)
        new_parts = _uri_parts(new_uri)
        if old_parts is None or new_parts is None:
            return False
        old_pkg, old_name = old_parts
        new_pkg, new_name = new_parts
        if old_name != new_name:
            return False
        if old_pkg is not None and new_pkg is not None and old_pkg != new_pkg:
            return False
    return True


def _emit_code_tokens(text: str, offset: int, out: list[_Token]) -> None:
    for hit in _TOKEN_RE.finditer(text):
        word = hit.group(0)
        kind = "ID" if (word[0].isalpha() or word[0] in "_$") else "OP"
        out.append((kind, word, offset + hit.start(), offset + hit.end()))


def _tokenize_dart(source: str, start_at: int) -> list[_Token]:
    from native_ui import _interp_spans

    tail = source[start_at:]
    tokens: list[_Token] = []
    pos = 0
    for is_comment, start, end in _interp_spans(tail, ".dart"):
        if start > pos:
            _emit_code_tokens(tail[pos:start], start_at + pos, tokens)
        if not is_comment:
            tokens.append(("STR", tail[start:end], start_at + start, start_at + end))
        pos = end
    if pos < len(tail):
        _emit_code_tokens(tail[pos:], start_at + pos, tokens)
    return tokens


def _consume_balanced(
    tokens: list[_Token], idx: int, opener: str, out: list[str]
) -> int | None:
    closer = _BRACKETS[opener]
    depth = 0
    while idx < len(tokens):
        kind, value, _, _ = tokens[idx]
        out.append(value)
        idx += 1
        if kind == "OP" and value == opener:
            depth += 1
        elif kind == "OP" and value == closer:
            depth -= 1
            if depth == 0:
                return idx
    return None


def _parse_dotted(tokens: list[_Token], idx: int) -> tuple[str, int] | None:
    if idx >= len(tokens) or tokens[idx][0] != "ID":
        return None
    parts = [tokens[idx][1]]
    idx += 1
    while (
        idx + 1 < len(tokens)
        and tokens[idx][0] == "OP"
        and tokens[idx][1] == "."
        and tokens[idx + 1][0] == "ID"
    ):
        parts.append(tokens[idx + 1][1])
        idx += 2
    return ".".join(parts), idx


def _parse_annotations(
    tokens: list[_Token], idx: int
) -> tuple[tuple[tuple[str, ...], ...], int] | None:
    items: list[tuple[str, ...]] = []
    while idx < len(tokens) and tokens[idx][0] == "OP" and tokens[idx][1] == "@":
        raw = ["@"]
        dotted = _parse_dotted(tokens, idx + 1)
        if dotted is None:
            return None
        name, idx = dotted
        raw.append(name)
        for opener in ("<", "("):
            if (
                idx < len(tokens)
                and tokens[idx][0] == "OP"
                and tokens[idx][1] == opener
            ):
                next_idx = _consume_balanced(tokens, idx, opener, raw)
                if next_idx is None:
                    return None
                idx = next_idx
        items.append(tuple(raw))
    return tuple(items), idx


def _parse_uri_literal(tokens: list[_Token], idx: int) -> tuple[str, int] | None:
    if idx >= len(tokens) or tokens[idx][0] != "STR":
        return None
    parts: list[str] = []
    while idx < len(tokens) and tokens[idx][0] == "STR":
        decoded = _decode_string(tokens[idx][1])
        if decoded is None:
            return None
        parts.append(decoded)
        idx += 1
    return "".join(parts), idx


def _parse_conditionals(
    tokens: list[_Token], idx: int
) -> tuple[list[_CondKey], list[str], int] | None:
    conds: list[_CondKey] = []
    uris: list[str] = []
    while idx < len(tokens) and tokens[idx][:2] == ("ID", "if"):
        idx += 1
        if idx >= len(tokens) or tokens[idx][:2] != ("OP", "("):
            return None
        dotted = _parse_dotted(tokens, idx + 1)
        if dotted is None:
            return None
        name, idx = dotted
        expected: str | None = None
        if idx < len(tokens) and tokens[idx][:2] == ("OP", "=="):
            val = _parse_uri_literal(tokens, idx + 1)
            if val is None:
                return None
            expected, idx = val
        if idx >= len(tokens) or tokens[idx][:2] != ("OP", ")"):
            return None
        uri_res = _parse_uri_literal(tokens, idx + 1)
        if uri_res is None:
            return None
        uri, idx = uri_res
        conds.append((name, expected))
        uris.append(uri)
    return conds, uris, idx


def _parse_combinators(
    tokens: list[_Token], idx: int
) -> tuple[tuple[_Combinator, ...], int] | None:
    combinators: list[_Combinator] = []
    while (
        idx < len(tokens)
        and tokens[idx][0] == "ID"
        and tokens[idx][1] in {"show", "hide"}
    ):
        kind = tokens[idx][1]
        idx += 1
        if idx >= len(tokens) or tokens[idx][0] != "ID":
            return None
        names = [tokens[idx][1]]
        idx += 1
        while idx < len(tokens) and tokens[idx][:2] == ("OP", ","):
            idx += 1
            if idx >= len(tokens) or tokens[idx][0] != "ID":
                return None
            names.append(tokens[idx][1])
            idx += 1
        combinators.append((kind, tuple(names)))
    return tuple(combinators), idx


def _parse_directive(
    tokens: list[_Token],
    idx: int,
    metadata: tuple[tuple[str, ...], ...],
) -> tuple[_Directive, int, int] | None:
    kind = tokens[idx][1]
    uri_res = _parse_uri_literal(tokens, idx + 1)
    if uri_res is None:
        return None
    main_uri, idx = uri_res
    cond_res = _parse_conditionals(tokens, idx)
    if cond_res is None:
        return None
    conds, cond_uris, idx = cond_res
    deferred = False
    prefix = ""
    if kind == "import" and idx < len(tokens) and tokens[idx][:2] == ("ID", "deferred"):
        deferred = True
        idx += 1
        if idx >= len(tokens) or tokens[idx][:2] != ("ID", "as"):
            return None
    if kind == "import" and idx < len(tokens) and tokens[idx][:2] == ("ID", "as"):
        idx += 1
        if idx >= len(tokens) or tokens[idx][0] != "ID":
            return None
        prefix = tokens[idx][1]
        idx += 1
    comb_res = _parse_combinators(tokens, idx)
    if comb_res is None:
        return None
    combinators, idx = comb_res
    if idx >= len(tokens) or tokens[idx][:2] != ("OP", ";"):
        return None
    directive = _Directive(
        kind=kind,
        metadata=metadata,
        uris=(main_uri, *cond_uris),
        conds=tuple(conds),
        deferred=deferred,
        prefix=prefix,
        combinators=combinators,
    )
    return directive, idx + 1, tokens[idx][3]


def _parse_library_prefix(
    tokens: list[_Token], script_end: int
) -> tuple[int, int] | None:
    ann = _parse_annotations(tokens, 0)
    if ann is None:
        return 0, script_end
    _, idx = ann
    if idx >= len(tokens) or tokens[idx][:2] != ("ID", "library"):
        return 0, script_end
    idx += 1
    if idx < len(tokens) and tokens[idx][0] == "ID":
        dotted = _parse_dotted(tokens, idx)
        if dotted is None:
            return None
        _, idx = dotted
    if idx >= len(tokens) or tokens[idx][:2] != ("OP", ";"):
        return None
    return idx + 1, tokens[idx][3]


def _parse_header(source: str) -> tuple[int, int, list[_Directive], int] | None:
    script_end = 0
    if source.startswith("#!"):
        newline = source.find("\n")
        script_end = len(source) if newline < 0 else newline + 1
    tokens = _tokenize_dart(source, script_end)
    lib_res = _parse_library_prefix(tokens, script_end)
    if lib_res is None:
        return None
    idx, prefix_end = lib_res
    directives: list[_Directive] = []
    body_start = prefix_end
    while idx < len(tokens):
        ann = _parse_annotations(tokens, idx)
        if ann is None:
            break
        metadata, next_idx = ann
        if (
            next_idx >= len(tokens)
            or tokens[next_idx][0] != "ID"
            or tokens[next_idx][1] not in {"import", "export"}
        ):
            break
        parsed = _parse_directive(tokens, next_idx, metadata)
        if parsed is None:
            return None
        directive, idx, body_start = parsed
        directives.append(directive)
    return script_end, prefix_end, directives, body_start


def _can_pair_all(old_items: list[_Directive], new_items: list[_Directive]) -> bool:
    if len(old_items) != len(new_items):
        return False
    match_right: dict[int, int] = {}

    def augment(left: int, seen: set[int]) -> bool:
        for right, candidate in enumerate(new_items):
            if right in seen or not _compatible_uris(
                old_items[left].uris, candidate.uris
            ):
                continue
            seen.add(right)
            if right not in match_right or augment(match_right[right], seen):
                match_right[right] = left
                return True
        return False

    return all(augment(i, set()) for i in range(len(old_items)))


def _directives_uri_only_rewrite(
    old_directives: list[_Directive], new_directives: list[_Directive]
) -> bool:
    if not old_directives or len(old_directives) != len(new_directives):
        return False
    old_counts = Counter(old_directives)
    new_counts = Counter(new_directives)
    removed = list((old_counts - new_counts).elements())
    added = list((new_counts - old_counts).elements())
    if len(removed) != len(added):
        return False
    old_groups: dict[_DirectiveKey, list[_Directive]] = {}
    new_groups: dict[_DirectiveKey, list[_Directive]] = {}
    for item in removed:
        old_groups.setdefault(item.key(), []).append(item)
    for item in added:
        new_groups.setdefault(item.key(), []).append(item)
    if set(old_groups) != set(new_groups):
        return False
    return all(_can_pair_all(old_groups[key], new_groups[key]) for key in old_groups)


def is_dart_import_only_patch(patch: str, text: str) -> bool:
    """Whether a unified Dart patch over `text` only rewrites import/export URIs while preserving directives and body."""
    from native_ui import _canonical_code, _reconstruct_old_lines

    new_lines = text.splitlines()
    old_lines = _reconstruct_old_lines(patch, new_lines)
    if old_lines is None:
        return False
    old_text = "\n".join(old_lines)
    new_text = "\n".join(new_lines)
    old_parsed = _parse_header(old_text)
    new_parsed = _parse_header(new_text)
    if old_parsed is None or new_parsed is None:
        return False
    old_script_end, old_prefix_end, old_directives, old_body_start = old_parsed
    new_script_end, new_prefix_end, new_directives, new_body_start = new_parsed
    if old_text[:old_script_end] != new_text[:new_script_end]:
        return False
    if _canonical_code(
        old_text[old_script_end:old_prefix_end], ".dart"
    ) != _canonical_code(new_text[new_script_end:new_prefix_end], ".dart"):
        return False
    if _canonical_code(old_text[old_body_start:], ".dart") != _canonical_code(
        new_text[new_body_start:], ".dart"
    ):
        return False
    return _directives_uri_only_rewrite(old_directives, new_directives)
