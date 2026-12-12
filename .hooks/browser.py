"""One browser command for agents: plain steps, sign-in per role and full-page captures."""

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import uuid
from collections.abc import Callable
from pathlib import Path
from typing import cast

from gate_config import GateConfig, parse_config

TOOL = "agent-browser"
INIT_SCRIPTS = "AGENT_BROWSER_INIT_SCRIPTS"
RELAUNCH = re.compile(r"init-scripts: (?!default )\S.*relaunched browser")
IDLE_LIMIT = "AGENT_BROWSER_IDLE_TIMEOUT_MS"
EXECUTABLE = "AGENT_BROWSER_EXECUTABLE_PATH"
ABORTED = ". The headless shell opens no PDF or other download, so that page has nothing to show; no image was kept."
IDLE_MS = "300000"
MAX_SESSIONS = 4
ROLE_NAME = re.compile(r"[A-Za-z0-9_-]+")
USAGE = (
    "browser --session S <agent-browser step>: run one step from .hard-eng/browser. "
    "browser capture <url> --session S [--state FILE] [--ring SELECTOR] [--name NAME]: "
    "whole-page images at the standard widths with red boxes and hidden emails and phones, "
    "and a measured record for each image; one line for each page, and exit 1 when a page has findings. "
    "browser capture --states FILE|--again RECORD --session S [--state FILE] [--ring SELECTOR]: each page of a JSON "
    'states file ([{name, url, steps}], steps only ["click", SELECTOR] or ["wait", SELECTOR or ms]), '
    "or the page that a capture record's replay names. "
    "browser measure --session S --name NAME [--ring SELECTOR]: the same for the open "
    "session's page at its current width. "
    "browser drag --session S --name NAME --item SELECTOR --to SELECTOR [--handle SELECTOR]: "
    "drag the item, by its handle when given, to the on-screen target with real mouse steps "
    "and judge every frame against the Drag row of ux.md. "
    "browser signin <role> --session S: save a session file for a role of hard-eng.gates.json. "
    "Every step needs its own --session; close --all is refused."
)
TIMEOUT = 600
STEP_TIMEOUT = 300
REFRESH_SECONDS = 24 * 60 * 60
WIDTHS = (390, 768, 1280)
PORTS = {"http": 80, "https": 443}
NO_REPLY = "the command reached the daemon but no response came back"
READABLE_KINDS = frozenset({"text/html", "application/xhtml+xml", "text/plain"})
SHARED = (
    "Each agent keeps its own browser session: pass --session NAME, and never "
    "`close --all`, because parallel agents share the tool."
)
USERNS_LIMIT = Path("/proc/sys/kernel/apparmor_restrict_unprivileged_userns")
NO_SANDBOX = re.compile(r"(?:^|[\s,])--no-sandbox(?=$|[\s,=])")
MAX_NOTED_STEPS = 8

