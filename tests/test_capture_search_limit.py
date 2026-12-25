"""A long list of changed file names reaches git in a form that git on macOS takes, so a capture still carries there."""

import os
import shutil
import sys
from pathlib import Path

import pytest
from test_capture_carry import captured, refusal

MAC_GIT = """#!{python}
import subprocess
import sys

at = sys.argv.index("-f") + 1 if "-f" in sys.argv else 0
data = sys.stdin.buffer.read() if at and sys.argv[at] == "-" else None
if "-F" not in sys.argv and data and max(map(len, data.split(b"\\n"))) > 65536:
    sys.stderr.write("fatal: regular expression too big\\n")
    sys.exit(128)
sys.exit(subprocess.run([{git!r}, *sys.argv[1:]], input=data).returncode)
"""


def test_a_word_list_past_the_macos_pattern_limit_keeps_the_carry(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Git on macOS refuses a pattern line of more than 65,536 bytes (measured with git 2.56.1 and Apple Git-157); this git refuses the same, so each system sees what a Mac sees."""
    root = captured(tmp_path, {"content/terms.md": "one\n"})
    shim = tmp_path / "bin/git"
    shim.parent.mkdir()
    shim.write_text(MAC_GIT.format(python=sys.executable, git=shutil.which("git")))
    shim.chmod(0o755)
    monkeypatch.setenv("PATH", f"{shim.parent}{os.pathsep}{os.environ['PATH']}")
    files: dict[str, str | None] = {
        f"content/{n:05}-{'x' * 60}.md": "one\n" for n in range(1200)
    }
    assert refusal(root, files) == ""
