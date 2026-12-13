"""HE-NO-TEXT-WALLS: the Dart files and the message catalog that hold the screen text of a Flutter package."""

import json
import re
from collections.abc import Callable
from pathlib import Path

GUIDELINES = (
    "textContrastGuideline",
    "labeledTapTargetGuideline",
    "iOSTapTargetGuideline",
    "androidTapTargetGuideline",
)
ARB_DIRECTORY = re.compile(r"(?m)^arb-dir:\s*(\S+)")
ARB_TEMPLATE = re.compile(r"(?m)^template-arb-file:\s*(\S+)")
FLUTTER_SDK = re.compile(r"sdk:\s*flutter")
_DART_STARTS = ("import ", "import'", 'import"', "export ", "export'", 'export"')
_DART_QUOTES = ("'", '"', "r'", 'r"', "/*")


def manifest_name_reader(
    root: Path, fetch: Callable[[str], str | None] | None = None
) -> Callable[[str], str | None]:
    """Return a per-revision cached `pubspec_path -> package name` reader anchored at `root`."""
    cache: dict[str, str | None] = {}

    def load(rel: str) -> str | None:
        if rel not in cache:
            if fetch is None:
                target = root / rel
                raw = target.read_text(errors="replace") if target.is_file() else None
            else:
                raw = fetch(rel)
            if raw is None:
                cache[rel] = None
            else:
                from dart_pubspec import parse_pubspec_name

                cache[rel] = parse_pubspec_name(root, raw)
        return cache[rel]

    return load


def _hunk_new_start(raw: str) -> int | None:
    after_plus = raw.partition("+")[2]
    num = after_plus.split(",", 1)[0].split(" ", 1)[0]
    return int(num) - 1 if num.isdigit() and int(num) > 0 else None


def _is_dart_cont_uri(body: str) -> bool:
    if (".dart'" not in body and '.dart"' not in body) or (
        ".dart'," in body or '.dart",' in body
    ):
        return False
    if body.startswith(("if ", "if(")) or (
        ")" in body and "(" not in body.partition(")")[0]
    ):
        tail = body.partition(")")[2].lstrip()
    else:
        tail = body
    return tail.startswith(_DART_QUOTES)


def _step_directive_line(code: str, cond_parens: int) -> tuple[bool | None, int]:
    if cond_parens > 0:
        cond_parens += code.count(")") - code.count("(")
        if cond_parens > 0:
            return None, cond_parens
        if cond_parens < 0 or not code.startswith(("if ", "if(")):
            return False, 0
        return None, 0
    if code.endswith(";"):
        return False, 0
    if code in {"import", "export"} or code.startswith(_DART_STARTS):
        return True, 0
    if code.startswith(("if ", "if(")):
        tail = code.partition(")")[2].lstrip()
        ok = ")" in code and (not tail or tail.startswith(_DART_QUOTES))
        return (None if ok else False), 0
    head, sep, tail = code.rpartition(")")
    if sep and (not tail.strip() or tail.lstrip().startswith(_DART_QUOTES)):
        depth = head.count(")") + 1 - head.count("(")
        return (None if depth > 0 else False), max(0, depth)
    return (None if code.startswith(_DART_QUOTES) else False), 0


def _in_directive_context(new_lines: list[str], idx: int) -> bool:
    cur = new_lines[idx].strip().split("//", 1)[0].rstrip()
    cond_parens = (
        1
        if not cur.startswith(("if ", "if("))
        and ")" in cur
        and "(" not in cur.partition(")")[0]
        else 0
    )
    for pos in range(idx - 1, -1, -1):
        line = new_lines[pos].strip()
        if not line or line.startswith(("//", "/*", "*")):
            continue
        code = line.split("//", 1)[0].rstrip()
        verdict, cond_parens = _step_directive_line(code, cond_parens)
        if verdict is not None:
            return verdict
    return False


def _line_offset(text: str, line_idx: int) -> int | None:
    pos = 0
    for _ in range(line_idx):
        nl = text.find("\n", pos)
        if nl < 0:
            return None
        pos = nl + 1
    return pos


def _skip_quoted(text: str, pos: int, limit: int) -> int:
    quote, raw_str = text[pos], pos > 0 and text[pos - 1] == "r"
    pos += 1
    while pos < limit and text[pos] != quote and text[pos] != "\n":
        pos += 2 if not raw_str and text[pos] == "\\" else 1
    return pos + 1


def _skip_triple(text: str, pos: int, limit: int) -> tuple[int, bool]:
    triple = text[pos : pos + 3]
    raw_str = pos > 0 and text[pos - 1] == "r"
    pos += 3
    while pos < limit:
        if not raw_str and text[pos] == "\\":
            pos += 2
        elif text.startswith(triple, pos):
            return pos + 3, True
        else:
            pos += 1
    return limit, False