EMAIL = r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+"
HIDE_JS = r"""const phone = /(?<!\d)(?:\+\d{1,3}[\s.-]?)?(?:\(\d{2,5}\)|\d{2,5})[\s.-]?\d{3,5}(?:[\s.-]?\d{3,5})?(?!\d)/g;
const hide = (text) => text
  .replace(/EMAIL/g, "[hidden]")
  .replace(phone, (found) => (found.replace(/\D/g, "").length >= 9 ? "[hidden]" : found));
""".replace("EMAIL", EMAIL)
CANDIDATES_JS = r"""const CONTROLS = "a[href],button,input,select,textarea,summary,label,[role=button],[role=link],[role=tab],[tabindex]:not([tabindex='-1'])";
const foldCandidates = () => {
const shown = (e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) && e.getBoundingClientRect().width > 0;
const ownText = (e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
const out = [];
for (const toggle of document.querySelectorAll("[aria-expanded]")) {
  if (out.length >= 12) break;
  if (!shown(toggle) || toggle.matches("[aria-haspopup]:not([aria-haspopup=false]),[role=combobox]") || toggle.closest("tr,[role=row],[role=treeitem],[role=gridcell],[role=option]")) continue;
  const box = toggle.getBoundingClientRect();
  const beside = (t) => { const r = t.getBoundingClientRect(); return r.top < box.bottom && r.bottom > box.top; };
  let title = null, row = toggle.parentElement;
  for (let n = 0; row && row !== document.body && n < 3; row = row.parentElement, n++) {
    if (row.getBoundingClientRect().height > 120) break;
    title = [...row.querySelectorAll("*")].find((t) => !toggle.contains(t) && !t.closest(CONTROLS) && shown(t) && ownText(t) && beside(t)) || null;
    if (title) break;
  }
  if (!title) continue;
  const named = (toggle.getAttribute("aria-controls") || "").split(/\s+/).filter(Boolean)[0];
  const region = named ? document.getElementById(named) : row.nextElementSibling;
  if (region && !region.contains(row) && !region.matches("nav,[role=navigation],dialog,[role=dialog],[role=menu],[role=listbox],[popover]") && !/^(absolute|fixed)$/.test(getComputedStyle(region).position)) out.push({ toggle, title, region });
}
return out;
};
"""
PAGE_SCRIPT = (
    "(async () => {\n"
    + HIDE_JS
    + CANDIDATES_JS
    + """const hideText = (node) => {
  if (node.parentElement?.closest("script,style,noscript")) return;
  const text = hide(node.nodeValue);
  if (text !== node.nodeValue) node.nodeValue = text;
};
const away = (frame) => { if (frame.matches("[sandbox]:not([sandbox~=allow-same-origin])")) return true; const src = frame.getAttribute("src");
  try { const url = new URL(src, frame.baseURI); return !!src && !frame.hasAttribute("srcdoc") && !/^(about|javascript):$/.test(url.protocol) && url.origin !== frame.ownerDocument.defaultView.location.origin; } catch (error) { return false; } };
const replaceFrame = (frame, opaque = false) => {
  if (!frame.isConnected) return;
  const box = frame.getBoundingClientRect(), style = getComputedStyle(frame);
  const holder = frame.ownerDocument.createElement("div");
  for (const name of ["id", "class", "style", "hidden"]) {
    const value = frame.getAttribute(name);
    if (value !== null) holder.setAttribute(name, value);
  }
  holder.setAttribute("data-hard-eng-frame", opaque || (frame.matches("iframe,frame") && away(frame)) ? "opaque" : "");
  holder.append(Object.assign(frame.ownerDocument.createElement("span"), { textContent: "[frame hidden]" }));
  Object.assign(holder.style, {
    boxSizing: "border-box", overflow: "hidden", background: "#888", color: "#fff", font: "12px sans-serif",
  });
  Object.assign(holder.style, frame.getClientRects().length ? { width: box.width + "px", height: box.height + "px" } : { width: style.width, height: style.height });
  if (style.display === "inline") holder.style.display = "inline-block";
  frame.replaceWith(holder);
};
const observer = new MutationObserver((changes) => {
  for (const change of changes) {
    if (change.type === "characterData") hideText(change.target);
    else if (change.type === "attributes" && change.target.matches("iframe,frame")) replaceFrame(change.target);
    else change.addedNodes.forEach(hideAll);
  }
});
const watch = (root) => {
  hideAll(root);
  observer.observe(root, {
    subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ["src", "srcdoc"],
  });
};
const wrap = (view) => {
  const attach = view.Element.prototype.attachShadow;
  if (attach.hardEngWrapped) return;
  const wrapped = function (init) {
    const root = attach.call(this, init);
    watch(root);
    return root;
  };
  wrapped.hardEngWrapped = true;
  view.Element.prototype.attachShadow = wrapped;
};
wrap(window);
const watchFrame = (frame) => {
  let inner = null;
  try { inner = frame.contentDocument; } catch (error) { inner = null; }
  if (!inner?.body || !READABLE.includes(inner.contentType) || (inner.URL === "about:blank" && frame.getAttribute("src"))) return replaceFrame(frame, !inner);
  frame.dataset.hardEngRead = "";
  wrap(inner.defaultView);
  if (!frame.hardEngWatched) {
    frame.hardEngWatched = true;
    frame.addEventListener("load", () => watchFrame(frame));
  }
  watch(inner.body);
};
const hideAll = (root) => {
  if (root.nodeType === Node.TEXT_NODE) return hideText(root);
  if (root.nodeType !== Node.ELEMENT_NODE && root.nodeType !== Node.DOCUMENT_FRAGMENT_NODE) return;
  const walker = (root.ownerDocument || document).createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) hideText(node);
  for (const element of [root, ...root.querySelectorAll("*")]) {
    if (element.matches?.("input,textarea") && element.type !== "password") element.value = hide(element.value);
    if (element.shadowRoot) watch(element.shadowRoot);
    if (element.matches?.("iframe,frame")) watchFrame(element);
    else if (element.matches?.("object,embed")) replaceFrame(element);
  }
};
watch(document.body);
window.hardEngMasked = true;
const pageHeight = document.documentElement.scrollHeight;
const fixed = [...document.body.querySelectorAll("*")].flatMap((element) => {
  const style = getComputedStyle(element);
  const box = element.getBoundingClientRect();
  const inside = box.left >= -1 && box.top >= -1 && box.right <= innerWidth + 1 && box.bottom <= innerHeight + 1;
  return style.position === "fixed" && box.width && box.height && inside ? [{ element, style, box }] : [];
});
window.hardEngMoved = fixed.map(({ element }) => [element, element.hasAttribute("style") ? element.style.cssText : null]);
for (const { element, style, box } of fixed) {
  const atBottom = style.top === "auto" || box.top + box.height / 2 > innerHeight / 2;
  Object.assign(element.style, {
    top: "0px", left: "0px", bottom: "auto", right: "auto",
    width: box.width + "px", height: box.height + "px", boxSizing: "border-box",
  });
  const now = element.getBoundingClientRect();
  element.style.top = (atBottom ? pageHeight - innerHeight : 0) + box.top - now.top - scrollY + "px";
  element.style.left = box.left - now.left + "px";
}
document.querySelectorAll("[data-he-ring]").forEach((ring) => ring.remove());
const missing = [];
const boxes = [];
for (const selector of RINGS) {
  let found = [];
  try { found = [...document.querySelectorAll(selector)]; } catch (error) { found = []; }
  const shown = found.filter((element) => {
    const box = element.getBoundingClientRect();
    return box.width > 0 && box.height > 0;
  });
  if (!shown.length) missing.push(selector);
  for (const element of shown) {
    const box = element.getBoundingClientRect();
    boxes.push({
      x: Math.round(box.left + scrollX),
      y: Math.round(box.top + scrollY),
      w: Math.round(box.width),
      h: Math.round(box.height),
    });
    const ring = document.createElement("div");
    ring.dataset.heRing = "";
    Object.assign(ring.style, {
      position: "absolute", left: box.left + scrollX + "px", top: box.top + scrollY + "px",
      width: box.width + "px", height: box.height + "px", boxSizing: "border-box",
      border: "3px solid red", pointerEvents: "none", zIndex: "2147483647",
    });
    document.documentElement.appendChild(ring);
  }
}
return JSON.stringify({ missing, boxes, folds: foldCandidates().length > 0 });
})()""".replace("READABLE", json.dumps(sorted(READABLE_KINDS)))
)


