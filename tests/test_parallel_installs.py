"""Processes that install into one tool folder at once install once, under the folder's own locks."""

import os
import subprocess
import sys
from pathlib import Path

from tool_setup import TOOL_VERSIONS

HOOKS = Path(__file__).resolve().parents[1] / ".hooks"
WORKER = """
import sys, time
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import text_readers

tools, builds = Path(sys.argv[2]), Path(sys.argv[3])
text_readers.tool_folder = lambda: tools


def build(staging):
    with builds.open("a") as written:
        written.write("x")
    time.sleep(1)
    (staging / "reader.exe").write_text("ok")


print(text_readers.reader_folder("dart", [b"key"], build))
"""
BUN = """#!{python}
import sys
from pathlib import Path
package, version = sys.argv[-1].rsplit("@", 1)
binary = Path.cwd() / "node_modules" / package / "bin/mise"
binary.parent.mkdir(parents=True)
binary.write_text(
    "#!/bin/sh\\n"
    f'[ "$1" = --version ] && echo "{{version}} test" && exit 0\\n'
    'exec {python} {mise} "$@"\\n'
)
binary.chmod(0o755)
"""
MISE = """
import json, os, sys, time
from pathlib import Path
state = Path(os.environ["STATE"])
data = Path(os.environ["MISE_DATA_DIR"])
tool = data / "installs/npm-agent-browser" / os.environ["PIN"] / "bin/agent-browser"
arguments = sys.argv[1:]
if arguments[1:2] == ["install"]:
    with (state / "install-commands").open("a") as log:
        log.write("x")
    if (state / "running").exists():
        (state / "overlap").touch()
    (state / "running").touch()
    time.sleep(0.5)
    if not tool.exists():
        with (state / "install-writes").open("a") as log:
            log.write("x")
        tool.parent.mkdir(parents=True)
        tool.write_text("#!/bin/sh\\nexit 0\\n")
        tool.chmod(0o755)
    (state / "running").unlink()
elif arguments[1:2] == ["env"]:
    if not tool.exists():
        sys.exit("Failed to resolve tool version")
    print(json.dumps({"PATH": str(tool.parent)}))
"""
ENSURE = """
import sys
sys.path.insert(0, sys.argv[1])
import browser
import browser_engine

browser_engine.install_shell = lambda timeout: False
browser_engine.remove_old_browsers = lambda *arguments: None
print(browser.ensure_tool())
"""
PROVISION = """
import sys
sys.path.insert(0, sys.argv[1])
import tool_setup

tool_setup.provision_batch([tool_setup.package_spec("agent-browser")], 60, offline=False)
"""


def fake_tools(tmp_path: Path) -> dict[str, str]:
    """A bun that makes a stand-in mise, and a mise that installs one tool and records each install it is asked for and each one that writes files."""
    state, bin_directory, mise = (
        tmp_path / "state",
        tmp_path / "bin",
        tmp_path / "mise.py",
    )
    state.mkdir()
    bin_directory.mkdir()
    mise.write_text(MISE)
    bun = bin_directory / "bun"
    bun.write_text(BUN.format(python=sys.executable, mise=mise))
    bun.chmod(0o755)
    (tmp_path / "home").mkdir()
    (tmp_path / "temporary").mkdir()
    return {
        **{
            name: value
            for name, value in os.environ.items()
            if not name.startswith(("MISE_", "BUN_", "HARD_ENG_", "RUNNER_"))
        },
        "PATH": f"{bin_directory}{os.pathsep}{os.environ['PATH']}",
        "STATE": str(state),
        "PIN": TOOL_VERSIONS["agent-browser"],
        "HOME": str(tmp_path / "home"),
        "TMPDIR": str(tmp_path / "temporary"),
    }


def run_together(script: str, environment: dict[str, str], count: int = 4) -> None:
    workers = [
        subprocess.Popen(
            [sys.executable, "-c", script, str(HOOKS)],
            env=environment,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        for _ in range(count)
    ]
    for worker in workers:
        output, _ = worker.communicate(timeout=180)
        assert worker.returncode == 0, output


def test_parallel_processes_build_one_reader_once(tmp_path: Path) -> None:
    tools, builds = tmp_path / "tools", tmp_path / "builds"
    workers = [
        subprocess.Popen(
            [sys.executable, "-c", WORKER, str(HOOKS), str(tools), str(builds)],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        for _ in range(4)
    ]
    folders = set()
    for worker in workers:
        output, _ = worker.communicate(timeout=120)
        assert worker.returncode == 0, output
        folders.add(output.strip())
    assert builds.read_text() == "x"
    assert len(folders) == 1
    assert (Path(folders.pop()) / "reader.exe").is_file()
    assert not list((tools / "text-readers").glob(".staging-*"))


def test_parallel_processes_install_the_browser_tool_once_under_the_browser_lock(
    tmp_path: Path,
) -> None:
    environment = fake_tools(tmp_path)
    run_together(ENSURE, environment)
    state = tmp_path / "state"
    assert (state / "install-commands").read_text() == "x"
    assert (state / "install-writes").read_text() == "x"
    assert not (state / "overlap").exists()


def test_parallel_installs_under_the_install_lock_never_overlap_and_only_the_first_writes(
    tmp_path: Path,
) -> None:
    environment = fake_tools(tmp_path)
    run_together(PROVISION, environment)
    state = tmp_path / "state"
    assert (state / "install-commands").read_text() == "x"
    assert (state / "install-writes").read_text() == "x"
    assert not (state / "overlap").exists()
