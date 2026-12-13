"""The early shell of a client-rendered web app: its HTML entry shows the static frame before the code runs (#1201 Rule 3), marked with `data-early-shell` until the app takes over, and the browser commands wait while the mark is on the page."""

import json
import re
from html.parser import HTMLParser
from pathlib import Path, PurePosixPath
from typing import override

EARLY_SHELL = "[data-early-shell]"
BLANK_ENTRY = (
    "HE-UI-SOURCE: this HTML entry shows nothing before the app's code runs, so each route without its "
    "own prerendered page is a blank screen until then; put the static frame (header, navigation, page "
    "title) in the body as a build-time shell, and mark it with `data-early-shell`, which the app removes "
    "when it takes over"
)
SERVER_OUTLET = re.compile(r"\s*(?:ssr-outlet|app-html)\s*")
FLUTTER_LOADER = re.compile(r"(?:^|/)flutter(?:_bootstrap)?\.js(?:$|\?)")
UNSHOWN = frozenset({"head", "title", "script", "style", "template", "noscript"})
DRAWN = frozenset(
    {
        "img",
        "svg",
        "canvas",
        "video",
        "picture",
        "input",
        "select",
        "textarea",
        "iframe",
        "object",
        "embed",
    }
)
VOID = frozenset(
    {
        "area",
        "base",
        "br",
        "col",
        "embed",
        "hr",
        "img",
        "input",
        "link",
        "meta",
        "source",
        "track",
        "wbr",
    }
)
SKIPPED_FOLDERS = frozenset(
    {"public", "dist", "build", "out", ".output", "node_modules"}
)
PRERENDER_TOOLS = frozenset(
    {
        "vite-ssg",
        "vite-react-ssg",
        "vite-prerender-plugin",
        "vike",
        "vite-plugin-ssr",
        "react-snap",
    }
)
WAIT_SCRIPT = """(async () => {
const stopBy = performance.now() + SETTLE_MS;
while (document.querySelector(MARK_JSON) && performance.now() < stopBy) await new Promise((done) => setTimeout(done, 50));
return document.querySelector(MARK_JSON) !== null;
})()"""


def prerendered(texts: dict[str, str], folder: PurePosixPath) -> bool:
    """Whether the package that owns this folder (its nearest `package.json`) depends on a known prerender tool."""
    for place in (folder, *folder.parents):
        if (text := texts.get(str(place / "package.json"))) is None:
            continue
        try:
            manifest = json.loads(text)
        except ValueError:
            return False
        names = {
            name
            for key in ("dependencies", "devDependencies")
            if isinstance(manifest, dict) and isinstance(manifest.get(key), dict)
            for name in manifest[key]
        }
        return bool(names & PRERENDER_TOOLS)
    return False


class Entry(HTMLParser):
    """What a page shows before its code runs: text or a drawn element outside the head, scripts, styles, templates and hidden markup, or a server outlet comment; and whether a script loads an app."""

    def __init__(self) -> None:
        super().__init__()
        self.app = self.shown = False
        self.body_line = 1
        self.open: list[tuple[str, bool]] = []

    def quiet(self) -> bool:
        return any(hidden for _, hidden in self.open)

    @override
    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        values = dict(attrs)
        if tag == "script":
            src = values.get("src") or ""
            self.app |= values.get("type") == "module" or bool(
                FLUTTER_LOADER.search(src)
            )
        if tag == "body":
            self.body_line = self.getpos()[0]
        hidden = (
            tag in UNSHOWN
            or "hidden" in values
            or (tag == "input" and (values.get("type") or "").lower() == "hidden")
        )
        if tag in DRAWN and not hidden and not self.quiet():
            self.shown = True
        if tag not in VOID:
            self.open.append((tag, hidden))

    @override
    def handle_endtag(self, tag: str) -> None:
        names = [name for name, _ in self.open]
        if tag in names:
            del self.open[len(names) - 1 - names[::-1].index(tag) :]

    @override
    def handle_data(self, data: str) -> None:
        self.shown |= bool(data.strip()) and not self.quiet()

    @override
    def handle_comment(self, data: str) -> None:
        self.shown |= bool(SERVER_OUTLET.fullmatch(data)) and not self.quiet()


def shell_findings(texts: dict[str, str]) -> list[str]:
    """One finding for each HTML entry of an app that shows nothing before its code runs (`Entry`); the caller passes no test files."""
    found: list[str] = []
    for name, text in texts.items():
        path = PurePosixPath(name)
        if path.suffix != ".html" or SKIPPED_FOLDERS & set(path.parts[:-1]):
            continue
        entry = Entry()
        entry.feed(text)
        entry.close()
        if entry.app and not entry.shown and not prerendered(texts, path.parent):
            found.append(f"{name}:{entry.body_line}: {BLANK_ENTRY}")
    return found


def wait_for_app(
    tool: str, folder: Path, session: str, width: int, wait: bool = True
) -> None:
    """Wait while the open page shows its early shell, at most the settle time, or with `wait` off only look; a page that still shows it keeps no image."""
    from browser import require, run_tool
    from ui_measure import LIMITS

    limit = LIMITS["settle_ms"] if wait else 0
    script = WAIT_SCRIPT.replace("SETTLE_MS", str(limit)).replace(
        "MARK_JSON", json.dumps(EARLY_SHELL)
    )
    reply = require(run_tool(tool, folder, session, "eval", "--stdin", text=script))
    if json.loads(reply):
        raise ValueError(
            f"the page still shows its early shell ({EARLY_SHELL}) at width {width} after the settle "
            "time: the app never took over, so no image was kept"
        )
