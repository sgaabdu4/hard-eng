"""HE-UI-SOURCE loading states: no Loading text on screen, a skeleton in each loading branch, and the static frame outside it."""

import json
import re
from pathlib import PurePosixPath

from ui_audit_rules import blanked, line_of
from ui_exempt import STRING

TEXT_STEP = (
    "show a skeleton shaped like the content that will arrive, with no Loading words"
)
SKELETON_STEP = (
    "show a skeleton shaped like the content (a skeleton library, a Skeleton part "
    "or placeholder shapes) in place of text, a spinner or nothing"
)
FRAME_STEP = (
    "render the header, navigation and title at once and put the skeleton "
    "only on the parts that wait for data"
)
NO_SKELETON = "a loading branch that shows no skeleton"
STRINGS = re.compile(STRING)
LOADING_TEXT = re.compile(r"^\s*Loading\b|\b[Ll]oading(?:\.\.\.|…|&hellip;)")
HIDDEN_VALUE = re.compile(
    r"(?:aria-[\w-]+|ariaLabel|semanticsLabel|semanticLabel)\s*[=:]\s*\{?\s*$"
)
MARKUP_TEXT = re.compile(r">([^<>{}]+)[<{]")
MARKUP_SUFFIXES = (".tsx", ".jsx", ".vue", ".svelte", ".html", ".astro")
SCRIPT_SUFFIXES = (".tsx", ".jsx", ".dart")
QUICK = re.compile(r"[Ll]oading|[Pp]ending|Suspense|#await|ConnectionState|Skeleton")
TEXT_QUICK = re.compile(r"[\"'`>]\s*Loading\b|[Ll]oading(?:\.\.\.|…|&hellip;)")
SKELETON_MARK = re.compile(r"[Ss]keleton|[Ss]himmer|animate-pulse")
TAG = re.compile(r"<([A-Za-z][\w.-]*)")
BUSY_WORD = re.compile(r"(?i)spin|progress|loader|loading")
CONDITION = re.compile(
    r"(?<![\w$.])(!\s*)?(?:[\w$]+\??\.)*[\w$]*(?:Loading|Pending|loading|pending)\b"
    r"(?!\s*\(|\s*[!=]==?\s*(?:null|undefined)\b)"
    r"|ConnectionState\.waiting|\bis\s+AsyncLoading\b"
)
STATE_COMPARE = re.compile(r"(!)?==?=?\s*[\"'](?:loading|pending)[\"']")
LOADING_WORD = re.compile(r"[Ll]oading|[Pp]ending|ConnectionState|AsyncLoading")
QUESTION = re.compile(r"(?<!\?)\?")
NOT_TERNARY = re.compile(r"[?.]|\s*[:),;=]")
IF_RETURN = re.compile(r"\bif\s*\(")
EARLY_RETURN = re.compile(r"\s*\{?\s*return\b")
MARKUP_RETURN = re.compile(r"\breturn\s*\(?\s*<")
FALLBACK = re.compile(r"<Suspense\b(?:[^>{]|\{[^{}]*\})*?\bfallback\s*=\s*\{")
DART_LOADING = re.compile(
    r"\bAsyncLoading\s*\(\s*\)\s*=>|\b(case)\s+AsyncLoading\s*\(\s*\)\s*:"
    r"|\bloading\s*:\s*\(\s*\)\s*=>"
)
DART_WIDGET = re.compile(r"(?:return\s+)?(?:const\s+)?[A-Z]")
NOTHING = frozenset(("null", "undefined", "false", "<></>"))
WEB_BUTTON = re.compile(r"<(button|(?:[A-Z][\w$.]*)?Button)\b")
DART_BUTTON = re.compile(r"\b(?:[A-Z]\w*)?Button(?:\.\w+)?\s*\(")
TAG_END = re.compile(r"(?:[^>{]|\{[^{}]*\})*?(/?)>")
BUTTON_REACH = 800
CONDITION_REACH = 400
VUE_BRANCH = re.compile(
    r"<([\w.-]+)\b[^>]*?\bv-(?:if|else-if|show)\s*=\s*\"([^\"]*)\"[^>]*?(/?)>"
)
VUE_FALLBACK = re.compile(r"<template\b[^>]*(?:#fallback|v-slot:fallback)[^>]*>")
SVELTE_AWAIT = re.compile(r"\{#await\b[^}]*\}")
SVELTE_IF = re.compile(r"\{#if\s+([^}]*)\}")
SVELTE_AWAIT_END = re.compile(r"\{[:/]")
SVELTE_IF_END = re.compile(r"\{:else|\{/if\}")
SVELTE_SHORT = re.compile(r"\s(?:then|catch)\b")
NOT_NEWLINE = re.compile(r"[^\n]")
AND = re.compile(r"&&")
NEXT_LOADING = re.compile(r"(?:^|/)app/(?:.*/)?loading\.(?:tsx|jsx|js)$")
NAME = re.compile(r"\b[A-Z][\w$]*")
WEB_FRAME = re.compile(r"<(?:header|nav|h1)\b")
DART_FRAME = re.compile(r"\b(?:Scaffold|AppBar|SliverAppBar|NavigationBar)\s*\(")
WEB_WRAPPER = re.compile(r"<([A-Z][\w$.]*Skeleton[\w$.]*)\b[^>]*?(?<!/)>")
DART_WRAPPER = re.compile(r"\bSkeletonizer\s*\(")
WEB_DEFINITION = re.compile(r"\b(?:function|class|const|let)\s+([A-Z][\w$]*)")
WEB_EXPORT = re.compile(
    r"\bexport\s+(?:default\s+)?(?:async\s+)?(?:function|class|const|let)\s+([A-Z][\w$]*)"
)
DART_DEFINITION = re.compile(r"\bclass\s+([A-Z]\w*)")
OPEN, CLOSE = "([{", ")]}"

