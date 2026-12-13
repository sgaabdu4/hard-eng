"""The pinned headless shell that every browser step runs on: its path, its checked install, its AppArmor sandbox profile, the removal of old browser copies, and the removal of a checkout's namespace folder after its last session."""

import hashlib
import json
import platform
import shutil
import subprocess
import sys
from collections.abc import Iterable
from pathlib import Path

from tool_setup import SHELL_SHA256, SHELL_VERSION, TOOL_VERSIONS

SHELL = "chrome-headless-shell"
SHELL_URL = "https://storage.googleapis.com/chrome-for-testing-public/{version}/{platform}/chrome-headless-shell-{platform}.zip"
PLATFORMS = {
    ("darwin", "arm64"): "mac-arm64",
    ("darwin", "x86_64"): "mac-x64",
    ("linux", "x86_64"): "linux64",
    ("linux", "aarch64"): "linux-arm64",
    ("linux", "arm64"): "linux-arm64",
}
LINUX_SHELLS = f"@{{HOME}}/.agent-browser/browsers/{SHELL}-*/{SHELL}-linux*/{SHELL}"
CHROME_PROFILE = Path("/etc/apparmor.d/agent-browser-chrome")
PROFILE = (
    "abi <abi/4.0>,\\ninclude <tunables/global>\\nprofile agent-browser-chrome "
    "{shells} flags=(unconfined) {{\\n  userns,\\n}}\\n"
)
FETCH = (
    "import shutil, sys, urllib.request\n"
    "with urllib.request.urlopen(sys.argv[1], timeout=60) as reply, open(sys.argv[2], 'wb') as out:\n"
    "    shutil.copyfileobj(reply, out, 1 << 20)"
)


def agent_browser() -> str | None:
    """The agent-browser that PATH finds."""
    return shutil.which("agent-browser")


def browsers_folder() -> Path:
    """agent-browser's own browser folder; it outlives a CI job on a self-hosted runner."""
    return Path.home() / ".agent-browser/browsers"


def shell_platform() -> str:
    key = (sys.platform, platform.machine().lower())
    if key not in PLATFORMS:
        raise ValueError(
            f"browser: no pinned {SHELL} for {sys.platform} {platform.machine()}"
        )
    return PLATFORMS[key]


def shell_path() -> Path:
    name = f"{SHELL}-{shell_platform()}"
    return browsers_folder() / f"{SHELL}-{SHELL_VERSION}" / name / SHELL


def install_shell(timeout: float) -> bool:
    """Download the pinned shell in a child process with a total time limit when it is missing, check its sha256, unpack it beside its folder and move it in whole; True when it was installed now."""
    import tempfile
    import zipfile

    path = shell_path()
    if path.is_file():
        return False
    folder = path.parent.parent
    folder.parent.mkdir(parents=True, exist_ok=True)
    name = shell_platform()
    url = SHELL_URL.format(version=SHELL_VERSION, platform=name)
    with tempfile.TemporaryDirectory(dir=folder.parent) as work:
        archive, unpacked = Path(work) / "shell.zip", Path(work) / "unpacked"
        done = subprocess.run(
            [sys.executable, "-I", "-c", FETCH, url, str(archive)],
            capture_output=True,
            text=True,
            check=False,
            timeout=timeout,
        )
        if done.returncode:
            reason = (done.stderr.strip().splitlines() or ["no reason given"])[-1]
            raise ValueError(f"browser: {url} did not download: {reason}")
        with archive.open("rb") as data:
            digest = hashlib.file_digest(data, "sha256").hexdigest()
        if digest != SHELL_SHA256[name]:
            raise ValueError(
                f"browser: {url} has sha256 {digest}, not the pinned {SHELL_SHA256[name]}"
            )
        with zipfile.ZipFile(archive) as bundle:
            for item in bundle.infolist():
                bundle.extract(item, unpacked)
                if mode := item.external_attr >> 16 & 0o777:
                    (unpacked / item.filename).chmod(mode)
        unpacked.rename(folder)
    return True