FRAME_CHECK = """(() => {
const unread = (root) => [...root.querySelectorAll("*")].reduce((count, element) => {
  if (element.matches("object,embed")) return count + 1;
  if (element.shadowRoot) count += unread(element.shadowRoot);
  if (!element.matches("iframe,frame")) return count;
  if (!("hardEngRead" in element.dataset)) return count + 1;
  try {
    const inner = element.contentDocument;
    return READABLE.includes(inner.contentType) ? count + unread(inner) : count + 1;
  } catch (error) { return count + 1; }
}, 0);
return unread(document);
})()""".replace("READABLE", json.dumps(sorted(READABLE_KINDS)))


DOCUMENT_STATE = "[document.contentType, window.hardEngMasked === true]"
RESTORE_MOVED = "window.hardEngMoved.splice(0).forEach(([element, style]) => style === null ? element.removeAttribute('style') : (element.style.cssText = style));"
AFTER_CAPTURE = (
    RESTORE_MOVED
    + "JSON.stringify([location.pathname + location.search + location.hash, innerHeight, performance.timeOrigin])"
)


def browser_roles(config: GateConfig) -> dict[str, dict[str, str]]:
    """Each `browser.roles` entry: a login page and the names of the variables that hold its sign-in."""
    section = config.get("browser", {})
    roles = section.get("roles", {}) if isinstance(section, dict) else None
    if not isinstance(roles, dict):
        raise TypeError("browser must be an object whose roles is an object")
    required = {"url", "username_env", "password_env"}
    for name, role in roles.items():
        if (
            not ROLE_NAME.fullmatch(name)
            or not isinstance(role, dict)
            or not required <= role.keys() <= required | {"env_file"}
            or not all(isinstance(value, str) and value for value in role.values())
        ):
            raise TypeError(
                f"browser.roles.{name} needs url, username_env and password_env as text, "
                "and may have env_file; the role name uses letters, digits, - and _"
            )
    return cast(dict[str, dict[str, str]], roles)


def output_folder(root: Path) -> Path:
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def ensure_tool() -> str:
    """Install agent-browser and the pinned headless shell when missing, else reuse them offline; look for a newer agent-browser once a day, and remove old browser copies after an install."""
    import fcntl
    from contextlib import redirect_stdout

    from browser_engine import agent_browser, install_shell, remove_old_browsers
    from tool_setup import package_spec, provision_batch, shared_tool_folder

    stamp = shared_tool_folder() / "browser-refreshed"
    stamp.parent.mkdir(parents=True, exist_ok=True)
    lock = (stamp.parent / "browser-install.lock").open("a")
    with lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        with redirect_stdout(sys.stderr):
            due = (
                not stamp.exists()
                or time.time() - stamp.stat().st_mtime > REFRESH_SECONDS
            )
            batch = [package_spec(TOOL)]
            try:
                provision_batch(batch, TIMEOUT, offline=not due)
            except (subprocess.SubprocessError, OSError, ValueError):
                if not due:
                    raise
                provision_batch(batch, TIMEOUT, offline=True)
                due = False
            tool = agent_browser()
            if tool is None:
                raise ValueError(f"{TOOL} is not on PATH after its install")
            if install_shell(TIMEOUT) or due:
                remove_old_browsers(tool, stamp.parent)
            if due:
                stamp.touch()
    return tool


def sandbox_refusal(steps: list[str]) -> str | None:
    if any(
        NO_SANDBOX.search(text)
        for text in [*steps, os.environ.get("AGENT_BROWSER_ARGS", "")]
    ):
        return (
            "browser: --no-sandbox is refused, because it lets a page reach this "
            "machine and the signed-in session files."
        )
    if USERNS_LIMIT.is_file() and USERNS_LIMIT.read_text().strip() == "1":
        from browser_engine import profile_current, root_step

        if not profile_current():
            return (
                "browser: this Linux limits user namespaces through AppArmor, so Chrome "
                "cannot start its sandbox. Never pass --no-sandbox. Ask the user to run "
                f"once, as root:\n{root_step()}"
            )
    return None