def _in_dart_header(text: str, limit: int) -> bool:
    from source_scan import comment_end

    pos, parens = 0, 0
    while pos < limit:
        if text.startswith(("//", "/*"), pos):
            is_block = text[pos + 1] == "*"
            pos = comment_end(text, pos, ".dart")
            if is_block and pos > limit:
                return False
        elif text.startswith(("'''", '"""'), pos):
            pos, closed = _skip_triple(text, pos, limit)
            if not closed or pos > limit:
                return False
        elif text[pos] in {"'", '"'}:
            pos = _skip_quoted(text, pos, limit)
        elif text[pos] == "{" and parens == 0:
            return False
        else:
            parens += (text[pos] == "(") - (text[pos] == ")" and parens > 0)
            pos += 1
    return True


def _plus_is_directive(
    body: str, text: str, lines_box: list[list[str] | None], new_idx: int | None
) -> bool:
    is_start = body.startswith(_DART_STARTS)
    if new_idx is None or (not is_start and not _is_dart_cont_uri(body)):
        return False
    limit = _line_offset(text, new_idx)
    if limit is None or not _in_dart_header(text, limit):
        return False
    if is_start:
        return True
    if lines_box[0] is None:
        lines_box[0] = text.splitlines()
    new_lines = lines_box[0]
    return new_idx < len(new_lines) and _in_directive_context(new_lines, new_idx)


def dart_import_visible(
    patch: str,
    text: str,
    path: str,
    read: Callable[[str], str | None] | None,
    is_theme: Callable[[str], bool],
) -> tuple[bool, bool] | None:
    """Classify `(visible, dart_uri_only)` once when `patch` edits Dart import/export URI lines on both sides."""
    lines_box: list[list[str] | None] = [None]
    new_idx: int | None = None
    has_minus = has_plus = False
    for raw in patch.splitlines():
        if raw.startswith("@@ "):
            new_idx = _hunk_new_start(raw)
        elif raw.startswith(("+++", "---", "\\")):
            continue
        elif raw[:1] == " ":
            if new_idx is not None:
                new_idx += 1
        elif raw[:1] == "-":
            body = raw[1:].lstrip()
            has_minus = (
                has_minus or body.startswith(_DART_STARTS) or _is_dart_cont_uri(body)
            )
        elif raw[:1] == "+":
            has_plus = has_plus or _plus_is_directive(
                raw[1:].lstrip(), text, lines_box, new_idx
            )
            if new_idx is not None:
                new_idx += 1
        if has_minus and has_plus:
            from dart_imports import dart_patch_check

            return dart_patch_check(patch, text, path, read, is_theme)
    return None


def flutter_packages(root: Path) -> list[str]:
    """The folder of each gates package with language dart and a Flutter pubspec, with a trailing slash."""
    try:
        packages = json.loads((root / "hard-eng.gates.json").read_text())["packages"]
    except (OSError, ValueError, KeyError, TypeError):
        return []
    found = []
    for package in packages if isinstance(packages, list) else []:
        if not isinstance(package, dict) or package.get("language") != "dart":
            continue
        folder = str(package.get("path", ".")).strip("/.")
        base = f"{folder}/" if folder else ""
        try:
            pubspec = (root / base / "pubspec.yaml").read_text()
        except OSError:
            continue
        if FLUTTER_SDK.search(pubspec):
            found.append(base)
    return found


def template_arb(root: Path, base: str) -> str:
    try:
        settings = (root / base / "l10n.yaml").read_text()
    except OSError:
        settings = ""
    folder = ARB_DIRECTORY.search(settings)
    template = ARB_TEMPLATE.search(settings)
    return f"{base}{(folder[1] if folder else 'lib/l10n').strip('/')}/{template[1] if template else 'app_en.arb'}"


def screen_files(root: Path, names: list[str]) -> list[str]:
    """The names that are Dart files under lib/ of a Flutter package, or its template ARB file."""
    if not any(name.endswith((".dart", ".arb")) for name in names):
        return []
    packages = flutter_packages(root)
    arbs = {template_arb(root, base) for base in packages}
    return [
        name
        for name in names
        if name in arbs
        or (
            name.endswith(".dart")
            and any(name.startswith(f"{b}lib/") for b in packages)
        )
    ]


def guideline_problem(root: Path, visible: list[str]) -> str | None:
    """Each changed Flutter screen file with widget code has a widget test that imports it by its package path and checks the four accessibility guidelines."""
    from generated_marks import package_name
    from native_ui import is_dart_visible
    from ui_atomic import DART_IMPORT

    packages = flutter_packages(root)
    for screen in screen_files(root, visible):
        if not screen.endswith(".dart") or not is_dart_visible(
            (root / screen).read_text(errors="replace")
        ):
            continue
        base = next(item for item in packages if screen.startswith(f"{item}lib/"))
        pubspec = (root / base / "pubspec.yaml").read_text(errors="replace")
        package = (
            f"package:{package_name(pubspec)}/{screen.removeprefix(f'{base}lib/')}"
        )
        covering = [
            text
            for path in sorted((root / base / "test").rglob("*_test.dart"))
            if "meetsGuideline" in (text := path.read_text(errors="replace"))
            and package in {uri for _, uri in DART_IMPORT.findall(text)}
        ]
        if not covering:
            return f"the Flutter screen {screen} changed, but no widget test imports it and calls meetsGuideline; add one"
        for guideline in GUIDELINES:
            if not any(guideline in text for text in covering):
                return f"the widget test for {screen} does not check {guideline}; add it with meetsGuideline"
    return None
