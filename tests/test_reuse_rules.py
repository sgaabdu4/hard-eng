from pathlib import Path

from whole_project import workflow_kinds

REFERENCES = Path(__file__).resolve().parents[1] / ".agents/skills/he/references"
WORKFLOW = ".github/workflows/tests.yml"


def _example() -> str:
    return (REFERENCES / "ci-reuse.md").read_text().split("```yaml\n")[1].split("```")[0]


def test_example(tmp_path: Path) -> None:
    line = next(
        line
        for line in (REFERENCES / "integrations.md").read_text().splitlines()
        if "Release flow =" in line
    )
    assert "](ci-reuse.md)" in line
    block = _example()
    assert "hard-eng.py reuse --job " in block
    assert workflow_kinds(tmp_path, {WORKFLOW: block}, set()) == []