def refusal(steps: list[str]) -> str | None:
    if not any(step == "--session" or step.startswith("--session=") for step in steps):
        return "browser: pass --session NAME. " + SHARED
    if "close" in steps and "--all" in steps:
        return "browser: `close --all` would end other agents' browsers. " + SHARED
    return None


def hold_script_file() -> str | None:
    """The file of the script that makes every request of a page wait the same time; it sits in the shared tool folder, named by its text, so no checkout changes."""
    from tool_setup import shared_tool_folder
    from ui_requests import hold_script

    text = hold_script()
    path = (
        shared_tool_folder()
        / f"request-hold-{hashlib.sha256(text.encode()).hexdigest()[:12]}.js"
    )
    if not path.is_file():
        path.parent.mkdir(parents=True, exist_ok=True)
        partial = path.with_suffix(f".{uuid.uuid4().hex[:8]}.tmp")
        partial.write_text(text)
        partial.replace(path)
    return str(path)


def checkout_space(folder: Path, session: str = "") -> dict[str, str]:
    """Sessions live in the home folder; a namespace per checkout keeps worktrees apart, an idle session shuts itself down after a fixed time, every session runs the pinned headless shell, and each page starts with the same request delay, beside the init scripts that the user's environment and the session's route name."""
    from browser_engine import shell_path
    from browser_notes import route_scripts

    digest = hashlib.sha256(str(folder.resolve()).encode()).hexdigest()[:10]
    env = {
        **os.environ,
        "AGENT_BROWSER_NAMESPACE": "he-" + digest,
        IDLE_LIMIT: IDLE_MS,
        EXECUTABLE: str(shell_path()),
    }
    scripts = [
        env.get(INIT_SCRIPTS),
        *route_scripts(folder, session),
        hold_script_file(),
    ]
    env[INIT_SCRIPTS] = ",".join(dict.fromkeys(script for script in scripts if script))
    return env


def step_session(steps: list[str]) -> str:
    for index, step in enumerate(steps):
        if step == "--session":
            return steps[index + 1] if index + 1 < len(steps) else ""
        if step.startswith("--session="):
            return step.removeprefix("--session=")
    return ""


def limit_sessions(tool: str, folder: Path, session: str) -> None:
    """Refuse a session name that is not open yet when this checkout already holds the most it may, so a job that never closes cannot pile up browsers."""
    from browser_notes import SESSION_NAME, forget_session
    from process_group import run_in_group

    done = run_in_group(
        [tool, "session", "list", "--json"],
        cwd=folder,
        env=checkout_space(folder, session),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        errors="replace",
        timeout=STEP_TIMEOUT,
    )
    try:
        payload = json.loads(done.stdout)
        open_names = [
            str(name) for name in (payload.get("data") or payload)["sessions"]
        ]
    except (ValueError, KeyError, TypeError, AttributeError):
        return
    if session not in open_names and SESSION_NAME.fullmatch(session):
        forget_session(folder, session)
    if session in open_names or len(open_names) < MAX_SESSIONS:
        return
    closers = "; ".join(
        f"python3 .hooks/hard-eng.py browser --session {name} close"
        for name in open_names
    )
    raise ValueError(
        f"this checkout holds {len(open_names)} open browser sessions ({', '.join(open_names)}), "
        f"the most it may hold, and {session} is a new one. Close one first: {closers}"
    )


def run_tool(
    tool: str, folder: Path, session: str, *arguments: str, text: str | None = None
) -> subprocess.CompletedProcess[str]:
    from process_group import run_in_group

    space = checkout_space(folder, session)
    done = run_in_group(
        [tool, "--session", session, *arguments],
        cwd=folder,
        env=space,
        input=text,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        errors="replace",
        timeout=STEP_TIMEOUT,
    )
    if arguments[:1] == ("close",):
        closed(tool, folder, session, space)
    return done


def closed(tool: str, folder: Path, session: str, space: dict[str, str]) -> None:
    """A session that the tool no longer lists leaves no init scripts and no pointer note; the checkout's last one leaves no namespace folder."""
    from browser_engine import drop_namespace
    from browser_notes import SESSION_NAME, forget_session

    still_open = drop_namespace(tool, folder, space)
    known = still_open is not None and session not in still_open
    if known and SESSION_NAME.fullmatch(session):
        forget_session(folder, session)


def require(result: subprocess.CompletedProcess[str], secret: str = "") -> str:
    if result.returncode:
        message = (result.stderr or result.stdout).strip()
        download = ABORTED if "net::ERR_ABORTED" in message else ""
        raise ValueError(
            f"{TOOL} failed: {message.replace(secret, '***') if secret else message}{download}"
        )
    if RELAUNCH.search(result.stderr):
        raise ValueError(
            f"{TOOL} started the page again because the init scripts of this step differ from the steps before it, "
            "so the page state is gone and no image was kept. Close the session and open the page again "
            f"with `browser --session NAME open --init-script <file> <url>`: {result.stderr.strip()}"
        )
    return result.stdout


def unread_frames(tool: str, folder: Path, session: str, width: int) -> None:
    if json.loads(require(run_tool(tool, folder, session, "eval", FRAME_CHECK))):
        raise ValueError(
            f"a frame or embed that the capture could not read was on the page at width {width}, "
            "so it could show personal data; no image was kept"
        )


