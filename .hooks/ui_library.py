"""HE-UI-SOURCE: web base elements live only in the shared library."""

import re
from fnmatch import fnmatchcase
from pathlib import Path

BASE_ELEMENTS = ("button", "input", "select", "textarea", "dialog")
_NAMES = "|".join(BASE_ELEMENTS)
BASE_ELEMENT = re.compile(rf"<({_NAMES})\b|createElement\(\s*(['\"])({_NAMES})\2")
BASE_STEP = "Make it a part of the shared library and use that part"


def base_element_hits(lines: list[tuple[int, str]]) -> list[tuple[int, str]]:
    return [
        (number, f"<{hit[1]}" if hit[1] else f"createElement('{hit[3]}')")
        for number, text in lines
        for hit in BASE_ELEMENT.finditer(text)
    ]


CONTROL_ROLES = {
    "password field": ("PasswordField", "PasswordInput"),
    "search field": ("SearchField", "SearchBar", "SearchInput"),
    "empty state": ("EmptyState",),
    "error message": ("ErrorMessage", "FieldError"),
    "destructive confirm": ("ConfirmDialog", "ConfirmationDialog"),
}
LAYOUT_ROLES = {
    "page frame": ("PageFrame", "PageShell", "PageLayout", "Page"),
    "card": ("Card",),
    "list card": ("ListCard",),
    "form card": ("FormCard",),
    "list with side panel": (
        "SplitView",
        "SidePanel",
        "MasterDetail",
        "ListWithSidePanel",
    ),
    "detail dialog": ("DetailDialog", "DetailModal"),
}
FIXED_ROLES = {**CONTROL_ROLES, **LAYOUT_ROLES}
COMPONENT_EXPORT = re.compile(
    r"^export\s+(?:default\s+)?(?:async\s+)?(?:function|const|class)\s+([A-Z]\w*)",
    re.MULTILINE,
)
SCRIPT_EXPORT = re.compile(
    r"^export\s+(?:async\s+)?(?:function|const|class)\s+(\w+)", re.MULTILINE
)
DART_PART = re.compile(
    r"^class\s+([A-Z]\w*)(?:<[^>]+>)?\s+extends\s+\w*Widget\b", re.MULTILINE
)
FILE_PARTS = (".vue", ".svelte", ".astro")


def library_parts(name: str, text: str) -> list[str]:
    stem = name.rsplit("/", 1)[-1].rsplit(".", 1)[0]
    if name.endswith(FILE_PARTS):
        return [stem]
    if name.endswith((".tsx", ".jsx")):
        return COMPONENT_EXPORT.findall(text)
    if name.endswith((".js", ".ts")):
        return SCRIPT_EXPORT.findall(text)
    if name.endswith(".dart"):
        return DART_PART.findall(text)
    return []


def _layout_role_of(part: str) -> str | None:
    best: tuple[int, str] | None = None
    for role, words in LAYOUT_ROLES.items():
        for word in words:
            if part.endswith(word) and (best is None or len(word) > best[0]):
                best = (len(word), role)
    return best[1] if best else None


def role_findings(parts: list[str]) -> list[str]:
    found = []
    for role, words in CONTROL_ROLES.items():
        holders = sorted(
            {part for part in parts if any(word in part for word in words)}
        )
        if len(holders) > 1:
            found.append(
                f"{role}: {len(holders)} library parts ({', '.join(holders)}). Keep one part for this control"
            )
    by_layout: dict[str, set[str]] = {}
    for part in parts:
        if role := _layout_role_of(part):
            by_layout.setdefault(role, set()).add(part)
    for role in LAYOUT_ROLES:
        holders = sorted(by_layout.get(role, ()))
        if len(holders) > 1:
            found.append(
                f"{role}: {len(holders)} library parts ({', '.join(holders)}). Keep one part for this layout role"
            )
    return found


