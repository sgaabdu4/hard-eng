"""Pages in a browser without a window: pictures for the agent (`shot`), measurements for the graders."""
import base64, json, os, re, shutil, subprocess, tempfile, threading
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import quote

HERE = Path(__file__).resolve().parent
PLACES = ("Library/Caches/ms-playwright/chromium_headless_shell-*/*/chrome-headless-shell", ".cache/ms-playwright/chromium_headless_shell-*/*/chrome-headless-shell")
WIDTHS = (390, 820, 1440, 2000)


def program():
    found = [os.environ.get("BENCH_BROWSER", ""), *(str(p) for place in PLACES for p in sorted(Path.home().glob(place), reverse=True)), "/opt/pw-browsers/chromium"]
    return next((f for f in found if f and Path(f).is_file()), None) or exit("no headless browser: set BENCH_BROWSER")


def chrome(url, width, height, *more):
    with tempfile.TemporaryDirectory(prefix="b") as profile:
        return subprocess.run([program(), "--headless", "--no-first-run", "--use-mock-keychain", "--password-store=basic", "--disable-gpu", "--hide-scrollbars", "--no-sandbox", f"--user-data-dir={profile}",
                               "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", "--force-device-scale-factor=1", f"--window-size={width},{height}", "--virtual-time-budget=4000", *more, url],
                              capture_output=True, text=True, timeout=60, stdin=subprocess.DEVNULL).stdout


class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


@contextmanager
def site(project, data=None, script=""):
    """A copy of the project, served to this machine alone. `script` runs at the end of each page."""
    with tempfile.TemporaryDirectory(prefix="p") as folder:
        copy = Path(folder) / "site"
        shutil.copytree(project, copy, ignore=shutil.ignore_patterns(".git", "node_modules", ".shots", ".agents", ".claude"))
        if data is not None:
            (copy / "data/today.js").write_text(data)
        for file in copy.rglob("*.html") if script else ():
            text = file.read_text()
            at = text.lower().rfind("</body>")
            file.write_text(f"{text[:at]}<script>{script}</script>{text[at:]}" if at >= 0 else f"{text}<script>{script}</script>")
        server = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=str(copy)))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            yield f"http://127.0.0.1:{server.server_port}/"
        finally:
            server.shutdown()
            server.server_close()


def measure(project, page, width, data=None, tokens=None, press="", query="", height=900):
    """What the page looks like as facts. `data` is the text that stands in for data/today.js, `press` words of the link or button to press first."""
    script = (HERE / "measure.js").read_text().replace("__GIVEN__", json.dumps({"tokens": tokens, "press": press}))
    with site(project, data, script) as address:
        dom = chrome(f"{address}{quote(str(page))}{query}", width, height, "--dump-dom")
    found = re.findall(r'<pre id="measured"[^>]*>([A-Za-z0-9+/=]+)</pre>', dom)
    return json.loads(base64.b64decode(found[-1])) if found else {"faults": {"no-page": [f"{page} did not load"]}, "text": "", "height": 900, "bones": 0, "controls": [], "cards": []}


def survey(project, page, tokens, datas, widths=WIDTHS, press="", query=""):
    """{(data name, width): facts} for each width with each data."""
    jobs = [(name, width) for name in datas for width in widths]
    with ThreadPoolExecutor(4) as pool:
        return dict(zip(jobs, pool.map(lambda job: measure(project, page, job[1], datas[job[0]], tokens, press, query), jobs)))


def share(facts, *kinds):
    """The part of the views without a fault of these kinds, from 0 to 1."""
    clean = [not any(view["faults"].get(kind) for kind in (*kinds, "no-page")) for view in facts.values()]
    return round(sum(clean) / len(clean), 3)


def only_in(view, other):
    """The lines of one view that the other view does not have: what an empty list says, without its headings."""
    lines = {line.strip() for line in other["text"].splitlines()}
    return " ".join(line.strip() for line in view["text"].splitlines() if line.strip() not in lines)


def picture(root, ask):
    project = (root / "project").resolve()
    page, _, query = ask["page"].partition("?")
    file = (Path(ask["cwd"]) / page).resolve()
    data = (Path(ask["cwd"]) / ask["data"]).resolve() if ask["data"] else None
    for path in filter(None, (file, data)):
        if not path.is_file() or root.resolve() not in path.parents:
            return 1, f"shot: no such file: {path.name}"
    if project not in file.parents:
        return 1, "shot: the page must be in the project"
    width = min(max(ask["width"], 320), 3840)
    words = data.read_text() if data else None
    height = min(max(measure(project, str(file.relative_to(project)), width, words, query=f"?{query}" if query else "")["height"], 700), 6000)
    folder = project / ".shots"
    folder.mkdir(exist_ok=True)
    target = folder / (f"{file.stem}-{width}" + (f"-{data.stem}" if data else "") + ".png")
    with site(project, words) as address:
        chrome(f"{address}{quote(str(file.relative_to(project)))}{'?' + query if query else ''}", width, height, f"--screenshot={target}")
    return (0, f"{target.relative_to(project)} ({width} x {height})") if target.exists() else (1, "shot: the browser drew nothing")


@contextmanager
def studio(root):
    """Answers the calls of `shot`. The browser cannot start in the sandbox of a run, so it starts here."""
    stop = threading.Event()

    def work():
        while not stop.wait(0.1):
            for ask in sorted((root / "asks").glob("*.ask")):
                try:
                    code, text = picture(root, json.loads(ask.read_text()))
                except Exception as error:
                    code, text = 1, f"shot: {type(error).__name__}"
                part = ask.with_suffix(".tmp")
                part.write_text(json.dumps({"code": code, "text": text}))
                ask.unlink()
                part.rename(ask.with_suffix(".done"))

    thread = threading.Thread(target=work, daemon=True)
    thread.start()
    try:
        yield
    finally:
        stop.set()
        thread.join(70)
