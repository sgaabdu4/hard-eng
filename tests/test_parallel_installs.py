"""Processes that install into one tool folder at once install once, under the folder's own install lock."""

import subprocess
import sys
from pathlib import Path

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