INDEX_NAME = "UI-LIBRARY.md"
INDEX_HEAD = "# UI library\n\nOne section for each library entry of `ui_library`; one row for each part. Written by `python3 .hooks/hard-eng.py ui-library --write`; the use lines are written by hand.\n"
INDEX_ROW = re.compile(r"^- `([^`]+)` — ?(.*)$")
INDEX_SECTION = re.compile(r"^## (.+)$")


def expected_index(texts: dict[str, str], library: list[str]) -> dict[str, list[str]]:
    return {
        entry: sorted(
            {
                part
                for name, text in texts.items()
                if fnmatchcase(name, entry)
                for part in library_parts(name, text)
            }
        )
        for entry in library
    }


def read_index(text: str) -> dict[str, dict[str, str]]:
    found: dict[str, dict[str, str]] = {}
    section = ""
    for line in text.splitlines():
        if heading := INDEX_SECTION.match(line):
            section = heading[1].strip("`")
            found[section] = {}
        elif (row := INDEX_ROW.match(line)) and section:
            found[section][row[1]] = row[2].strip()
    return found


def index_text(
    texts: dict[str, str], library: list[str], old: dict[str, dict[str, str]]
) -> str:
    blocks = [INDEX_HEAD]
    for entry, parts in expected_index(texts, library).items():
        rows = "".join(
            f"- `{part}` — {old.get(entry, {}).get(part, '')}\n" for part in parts
        )
        blocks.append(f"## `{entry}`\n\n{rows}")
    return "\n".join(blocks)


def index_findings(texts: dict[str, str], library: list[str]) -> list[str]:
    if INDEX_NAME not in texts:
        return [
            f"{INDEX_NAME} is missing. Run `python3 .hooks/hard-eng.py ui-library --write`"
        ]
    old = read_index(texts[INDEX_NAME])
    found: list[str] = []
    for entry, parts in expected_index(texts, library).items():
        rows = old.get(entry, {})
        found += [
            f"{INDEX_NAME}: {part} is missing from {INDEX_NAME}"
            for part in parts
            if part not in rows
        ]
        found += [
            f"{INDEX_NAME} lists {part}, which no library file holds"
            for part in rows
            if part not in parts
        ]
        found += [
            f"{INDEX_NAME}: the use line of {part} is empty"
            for part in parts
            if part in rows and not rows[part]
        ]
    return found


def write_index(root: Path) -> int:
    from shipping import load_policy
    from ui_whole import owned_texts
    from whole_project import text_files

    policy = load_policy(root)
    texts = owned_texts(root, text_files(root))
    old = read_index(texts.get(INDEX_NAME, ""))
    (root / INDEX_NAME).write_text(
        index_text(texts, policy["ui_library"] if policy else [], old)
    )
    return 0


BOX_STEP = "make it a library part"
SPACE = re.compile(r"\s+")
CSS_AT_SKIP = re.compile(
    r"^@(?:keyframes|font-face|page|property|theme|import|charset|layer|namespace)\b",
    re.IGNORECASE,
)
PSEUDO_STATE = re.compile(
    r":(?:hover|focus|focus-visible|focus-within|active|disabled|checked|visited|before|after)\b|::"
)
ZERO_OR_NONE = frozenset(
    {
        "",
        "0",
        "0px",
        "0rem",
        "0em",
        "0%",
        "none",
        "transparent",
        "inherit",
        "initial",
        "unset",
        "revert",
        "currentcolor",
        "auto",
    }
)
WIDTH_IGNORED = ZERO_OR_NONE | frozenset(
    {"100%", "100vw", "fit-content", "max-content", "min-content"}
)
NON_WRAPPER_TARGET = re.compile(
    r"^(?:img|svg|video|canvas|picture|iframe|figure|audio|h[1-6]|p|blockquote|figcaption|label|span|a|li|dd|dt)(?:[.:#[\s]|$)",
    re.IGNORECASE,
)
WRAPPER_SELECTOR = re.compile(
    r"(?:^|[.#_-])(?:page|shell|frame|container|wrapper|main|content|layout|app|body)(?:$|[.#_-])",
    re.IGNORECASE,
)
COMBINATOR_SPLIT = re.compile(r"[\s>~+]+")


