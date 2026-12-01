"""The CLAUDE files of a repository that setup must look at before it writes AGENTS.md."""

import subprocess
from pathlib import Path

NAMES = (":(glob)**/CLAUDE.md", ":(glob)**/CLAUDE.local.md")
NOT_THE_PROJECT = (
    ":(glob,exclude)**/node_modules/**",
    ":(glob,exclude)**/vendor/**",
    ":(glob,exclude)**/.venv/**",
    ":(glob,exclude)**/.dart_tool/**",
    ":(glob,exclude)**/build/**",
    ":(glob,exclude).agents/**",
    ":(glob,exclude).hard-eng/**",
)


def claude_files(root: Path) -> list[str]:
    return subprocess.check_output(
        [
            "git",
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--",
            *NAMES,
            *NOT_THE_PROJECT,
        ],
        cwd=root,
        text=True,
    ).split("\0")
