"""The pinned headless shell that every browser step runs on: its path and its checked install."""

import hashlib
import platform
import subprocess
import sys
from pathlib import Path

from tool_setup import SHELL_SHA256, SHELL_VERSION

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
FETCH = (
    "import shutil, sys, urllib.request\n"
    "with urllib.request.urlopen(sys.argv[1], timeout=60) as reply, open(sys.argv[2], 'wb') as out:\n"
    "    shutil.copyfileobj(reply, out, 1 << 20)"
)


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
