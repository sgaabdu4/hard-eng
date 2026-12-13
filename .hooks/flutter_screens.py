"""HE-NO-TEXT-WALLS: the Dart files and the message catalog that hold the screen text of a Flutter package."""

import json
import re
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