def require_readable_document(
    tool: str, folder: Path, session: str, masked: bool = False
) -> None:
    """Refuse a document that the page script cannot read and mask; the browser reports its kind. With `masked`, also refuse a document that is not the one the page script hid personal data in."""
    kind, hidden = json.loads(
        require(run_tool(tool, folder, session, "eval", DOCUMENT_STATE))
    )
    if kind not in READABLE_KINDS:
        raise ValueError(
            f"the document is {kind}, which capture cannot read to hide emails and phones, "
            "so no image was kept"
        )
    if masked and not hidden:
        raise ValueError(
            "the page changed to another document after its emails and phones were hidden, "
            "so no image was kept"
        )


def eval_flags(tool: str, folder: Path, session: str, script: str) -> list[bool]:
    """The list of true and false values that a script run in the open page returns."""
    reply = require(run_tool(tool, folder, session, "eval", "--stdin", text=script))
    return cast(list[bool], json.loads(json.loads(reply)))


def axe_on_screen(tool: str, folder: Path, session: str) -> list[dict[str, object]]:
    """The axe violations on elements the page shows: none inside a frame the page cannot read, none behind a modal and no contrast finding on decoration."""
    from ui_axe import AXE_TAGS, axe_findings
    from ui_measure import behind_script, decoration_script, readable_frames_script

    audit = require(
        run_tool(tool, folder, session, "a11y", "--tags", AXE_TAGS, "--json")
    )
    axe = axe_findings(audit)
    if framed := [item for item in axe if "frames" in item]:
        paths = [cast(list[str], item["frames"]) for item in framed]
        readable = eval_flags(tool, folder, session, readable_frames_script(paths))
        opaque = [item for item, flag in zip(framed, readable, strict=True) if not flag]
        axe = [
            {key: value for key, value in item.items() if key != "frames"}
            for item in axe
            if not any(item is gone for gone in opaque)
        ]
    if axe:
        gone = eval_flags(
            tool, folder, session, behind_script([str(item["at"]) for item in axe])
        )
        axe = [item for item, flag in zip(axe, gone, strict=True) if not flag]
    contrast = [item for item in axe if item["rule"] == "contrast"]
    if contrast:
        flags = eval_flags(
            tool,
            folder,
            session,
            decoration_script([str(item["at"]) for item in contrast]),
        )
        skipped = [item for item, flag in zip(contrast, flags, strict=True) if flag]
        axe = [item for item in axe if not any(item is gone for gone in skipped)]
    return axe


def measure_page(
    tool: str, folder: Path, session: str, scale: dict[str, list[float]]
) -> tuple[list[dict[str, object]], dict[str, object]]:
    """The faults and the measured values of the page as it is now: the page script and axe, before anything draws on it."""
    from browser_notes import session_actions
    from ui_measure import measure_script, same_element_script

    reply = require(
        run_tool(
            tool,
            folder,
            session,
            "eval",
            "--stdin",
            text=measure_script(session_actions(folder, session), scale),
        )
    )
    page = json.loads(json.loads(reply))
    measured = cast(dict[str, object], page["measured"])
    if page.get("missing"):
        raise ValueError(
            "the open page has no fixed request delay, because its session was opened outside this command; "
            f"close session {session} and open the page again with `browser --session {session} open <url>`"
        )
    axe = axe_on_screen(tool, folder, session)
    own = [item for item in page["found"] if item["rule"] == "contrast"]
    axe_contrast = [str(item["at"]) for item in axe if item["rule"] == "contrast"]
    if own and axe_contrast:
        same = eval_flags(
            tool,
            folder,
            session,
            same_element_script(axe_contrast, [str(item["path"]) for item in own]),
        )
        own = [item for item, flag in zip(own, same, strict=True) if not flag]
    others = [item for item in page["found"] if item["rule"] != "contrast"]
    return [
        *others,
        *axe,
        *({key: value for key, value in item.items() if key != "path"} for item in own),
    ], measured


