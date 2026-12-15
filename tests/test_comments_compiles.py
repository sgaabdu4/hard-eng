"""#1080: loading `comments` and choosing the files to scan compile no switch-off pattern and load no Rust check; the path that reads added code lines compiles them."""

import cProfile
import subprocess
import sys
from pathlib import Path

from whole_project import may_hold_block

HOOKS = Path(__file__).resolve().parents[1] / ".hooks"
PROBE = """
import re, sys
from pathlib import Path
from re import _compiler
sys.path.insert(0, sys.argv[1])
compiled = []
real = _compiler.compile
def counted(pattern, flags=0):
    compiled.append(pattern)
    return real(pattern, flags)
_compiler.compile = counted
import comments
print(comments.scoped_names({"a.py": [(1, "x")]}, {}))
names = ("PYTHON_OFF", "SCRIPT_OFF", "DART_OFF", "SWIFT_OFF", "RUST_OFF")
sources = {getattr(getattr(comments, name), "pattern", getattr(comments, name)) for name in names}
print(len(sources & set(compiled)), "rust_settings" in sys.modules)
import gate_config, rust_settings, whole_project
print(sum("cfg_attr" in str(pattern) for pattern in compiled))
root = Path(sys.argv[2])
print(comments.pattern_switch_offs(root, "a.py", [(1, sys.argv[3])], "adds"))
"""
MARK = "# no" + "qa"


def test_loading_comments_compiles_no_switch_off_pattern(tmp_path: Path) -> None:
    line = f"x = 1  {MARK}"
    (tmp_path / "a.py").write_text(line + "\n")
    done = subprocess.run(
        [sys.executable, "-c", PROBE, str(HOOKS), str(tmp_path), line],
        capture_output=True,
        text=True,
        check=True,
    )
    scoped, loaded, rust, found = done.stdout.splitlines()
    assert rust == "0", "the gate check loads the Rust settings for every gate"
    assert scoped == "['a.py']"
    assert loaded == "0 False"
    assert f"a.py:1 adds '{MARK}'" in found


def test_the_comment_block_prescan_makes_no_extra_calls_per_line() -> None:
    def calls(lines: int) -> int:
        text = "x = 1\n" * lines + "# why\n# this matters\n"
        profile = cProfile.Profile()
        assert profile.runcall(may_hold_block, "app.py", text)
        return sum(entry.callcount for entry in profile.getstats())

    assert calls(1_000) == calls(1)