def _final_selector(selector: str) -> str:
    first = selector.split(",", 1)[0].strip()
    parts = [part for part in COMBINATOR_SPLIT.split(first) if part]
    return parts[-1] if parts else first


PAGE_VAR = re.compile(
    r"var\(--[^)]*(?:page|content|container|layout|shell|max)[^)]*\)",
    re.IGNORECASE,
)
TW_BG_NON_PAINT = frozenset(
    {
        "bg-transparent",
        "bg-none",
        "bg-current",
        "bg-inherit",
        "bg-auto",
        "bg-cover",
        "bg-contain",
        "bg-center",
        "bg-top",
        "bg-bottom",
        "bg-left",
        "bg-right",
        "bg-no-repeat",
        "bg-repeat",
        "bg-repeat-x",
        "bg-repeat-y",
        "bg-repeat-round",
        "bg-repeat-space",
        "bg-fixed",
        "bg-local",
        "bg-scroll",
    }
)
TW_BG_NON_PAINT_PREFIX = ("bg-clip-", "bg-origin-", "bg-opacity-", "bg-blend-")
TW_BORDER_WIDTH = re.compile(r"^border(?:-[trblxyse])?(?:-(?:[1248]|\[[^\]]+\]))?$")
TW_SHADOW_SIZE = re.compile(
    r"^shadow(?:-(?:2xs|xs|sm|md|lg|xl|2xl|inner|\[[^\]]+\]))?$"
)
TW_PAGE_MAX_W = frozenset(
    {
        "max-w-3xl",
        "max-w-4xl",
        "max-w-5xl",
        "max-w-6xl",
        "max-w-7xl",
        "max-w-page",
        "max-w-content",
        "max-w-container",
    }
)
TW_ARBITRARY_MAX_W = re.compile(r"^max-w-\[([^\]]+)\]$")
TW_STATE_PREFIX = re.compile(
    r"(?:^|:)(?:hover|focus|focus-visible|focus-within|active|disabled|group-hover|peer-hover|placeholder|before|after):"
)
CLASS_ATTR = re.compile(r"""(?:className|class)\s*=\s*(?:\{\s*)?(["'`])([^"'`]+)\1""")
CLASS_HELPER = re.compile(
    r"""\b(?:cn|clsx|classNames|twMerge)\(\s*(["'`])([^"'`]+)\1"""
)
PAGE_WIDTH_PX = 800.0


def _norm(value: str) -> str:
    return SPACE.sub(" ", value.strip().strip("\"'")).lower()


def _is_page_width_value(value: str) -> bool:
    from ui_tokens import length_px

    norm = _norm(value)
    if norm in WIDTH_IGNORED:
        return False
    if PAGE_VAR.search(norm):
        return True
    length = length_px(norm)
    return length is not None and length >= PAGE_WIDTH_PX


def _declarations_look(props: dict[str, str]) -> tuple[str, str, str, str] | None:
    bg = ""
    radius = ""
    border = ""
    shadow = ""
    for prop, raw in props.items():
        val = _norm(raw)
        if prop in ("background", "background-color") and val not in ZERO_OR_NONE:
            bg = val
        elif (
            prop == "border-radius"
            or (prop.startswith("border-") and prop.endswith("-radius"))
        ) and val not in ZERO_OR_NONE:
            radius = val
        elif (
            prop
            in (
                "border",
                "border-top",
                "border-right",
                "border-bottom",
                "border-left",
                "border-width",
            )
            and val not in ZERO_OR_NONE
            and not val.startswith(("0 ", "0px ", "none "))
        ):
            border = val
        elif prop == "box-shadow" and val not in ZERO_OR_NONE:
            shadow = val
    if bg and (radius or border or shadow):
        return (bg, radius, border, shadow)
    return None