def shoot_page(
    tool: str,
    root: Path,
    session: str,
    rings: list[str],
    name: str,
    width: int,
    settle_limit: bool = False,
    tap: bool = False,
    loading: tuple[bool, list[dict[str, object]]] | None = None,
    frames: list[dict[str, object]] | None = None,
) -> Path:
    """Measure the open page, hide personal data, draw rings and keep an image with its record; a capture adds the held page's blank flag and own findings, and the frame findings."""
    from browser_notes import pointer_held, session_actions
    from ui_measure import write_record

    folder = output_folder(root)
    require_readable_document(tool, folder, session)
    if not pointer_held(folder, session):
        require(run_tool(tool, folder, session, "mouse", "move", "-1", "-1"))
    from ui_scale import design_scale

    findings, measured = measure_page(tool, folder, session, design_scale(root))
    if loading is not None:
        from ui_load_frames import state_extra

        findings += state_extra("loading", *loading, findings)
    findings += frames or []
    script = PAGE_SCRIPT.replace("RINGS", json.dumps(rings))
    reply = require(run_tool(tool, folder, session, "eval", "--stdin", text=script))
    image = folder / f"{name}-{width}.png"
    try:
        page_result = json.loads(json.loads(reply))
        if missing := page_result["missing"]:
            raise ValueError(
                f"--ring {', '.join(missing)} matched no visible element at width {width}"
            )
        ring_boxes = cast(list[dict[str, int]], page_result["boxes"])
        unread_frames(tool, folder, session, width)
        require_readable_document(tool, folder, session, masked=True)
        require(run_tool(tool, folder, session, "screenshot", "--full", str(image)))
        unread_frames(tool, folder, session, width)
        require_readable_document(tool, folder, session, masked=True)
        route, viewport_height, loaded_at = json.loads(
            json.loads(require(run_tool(tool, folder, session, "eval", AFTER_CAPTURE)))
        )
        if tap and page_result.get("folds"):
            from ui_fold import fold_findings

            findings += fold_findings(tool, folder, session)
        steps = [
            verb
            for stamp, verb in session_actions(folder, session)
            if stamp > loaded_at
        ][-MAX_NOTED_STEPS:]
        write_record(
            root,
            image,
            width,
            findings,
            str(route),
            ring_boxes=ring_boxes,
            measured=measured,
            image_height=int.from_bytes(image.read_bytes()[20:24], "big"),
            viewport_height=int(viewport_height),
            steps=steps,
            settle_limit=settle_limit,
        )
    except ValueError:
        forget([image])
        run_tool(tool, folder, session, "eval", RESTORE_MOVED)
        raise
    except BaseException:
        forget([image])
        raise
    return image


def page_frame(tool: str, folder: Path, session: str) -> dict[str, object]:
    from ui_load_frames import frame_script

    reply = run_tool(tool, folder, session, "eval", "--stdin", text=frame_script())
    return json.loads(json.loads(require(reply)))


def frames_before_code(
    tool: str, root: Path, args: argparse.Namespace
) -> dict[int, dict[str, object]]:
    """The page at each width with every script request blocked, taken before any open that lets the browser keep a script file, since a kept file runs past the block."""
    from ui_load_frames import BLOCK_SCRIPTS

    folder = output_folder(root)
    state = ["--state", args.state] if args.state else []
    frames: dict[int, dict[str, object]] = {}
    for width in WIDTHS:
        first = width == WIDTHS[0]
        for arguments in (
            (*(state if first else []), "set", "viewport", str(width), "900"),
            *([BLOCK_SCRIPTS] if first else []),
            ("open", args.url),
            ("wait", "--load", "load"),
        ):
            require(run_tool(tool, folder, args.session, *arguments))
        frames[width] = page_frame(tool, folder, args.session)
        if frames[width]["ran"]:
            raise ValueError(
                f"a script file of the page ran at width {width} although the capture blocked "
                f"script requests, because the browser kept it from an earlier open; close session "
                f"{args.session} and capture again"
            )
    require(run_tool(tool, folder, args.session, "network", "unroute", "**"))
    return frames


def capture_page(
    tool: str,
    root: Path,
    args: argparse.Namespace,
    width: int,
    before: dict[str, object],
) -> tuple[Path, str, str]:
    """Open the page with its data requests held and measure it; then open it again and wait for its load event and a still layout, not for network idle: a payment, chat or analytics frame keeps a connection open. It returns the image, where the page landed and the held page's text."""
    import ui_load_frames as load
    from browser_notes import pointer_file

    folder = output_folder(root)
    step, measure = tool_steps(tool, root, args)
    step("set", "viewport", str(width), "900")
    held = load.state_open(step, args.url, ("eval", load.HOLD_ON), "hold")
    if held is None:
        raise ValueError(
            f"the capture could not hold the page's data requests at width {width}; "
            f"close session {args.session} and capture again"
        )
    loading = page_frame(tool, folder, args.session)
    held_found = measure()
    held_text = json.loads(step("eval", load.PAGE_TEXT))
    step("open", args.url)
    step("wait", "--load", "load")
    status, blank, landed, limited = load.settled_after_moves(step)
    if status >= 400:
        raise ValueError(
            f"the page answered HTTP {status} at width {width}, so no image was kept"
        )
    if blank:
        raise ValueError(
            f"the page is blank at width {width}: it shows no text and draws nothing, "
            "so no image was kept"
        )
    if args.state:
        refuse_sign_in_page(root, args, landed, width)
    if limited:
        print(
            f"browser: the page was still busy when the settle limit ended at width {width}; "
            "its record marks it",
            file=sys.stderr,
        )
    loaded = page_frame(tool, folder, args.session)
    frames = load.frame_findings(before, loading, loaded)
    pointer_file(folder, args.session).unlink(missing_ok=True)
    image = shoot_page(
        tool,
        root,
        args.session,
        args.ring,
        args.name,
        width,
        settle_limit=limited,
        tap=True,
        loading=(held[0], held_found),
        frames=frames,
    )
    return image, landed, held_text


def tool_steps(
    tool: str, root: Path, args: argparse.Namespace
) -> tuple[Callable[..., str], Callable[[], list[dict[str, object]]]]:
    """A step of the capture's session that fails on a tool error, and the measure of its open page."""
    from ui_scale import design_scale

    folder = output_folder(root)

    def step(*arguments: str, text: str | None = None) -> str:
        return require(run_tool(tool, folder, args.session, *arguments, text=text))

    def measure() -> list[dict[str, object]]:
        return measure_page(tool, folder, args.session, design_scale(root))[0]

    return step, measure


