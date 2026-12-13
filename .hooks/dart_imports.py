"""Detect Dart patches whose only non-comment changes are import/export path rewrites."""

import re
from collections import Counter
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from functools import cache
from pathlib import Path, PurePosixPath


@cache
def _token_re() -> re.Pattern[str]:
    return re.compile(r"[A-Za-z_$][A-Za-z0-9_$]*|==|\S")


@cache
def _body_token_re() -> re.Pattern[str]:
    return re.compile(
        r"[A-Za-z0-9_$]+|>>>=|<<=|>>=|~/=|\.\.\.\?|\.\.\.|\?\?=|\?\?|\?\.|==|!=|<=|>=|&&|\|\||\+\+|--|=>|~/|[+\-*/%&|^]=|<<|>>|>>>|\S"
    )


@cache
def _pkg_name_re() -> re.Pattern[str]:
    return re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")


_BRACKETS = {"(": ")", "<": ">"}
_DIFF_HEADERS = (
    "diff ",
    "index ",
    "--- ",
    "+++ ",
    "old mode ",
    "new mode ",
    "similarity ",
    "rename ",
)

_Token = tuple[str, str, int]
_CondKey = tuple[str, str | None]
_Combinator = tuple[str, tuple[str, ...]]
_LibraryPrefix = tuple[tuple[tuple[str, ...], ...], str]
_SourceReader = Path | Callable[[str], str | None]
_Owner = tuple[str, tuple[str, ...]]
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
            tuple(_canonical_uri_key(uri) for uri in self.uris),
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
        if len(parts) < 2 or not _pkg_name_re().match(parts[0]):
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


def _pubspec_name_plain(text: str) -> str | None:
    lines = text.lstrip("\ufeff").splitlines()
    for idx, line in enumerate(lines):
        for key in ("name", '"name"', "'name'"):
            if not line.startswith(key):
                continue
            rest = line[len(key) :].lstrip(" \t")
            if not rest.startswith(":"):
                continue
            raw = rest[1:].split("#", 1)[0].strip()
            if not raw and idx + 1 < len(lines) and lines[idx + 1][:1] in {" ", "\t"}:
                raw = lines[idx + 1].split("#", 1)[0].strip()
            if len(raw) >= 2 and raw[0] == raw[-1] and raw[0] in {"'", '"'}:
                raw = raw[1:-1]
            return raw if _pkg_name_re().match(raw) else None
    return None


def _pubspec_name(text: str, source: _SourceReader) -> str | None:
    from dart_pubspec import _safe_import_yaml

    root = source if isinstance(source, Path) else Path.cwd()
    if _safe_import_yaml(root) is not None:
        import yaml

        try:
            data = yaml.load(text, Loader=yaml.BaseLoader)
        except yaml.YAMLError:
            return None
        raw = data.get("name") if isinstance(data, dict) else None
        return raw if isinstance(raw, str) and _pkg_name_re().match(raw) else None
    return _pubspec_name_plain(text)


def _read_source(source: _SourceReader, rel: str) -> str | None:
    if isinstance(source, Path):
        target = source / rel
        return target.read_text(errors="replace") if target.is_file() else None
    return source(rel)


def _lib_base_dirs(file_path: str) -> tuple[str, ...]:
    parts = PurePosixPath(file_path).parts
    lib_idx = max(idx for idx in range(len(parts) - 1) if parts[idx] == "lib")
    return parts[lib_idx + 1 : -1]


def _owning_package(file_path: str, source: _SourceReader | None) -> _Owner | None:
    if source is None:
        return None
    parts = PurePosixPath(file_path).parts
    for idx in range(len(parts) - 2, -1, -1):
        if parts[idx] != "lib":
            continue
        pubspec = "/".join((*parts[:idx], "pubspec.yaml"))
        raw = _read_source(source, pubspec)
        if raw is not None:
            pkg = _pubspec_name(raw, source)
            return (pkg, parts[idx + 1 : -1]) if pkg is not None else None
    return None


def _resolve_relative_in_lib(uri: str, base_dirs: tuple[str, ...]) -> str | None:
    stack = list(base_dirs)
    for seg in uri.split("/"):
        if seg == ".":
            continue
        if seg == "..":
            if not stack:
                return None
            stack.pop()
        else:
            stack.append(seg)
    return "/".join(stack)


