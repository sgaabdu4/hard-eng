#!/usr/bin/env python3
"""A stand-in for the rebuild program: `tools install`, `install`, `check`, `verify` and `hook`."""

import os
import subprocess
import sys
from pathlib import Path

words = sys.argv[1:]
data = Path(os.environ["XDG_DATA_HOME"], "hard-eng")
if words == ["tools", "install", "kingfisher"]:
    (data / "rules-for").write_text(str(data), encoding="utf-8")
elif words[:2] == ["tools", "install"]:
    (data / "tools").mkdir(parents=True, exist_ok=True)
    (data / "tools/large-tool").write_bytes(b"tool" * 300_000)
elif words[:1] == ["install"]:
    Path("AGENTS.md").write_text("Stand-in rules.\n", encoding="utf-8")
    subprocess.run(["git", "add", "-A"], check=True)
    subprocess.run(["git", "commit", "-q", "-m", "Install the stand-in"], check=True)
    subprocess.run(["claude", "--version"], capture_output=True, check=False)
elif words[:1] == ["check"]:
    if Path.cwd().name == "trial":
        (data / "records").mkdir(parents=True, exist_ok=True)
        Path(os.environ["TMPDIR"], "of-the-trial").write_text("x", encoding="utf-8")
    print("not judged by any job: Go, 1 changed file, first a.go")
    print("not judged by types: packages/x has no tsconfig.json and no TypeScript file, 1 JavaScript file")
    print("hard-eng check: pass")
elif words[:1] == ["verify"]:
    print("hard-eng verify: ran 0 tests")
