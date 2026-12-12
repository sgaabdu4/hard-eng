"""HE-UI-SOURCE drag rules for added UI lines: a hand-written drag or reorder needs a maintained drag library, and a list or item never traps page scrolling."""

import json
import re
from collections.abc import Iterable
from pathlib import Path, PurePosixPath

from plans import _is_test as is_test_path
from ui_rules import COMMENT_LINE, UNOWNED
from ui_rules import MARKUP_TOKEN_SUFFIXES as MARKUP_SUFFIXES
from ui_rules import STYLE_TOKEN_SUFFIXES as STYLE_SUFFIXES

WEB_SUFFIXES = (".js", ".ts", *MARKUP_SUFFIXES)
MOVE_HANDLER = re.compile(
    r"(?i)(?:\bon:?|@|v-on:|\(|['\"])(?:pointer|mouse|touch)move\b"
)
COORDINATES = re.compile(r"\b(?:client|page|screen|offset|movement)[XY]\b")
POSITION = re.compile(
    r"translate|\.style\.(?:top|left|transform)\b|[\s{,](?:top|left)\s*:|\.(?:top|left)\s*="
)
DRAG_WORD = re.compile(r"(?i)drag")
REORDER = re.compile(
    r"(?i)reorder|sortable|arrayMove|\b(?:splice|toSpliced|moveBefore|insertBefore)\(|\bdrop(?!down)|\bswap"
)
FLUTTER_DRAG = re.compile(
    r"\b(?:on(?:Pan|VerticalDrag|HorizontalDrag|Drag)Update|onLongPressMoveUpdate"
    r"|onPointerMove|DragTarget)\b"
)
TOUCH_NONE = re.compile(
    r"touch-action\s*:\s*none\b|touchAction\s*:\s*['\"]none['\"]|(?<![\w-])touch-none(?![\w-])"
)
SMOOTH = re.compile(
    r"scroll-behavior\s*:\s*smooth\b|scrollBehavior\s*:\s*['\"]smooth['\"]"
    r"|(?<![\w-])scroll-smooth(?![\w-])"
)
WEB_ITEM = re.compile(
    r"(?<=\s)draggable(?:=(?:\{(?!false\})[^}]*\}|\"(?!false\")[^\"]*\"|'(?!false')[^']*'))?(?=[\s>/])"
    r"|ref=\{set\w*NodeRef\}|<(?:VueDraggable|draggable)\b|v-draggable|use:dndzone|\bcdkDrag(?![A-Za-z])"
)
HOOK_ITEM = re.compile(r"\buse(?:Sortable|Draggable)\(|\bdraggable\(\{")
HOOK_REF = re.compile(r"\sref=\{")
WEB_FIELD = re.compile(
    r"<(?:(?:input|(?:[A-Z]\w*)?Input)\b(?![^>]*type=[\"'](?:checkbox|radio|hidden|file|range)[\"'])"
    r"|textarea\b|(?:[A-Z]\w*)?(?:TextField|TextArea|Textarea)\b)|(?i:contenteditable)"
)
FLUTTER_ITEM = re.compile(
    r"\b(?:LongPress)?Draggable(?:<[^>]*>)?\(|\bReorderable\w*(?:\.\w+)?\("
)
FLUTTER_FIELD = re.compile(r"\b(?:TextField|TextFormField|CupertinoTextField)\(")
FIELD_STEP = (
    "a text field inside a draggable item makes a long item that is hard to drag. "
    "Keep the item compact: open its details in a panel or dialog from a small button"
)
MOTION = re.compile(
    r"@keyframes|\banimation\s*:\s*[\"'`]?[\w-]+\s+[\d.]+m?s\b|\banimation-name\s*:\s*(?!none\b)[\w-]"
    r"|(?<![\w-])animate-(?!spin\b|pulse\b|ping\b|none\b)[a-z]"
    r"|\.animate\(|startViewTransition|view-transition-name|<motion\.|AnimatePresence|\buseSpring\("
    r"|\bonSwipe\w*|\buseSwipe\w*|\bSwipe(?:able|r)\b|\bswiper\b|\bAnimationController\(|\bAnimated[A-Z]\w*\(|\bHero\(|\bDismissible\(|\bPageView\b"
    r"|\bwithAnimation\b|\.animation\(|\bDragGesture\b|matchedGeometryEffect"
)
DRAG_MOTION = (MOVE_HANDLER, FLUTTER_DRAG, FLUTTER_ITEM, WEB_ITEM, HOOK_ITEM)
WORDS = re.compile(r"[A-Z]+(?![a-z])|[A-Z]?[a-z0-9]+")
LIST_WORDS = frozenset(
    (
        "list",
        "item",
        "row",
        "card",
        "ul",
        "ol",
        "li",
        "tr",
        "tbody",
        "sortable",
        "draggable",
        "dropzone",
        "reorder",
        "reorderable",
    )
)
HANDLE_WORDS = frozenset(("handle", "grip", "grabber"))
WEB_LIBRARIES = frozenset(
    (
        "@atlaskit/pragmatic-drag-and-drop",
        "sortablejs",
        "vue-draggable-plus",
        "svelte-dnd-action",
        "@angular/cdk",
        "react-aria",
        "react-aria-components",
        "@react-aria/dnd",
        "@formkit/drag-and-drop",
        "@hello-pangea/dnd",
        "@shopify/draggable",
    )
)
FLUTTER_PACKAGES = (
    "flutter_reorderable_grid_view",
    "reorderable_grid",
    "reorderable_grid_view",
    "animated_reorderable_list",
    "super_drag_and_drop",
)
PUBSPEC_PACKAGE = re.compile(rf"^\s+(?:{'|'.join(FLUTTER_PACKAGES)})\s*:", re.MULTILINE)
DEPENDENCY_KEYS = (
    "dependencies",
    "devDependencies",
    "peerDependencies",
    "optionalDependencies",
)
WEB_STEP = (
    "a hand-written drag move handler. Use a maintained drag library "
    "(@dnd-kit/react, Pragmatic drag and drop, SortableJS or React Aria drag and drop): "
    "it keeps the page still, the item under the pointer, animates the drop "
    "and gives touch long press and keyboard moves"
)
FLUTTER_STEP = (
    "a hand-built reorder. Use ReorderableListView, SliverReorderableList "
    "or a reorder package such as reorderable_grid or flutter_reorderable_grid_view"
)
TOUCH_STEP = (
    "touch-action: none on a list or item traps page scrolling on touch. "
    "Put it on the drag handle only"
)
SMOOTH_STEP = (
    "scroll-behavior: smooth on a drag list makes auto-scroll lag and the page jump. "
    "Remove it from the list"
)
KEYBOARD_STEP = (
    "a drag sensor list without KeyboardSensor leaves no keyboard path. "
    "Add useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates })"
)