def _canonical_uri(uri: str, base_dirs: tuple[str, ...], owner: _Owner | None) -> str:
    parts = _uri_parts(uri)
    if parts is None:
        return f"raw:{uri}"
    pkg, _ = parts
    if pkg is not None:
        return uri
    resolved = _resolve_relative_in_lib(uri, base_dirs)
    if resolved is not None:
        return (
            f"package:{owner[0]}/{resolved}"
            if owner is not None
            else f"rel_in:{resolved}"
        )
    return f"rel_out:{uri}"


def _canonical_uri_key(canon: str) -> str:
    if canon.startswith("package:"):
        pkg, _, tail = canon.removeprefix("package:").partition("/")
        return f"pkg:{pkg}:{tail.rsplit('/', 1)[-1]}"
    if canon.startswith("rel_in:"):
        return f"rel_in:{canon.rsplit('/', 1)[-1]}"
    return canon


def _apply_hunk_row(
    raw: str,
    new_lines: list[str],
    old_lines: list[str],
    cursor: int,
    seen_old: int,
    seen_new: int,
) -> tuple[int, int, int] | None:
    if raw.startswith("\\"):
        return cursor, seen_old, seen_new
    prefix, content = raw[:1], raw[1:]
    if prefix == "-":
        old_lines.append(content)
        return cursor, seen_old + 1, seen_new
    if (
        prefix not in {" ", "+"}
        or cursor >= len(new_lines)
        or new_lines[cursor] != content
    ):
        return None
    if prefix == " ":
        old_lines.append(content)
        seen_old += 1
    return cursor + 1, seen_old, seen_new + 1


def _reconstruct_strict_old_lines(patch: str, new_lines: list[str]) -> list[str] | None:
    from native_ui import HUNK_HEADER

    old_lines: list[str] = []
    cursor = expect_old = expect_new = seen_old = seen_new = 0
    saw_hunk = False
    for raw in patch.splitlines():
        if match := HUNK_HEADER.match(raw):
            if saw_hunk and (seen_old != expect_old or seen_new != expect_new):
                return None
            expect_old = 1 if match[2] is None else int(match[2])
            expect_new = 1 if match[4] is None else int(match[4])
            new_target = int(match[3]) if expect_new == 0 else int(match[3]) - 1
            if new_target < cursor or new_target > len(new_lines):
                return None
            old_lines.extend(new_lines[cursor:new_target])
            cursor = new_target
            old_target = int(match[1]) if expect_old == 0 else int(match[1]) - 1
            if len(old_lines) != old_target:
                return None
            saw_hunk, seen_old, seen_new = True, 0, 0
        elif not saw_hunk:
            if not raw.startswith(_DIFF_HEADERS):
                return None
        else:
            step = _apply_hunk_row(
                raw, new_lines, old_lines, cursor, seen_old, seen_new
            )
            if step is None:
                return None
            cursor, seen_old, seen_new = step
    if not saw_hunk or seen_old != expect_old or seen_new != expect_new:
        return None
    old_lines.extend(new_lines[cursor:])
    return old_lines


def _iter_code_tokens(text: str, offset: int) -> Iterator[_Token]:
    for hit in _token_re().finditer(text):
        word = hit.group(0)
        kind = "ID" if (word[0].isalpha() or word[0] in "_$") else "OP"
        yield (kind, word, offset + hit.end())


def _iter_header_tokens(
    source: str, spans: list[tuple[bool, int, int]]
) -> Iterator[_Token]:
    pos = 0
    for is_comment, start, end in spans:
        if start > pos:
            yield from _iter_code_tokens(source[pos:start], pos)
        if not is_comment:
            yield ("STR", source[start:end], end)
        pos = end
    if pos < len(source):
        yield from _iter_code_tokens(source[pos:], pos)


class _TokenStream:
    def __init__(self, source: str, spans: list[tuple[bool, int, int]]) -> None:
        self._iter = _iter_header_tokens(source, spans)
        self._buf: list[_Token] = []

    def at(self, idx: int) -> _Token | None:
        while len(self._buf) <= idx:
            nxt = next(self._iter, None)
            if nxt is None:
                return None
            self._buf.append(nxt)
        return self._buf[idx]