Branch = tuple[int, str, str | None]


def expression_end(code: str, start: int, stops: str) -> int:
    depth = 0
    for at in range(start, len(code)):
        char = code[at]
        if char in OPEN:
            depth += 1
        elif char in CLOSE:
            if depth == 0:
                return at
            depth -= 1
        elif depth == 0 and char in stops:
            return at
    return len(code)


def condition_start(code: str, end: int) -> int:
    depth = 0
    for at in range(end - 1, max(end - CONDITION_REACH, 0) - 1, -1):
        char = code[at]
        if char in CLOSE:
            depth += 1
        elif char in OPEN:
            if depth == 0:
                return at + 1
            depth -= 1
        elif depth == 0 and code.startswith("return", at):
            return at + len("return")
        elif depth == 0 and (char in ";,?:" or code.startswith(("&&", "||"), at - 1)):
            return at + 1
    return max(end - CONDITION_REACH, 0)


def blank_string(text: str) -> str:
    if "\n" in text:
        return text[0] + NOT_NEWLINE.sub(" ", text[1:-1]) + text[-1]
    return text[0] + " " * (len(text) - 2) + text[-1]


def without_strings(code: str) -> str:
    return STRINGS.sub(lambda hit: blank_string(hit[0]), code)


def loading_condition(text: str) -> bool:
    hits = [*CONDITION.finditer(without_strings(text)), *STATE_COMPARE.finditer(text)]
    return bool(hits) and not any(hit[1] for hit in hits)


def shown_part(body: str, dart: bool) -> bool:
    """A widget or markup, or nothing at all: each is what the screen shows while it waits."""
    text = body.strip().lstrip("(").strip()
    if dart:
        return bool(DART_WIDGET.match(text))
    return text.startswith("<") or text in NOTHING


def button_at(text: str, dart: bool) -> bool:
    text = text.strip().lstrip("(").strip()
    return bool(
        (DART_BUTTON if dart else WEB_BUTTON).match(text.removeprefix("const "))
    )


def closing_tag(code: str, tag: str, start: int) -> int:
    depth = 1
    for hit in re.finditer(rf"<(/?){re.escape(tag)}\b[^>]*?(/?)>", code[start:]):
        if hit[1]:
            depth -= 1
            if depth == 0:
                return start + hit.end()
        elif not hit[2]:
            depth += 1
    return len(code)


def in_button(bare: str, start: int, dart: bool) -> bool:
    """A busy mark inside a button is the state of an action, not of content that loads."""
    reach = max(start - BUTTON_REACH, 0)
    if dart:
        return any(
            expression_end(bare, hit.end(), "") > start
            for hit in DART_BUTTON.finditer(bare, reach, start)
        )
    for hit in WEB_BUTTON.finditer(bare, reach, start):
        tag = TAG_END.match(bare, hit.end())
        if tag is None:
            continue
        end = tag.end() if tag[1] else closing_tag(bare, hit[1], tag.end())
        if end > start:
            return True
    return False


def ternary_branches(bare: str, code: str, dart: bool) -> list[Branch]:
    found: list[Branch] = []
    for at in (hit.start() for hit in QUESTION.finditer(bare)):
        if NOT_TERNARY.match(bare, at + 1) or not LOADING_WORD.search(
            code, max(at - CONDITION_REACH, 0), at
        ):
            continue
        start = condition_start(bare, at)
        if not loading_condition(code[start:at]):
            continue
        colon = expression_end(bare, at + 1, ":;,")
        body = code[at + 1 : colon]
        other = bare[colon + 1 : expression_end(bare, colon + 1, ":;,")]
        if (
            shown_part(body, dart)
            and shown_part(other, dart)
            and other.strip() not in NOTHING
            and not button_at(other, dart)
            and not in_button(bare, start, dart)
        ):
            found.append((start, body, None))
    return found