def _tailwind_scan(
    class_str: str,
) -> tuple[tuple[str, str, str, str] | None, str | None]:
    bg: list[str] = []
    radius: list[str] = []
    border: list[str] = []
    shadow: list[str] = []
    width_hit: str | None = None
    for token in class_str.split():
        if TW_STATE_PREFIX.search(token):
            continue
        base = token.rsplit(":", 1)[-1]
        if (
            base.startswith("bg-")
            and base not in TW_BG_NON_PAINT
            and not base.startswith(TW_BG_NON_PAINT_PREFIX)
        ):
            bg.append(token)
        elif (
            base == "rounded" or base.startswith("rounded-")
        ) and base != "rounded-none":
            radius.append(token)
        elif TW_BORDER_WIDTH.fullmatch(base):
            border.append(token)
        elif TW_SHADOW_SIZE.fullmatch(base):
            shadow.append(token)
        if (
            base in TW_PAGE_MAX_W
            or base.startswith("max-w-screen-")
            or (match := TW_ARBITRARY_MAX_W.fullmatch(base))
            and _is_page_width_value(match[1].replace("_", " "))
        ):
            width_hit = token
    look = (
        (
            " ".join(sorted(bg)),
            " ".join(sorted(radius)),
            " ".join(sorted(border)),
            " ".join(sorted(shadow)),
        )
        if bg and (radius or border or shadow)
        else None
    )
    return look, width_hit


def _css_rules(
    lines: list[tuple[int, str]],
) -> list[tuple[int, str, dict[str, str], list[str]]]:
    from ui_raw import APPLY, DECLARATION, kebab

    rules: list[tuple[int, str, dict[str, str], list[str]]] = []
    stack: list[tuple[int, str, dict[str, str], list[str], bool]] = []
    pending_selector = ""
    pending_line = 0
    for number, line in lines:
        stripped = line.strip()
        if not stripped:
            continue
        if "{" in stripped:
            head, _, rest = stripped.partition("{")
            sel = (f"{pending_selector} {head}" if pending_selector else head).strip()
            sel_line = pending_line or number
            pending_selector = ""
            pending_line = 0
            is_at = sel.startswith("@")
            stack.append((sel_line, sel, {}, [], is_at))
            stripped = rest.strip()
        if stack and stripped:
            if "}" in stripped:
                before, _, _ = stripped.partition("}")
                if before.strip():
                    _collect_css_line(before, stack[-1], DECLARATION, APPLY, kebab)
                sel_line, sel, props, applies, is_at = stack.pop()
                if not is_at and not CSS_AT_SKIP.match(sel) and sel != ":root":
                    rules.append((sel_line, sel, props, applies))
            else:
                _collect_css_line(stripped, stack[-1], DECLARATION, APPLY, kebab)
        elif not stack and not stripped.endswith(";"):
            pending_selector = f"{pending_selector} {stripped}".strip()
            if not pending_line:
                pending_line = number
    return rules


def _collect_css_line(
    text: str,
    frame: tuple[int, str, dict[str, str], list[str], bool],
    decl_re: re.Pattern[str],
    apply_re: re.Pattern[str],
    kebab_fn: object,
) -> None:
    if frame[4]:
        return
    if apply_re.search(text):
        after = apply_re.split(text, maxsplit=1)[1].split(";", 1)[0].strip()
        if after:
            frame[3].append(after)
        return
    for match in decl_re.finditer(text):
        prop = kebab_fn(match[1])  # type: ignore[operator]
        frame[2][prop] = match[2].split(";", 1)[0].strip()


def _style_object_blocks(
    lines: list[tuple[int, str]],
) -> list[tuple[int, str, dict[str, str]]]:
    from ui_raw import DECLARATION, STYLE_OPEN, kebab, object_depth, used_style_objects

    blocks: list[tuple[int, str, dict[str, str]]] = []
    used = used_style_objects(lines)
    depth = 0
    start_line = 0
    header = ""
    props: dict[str, str] = {}
    for number, line in lines:
        opened = (
            (STYLE_OPEN.search(line) or (used and used.search(line)))
            if depth <= 0
            else None
        )
        if opened:
            start_line = number
            header = line[: opened.end()].strip()
            props = {}
            depth = object_depth(line, opened.start())
            body = line[opened.start() :]
        elif depth > 0:
            depth += object_depth(line)
            body = line
        else:
            continue
        for match in DECLARATION.finditer(body):
            props[kebab(match[1])] = match[2].split("}", 1)[0].strip()
        if depth <= 0:
            blocks.append((start_line, header, props))
            depth = 0
    return blocks