def _consume_balanced(
    stream: _TokenStream, idx: int, opener: str, out: list[str]
) -> int | None:
    closer = _BRACKETS[opener]
    depth = 0
    while (tok := stream.at(idx)) is not None:
        kind, value, _ = tok
        out.append(value)
        idx += 1
        if kind == "OP" and value == opener:
            depth += 1
        elif kind == "OP" and value == closer:
            depth -= 1
            if depth == 0:
                return idx
    return None


def _parse_dotted(stream: _TokenStream, idx: int) -> tuple[str, int] | None:
    first = stream.at(idx)
    if first is None or first[0] != "ID":
        return None
    parts = [first[1]]
    idx += 1
    while (
        (dot := stream.at(idx)) is not None
        and dot[:2] == ("OP", ".")
        and (nxt := stream.at(idx + 1)) is not None
        and nxt[0] == "ID"
    ):
        parts.append(nxt[1])
        idx += 2
    return ".".join(parts), idx


def _parse_annotations(
    stream: _TokenStream, idx: int
) -> tuple[tuple[tuple[str, ...], ...], int] | None:
    items: list[tuple[str, ...]] = []
    while (tok := stream.at(idx)) is not None and tok[:2] == ("OP", "@"):
        raw = ["@"]
        dotted = _parse_dotted(stream, idx + 1)
        if dotted is None:
            return None
        name, idx = dotted
        raw.append(name)
        for opener in ("<", "("):
            if (cur := stream.at(idx)) is not None and cur[:2] == ("OP", opener):
                next_idx = _consume_balanced(stream, idx, opener, raw)
                if next_idx is None:
                    return None
                idx = next_idx
        items.append(tuple(raw))
    return tuple(items), idx


def _parse_uri_literal(stream: _TokenStream, idx: int) -> tuple[str, int] | None:
    first = stream.at(idx)
    if first is None or first[0] != "STR":
        return None
    parts: list[str] = []
    while (tok := stream.at(idx)) is not None and tok[0] == "STR":
        decoded = _decode_string(tok[1])
        if decoded is None:
            return None
        parts.append(decoded)
        idx += 1
    return "".join(parts), idx


def _parse_conditionals(
    stream: _TokenStream, idx: int
) -> tuple[list[_CondKey], list[str], int] | None:
    conds: list[_CondKey] = []
    uris: list[str] = []
    while (tok := stream.at(idx)) is not None and tok[:2] == ("ID", "if"):
        idx += 1
        if (lp := stream.at(idx)) is None or lp[:2] != ("OP", "("):
            return None
        dotted = _parse_dotted(stream, idx + 1)
        if dotted is None:
            return None
        name, idx = dotted
        expected: str | None = None
        if (eq := stream.at(idx)) is not None and eq[:2] == ("OP", "=="):
            val = _parse_uri_literal(stream, idx + 1)
            if val is None:
                return None
            expected, idx = val
        if (rp := stream.at(idx)) is None or rp[:2] != ("OP", ")"):
            return None
        uri_res = _parse_uri_literal(stream, idx + 1)
        if uri_res is None:
            return None
        uri, idx = uri_res
        conds.append((name, expected))
        uris.append(uri)
    return conds, uris, idx


def _parse_combinators(
    stream: _TokenStream, idx: int
) -> tuple[tuple[_Combinator, ...], int] | None:
    combinators: list[_Combinator] = []
    while (
        (tok := stream.at(idx)) is not None
        and tok[0] == "ID"
        and tok[1] in {"show", "hide"}
    ):
        kind = tok[1]
        idx += 1
        first = stream.at(idx)
        if first is None or first[0] != "ID":
            return None
        names = [first[1]]
        idx += 1
        while (comma := stream.at(idx)) is not None and comma[:2] == ("OP", ","):
            idx += 1
            nxt = stream.at(idx)
            if nxt is None or nxt[0] != "ID":
                return None
            names.append(nxt[1])
            idx += 1
        combinators.append((kind, tuple(names)))
    return tuple(combinators), idx