def refuse_sign_in_page(
    root: Path, args: argparse.Namespace, landed: str, width: int
) -> None:
    """With a saved sign-in, landing on its role's sign-in page means the sign-in no longer works; `signin` names the state file after its role, and only the origin and path are compared, since a redirect adds a query."""
    from urllib.parse import urlsplit

    role = Path(args.state).stem
    try:
        text = (root / "hard-eng.gates.json").read_text()
    except OSError:
        return
    login = (
        browser_roles(parse_config(text, require_impact_review=False))
        .get(role, {})
        .get("url")
    )

    def place(url: str) -> tuple[str, str, str]:
        parts = urlsplit(url)
        return parts.scheme, parts.netloc, parts.path.rstrip("/")

    if login and place(landed) == place(login) != place(args.url):
        raise ValueError(
            f"the page went to the {role} sign-in page {login} at width {width}: "
            f"the saved sign-in no longer works; run `hard-eng.py browser signin {role}` "
            "again, so no image was kept"
        )


def forget(images: list[Path]) -> None:
    for image in images:
        image.unlink(missing_ok=True)
        image.with_suffix(".json").unlink(missing_ok=True)


def refuse_dead_local_server(url: str) -> None:
    """After a failed capture, name the cause with one line when the page is on this machine and nothing answers at its address, since the local server ends with the command that started it."""
    from ipaddress import ip_address
    from socket import create_connection
    from urllib.parse import urlsplit

    parts = urlsplit(url)
    host = parts.hostname or ""
    if parts.scheme not in ("http", "https"):
        return
    try:
        local = ip_address(host).is_loopback
    except ValueError:
        local = host == "localhost"
    if not local:
        return
    try:
        create_connection((host, parts.port or PORTS[parts.scheme]), timeout=3).close()
    except OSError:
        raise ValueError(f"no server answers at {url}") from None


def capture_all(tool: str, root: Path, args: argparse.Namespace) -> list[Path]:
    from ui_load_frames import add_states, state_pages

    images: list[Path] = []
    try:
        if getattr(args, "steps", None):
            from browser_states import capture_stepped_page

            for width in WIDTHS:
                images.append(capture_stepped_page(tool, root, args, width))
            return images
        before = frames_before_code(tool, root, args)
        places: dict[int, tuple[Path, str, str]] = {}
        for width in WIDTHS:
            image, landed, held = capture_page(tool, root, args, width, before[width])
            images.append(image)
            places[width] = (image.with_suffix(".json"), landed, held)
        add_states(state_pages(*tool_steps(tool, root, args), args.url, places), places)
    except BaseException:
        forget(images)
        raise
    return images


def capture_widths(
    tool: str, root: Path, folder: Path, args: argparse.Namespace
) -> list[Path]:
    """Capture the page at each width; one error of the tool that says no reply came back closes the session and takes the whole page once more, since a capture with no click step only opens, waits and reads a page; a click step can send a form, so a page with a click step is not taken again."""
    try:
        return capture_all(tool, root, args)
    except ValueError as error:
        if NO_REPLY not in str(error) or any(
            step[:1] == ["click"] for step in args.steps
        ):
            raise
    print(
        f"browser: retried the capture of {args.url}: the tool gave no reply",
        file=sys.stderr,
    )
    run_tool(tool, folder, args.session, "close")
    return capture_all(tool, root, args)


def capture(root: Path, argv: list[str]) -> int:
    from browser_states import run_capture

    return run_capture(root, argv)


def measure(root: Path, argv: list[str]) -> int:
    """Measure and capture the open session's page at its current width, and leave the session open."""
    parser = argparse.ArgumentParser(prog="hard-eng.py browser measure")
    parser.add_argument("--session", required=True)
    parser.add_argument("--ring", action="append", default=[])
    parser.add_argument("--name", required=True)
    args = parser.parse_args(argv)
    tool, folder = ensure_tool(), output_folder(root)
    limit_sessions(tool, folder, args.session)
    from browser_states import page_line

    width = int(
        json.loads(require(run_tool(tool, folder, args.session, "eval", "innerWidth")))
    )
    image = shoot_page(tool, root, args.session, args.ring, args.name, width)
    print(image)
    line, found = page_line(args.name, [image])
    if found:
        print(line, file=sys.stderr)
    return 0