def jsx_branches(bare: str, code: str) -> list[Branch]:
    found: list[Branch] = []
    for hit in AND.finditer(bare):
        start = condition_start(bare, hit.start())
        if not loading_condition(code[start : hit.start()]):
            continue
        body = code[hit.end() : expression_end(bare, hit.end(), ";,")]
        if body.strip().lstrip("(").strip().startswith("<") and not in_button(
            bare, start, False
        ):
            found.append((start, body, None))
    found.extend(
        (hit.start(), code[hit.end() : expression_end(bare, hit.end(), "")], None)
        for hit in FALLBACK.finditer(bare)
    )
    return found


def early_returns(bare: str, code: str, dart: bool) -> list[Branch]:
    """Each `if (loading) return <part>;` with the rest of its function, where the static frame would render."""
    found: list[Branch] = []
    for hit in IF_RETURN.finditer(bare):
        if not LOADING_WORD.search(code, hit.end(), hit.end() + CONDITION_REACH):
            continue
        close = expression_end(bare, hit.end(), "")
        returned = EARLY_RETURN.match(bare, close + 1)
        if returned is None or not loading_condition(code[hit.end() : close]):
            continue
        body_end = expression_end(bare, returned.end(), ";")
        body = code[returned.end() : body_end]
        if not shown_part(body, dart):
            continue
        block_end = expression_end(bare, body_end, "")
        if returned[0].strip().startswith("{"):
            block_end = expression_end(bare, block_end + 1, "")
        rest = code[body_end:block_end]
        if body.strip() not in NOTHING or MARKUP_RETURN.search(rest):
            found.append((hit.start(), body, rest))
    return found


def script_branches(name: str, code: str, bare: str) -> list[Branch]:
    dart = name.endswith(".dart")
    found = ternary_branches(bare, code, dart) + early_returns(bare, code, dart)
    if dart:
        for hit in DART_LOADING.finditer(bare):
            end = expression_end(bare, hit.end(), ";" if hit[1] else ",;")
            body = code[hit.end() : end]
            if shown_part(body, dart) and not in_button(bare, hit.start(), dart):
                found.append((hit.start(), body, None))
    else:
        found += jsx_branches(bare, code)
    if NEXT_LOADING.search(name):
        start = max(bare.find("export default"), 0)
        found.append((start, code[start:], None))
    return found


def markup_branches(name: str, code: str) -> list[Branch]:
    found: list[Branch] = []
    if name.endswith(".vue"):
        for hit in VUE_BRANCH.finditer(code):
            if loading_condition(hit[2]):
                end = hit.end() if hit[3] else closing_tag(code, hit[1], hit.end())
                found.append((hit.start(), code[hit.start() : end], None))
        found.extend(
            (
                hit.start(),
                code[hit.end() : closing_tag(code, "template", hit.end())],
                None,
            )
            for hit in VUE_FALLBACK.finditer(code)
        )
    if name.endswith(".svelte"):
        blocks = [(hit, SVELTE_AWAIT_END) for hit in SVELTE_AWAIT.finditer(code)] + [
            (hit, SVELTE_IF_END)
            for hit in SVELTE_IF.finditer(code)
            if loading_condition(hit[1])
        ]
        for hit, ending in blocks:
            pending = "" if SVELTE_SHORT.search(hit[0]) else None
            stop = ending.search(code, hit.end())
            body = code[hit.end() : stop.start() if stop else len(code)]
            found.append((hit.start(), body if pending is None else pending, None))
    return found


def text_findings(name: str, code: str) -> list[str]:
    lines: dict[int, str] = {}
    for hit in STRINGS.finditer(code):
        line_start = code.rfind("\n", 0, hit.start()) + 1
        if LOADING_TEXT.search(hit[0][1:-1]) and not HIDDEN_VALUE.search(
            code, line_start, hit.start()
        ):
            lines.setdefault(line_of(code, hit.start()), hit[0][1:-1].strip())
    if name.endswith(MARKUP_SUFFIXES):
        for hit in MARKUP_TEXT.finditer(code):
            if LOADING_TEXT.search(hit[1]):
                shown = hit[1].lstrip()
                lines.setdefault(line_of(code, hit.end(1) - len(shown)), shown.strip())
    return [
        f"{name}:{line}: Loading text ({shown[:60]}) on screen; {TEXT_STEP}"
        for line, shown in sorted(lines.items())
    ]