def _parse_directive(
    stream: _TokenStream,
    idx: int,
    metadata: tuple[tuple[str, ...], ...],
) -> tuple[_Directive, int, int] | None:
    head = stream.at(idx)
    assert head is not None
    kind = head[1]
    uri_res = _parse_uri_literal(stream, idx + 1)
    if uri_res is None:
        return None
    main_uri, idx = uri_res
    cond_res = _parse_conditionals(stream, idx)
    if cond_res is None:
        return None
    conds, cond_uris, idx = cond_res
    deferred = False
    prefix = ""
    if (
        kind == "import"
        and (cur := stream.at(idx)) is not None
        and cur[:2] == ("ID", "deferred")
    ):
        deferred = True
        idx += 1
        if (as_tok := stream.at(idx)) is None or as_tok[:2] != ("ID", "as"):
            return None
    if (
        kind == "import"
        and (cur := stream.at(idx)) is not None
        and cur[:2] == ("ID", "as")
    ):
        idx += 1
        name_tok = stream.at(idx)
        if name_tok is None or name_tok[0] != "ID":
            return None
        prefix = name_tok[1]
        idx += 1
    comb_res = _parse_combinators(stream, idx)
    if comb_res is None:
        return None
    combinators, idx = comb_res
    semi = stream.at(idx)
    if semi is None or semi[:2] != ("OP", ";"):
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
    return directive, idx + 1, semi[2]


def _parse_library_prefix(
    stream: _TokenStream,
) -> tuple[_LibraryPrefix | None, int, int] | None:
    ann = _parse_annotations(stream, 0)
    if ann is None:
        return None, 0, 0
    metadata, idx = ann
    tok = stream.at(idx)
    if tok is None or tok[:2] != ("ID", "library"):
        return None, 0, 0
    idx += 1
    name = ""
    if (dotted := _parse_dotted(stream, idx)) is not None:
        name, idx = dotted
    semi = stream.at(idx)
    if semi is None or semi[:2] != ("OP", ";"):
        return None
    return (metadata, name), idx + 1, semi[2]


def _body_tokens(
    source: str, spans: list[tuple[bool, int, int]], body_start: int
) -> list[tuple[str, str]]:
    out: list[tuple[str, str]] = []
    pos = body_start
    body_re = _body_token_re()
    for is_comment, start, end in spans:
        if end <= pos:
            continue
        if start > pos:
            out.extend(
                ("CODE", m.group(0)) for m in body_re.finditer(source[pos:start])
            )
        if not is_comment:
            out.append(("STR", source[start:end]))
        pos = end
    if pos < len(source):
        out.extend(("CODE", m.group(0)) for m in body_re.finditer(source[pos:]))
    return out


def _parse_dart_file(
    source: str, spans: list[tuple[bool, int, int]]
) -> tuple[_LibraryPrefix | None, list[_Directive], list[tuple[str, str]]] | None:
    stream = _TokenStream(source, spans)
    lib_res = _parse_library_prefix(stream)
    if lib_res is None:
        return None
    library_prefix, idx, body_start = lib_res
    directives: list[_Directive] = []
    while True:
        ann = _parse_annotations(stream, idx)
        if ann is None:
            break
        metadata, next_idx = ann
        nxt = stream.at(next_idx)
        if nxt is None or nxt[0] != "ID" or nxt[1] not in {"import", "export"}:
            break
        parsed = _parse_directive(stream, next_idx, metadata)
        if parsed is None:
            return None
        directive, idx, body_start = parsed
        directives.append(directive)
    return library_prefix, directives, _body_tokens(source, spans, body_start)


def _active_uris(
    raw_removed: list[_Directive], raw_added: list[_Directive]
) -> set[str]:
    removed_slots = Counter(
        (
            idx,
            uri,
            item.kind,
            item.metadata,
            item.deferred,
            item.prefix,
            item.combinators,
            item.conds,
        )
        for item in raw_removed
        for idx, uri in enumerate(item.uris)
    )
    added_slots = Counter(
        (
            idx,
            uri,
            item.kind,
            item.metadata,
            item.deferred,
            item.prefix,
            item.combinators,
            item.conds,
        )
        for item in raw_added
        for idx, uri in enumerate(item.uris)
    )
    return {slot[1] for slot in (removed_slots - added_slots)} | {
        slot[1] for slot in (added_slots - removed_slots)
    }