def drag(root: Path, argv: list[str]) -> int:
    """Drag one item of the open page to another with real mouse steps, and judge every frame of it."""
    from ui_drag_probe import READ_JS, drag_faults, log_script, path

    parser = argparse.ArgumentParser(prog="hard-eng.py browser drag")
    parser.add_argument("--session", required=True)
    parser.add_argument("--name", required=True)
    parser.add_argument("--item", required=True)
    parser.add_argument("--to", required=True)
    parser.add_argument("--handle")
    args = parser.parse_args(argv)
    tool, folder = ensure_tool(), output_folder(root)
    limit_sessions(tool, folder, args.session)
    session = args.session

    def step(*arguments: str) -> str:
        return require(run_tool(tool, folder, session, *arguments))

    script = log_script(args.item, args.to, args.handle)
    reply = json.loads(json.loads(step("eval", script)))
    if "missing" in reply:
        raise ValueError(f"no element on the open page matches {reply['missing']}")
    if "offscreen" in reply:
        raise ValueError(
            f"{reply['offscreen']} is off screen or at its edge, where auto-scroll "
            "moves the list; drag between items in the middle of the screen"
        )
    start = [str(round(value)) for value in reply["from"]]
    step("mouse", "move", *start)
    step("mouse", "down")
    for x, y in path(reply["from"], reply["to"]):
        step("mouse", "move", str(x), str(y))
    step("mouse", "up")
    step("wait", "800")
    log = json.loads(json.loads(step("eval", READ_JS)))
    faults = drag_faults(log)
    record = folder / f"{args.name}-drag.json"
    record.write_text(json.dumps({"faults": faults, "start": log["start"]}, indent=2))
    print(record)
    for fault in faults:
        print(f"drag: {fault}", file=sys.stderr)
    return 1 if faults else 0


def environment_value(name: str, env_file: Path | None) -> str:
    if name in os.environ:
        return os.environ[name]
    if env_file is not None and env_file.is_file():
        for line in env_file.read_text().splitlines():
            key, _, value = line.removeprefix("export ").partition("=")
            if key.strip() == name:
                return value.strip().strip("'\"")
    raise ValueError(f"{name} is not set in the environment or the role's env_file")


def signin(root: Path, argv: list[str]) -> int:
    parser = argparse.ArgumentParser(prog="hard-eng.py browser signin")
    parser.add_argument("role")
    parser.add_argument("--session", required=True)
    args = parser.parse_args(argv)
    roles = browser_roles(
        parse_config(
            (root / "hard-eng.gates.json").read_text(), require_impact_review=False
        )
    )
    if args.role not in roles:
        raise ValueError(f"browser.roles has no role {args.role}")
    role = roles[args.role]
    env_file = root / role["env_file"] if "env_file" in role else None
    username = environment_value(role["username_env"], env_file)
    password = environment_value(role["password_env"], env_file)
    tool, folder = ensure_tool(), output_folder(root)
    limit_sessions(tool, folder, args.session)
    state = folder / "state" / f"{args.role}.json"
    login = f"{args.role}-{uuid.uuid4().hex[:12]}"
    state.parent.mkdir(exist_ok=True)

    def step(*arguments: str, text: str | None = None) -> str:
        return require(
            run_tool(tool, folder, args.session, *arguments, text=text), password
        )

    try:
        step(
            "auth",
            "save",
            login,
            "--url",
            role["url"],
            "--username",
            username,
            "--password-stdin",
            text=password,
        )
        step("auth", "login", login)
        step("state", "save", str(state))
    finally:
        run_tool(tool, folder, args.session, "auth", "delete", login)
        run_tool(tool, folder, args.session, "close")
    print(state)
    return 0


def dispatch(root: Path, argv: list[str]) -> int:
    if argv[:1] in (["capture"], ["measure"]):
        from tool_setup import ensure_python_runtime

        ensure_python_runtime()
    if argv[:1] == ["capture"]:
        return capture(root, argv[1:])
    if argv[:1] == ["signin"]:
        return signin(root, argv[1:])
    if argv[:1] == ["measure"]:
        return measure(root, argv[1:])
    if argv[:1] == ["drag"]:
        return drag(root, argv[1:])
    if reason := refusal(argv):
        print(reason, file=sys.stderr)
        return 2
    from browser_notes import (
        keep_route_scripts,
        record_action,
        record_pointer,
        split_route_scripts,
    )

    folder = output_folder(root)
    session = step_session(argv)
    steps, scripts = split_route_scripts(argv)
    tool = ensure_tool()
    limit_sessions(tool, folder, session)
    if scripts:
        keep_route_scripts(folder, session, scripts)
    record_action(folder, steps)
    record_pointer(folder, steps)
    space = checkout_space(folder, session)
    if "close" in steps:
        done = subprocess.run(
            [tool, *steps], cwd=folder, env=space, check=False, timeout=STEP_TIMEOUT
        )
        closed(tool, folder, session, space)
        return done.returncode
    os.chdir(folder)
    os.execve(tool, [tool, *steps], space)


def run(root: Path, argv: list[str]) -> int:
    """The launcher's entry for `browser` and for `look`, which shares its fast start."""
    if argv[0] == "look":
        from look import look_main

        return look_main(root, argv[1:])
    return browser_command(root, argv[1:])


def browser_command(root: Path, argv: list[str]) -> int:
    if reason := sandbox_refusal(argv):
        print(reason, file=sys.stderr)
        return 2
    try:
        return dispatch(root, argv)
    except (ValueError, TypeError, OSError, subprocess.SubprocessError) as error:
        from browser_engine import read_site

        print(f"Hard Eng: {error}{read_site(error)}", file=sys.stderr)
        return 1


def add_browser_command(add_parser: Callable[..., argparse.ArgumentParser]) -> None:
    add_parser(
        "browser",
        help="Drive a real browser with agent-browser: plain steps, capture, signin",
        description=USAGE,
    )