def arb_findings(name: str, text: str) -> list[str]:
    try:
        values = json.loads(text)
    except ValueError:
        return []
    return [
        f"{name}:{line_of(text, max(text.find(json.dumps(key)), 0))}: "
        f"Loading text ({value[:60]}) on screen; {TEXT_STEP}"
        for key, value in (values.items() if isinstance(values, dict) else [])
        if not key.startswith("@")
        and isinstance(value, str)
        and LOADING_TEXT.search(value)
    ]


def placeholder_shapes(body: str) -> bool:
    """Plain markup tags with no text and no busy mark draw the shapes of the content that will arrive."""
    tags = TAG.findall(body)
    return (
        bool(tags)
        and all(tag[0].islower() for tag in tags)
        and not any(text.strip() for text in MARKUP_TEXT.findall(body))
        and not BUSY_WORD.search(body)
    )


def definitions(name: str, text: str, every: bool) -> list[tuple[int, str]]:
    if name.endswith((".vue", ".svelte")):
        return [(0, PurePosixPath(name).stem)]
    if name.endswith(".dart"):
        pattern = DART_DEFINITION
    else:
        pattern = WEB_DEFINITION if every else WEB_EXPORT
    return [(hit.start(), hit[1]) for hit in pattern.finditer(text)]


class Parts:
    """The UI parts each file defines, so a branch can follow a part to its own text."""

    def __init__(self, texts: dict[str, str], names: list[str]) -> None:
        self.texts = texts
        self.bare_text: dict[str, str] = {}
        self.owner: dict[str, str] = {}
        for name in names:
            for _, part in definitions(name, texts[name], every=False):
                self.owner.setdefault(part, name)

    def bare(self, name: str) -> str:
        if name not in self.bare_text:
            self.bare_text[name] = without_strings(self.texts[name])
        return self.bare_text[name]

    def part_text(self, name: str, part: str) -> str:
        """From the part's definition to the next definition in its file."""
        text = self.texts[name]
        starts = definitions(name, text, every=True)
        for index, (start, defined) in enumerate(starts):
            if defined == part:
                end = starts[index + 1][0] if index + 1 < len(starts) else len(text)
                return text[start:end]
        return ""

    def skeleton(self, body: str, name: str, depth: int = 2) -> bool:
        """A skeleton mark in the branch, or in a part it shows, followed two parts deep."""
        if SKELETON_MARK.search(body) or placeholder_shapes(body):
            return True
        if not depth:
            return False
        local = {part for _, part in definitions(name, self.texts[name], every=True)}
        for part in set(NAME.findall(without_strings(body))):
            owner = name if part in local else self.owner.get(part)
            if owner and self.skeleton(self.part_text(owner, part), owner, depth - 1):
                return True
        return False


def frame_findings(name: str, code: str, bare: str) -> list[str]:
    if name.endswith(".dart"):
        wrapped = [
            hit.start()
            for hit in DART_WRAPPER.finditer(bare)
            if DART_FRAME.search(bare[hit.end() : expression_end(bare, hit.end(), "")])
        ]
    else:
        wrapped = [
            hit.start()
            for hit in WEB_WRAPPER.finditer(code)
            if WEB_FRAME.search(code[hit.end() : closing_tag(code, hit[1], hit.end())])
        ]
    return [
        f"{name}:{line_of(code, at)}: a skeleton that wraps the static frame; {FRAME_STEP}"
        for at in wrapped
    ]


def file_findings(name: str, parts: Parts) -> list[str]:
    code = parts.texts[name]
    if not QUICK.search(code):
        return []
    found = text_findings(name, blanked(code)) if TEXT_QUICK.search(code) else []
    if name.endswith(SCRIPT_SUFFIXES):
        branches = script_branches(name, code, parts.bare(name))
    else:
        branches = markup_branches(name, code)
    frame = DART_FRAME if name.endswith(".dart") else WEB_FRAME
    for start, body, rest in branches:
        line = line_of(code, start)
        if not parts.skeleton(body, name):
            found.append(f"{name}:{line}: {NO_SKELETON}; {SKELETON_STEP}")
        if rest is not None and frame.search(rest) and not frame.search(body):
            found.append(
                f"{name}:{line}: a loading branch that hides the static frame; {FRAME_STEP}"
            )
    return found + frame_findings(name, code, parts.bare(name))


def loading_findings(
    texts: dict[str, str], judged: list[str], ui_paths: list[str]
) -> list[str]:
    from ui_whole import inside

    names = [name for name in judged if name.endswith((*MARKUP_SUFFIXES, ".dart"))]
    parts = Parts(texts, names)
    found = [item for name in names for item in file_findings(name, parts)]
    for name in sorted(texts):
        if name.endswith(".arb") and inside(name, ui_paths):
            found.extend(arb_findings(name, texts[name]))
    return found