def _resolve_owner(
    raw_removed: list[_Directive],
    raw_added: list[_Directive],
    file_path: str,
    source: _SourceReader | None,
) -> tuple[tuple[str, ...], _Owner | None]:
    base_dirs = _lib_base_dirs(file_path)
    multi_lib = PurePosixPath(file_path).parts[:-1].count("lib") > 1
    has_rel_in = has_pkg = escapes = False
    for uri in _active_uris(raw_removed, raw_added):
        parts = _uri_parts(uri)
        if parts is None:
            continue
        if parts[0] is None:
            if _resolve_relative_in_lib(uri, base_dirs) is not None:
                has_rel_in = True
            elif multi_lib:
                escapes = True
        else:
            has_pkg = True
    owner = (
        _owning_package(file_path, source)
        if (has_rel_in and has_pkg) or escapes
        else None
    )
    return (owner[1] if owner is not None else base_dirs), owner


def _canon_directive(
    item: _Directive, dirs: tuple[str, ...], owner: _Owner | None
) -> _Directive:
    return _Directive(
        item.kind,
        item.metadata,
        tuple(_canonical_uri(uri, dirs, owner) for uri in item.uris),
        item.conds,
        item.deferred,
        item.prefix,
        item.combinators,
    )


def _directives_uri_only_rewrite(
    old_directives: list[_Directive],
    new_directives: list[_Directive],
    file_path: str,
    source: _SourceReader | None,
) -> bool:
    if not old_directives or len(old_directives) != len(new_directives):
        return False
    old_counts = Counter(old_directives)
    new_counts = Counter(new_directives)
    raw_removed = list((old_counts - new_counts).elements())
    raw_added = list((new_counts - old_counts).elements())
    if not raw_removed:
        return False
    dirs, owner = _resolve_owner(raw_removed, raw_added, file_path, source)
    canon_old = Counter(_canon_directive(item, dirs, owner) for item in raw_removed)
    canon_new = Counter(_canon_directive(item, dirs, owner) for item in raw_added)
    removed = list((canon_old - canon_new).elements())
    added = list((canon_new - canon_old).elements())
    if not removed:
        return True
    removed_slots = Counter(
        (uri, idx, item.key()) for item in removed for idx, uri in enumerate(item.uris)
    )
    added_slots = Counter(
        (uri, idx, item.key()) for item in added for idx, uri in enumerate(item.uris)
    )
    if {slot[0] for slot in (removed_slots - added_slots)} & {
        slot[0] for slot in (added_slots - removed_slots)
    }:
        return False
    return Counter(item.key() for item in removed) == Counter(
        item.key() for item in added
    )


def dart_patch_check(
    patch: str,
    text: str,
    file_path: str,
    source: _SourceReader | None,
    is_theme: Callable[[str], bool],
) -> tuple[bool, bool] | None:
    """Classify a unified Dart patch over `text` once: `(visible, dart_uri_only)`, or `None` when reconstruction fails."""
    from native_ui import _canonical_stream, _interp_spans, is_dart_visible

    new_lines = text.splitlines()
    old_lines = _reconstruct_strict_old_lines(patch, new_lines)
    if old_lines is None:
        return None
    old_text = "\n".join(old_lines)
    new_text = "\n".join(new_lines)
    old_spans = _interp_spans(old_text, ".dart")
    new_spans = _interp_spans(new_text, ".dart")
    old_parsed = _parse_dart_file(old_text, old_spans)
    new_parsed = _parse_dart_file(new_text, new_spans)
    if old_parsed is not None and new_parsed is not None:
        old_lib, old_directives, old_body = old_parsed
        new_lib, new_directives, new_body = new_parsed
        if (
            old_lib == new_lib
            and old_body == new_body
            and _directives_uri_only_rewrite(
                old_directives, new_directives, file_path, source
            )
        ):
            return False, True
    if _canonical_stream(old_text, old_spans) == _canonical_stream(new_text, new_spans):
        return False, False
    return (
        is_theme(file_path) or is_dart_visible(new_text) or is_dart_visible(old_text)
    ), False
