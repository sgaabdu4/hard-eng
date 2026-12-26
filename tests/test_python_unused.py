"""Which names the search for unused Python code lets pass, with a tool that calls each function unused."""

import ast
import io
import json
import sys
from contextlib import redirect_stdout
from pathlib import Path
from runpy import run_path
from types import ModuleType, SimpleNamespace
from unittest.mock import patch

PROGRAM = Path(__file__).parent.parent / "src/languages/python-unused.py"


class EachFunctionIsUnused:
    def __init__(self) -> None:
        self.found: list[SimpleNamespace] = []

    def scavenge(self, paths: list[Path]) -> None:
        for path in paths:
            for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
                if isinstance(node, ast.FunctionDef):
                    self.found.append(
                        SimpleNamespace(
                            filename=path,
                            name=node.name,
                            typ="function",
                            first_lineno=node.lineno,
                            last_lineno=node.lineno,
                        )
                    )

    def get_unused_code(self, min_confidence: int) -> list[SimpleNamespace]:
        assert min_confidence > 0
        return self.found


def test_a_test_is_used_only_in_a_file_that_pytest_reads(tmp_path: Path) -> None:
    text = "def test_more() -> None:\n    pass\n\n\ndef more() -> None:\n    pass\n"
    for name in ("spec_more.py", "code.py"):
        (tmp_path / name).write_text(text, encoding="utf-8")
    asked = tmp_path / "asked.json"
    files = {
        "files": ["spec_more.py", "code.py"],
        "named_tests": ["spec_more.py"],
        "helps": ["conftest.py"],
    }
    asked.write_text(json.dumps(files), encoding="utf-8")
    vulture = ModuleType("vulture")
    core = SimpleNamespace(Vulture=EachFunctionIsUnused, noqa=SimpleNamespace())
    vulture.__dict__["core"] = core
    words = [str(PROGRAM), str(tmp_path / "tool"), str(tmp_path), str(asked)]
    heard = io.StringIO()
    with (
        redirect_stdout(heard),
        patch.dict(sys.modules, {"vulture": vulture}),
        patch.object(sys, "argv", words),
        patch.object(sys, "path", list(sys.path)),
        patch.object(sys, "excepthook", sys.excepthook),
    ):
        run_path(str(PROGRAM))
    said = json.loads(heard.getvalue())
    assert [(one["file"], one["name"]) for one in said["found"]] == [
        ("spec_more.py", "more"),
        ("code.py", "test_more"),
        ("code.py", "more"),
    ]
