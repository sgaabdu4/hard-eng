"""HE-COMMENT-LINES: a changed one-line comment stating a constraint fails; near misses pass."""

from pathlib import Path

import pytest
from comments import validate_rules
from conftest import commit, git, init

REFUSAL = (
    "HE-COMMENT-LINES: this comment states a constraint; "
    "prove it with a type, test or lint, then delete it."
)


def _repo(tmp_path: Path, files: dict[str, str]) -> tuple[Path, str]:
    root = tmp_path / "repo"
    init(root)
    (root / "README.md").write_text("# App\n")
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, "baseline")
    return root, git(root, "rev-parse", "HEAD")


@pytest.mark.parametrize(
    ("name", "text", "phrase"),
    [
        ("app.py", "# do not remove this header\nx = 1\n", "do not remove"),
        ("app.py", "x = 1  # must stay first\n", "must stay"),
        ("run.sh", "#!/bin/sh\n# do not change this order\necho ok\n", "do not change"),
        ("run.sh", "#!/bin/sh\necho ok  # keep in sync with ci\n", "keep in sync"),
        (
            "run.sh",
            "#!/bin/sh\necho ok;# do not remove this command\n",
            "do not remove",
        ),
        (
            "run.sh",
            '#!/bin/sh\npayload="$(generate_payload # must match the schema\n)"\n',
            "must match",
        ),
        (
            "src/app.ts",
            "// keep in sync with the API\nexport const x = 1;\n",
            "keep in sync",
        ),
        ("src/app.ts", "export const x = 1; // must match schema\n", "must match"),
        ("src/app.ts", "/* Do not remove */\nexport const x = 1;\n", "do not remove"),
        (
            "src/lib.rs",
            "/// Must match the wire code.\npub fn code() -> u8 { 1 }\n",
            "must match",
        ),
        ("lib/app.dart", "// MUST STAY sorted\nconst items = [1, 2];\n", "must stay"),
        ("Sources/App.swift", "/* do not change */\nlet value = 1\n", "do not change"),
    ],
)
def test_a_changed_one_line_constraint_comment_fails_for_each_syntax(
    tmp_path: Path, name: str, text: str, phrase: str
) -> None:
    """HE-COMMENT-LINES: changed one-line constraint comments fail across every comment syntax."""
    root, base = _repo(tmp_path, {})
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)
    with pytest.raises(ValueError) as error:
        validate_rules(root, base, screens=False, full=True)
    message = str(error.value)
    assert REFUSAL in message
    assert f"{name}:" in message
    assert phrase in message.lower()


def test_constraint_comment_near_misses_pass(tmp_path: Path) -> None:
    """HE-COMMENT-LINES: strings, docstrings, heredocs, partial words, old untouched comments, generated files and .agents/ pass."""
    old = "# keep in sync with legacy code\nx = 1\n"
    root, base = _repo(
        tmp_path,
        {
            "old.py": old,
            ".gitattributes": "/gen.py linguist-generated=true\n",
        },
    )
    (root / "old.py").write_text(old + "y = 2\n")
    (root / "ok.py").write_text(
        '"""Values must match the wire format."""\n'
        'MSG = "do not remove or do not change; must stay"\n'
        "# must matching is not a whole-word phrase\n"
        "a = 1\n"
        "# do not remove_item is an identifier\n"
        "b = 2\n"
        "# core.quotepath=off writes UTF-8 paths\n"
        "keep_in_sync = True\n"
    )
    (root / "run.sh").write_text(
        "#!/bin/sh\ncat <<EOF\n# do not remove inside heredoc\nEOF\n"
    )
    (root / "src").mkdir()
    (root / "src/app.ts").write_text(
        'export const note = "keep in sync";\n// SQLite needs WAL mode for readers\n'
    )
    (root / "gen.py").write_text("# do not change generated file\nx = 1\n")
    (root / ".agents/skills/tool").mkdir(parents=True)
    (root / ".agents/skills/tool/run.sh").write_text("# do not remove\necho ok\n")
    validate_rules(root, base, screens=False, full=True)
