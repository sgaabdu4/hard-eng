"""The early shell of a client-rendered web app: its HTML entry shows the static frame before the code runs (#1201 Rule 3), marked with `data-early-shell` until the app takes over, and the browser commands wait while the mark is on the page."""

import json
import re
from pathlib import Path, PurePosixPath

EARLY_SHELL = "[data-early-shell]"
BLANK_ENTRY = (
    "HE-UI-SOURCE: this HTML entry shows nothing before the app's code runs, so each route without its "
    "own prerendered page is a blank screen until then; put the static frame (header, navigation, page "
    "title) in the body as a build-time shell, and mark it with `data-early-shell`, which the app removes "
    "when it takes over"
)
COMMENT = re.compile(r"<!--(?!\s*(?:ssr-outlet|app-html)\s*-->).*?-->", re.DOTALL)
APP_SCRIPT = re.compile(
    r"<script\b[^>]*\btype\s*=\s*[\"']?module\b|<script\b[^>]*\bsrc\s*=\s*[\"']?[^\"'>]*flutter(?:_bootstrap)?\.js",
    re.IGNORECASE,
)
BODY = re.compile(r"<body\b[^>]*>(.*?)(?:</body>|$)", re.IGNORECASE | re.DOTALL)
HIDDEN = re.compile(
    r"<(script|noscript|style|template)\b.*?</\1\s*>"
    r"|<([\w-]+)\b[^>]*\shidden(?=[\s=>/])[^>]*>.*?</\2\s*>"
    r"|<input\b[^>]*\btype\s*=\s*[\"']?hidden\b[^>]*>",
    re.IGNORECASE | re.DOTALL,
)
EMPTY_TAG = re.compile(r"<([\w-]+)\b[^>]*>\s*</\1\s*>", re.DOTALL)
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


def shell_findings(texts: dict[str, str]) -> list[str]:
    """One finding for each HTML entry of an app whose body, without scripts, styles, templates, comments and hidden markup, shows no text and no element but empty ones; a server outlet comment counts as content."""
    from plans import _is_test as is_test_path

    found: list[str] = []
    for name, text in texts.items():
        path = PurePosixPath(name)
        if (
            path.suffix != ".html"
            or SKIPPED_FOLDERS & set(path.parts[:-1])
            or is_test_path(path)
            or not APP_SCRIPT.search(COMMENT.sub("", text))
            or not (body := BODY.search(text))
        ):
            continue
        shown = HIDDEN.sub("", COMMENT.sub("", body[1]))
        while (smaller := EMPTY_TAG.sub("", shown)) != shown:
            shown = smaller
        if not shown.strip() and not prerendered(texts, path.parent):
            line = text.count("\n", 0, body.start()) + 1
            found.append(f"{name}:{line}: {BLANK_ENTRY}")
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