def _words(text: str) -> set[str]:
    return {word.lower().removesuffix("s") for word in WORDS.findall(text)}


def _ancestors(root: Path, name: str, marker: str) -> list[Path]:
    """Each project file named `marker` from the file's folder up to the root."""
    return [
        root / parent / marker
        for parent in PurePosixPath(name).parents
        if (root / parent / marker).is_file()
    ]


def _has_web_library(root: Path, name: str) -> bool:
    for path in _ancestors(root, name, "package.json"):
        try:
            data = json.loads(path.read_text())
        except (OSError, ValueError):
            continue
        for key in DEPENDENCY_KEYS:
            section = data.get(key) if isinstance(data, dict) else None
            if isinstance(section, dict) and any(
                dep in WEB_LIBRARIES or dep.startswith("@dnd-kit/") for dep in section
            ):
                return True
    return False


def _has_flutter_package(root: Path, name: str) -> bool:
    return any(
        PUBSPEC_PACKAGE.search(path.read_text(errors="replace"))
        for path in _ancestors(root, name, "pubspec.yaml")
    )


def _selector(text: str, offset: int) -> str:
    """The selector of the style rule that holds `offset`, or an empty string outside a rule."""
    opened = text.rfind("{", 0, offset)
    if opened <= text.rfind("}", 0, offset):
        return ""
    start = max(text.rfind("}", 0, opened), text.rfind(";", 0, opened))
    return text[start + 1 : opened]


def _scroll_findings(
    name: str, lines: list[tuple[int, str]], text: str | None
) -> list[str]:
    found: list[str] = []
    style = name.endswith(STYLE_SUFFIXES)
    starts = (
        [0, *(i + 1 for i, c in enumerate(text) if c == "\n")]
        if style and text is not None
        else []
    )
    for number, line in lines:
        for pattern, step, handle_passes in (
            (TOUCH_NONE, TOUCH_STEP, True),
            (SMOOTH, SMOOTH_STEP, False),
        ):
            if not (hit := pattern.search(line)):
                continue
            context = line
            if style and text is not None and number <= len(starts):
                context = _selector(text, starts[number - 1] + hit.start())
            words = _words(context)
            if words & LIST_WORDS and not (handle_passes and words & HANDLE_WORDS):
                found.append(f"{name}:{number}: {step}")
    return found