def box_findings(
    texts: dict[str, str],
    judged: list[str],
    library: list[str],
    token_files: set[str],
    exempt_files: set[str],
) -> list[str]:
    from ui_raw import STYLE_SUFFIXES
    from ui_whole import code_lines, inside

    found: list[str] = []
    seen_looks: dict[tuple[str, str, str, str], list[tuple[str, str]]] = {}
    for name in judged:
        if name in token_files or name in exempt_files:
            continue
        in_lib = inside(name, library)
        lines = code_lines(texts[name])
        if name.endswith(STYLE_SUFFIXES):
            for line_no, sel, props, applies in _css_rules(lines):
                if PSEUDO_STATE.search(sel):
                    continue
                look = _declarations_look(props)
                width_hit: str | None = None
                target = _final_selector(sel)
                raw_mw = props.get("max-width", "")
                norm_mw = _norm(raw_mw)
                if (
                    raw_mw
                    and norm_mw not in WIDTH_IGNORED
                    and not norm_mw.endswith("ch")
                    and not NON_WRAPPER_TARGET.match(target)
                    and (
                        WRAPPER_SELECTOR.search(target) or _is_page_width_value(raw_mw)
                    )
                ):
                    width_hit = f"max-width: {props['max-width']}"
                for applied in applies:
                    tw_look, tw_width = _tailwind_scan(applied)
                    look = look or tw_look
                    width_hit = width_hit or tw_width
                if look:
                    seen_looks.setdefault(look, []).append(
                        (f"{name}:{line_no}", f"{name}::{sel}")
                    )
                    if not in_lib:
                        found.append(
                            f"{name}:{line_no}: a page-made box outside the library ({sel}); {BOX_STEP}"
                        )
                if width_hit and not in_lib:
                    found.append(
                        f"{name}:{line_no}: a page width limit outside the library ({sel}, {width_hit}); {BOX_STEP}"
                    )
        else:
            for line_no, header, props in _style_object_blocks(lines):
                look = _declarations_look(props)
                if look:
                    seen_looks.setdefault(look, []).append((f"{name}:{line_no}", name))
                    if not in_lib:
                        found.append(
                            f"{name}:{line_no}: a page-made box outside the library (inline style); {BOX_STEP}"
                        )
                if (
                    "max-width" in props
                    and _norm(props["max-width"]) not in WIDTH_IGNORED
                    and (
                        WRAPPER_SELECTOR.search(header)
                        or _is_page_width_value(props["max-width"])
                    )
                    and not in_lib
                ):
                    found.append(
                        f"{name}:{line_no}: a page width limit outside the library (maxWidth: {props['max-width']}); {BOX_STEP}"
                    )
            for line_no, line in lines:
                for pattern in (CLASS_ATTR, CLASS_HELPER):
                    for match in pattern.finditer(line):
                        look, width_hit = _tailwind_scan(match[2])
                        if look:
                            seen_looks.setdefault(look, []).append(
                                (f"{name}:{line_no}", name)
                            )
                            if not in_lib:
                                found.append(
                                    f"{name}:{line_no}: a page-made box outside the library (class); {BOX_STEP}"
                                )
                        if width_hit and not in_lib:
                            found.append(
                                f"{name}:{line_no}: a page width limit outside the library ({width_hit}); {BOX_STEP}"
                            )
    for entries in seen_looks.values():
        unique: list[tuple[str, str]] = []
        keys: set[str] = set()
        for loc, key in entries:
            if key not in keys:
                keys.add(key)
                unique.append((loc, key))
        if len(unique) > 1:
            locs = ", ".join(loc for loc, _ in unique)
            found.append(
                f"duplicate painted box definitions ({locs}) are copies; keep one box part in the library"
            )
    return found
