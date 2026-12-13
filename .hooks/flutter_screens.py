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


def _hunk_new_start(raw: str) -> int | None:
    after_plus = raw.partition("+")[2]
    num = after_plus.split(",", 1)[0].split(" ", 1)[0]
    return int(num) - 1 if num.isdigit() and int(num) > 0 else None


def _is_dart_cont_uri(body: str) -> bool:
    if (".dart'" not in body and '.dart"' not in body) or (
        ".dart'," in body or '.dart",' in body
    ):
        return False
    tail = body.partition(")")[2].lstrip() if body.startswith(("if ", "if(")) else body
    return tail.startswith(_DART_QUOTES)


def _in_directive_context(new_lines: list[str], idx: int) -> bool:
    for pos in range(idx - 1, -1, -1):
        line = new_lines[pos].strip()
        if not line or line.startswith(("//", "/*", "*")):
            continue
        code = line.split("//", 1)[0].rstrip()
        if code.endswith(";"):
            return False
        if code in {"import", "export"} or code.startswith(_DART_STARTS):
            return True
        tail = (
            code.partition(")")[2].lstrip() if code.startswith(("if ", "if(")) else code
        )
        if not tail.startswith(_DART_QUOTES):
            return False
    return False


def _plus_is_directive(
    body: str, text: str, lines_box: list[list[str] | None], new_idx: int | None
) -> bool:
    if body.startswith(_DART_STARTS):
        return True
    if new_idx is None or not _is_dart_cont_uri(body):
        return False
    if lines_box[0] is None:
        lines_box[0] = text.splitlines()
    new_lines = lines_box[0]
    return 0 <= new_idx < len(new_lines) and _in_directive_context(new_lines, new_idx)


def dart_import_visible(
    patch: str,
    text: str,
    path: str,
    read: Path | Callable[[str], str | None] | None,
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
