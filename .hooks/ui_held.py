"""HE-UI-SOURCE class strings held outside class attributes on screens, and screen imports of library class strings."""

import re
from pathlib import PurePosixPath

from ui_atomic import CLASS_STRING, TW_UTILITY, _resolve_relative

HOLDER = re.compile(
    r"""^(?:(export\s+)?const\s+(\w+)\s*(?::[^=\n]+)?=\s*(?:(?:cn|clsx|classNames|twMerge)\(([^)]*)\)|\{((?:(?!^export\b).)*?)(?:\}(?:\s*as\s+const)?\s*;?\s*$|^\})|((["'`])(?:\\.|(?!\6)[^\\])*\6))|export\s+default\s+((["'`])(?:\\.|(?!\8)[^\\])*\8))""",
    re.MULTILINE | re.DOTALL,
)
EXPORT_LIST = re.compile(r"^export\s*\{([^}]*)\}(?!\s*from\b)", re.MULTILINE)
IMPORT_CLAUSE = re.compile(
    r"""^[ \t]*import\s+(?!type\b)([^'";]+?)\s*\bfrom\s*(['"])([^'"]+)\2""",
    re.MULTILINE,
)
NAMESPACE = re.compile(r"\*\s*as\s+(\w+)")
BARE_UTILITY = re.compile(
    r"flex|grid|block|inline|hidden|relative|absolute|fixed|sticky|static"
    r"|grow|shrink|truncate|border|rounded|shadow|ring|outline|transition"
    r"|italic|underline|overline|uppercase|lowercase|capitalize|contents"
    r"|table|container|visible|invisible|isolate|antialiased|grayscale|invert"
    r"|blur"
)
SCALE = re.compile(
    r"[\d[]|-(?:xs|sm|base|md|lg|\d?xl|full|screen|auto|none|px|min|max|fit)$"
)
CLASS_WORD = re.compile(r"[a-z_][a-z0-9_-]*")
SIZED = re.compile(
    r"-?(?:p[xytrblse]?|m[xytrblse]?|gap|space|w|h|size|min|max|text|bg|rounded"
    r"|border|shadow|font|leading|tracking|opacity|inset|translate|scale|rotate"
    r"|basis|grid|ring|outline|duration|aspect)-"
)
TEMPLATE_PAIR = re.compile(r"`[^`]*`")


def _utility(token: str) -> bool:
    if "-" in token or ":" in token:
        return bool(TW_UTILITY.fullmatch(token))
    return bool(BARE_UTILITY.fullmatch(token))


def held_classes(body: str, allowed: set[str]) -> list[str]:
    """The utility classes of a string of class names: one sized spacing, size or paint utility, two or more utilities, or two or more utilities with a size beside custom class names; ids such as `row-1`, CSS values such as `ease-in-out` and prose hold none."""
    if "${" in body:
        from ui_rules import TEMPLATE_EXPR

        body = TEMPLATE_EXPR.sub(" ", body)
    tokens = body.split()
    bad: list[str] = []
    custom = False
    for tok in tokens:
        if tok in allowed:
            custom = True
        elif _utility(tok):
            bad.append(tok)
        elif CLASS_WORD.fullmatch(tok):
            custom = True
        else:
            return []
    if not bad:
        return []
    if len(tokens) == 1:
        sized = ":" in bad[0] or (SIZED.match(bad[0]) and SCALE.search(bad[0]))
        return bad if sized else []
    if custom:
        scaled = any(":" in tok or SCALE.search(tok) for tok in bad)
        return bad if len(bad) > 1 and scaled else []
    return bad if len(bad) > 1 or "-" in bad[0] or ":" in bad[0] else []


def library_class_exports(
    texts: dict[str, str], library: list[str], allowed: set[str]
) -> dict[str, set[str]]:
    from ui_raw import SCRIPT_SUFFIXES
    from ui_whole import inside

    exports: dict[str, set[str]] = {}
    for name, text in texts.items():
        if name.endswith(SCRIPT_SUFFIXES) and inside(name, library):
            listed = {
                local.strip(): (alias or local).strip()
                for hit in EXPORT_LIST.finditer(text)
                for local, _, alias in (
                    item.partition(" as ") for item in hit[1].split(",")
                )
                if local.strip() and (alias or local).strip() != "default"
            }
            held = {
                "default" if hit[2] is None else hit[2] if hit[1] else listed[hit[2]]
                for hit in HOLDER.finditer(text)
                if (hit[1] or hit[2] is None or hit[2] in listed)
                and _holds_classes(hit[3] or hit[4] or hit[5] or hit[7] or "", allowed)
            }
            if held:
                exports[name] = held
    return exports


def _holds_classes(code: str, allowed: set[str]) -> bool:
    from ui_rules import STRING_TOKEN

    flat = code.replace("\n", " ")
    return any(held_classes(hit[2], allowed) for hit in STRING_TOKEN.finditer(flat))


