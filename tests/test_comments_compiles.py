"""#1080: loading `comments` and choosing the files to scan compile no switch-off pattern and load no Rust check; the path that reads added code lines compiles them."""

import cProfile
import subprocess
import sys
from pathlib import Path

import pytest
from comments import comment_blocks
from source_scan import may_hold_block
from whole_project import OPEN_COMMENT

HOOKS = Path(__file__).resolve().parents[1] / ".hooks"
COUNTED = """
import bisect, contextlib, keyword, re, sys, tokenize
from pathlib import Path
from re import _compiler
sys.path.insert(0, sys.argv[1])
compiled = []
real = _compiler.compile
def counted(pattern, flags=0):
    compiled.append(pattern)
    return real(pattern, flags)
_compiler.compile = counted
"""
PROBE = """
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


def probed(code: str, *arguments: str) -> list[str]:
    done = subprocess.run(
        [sys.executable, "-c", COUNTED + code, str(HOOKS), *arguments],
        capture_output=True,
        text=True,
        check=True,
    )
    return done.stdout.splitlines()


def test_loading_comments_compiles_no_switch_off_pattern(tmp_path: Path) -> None:
    line = f"x = 1  {MARK}"
    (tmp_path / "a.py").write_text(line + "\n")
    scoped, loaded, rust, found = probed(PROBE, str(tmp_path), line)
    assert rust == "0", "the gate check loads the Rust settings for every gate"
    assert scoped == "['a.py']"
    assert loaded == "0 False"
    assert f"a.py:1 adds '{MARK}'" in found


def test_the_comment_block_prescan_makes_no_extra_calls_per_line() -> None:
    def calls(lines: int) -> int:
        text = "x = 1\n" * lines + "# why\n# this matters\n"
        profile = cProfile.Profile()
        assert profile.runcall(may_hold_block, "app.py", text, OPEN_COMMENT)
        return sum(entry.callcount for entry in profile.getstats())

    assert calls(1_000) == calls(1)


def test_loading_the_scanner_compiles_no_more_patterns() -> None:
    (count,) = probed("import source_scan\nprint(len(compiled))\n")
    assert int(count) <= 12, "each hook process that loads the scanner pays"


def test_the_open_comment_pattern_compiles_in_few_calls() -> None:
    (count,) = probed(
        "import whole_project\n"
        "count = 0\n"
        "def called(frame, event, value):\n"
        "    global count\n"
        "    count += event in ('call', 'c_call')\n"
        "sys.setprofile(called)\n"
        "real(whole_project.OPEN_COMMENT.pattern)\n"
        "sys.setprofile(None)\n"
        "print(count)\n"
    )
    assert int(count) <= 256, "each Stop check loads this pattern"


@pytest.mark.parametrize(
    ("text", "held"),
    [
        ("/* why */\n/* this matters */\n", True),
        ("/* why */\n// this matters\n", True),
        ("/* why\nthis matters */\n", True),
        ("/*/ why\nthis matters */\n", True),
        ("/** why */\nexport const x = 1;\n", False),
    ],
)
def test_the_prescan_of_a_script_passes_each_form_of_a_comment_block(
    text: str, held: bool
) -> None:
    assert bool(comment_blocks(Path("app.ts"), text)) == held
    assert may_hold_block("app.ts", text, OPEN_COMMENT) == held
