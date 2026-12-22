"""HE-UI-SOURCE: the real full check, in a sealed copy, from a refused screen to a passing one."""

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import pytest
from conftest import commit, gate, product_docs
from test_design_yes import filled, follow, forms
from test_ui_quality import NO_UX, REAL_UX
from test_ui_single_source import build


def full_check(root: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, ".hooks/hard-eng.py", "check", "--only-language", "swift"]
        + ["--plan-stage", "Complete"],
        cwd=root,
        env={**os.environ, "CI": "true"},
        capture_output=True,
        text=True,
        check=False,
    )


def refusal(root: Path) -> str:
    done = full_check(root)
    assert done.returncode != 0
    return done.stderr


def printed(text: str, words: str) -> str:
    """The one line of a refusal that holds these words."""
    (line,) = {line.strip() for line in text.splitlines() if words in line}
    return line


def test_raw_button_to_library_journey_end_to_end(
    tmp_path: Path, completed_plan: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-UI-SOURCE: in a sealed copy the real full check refuses a screen with a raw button and a hex colour, and passes once the button is a library part, the colour a token, the index written, the DESIGN.md change has a recorded yes, and the new part has the yes and the entry that the refusals print."""
    root = build(tmp_path, "web-fixed")
    for folder in (".hooks", ".agents/skills/he-plan/references"):
        shutil.copytree(
            Path(__file__).parents[1] / folder,
            root / folder,
            ignore=shutil.ignore_patterns("__pycache__"),
        )
    gates = json.loads((root / "hard-eng.gates.json").read_text())
    (root / "hard-eng.gates.json").write_text(
        json.dumps(
            gates
            | {
                "packages": [],
                "shared": [gate("ok", "pass", role="custom", parallel=True)],
            }
        )
    )
    (root / "PRODUCT.md").write_text(product_docs()["PRODUCT.md"])
    with (root / "DESIGN.md").open("a") as design:
        design.write(
            "\n## Overview\n\nA fixture design.\n\n## Components\n\nButton and Modal.\n"
            "\n## Do's and Don'ts\n\nUse the tokens.\n"
        )
    commit(root, "base")
    (root / "PLAN.md").write_text(completed_plan + "Delivery target: Merge\n")
    assert full_check(root).returncode == 0
    screen = root / "src/screens/Extra.tsx"
    screen.write_text(
        'export const Extra = () => <button style={{ color: "#0a0b0c" }}>Go</button>;\n'
    )
    refused = full_check(root)
    assert refused.returncode != 0
    assert (
        "a base element (<button) outside the library"
        in refused.stdout + refused.stderr
    )
    assert "a colour typed in the file (#0a0b0c)" in refused.stdout + refused.stderr
    (root / "src/ui/Action.tsx").write_text(
        'export const Action = () => <button className="text-accent">Go</button>;\n'
    )
    screen.write_text(
        'import { Action } from "../ui/Action";\nexport const Extra = () => <Action />;\n'
    )
    tokens = root / "src/theme/tokens.css"
    tokens.write_text(tokens.read_text().replace("}", "  --color-accent: #0a0b0c;\n}"))
    design = root / "DESIGN.md"
    design.write_text(
        design.read_text().replace("colors:\n", 'colors:\n  accent: "#0a0b0c"\n')
    )
    subprocess.run(
        [sys.executable, ".hooks/hard-eng.py", "ui-library", "--write"],
        cwd=root,
        check=True,
        capture_output=True,
    )
    index = root / "UI-LIBRARY.md"
    index.write_text(
        index.read_text().replace("- `Action` — ", "- `Action` — a plain action")
    )
    without_yes = full_check(root)
    assert without_yes.returncode != 0
    assert "record their yes" in without_yes.stdout + without_yes.stderr
    (root / "PLAN.md").write_text(
        completed_plan.replace(
            "Sources: N/A — the request is the only source.\n",
            "Sources: the owner's chat, read in full\nReviewer: N/A — one source.\n"
            "Deliverables: None\n\n- DESIGN.md accent colour: Proposal — add an accent "
            "colour; yes — user, chat of 11 December\n",
        )
        + "Delivery target: Merge\n"
    )
    action = "src/ui/Action.tsx: the new part Action"
    no_yes = refusal(root)
    assert f"{action} has no yes from a person." in no_yes
    asked = printed(no_yes, "Decision: add ")
    assert "A ux_reference section that is `N/A` must first become" in asked
    line = filled(forms(asked)[0], {"<part>": "Action"})
    plan = root / "PLAN.md"
    plan.write_text(plan.read_text().replace(NO_UX, f"{REAL_UX}\n{line}"))
    no_entry = refusal(root)
    assert f"{action} has no `new` entry." in no_entry
    monkeypatch.chdir(root)
    follow(
        root,
        printed(no_entry, "The form of an entry: "),
        {"Action": "src/ui/Action.tsx"},
    )
    passed = full_check(root)
    assert passed.returncode == 0, passed.stdout + passed.stderr
