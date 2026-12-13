"""The early shell of a client-rendered web app: its HTML entry shows the static frame before the code runs (#1201 Rule 3), marked with `data-early-shell` until the app takes over, and the browser commands wait while the mark is on the page."""

import json
import re
from html import unescape
from pathlib import Path, PurePosixPath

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


TOKEN = re.compile(
    r"<!--(?P<comment>.*?)-->"
    r"|<[!?][^>]*>"
    r"|<(?P<raw>script|style)\b(?P<raw_attrs>(?:\"[^\"]*\"|'[^']*'|[^'\">])*)>.*?(?:</(?P=raw)\s*>|\Z)"
    r"|<(?P<close>/)?(?P<tag>[A-Za-z][\w:-]*)(?P<attrs>(?:\"[^\"]*\"|'[^']*'|[^'\">])*)>"
    r"|(?P<text>[^<]+)",
    re.DOTALL | re.IGNORECASE,
)
ATTRIBUTE = re.compile(
    r"""([^\s="'/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?"""
)


def attributes(text: str) -> dict[str, str]:
    return {
        name.lower(): unescape(double or single or bare)
        for name, double, single, bare in ATTRIBUTE.findall(text)
    }


def entry_facts(text: str) -> tuple[bool, bool, int]:
    """What a page shows before its code runs: text or a drawn element outside the head, scripts, styles, templates and hidden markup, or a server outlet comment; whether a script loads an app; and the line of its body tag."""
    app = shown = False
    body_line = 1
    open_tags: list[tuple[str, bool]] = []
    for token in TOKEN.finditer(text):
        quiet = any(hidden for _, hidden in open_tags)
        if (raw := token["raw"]) is not None:
            values = attributes(token["raw_attrs"])
            app |= raw.lower() == "script" and (
                values.get("type") == "module"
                or bool(FLUTTER_LOADER.search(values.get("src", "")))
            )
        elif token["comment"] is not None:
            shown |= bool(SERVER_OUTLET.fullmatch(token["comment"])) and not quiet
        elif token["text"] is not None:
            shown |= bool(unescape(token["text"]).strip()) and not quiet
        elif token["tag"] is None:
            continue
        elif token["close"]:
            names = [name for name, _ in open_tags]
            if (tag := token["tag"].lower()) in names:
                del open_tags[len(names) - 1 - names[::-1].index(tag) :]
        else:
            tag, attrs = token["tag"].lower(), token["attrs"]
            values = attributes(attrs)
            if tag == "body":
                body_line = text.count("\n", 0, token.start()) + 1
            hidden = (
                tag in UNSHOWN
                or "hidden" in values
                or (tag == "input" and values.get("type", "").lower() == "hidden")
            )
            shown |= tag in DRAWN and not hidden and not quiet
            if tag not in VOID and not attrs.rstrip().endswith("/"):
                open_tags.append((tag, hidden))
    return app, shown, body_line


def shell_findings(texts: dict[str, str]) -> list[str]:
    """One finding for each HTML entry of an app that shows nothing before its code runs (`entry_facts`); the caller passes no test files."""
    found: list[str] = []
    for name, text in texts.items():
        path = PurePosixPath(name)
        if path.suffix != ".html" or SKIPPED_FOLDERS & set(path.parts[:-1]):
            continue
        app, shown, body_line = entry_facts(text)
        if app and not shown and not prerendered(texts, path.parent):
            found.append(f"{name}:{body_line}: {BLANK_ENTRY}")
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