def profile_current() -> bool:
    """The AppArmor profile is there and lets the pinned headless shell keep its sandbox."""
    try:
        return LINUX_SHELLS in CHROME_PROFILE.read_text()
    except OSError:
        return False


def root_step() -> str:
    """The one-time step that lets the downloaded headless shell keep its sandbox under AppArmor."""
    return (
        f"printf '{PROFILE.format(shells=LINUX_SHELLS)}' | sudo tee {CHROME_PROFILE} >/dev/null"
        f" && sudo apparmor_parser -r {CHROME_PROFILE}"
    )


def read_site(error: BaseException) -> str:
    """Where a Hard Eng line read bytes as text, so a decode fault names its file read or command."""
    import traceback

    if not isinstance(error, UnicodeDecodeError):
        return ""
    own = Path(__file__).parent
    frames = traceback.extract_tb(error.__traceback__)
    site = [frame for frame in frames if Path(frame.filename).parent == own][-1:]
    return "".join(
        f"; read at {Path(frame.filename).name}:{frame.lineno}: {frame.line}"
        for frame in site
    )


def drop_namespace(tool: str, folder: Path, env: dict[str, str]) -> list[str] | None:
    """Remove the checkout's agent-browser namespace folder once none of its sessions is open, and give the sessions still open; None when the tool cannot say. The tool names the folder; one that is not the namespace's own stays."""

    def ask(step: str) -> dict[str, object]:
        from process_group import run_in_group

        done = run_in_group(
            [tool, "session", step, "--json"],
            cwd=folder,
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            errors="replace",
            timeout=60,
        )
        payload = json.loads(done.stdout)
        return payload.get("data") or payload

    errors = (
        ValueError,
        KeyError,
        TypeError,
        AttributeError,
        OSError,
        subprocess.SubprocessError,
    )
    try:
        sessions = ask("list")["sessions"]
        if not isinstance(sessions, list):
            return None
        if sessions:
            return [str(name) for name in sessions]
        run = Path(str(ask("info")["socketDir"]))
    except errors:
        return None
    if run.name == "run" and run.parent.name == env.get("AGENT_BROWSER_NAMESPACE"):
        shutil.rmtree(run.parent, ignore_errors=True)
    return []


def running_commands() -> list[str] | None:
    try:
        done = subprocess.run(
            ["ps", "-axww", "-o", "command="],
            capture_output=True,
            text=True,
            check=False,
            timeout=60,
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    return done.stdout.splitlines() if done.returncode == 0 else None


def in_use(path: Path, commands: Iterable[str]) -> bool:
    forms = {f"{path}/", f"{path.resolve()}/"}
    return any(form in command for command in commands for form in forms)


def remove_old_copies(
    folder: Path, keep: str, commands: list[str], gone: list[Path]
) -> None:
    """Remove each copy in the folder other than the kept name that no running process runs from; a link left pointing at nothing goes too."""
    if not folder.is_dir():
        return
    copies = sorted(folder.iterdir())
    for copy in copies:
        if copy.name == keep or copy.is_symlink() or not copy.is_dir():
            continue
        if not in_use(copy, commands):
            shutil.rmtree(copy, ignore_errors=True)
            gone.append(copy)
    for link in copies:
        if link.is_symlink() and not link.exists():
            link.unlink()


def remove_old_browsers(
    tool: str, markers: Path, commands: list[str] | None = None
) -> list[Path]:
    """Every browser copy but the pinned shell, and every agent-browser version but the pinned one, unless a running process uses it. Older Hard Eng revisions skip their Chrome install while their marker stands, so the markers go too."""
    found = running_commands() if commands is None else commands
    gone: list[Path] = []
    if found is None:
        return gone
    remove_old_copies(browsers_folder(), f"{SHELL}-{SHELL_VERSION}", found, gone)
    version = Path(tool).parent.parent
    if version.name == TOOL_VERSIONS["agent-browser"]:
        remove_old_copies(version.parent, version.name, found, gone)
    for marker in markers.glob("browser-chrome-*"):
        marker.unlink(missing_ok=True)
    return gone