def _import_target(src: str, spec: str, exports: dict[str, set[str]]) -> str | None:
    if spec.startswith("."):
        return _resolve_relative(src, spec, set(exports))
    if not spec.startswith(("@/", "~/")):
        return None
    tail = "/" + spec[2:].removesuffix("/index")
    return next(
        (
            name
            for name in exports
            if ("/" + name.rsplit(".", 1)[0]).removesuffix("/index").endswith(tail)
        ),
        None,
    )


def imported_class_strings(
    name: str, text: str, exports: dict[str, set[str]]
) -> list[str]:
    found: list[str] = []
    for hit in IMPORT_CLAUSE.finditer(text):
        target = _import_target(name, hit[3], exports)
        if target is None:
            continue
        held = exports[target]
        clause = hit[1]
        named, _, after = clause.partition("{")
        shown = [
            words[0]
            for item in after.partition("}")[0].split(",")
            if (words := item.split()) and words[0] in held
        ]
        lead = named.split(",")[0].strip()
        if (space := NAMESPACE.search(clause)) is not None:
            used = re.findall(rf"\b{space[1]}\.(\w+)", text)
            shown += [
                f"{space[1]}.{member}"
                for member in dict.fromkeys(used)
                if member in held
            ]
        elif lead and "default" in held:
            shown.append(lead)
        line = text.count("\n", 0, hit.start()) + 1
        found += [
            f"{name}:{line}: a screen imports a class string ({item}) from the library; use a library part instead"
            for item in shown
        ]
    return found


def _code_lines(name: str, text: str) -> dict[int, str]:
    from source_scan import code_without_comments
    from ui_rules import _mask_non_class_attrs

    suffix = PurePosixPath(name).suffix
    masked = code_without_comments(_mask_non_class_attrs(text, suffix), suffix)
    return dict(enumerate(masked.splitlines(), 1))


def _bare_lead(body: str, allowed: set[str]) -> bool:
    first = (body.split(None, 1) or [""])[0]
    return first in allowed or bool(BARE_UTILITY.fullmatch(first))


def template_lines(text: str, suffix: str) -> list[tuple[int, str]]:
    """Each line of every multi-line template literal, with `${x}` where a value was, so a line reads as it would on one line."""
    from source_scan import scan

    found: list[tuple[int, str]] = []
    open_templates: list[list[tuple[int, int]]] = []
    last = text.rfind("`")
    for comment, start, close, _ in scan(text, suffix):
        if start > last and not open_templates:
            break
        if comment or text[start] not in "`}":
            continue
        if text[start] == "`":
            open_templates.append([])
        elif not open_templates:
            continue
        pieces = open_templates[-1]
        pieces.append((start, close))
        if text.endswith("${", start, close) and close - start > 1:
            continue
        open_templates.pop()
        if "\n" not in text[pieces[0][0] : close]:
            continue
        joined = ""
        for index, (begin, end) in enumerate(pieces):
            if index:
                joined += "${x}" + "\n" * text.count("\n", pieces[index - 1][1], begin)
            joined += text[
                begin + 1 : end - (2 if text.endswith("${", begin, end) else 1)
            ]
        first = text.count("\n", 0, pieces[0][0]) + 1
        found += [
            (first + offset, part)
            for offset, part in enumerate(joined.split("\n"))
            if part.strip()
        ]
    return found


def held_class_findings(
    name: str,
    lines: list[tuple[int, str]],
    text: str,
    allowed: set[str],
) -> list[str]:
    """Class strings on a screen outside class attributes and helpers: constants, object values, helper returns and templates."""
    from ui_rules import STRING_TOKEN

    found: list[tuple[int, list[str], int, str]] = []
    for line_no, line in lines:
        if '"' not in line and "'" not in line and "`" not in line:
            continue
        judged: set[int] | None = None
        for match in STRING_TOKEN.finditer(line):
            body = match[2]
            if (
                "-" in body
                or ":" in body
                or (" " in body and _bare_lead(body, allowed))
            ) and (bad := held_classes(body, allowed)):
                if judged is None:
                    judged = {hit.start(2) for hit in CLASS_STRING.finditer(line)}
                if match.start(2) not in judged:
                    found.append((line_no, bad, match.start(2), body))
    code = _code_lines(name, text) if found else {}
    held = [
        (line_no, bad)
        for line_no, bad, start, body in found
        if code.get(line_no, "")[start : start + len(body)] == body
    ]
    if "`" in text and any("\n" in hit[0] for hit in TEMPLATE_PAIR.finditer(text)):
        every = {number for number, _ in lines}
        held += [
            (line_no, bad)
            for line_no, part in template_lines(text, PurePosixPath(name).suffix)
            if line_no in every and (bad := held_classes(part, allowed))
        ]
    return [
        f"{name}:{line_no}: a screen holds utility classes in a string ({' '.join(bad[:4])}); compose library parts instead"
        for line_no, bad in held
    ]
