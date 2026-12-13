"""CSS @import graph of one app: each entrypoint expanded in exact import order."""

import re
from pathlib import Path, PurePosixPath

from generated_marks import generated_sources

OUTSIDE_STEP = "Keep the app's design tokens inside the app's folder"
BUILD_FOLDERS = frozenset(("dist", "build", ".next", "out", "coverage", "node_modules"))
CSS_COMMENT = re.compile(r"/\*.*?\*/", re.DOTALL)
CSS_IMPORT = re.compile(r"""@import\s+(?:url\(\s*)?["']([^"']+)["']""")
LAYERED_UTILITIES = re.compile(r"""@import\s+(?:url\(\s*)?["']tailwindcss["']""")
CLASS_ATTR = re.compile(r"""\b(?:className|class)\s*=\s*\{?\s*(["'`])([^"'`]+)\1""")
LAYER_IMPORT = re.compile(r"""@import\s+(?:url\(\s*)?["'][^"']+["']\s*\)?\s*layer\b""")
SPACING_UTILITY = re.compile(
    r"-?(p|m)([xytrblse]?)-(?:\d+(?:\.\d+)?|px|auto|\[[^\]]+\]|\([^)]+\))"
)
FAMILIES = {"p": "padding", "m": "margin"}
EVERY_SIDE = frozenset(("top", "right", "bottom", "left"))
SIDES = {
    "": EVERY_SIDE,
    "x": frozenset(("left", "right")),
    "y": frozenset(("top", "bottom")),
    "t": frozenset(("top",)),
    "r": frozenset(("right",)),
    "b": frozenset(("bottom",)),
    "l": frozenset(("left",)),
    "s": frozenset(("left",)),
    "e": frozenset(("right",)),
}
SPACING_PROPERTY = re.compile(
    r"(padding|margin)(?:-(top|right|bottom|left|inline|block)(?:-(start|end))?)?"
)
LOGICAL = {
    ("inline", ""): SIDES["x"],
    ("block", ""): SIDES["y"],
    ("inline", "start"): SIDES["s"],
    ("inline", "end"): SIDES["e"],
    ("block", "start"): SIDES["t"],
    ("block", "end"): SIDES["b"],
}
BLOCK_MARK = re.compile(r"[{};]")
ONE_CLASS = re.compile(r"\.([\w-]+)")
CLASS_WORD = re.compile(r"[A-Za-z_][\w-]*")
LOST_STEP = "Put the value in that rule, or move the rule into `@layer components`."


def local_imports(text: str) -> list[tuple[int, str]]:
    """Each non-URL @import as (offset, target)."""
    return [
        (match.start(), match[1])
        for match in CSS_IMPORT.finditer(text)
        if not match[1].startswith(("http://", "https://", "//"))
    ]


def css_import_targets(
    path: Path, text: str, by_resolved: dict[Path, Path]
) -> list[Path]:
    found: list[Path] = []
    for _, target in local_imports(text):
        for suffix in ("", ".css"):
            candidate = (path.parent / (target + suffix)).resolve()
            if candidate in by_resolved:
                found.append(by_resolved[candidate])
                break
    return found


def css_entrypoint_orders(
    files: list[Path], texts: dict[Path, str]
) -> list[list[Path]]:
    """Expand each CSS entrypoint independently in exact @import order so separate builds do not reset one another."""
    by_resolved = {path.resolve(): path for path in files}
    edges = {path: css_import_targets(path, texts[path], by_resolved) for path in files}
    imported = {target.resolve() for targets in edges.values() for target in targets}
    reached: set[Path] = set()
    groups: list[list[Path]] = []
    limit = max(64, len(files) * 8)

    def collect(root_path: Path) -> list[Path]:
        ordered: list[Path] = []
        visiting: set[Path] = set()

        def visit(path: Path) -> None:
            resolved = path.resolve()
            if resolved in visiting or len(ordered) >= limit:
                return
            visiting.add(resolved)
            for target in edges[path]:
                visit(target)
            visiting.remove(resolved)
            reached.add(resolved)
            ordered.append(path)

        visit(root_path)
        return ordered

    for path in files:
        if path.resolve() not in imported:
            groups.append(collect(path))
    for path in files:
        if path.resolve() not in reached:
            groups.append(collect(path))
    return groups


def package_dir(root: Path, name: str) -> Path:
    for parent in PurePosixPath(name).parents:
        candidate = root / parent
        if (candidate / "package.json").is_file():
            return candidate
    return root


def outside_target(root: Path, package: Path, path: Path, target: str) -> bool:
    for suffix in ("", ".css"):
        candidate = (path.parent / (target + suffix)).resolve()
        if candidate.suffix == ".css" and candidate.is_file():
            base = root.resolve()
            if not candidate.is_relative_to(base):
                return True
            rel = candidate.relative_to(base)
            return (
                not BUILD_FOLDERS.intersection(rel.parts)
                and package_dir(root, rel.as_posix()) != package
            )
    return False


def in_comment(text: str, offset: int) -> bool:
    return any(hit.start() <= offset < hit.end() for hit in CSS_COMMENT.finditer(text))


def outside_text(rel: str, line: int, target: str) -> str:
    return f"{rel}:{line}: imports {target} from outside this app. {OUTSIDE_STEP}"


def outside_imports(
    root: Path, package: Path, texts: dict[Path, str]
) -> list[tuple[str, int, str]]:
    """Each @import in the app's CSS that names an existing CSS file outside the app, as (file, line, target)."""
    found: list[tuple[str, int, str]] = []
    for path, text in texts.items():
        if "@import" not in text or ".." not in text:
            continue
        rel = path.relative_to(root).as_posix()
        for offset, target in local_imports(text):
            if (
                ".." in target
                and outside_target(root, package, path, target)
                and not in_comment(text, offset)
            ):
                found.append((rel, text.count("\n", 0, offset) + 1, target))
    return found


