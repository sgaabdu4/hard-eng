"""Ship's motion rule for added UI lines: which files add a drag, swipe or animation line, so that the PR needs an After video. Only the ship check loads it, so a Stop check of a drag edit does not build its patterns."""

import re
from collections.abc import Iterable
from itertools import pairwise
from pathlib import PurePosixPath

from plans import _is_test as is_test_path
from ui_drag import (
    DRAG_WORD,
    FLUTTER_DRAG,
    FLUTTER_ITEM,
    HOOK_ITEM,
    MOVE_HANDLER,
    WEB_ITEM,
    WEB_SUFFIXES,
)
from ui_rules import COMMENT_LINE
from ui_rules import STYLE_TOKEN_SUFFIXES as STYLE_SUFFIXES

UI_SOURCE = (*WEB_SUFFIXES, *STYLE_SUFFIXES, ".dart", ".swift")
TOUCH_MOVE = re.compile(r"(?i)touchmove")
SHORTHAND = re.compile(r"\banimation\s*:\s*([^;{}\n]+)")
ANIMATION_WORD = re.compile(r"[\w-]+")
SPINNER_NAMES = frozenset(("spin", "spinner", "loader", "loading", "pulse", "ping"))
SPINNER_FRAMES = frozenset(("spin", "spinner"))
LOADING_WORDS = frozenset(("spinner", "loader", "loading"))
MOTION = re.compile(
    r"@keyframes|(?<![\w-])(?:-webkit-)?animation\s*:\s*(?!none\b)(?:\$\{[^}\n]*\}|[^;{}\n])*?(?:(?<![\w.-])\d*\.?\d+m?s\b|\bvar\(\s*--)"
    r"|(?<![\w-])(?:-webkit-)?animation(?:-d|D)uration\s*:[^;{}\n]*\bvar\(\s*--"
    r"|\banimation-name\s*:\s*(?!none\b)[\w-]"
    r"|(?<![\w-])animate-(?!spin\b|pulse\b|ping\b|none\b)[a-z]"
    r"|\.animate\(|startViewTransition|view-transition-name|<motion\.|AnimatePresence|\buseSpring\("
    r"|\bonSwipe\w*|\buseSwipe\w*|\bSwipe(?:able|r)\b|\bswiper\b|\bAnimationController\(|\bAnimated[A-Z]\w*\(|\bHero\(|\bDismissible\(|\bPageView\b"
    r"|\bwithAnimation\b|\.animation\(|\bDragGesture\b|matchedGeometryEffect"
)
MOTION_LINES = (MOTION, WEB_ITEM, HOOK_ITEM)
FLUTTER_MOTION = (MOTION, FLUTTER_DRAG, FLUTTER_ITEM)


def _spinner(part: str) -> bool:
    words = set(ANIMATION_WORD.findall(part))
    return "infinite" in words and bool(words & SPINNER_NAMES)


def _animations(value: str) -> list[str]:
    """The animations of one `animation:` value, split at commas outside brackets, empty parts left out."""
    cuts, depth = [-1], 0
    for i, char in enumerate(value):
        depth += (char == "(") - (char == ")")
        if char == "," and depth == 0:
            cuts.append(i)
    cuts.append(len(value))
    parts = (value[a + 1 : b] for a, b in pairwise(cuts))
    return [part for part in parts if part.strip(" '\"`")]


def _without_spinners(line: str) -> str:
    """The line without the `@keyframes` of a loading spinner, or an `animation:` value whose every animation is a looping spinner."""
    before, mark, after = line.partition("@keyframes")
    name = after.split("{", 1)[0].strip()
    parts = set(name.split("-"))
    if mark and (
        name in SPINNER_FRAMES or (parts & SPINNER_FRAMES and parts & LOADING_WORDS)
    ):
        line = before + after.removeprefix(after.split("{", 1)[0])
    found = SHORTHAND.search(line)
    if found and all(map(_spinner, _animations(found[1]))):
        return line[: found.start()] + line[found.end() :]
    return line


def motion_files(changes: Iterable[tuple[str, str | None]]) -> list[str]:
    """The files whose patch adds a drag, swipe or animation line, tests and comments left out."""
    moving = []
    for name, patch in changes:
        if (
            patch is None
            or not name.endswith(UI_SOURCE)
            or is_test_path(PurePosixPath(name))
        ):
            continue
        added = [
            _without_spinners(line[1:])
            for line in patch.splitlines()
            if line.startswith("+")
            and not line.startswith("+++")
            and not COMMENT_LINE.match(line[1:])
        ]
        dragged = any(DRAG_WORD.search(line) for line in added)
        patterns = FLUTTER_MOTION if name.endswith(".dart") else MOTION_LINES
        if any(
            any(pattern.search(line) for pattern in patterns)
            or (
                (dragged or TOUCH_MOVE.search(line))
                and MOVE_HANDLER.search(line)
                and "removeEventListener" not in line
            )
            for line in added
        ):
            moving.append(name)
    return moving