def _web_drag(text: str) -> bool:
    return all(
        pattern.search(text) for pattern in (COORDINATES, POSITION, DRAG_WORD, REORDER)
    )


def _indent(line: str) -> int:
    return len(line) - len(line.lstrip())


def _item_regions(name: str, rows: list[str]) -> list[tuple[int, int]]:
    """The first and last line numbers of each draggable item; indentation marks where an item ends."""
    if name.endswith(".dart"):
        anchors = [i for i, row in enumerate(rows) if FLUTTER_ITEM.search(row)]
        starts = anchors
    elif name.endswith(MARKUP_SUFFIXES):
        hooked = any(HOOK_ITEM.search(row) for row in rows)
        anchors = [
            i
            for i, row in enumerate(rows)
            if WEB_ITEM.search(row) or (hooked and HOOK_REF.search(row))
        ]
        starts = [
            next(
                (
                    j
                    for j in range(i, max(-1, i - 10), -1)
                    if rows[j].lstrip().startswith("<")
                    and not rows[j].lstrip().startswith("</")
                ),
                i,
            )
            for i in anchors
        ]
    else:
        return []
    regions: list[tuple[int, int]] = []
    for start in starts:
        end = start
        for j in range(start + 1, len(rows)):
            if rows[j].strip() and _indent(rows[j]) <= _indent(rows[start]):
                break
            end = j
        regions.append((start + 1, end + 1))
    return regions


def _field_findings(name: str, numbers: set[int], text: str) -> list[str]:
    rows = text.splitlines()
    field = FLUTTER_FIELD if name.endswith(".dart") else WEB_FIELD
    found = set()
    for first, last in _item_regions(name, rows):
        fields = [n for n in range(first, last + 1) if field.search(rows[n - 1])]
        if fields and (numbers & set(range(first, last + 1))):
            found.update(fields)
    return [f"{name}:{n}: {FIELD_STEP}" for n in sorted(found)]


def _flutter_reorder(text: str) -> bool:
    return ".removeAt(" in text and ".insert(" in text and "Reorderable" not in text


def motion_files(changes: Iterable[tuple[str, str | None]]) -> list[str]:
    """The files whose patch adds a drag, swipe or animation line, tests and comments left out."""
    moving = []
    for name, patch in changes:
        if patch is None or is_test_path(PurePosixPath(name)):
            continue
        added = (
            line[1:]
            for line in patch.splitlines()
            if line.startswith("+") and not line.startswith("+++")
        )
        if any(
            not COMMENT_LINE.match(line)
            and any(pattern.search(line) for pattern in (MOTION, *DRAG_MOTION))
            for line in added
        ):
            moving.append(name)
    return moving


def drag_findings(
    root: Path, candidates: dict[str, list[tuple[int, str]]]
) -> list[str]:
    """Findings for the added lines that a drag mark picked, in UI source outside tests."""
    found: list[str] = []
    for name, all_lines in candidates.items():
        if name.startswith(UNOWNED) or is_test_path(PurePosixPath(name)):
            continue
        lines = [(n, t) for n, t in all_lines if not COMMENT_LINE.match(t)]
        path = root / name
        text = path.read_text(errors="replace") if path.is_file() else None
        found += _scroll_findings(name, lines, text)
        if text is None:
            continue
        found += _field_findings(name, {n for n, _ in lines}, text)
        if "KeyboardSensor" not in text:
            found += [
                f"{name}:{n}: {KEYBOARD_STEP}" for n, t in lines if "useSensors(" in t
            ]
        if name.endswith(WEB_SUFFIXES):
            moves = [
                n
                for n, t in lines
                if MOVE_HANDLER.search(t) and "removeEventListener" not in t
            ]
            if moves and _web_drag(text) and not _has_web_library(root, name):
                found += [f"{name}:{n}: {WEB_STEP}" for n in moves]
        elif name.endswith(".dart"):
            drags = [n for n, t in lines if FLUTTER_DRAG.search(t)]
            if (
                drags
                and _flutter_reorder(text)
                and not _has_flutter_package(root, name)
            ):
                found += [f"{name}:{n}: {FLUTTER_STEP}" for n in drags]
    return found