def unlayered_rules(text: str) -> list[tuple[str, str]]:
    """Each rule outside any `@layer` block, as (selector list, declarations)."""
    found: list[tuple[str, str]] = []
    stack: list[tuple[str, int]] = []
    last = 0
    for mark in BLOCK_MARK.finditer(text):
        if mark[0] == "{":
            stack.append((text[last : mark.start()].strip(), mark.end()))
        elif mark[0] == "}" and stack:
            prelude, start = stack.pop()
            if not prelude.startswith("@") and not any(
                outer.startswith("@layer") for outer, _ in stack
            ):
                found.append((prelude, text[start : mark.start()]))
        last = mark.end()
    return found


def spacing_sides(body: str) -> set[tuple[str, str]]:
    """The (family, side) pairs that the padding and margin declarations of a rule set."""
    found: set[tuple[str, str]] = set()
    for part in body.split(";"):
        if hit := SPACING_PROPERTY.fullmatch(part.partition(":")[0].strip().lower()):
            family, side, end = hit[1], hit[2] or "", hit[3] or ""
            sides = LOGICAL.get((side, end)) or (
                frozenset((side,)) if side else EVERY_SIDE
            )
            found.update((family, each) for each in sides)
    return found


def layered_files(files: list[Path], texts: dict[Path, str]) -> set[Path]:
    """The stylesheets that an `@import ... layer(...)` puts in a layer, with every file they import."""
    by_resolved = {path.resolve(): path for path in files}
    layered = {
        target
        for path in files
        for hit in LAYER_IMPORT.finditer(texts[path])
        for target in css_import_targets(path, hit[0], by_resolved)
    }
    waiting = list(layered)
    while waiting:
        for target in css_import_targets(
            path := waiting.pop(), texts[path], by_resolved
        ):
            if target not in layered:
                layered.add(target)
                waiting.append(target)
    return layered


def class_properties(
    root: Path, files: list[Path], texts: dict[Path, str]
) -> dict[str, list[tuple[str, set[tuple[str, str]]]]]:
    """For each class with an unlayered one-class rule in a build that layers its Tailwind utilities: the stylesheet and the spacing sides of each such rule."""
    found: dict[str, list[tuple[str, set[tuple[str, str]]]]] = {}
    layered = layered_files(files, texts)
    for group in css_entrypoint_orders(files, texts):
        if not any(LAYERED_UTILITIES.search(texts[path]) for path in group):
            continue
        for path in group:
            if path in layered:
                continue
            for selectors, body in unlayered_rules(texts[path]):
                if not (props := spacing_sides(body)):
                    continue
                for selector in selectors.split(","):
                    if one := ONE_CLASS.fullmatch(selector.strip()):
                        found.setdefault(one[1], []).append(
                            (path.relative_to(root).as_posix(), props)
                        )
    return found


def lost_utilities(
    line: str,
) -> list[tuple[str, str, frozenset[str], list[str]]]:
    """Each spacing utility of a class attribute that also holds another class, as (utility, property family, sides, other classes)."""
    found: list[tuple[str, str, frozenset[str], list[str]]] = []
    for attr in CLASS_ATTR.finditer(line):
        tokens = attr[2].split()
        utilities = {
            token: (FAMILIES[hit[1]], SIDES[hit[2]])
            for token in tokens
            if (hit := SPACING_UTILITY.fullmatch(token.rpartition(":")[2]))
        }
        others = [
            token
            for token in tokens
            if token not in utilities and CLASS_WORD.fullmatch(token)
        ]
        found.extend(
            (token, family, sides, others)
            for token, (family, sides) in utilities.items()
            if others
        )
    return found


def lost_utility_findings(
    root: Path,
    candidates: dict[str, list[tuple[int, str]]],
    css_entries: list[str] | None,
) -> list[str]:
    """Each added spacing utility that an unlayered rule of another class on the same element overrides; Tailwind's layered utilities lose to every unlayered rule. Unlayered utility builds and compound selectors are not checked."""
    from ui_rules import MARKUP_TOKEN_SUFFIXES, UNOWNED, _css_files

    marked = {
        (name, number): hits
        for name, lines in candidates.items()
        if name.endswith(MARKUP_TOKEN_SUFFIXES) and not name.startswith(UNOWNED)
        for number, text in lines
        if (hits := lost_utilities(text))
    }
    if not marked:
        return []
    rules: dict[Path, dict[str, list[tuple[str, set[tuple[str, str]]]]]] = {}
    found: list[str] = []
    for (name, number), hits in marked.items():
        package = package_dir(root, name)
        if package not in rules:
            files = _css_files(root, package, css_entries)
            texts = {
                path: CSS_COMMENT.sub("", path.read_text(errors="replace"))
                for path in files
            }
            rules[package] = class_properties(root, files, texts)
        found.extend(
            f"{name}:{number}: `{utility}` sets {family}, but the unlayered `.{other}` rule "
            f"in {css} sets it too and wins over every Tailwind utility, so `{utility}` "
            f"does nothing. {LOST_STEP}"
            for utility, family, sides, others in hits
            for other in others
            for css, props in rules[package].get(other, [])
            if any((family, side) in props for side in sides)
        )
    return found


def authored_imports(
    root: Path, imports: list[tuple[str, int, str]]
) -> list[tuple[str, int, str]]:
    """The imports of stylesheets that are not generated; the lookup starts a process, so ask only about imports that would be reported."""
    if not imports:
        return []
    gone = generated_sources(root, sorted({rel for rel, _, _ in imports}))
    return [item for item in imports if item[0] not in gone]
