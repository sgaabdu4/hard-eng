"""An installed workflow gains each step a newer template adds, once, and keeps its own changes."""

from pathlib import Path

import pytest
import yaml
from ci_setup import configure_ci
from conftest import SOURCE, WORKFLOW_TEMPLATE
from shards import without_record


def test_old_workflow_gains_docs_only_steps(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """Installed workflows skip tool setup for docs-only changes after an update; a workflow that old has no record of passed gates either, and gains both of its steps."""
    template = WORKFLOW_TEMPLATE.read_text()
    bare = without_record(template)
    impact = bare[
        bare.index("      - name: Find whether") : bare.index(
            "      - uses: oven-sh/setup-bun@"
        )
    ]
    scan = bare[
        bare.index("      - name: Run the secret") : bare.index(
            "      - name: Run required checks"
        )
    ]
    old = bare.replace(impact, "").replace(scan, "")
    old = old.replace(
        "        if: steps.impact.outputs.proven != 'true' && steps.impact.outputs.docs_only != 'true'\n",
        "",
    )
    assert migrated_workflow(tmp_path, old) == {
        ".github/workflows/hard-eng.yml": template
    }
    pre_proven = bare.replace(
        "        if: steps.impact.outputs.proven != 'true'\n", ""
    ).replace(
        "steps.impact.outputs.proven != 'true' && steps.impact.outputs.docs_only",
        "steps.impact.outputs.docs_only",
    )
    assert pre_proven != template
    assert migrated_workflow(tmp_path, pre_proven) == {
        ".github/workflows/hard-eng.yml": template
    }
    assert migrated_workflow(tmp_path, template) == {}
    assert "Docs-only CI steps not added" not in capsys.readouterr().err
    custom = old.replace("Run required checks", "Run project checks")
    assert migrated_workflow(tmp_path, custom) == {}
    assert "Docs-only CI steps not added" in capsys.readouterr().err


def migrated_workflow(root: Path, content: str) -> dict[str, str]:
    path = root / ".github/workflows/hard-eng.yml"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content)
    changes: dict[str, str] = {}
    configure_ci(root, SOURCE, {"packages": [], "shared": []}, changes)
    return changes


def test_every_template_step_that_runs_mise_has_a_token_mise_reads() -> None:
    """mise ignores GH_TOKEN; unauthenticated runners share a 60-call hourly limit."""
    workflow = yaml.safe_load(WORKFLOW_TEMPLATE.read_text())
    steps = [
        step
        for job in workflow["jobs"].values()
        for step in job["steps"]
        if " mise --no-config " in step.get("run", "")
    ]
    assert steps
    for step in steps:
        assert step["env"]["GITHUB_TOKEN"] == "${{ github.token }}", step["name"]


def test_docs_only_step_gains_the_token_mise_reads(tmp_path: Path) -> None:
    template = WORKFLOW_TEMPLATE.read_text()
    start = template.index("      - name: Run the secret scan for docs-only changes")
    token = "          GITHUB_TOKEN: ${{ github.token }}\n"
    old = template[:start] + template[start:].replace(token, "", 1)
    assert old.count(token) == template.count(token) - 1
    assert migrated_workflow(tmp_path, old) == {
        ".github/workflows/hard-eng.yml": template
    }
    own = template.replace(token, "          GITHUB_TOKEN: ${{ secrets.CI_TOKEN }}\n")
    for current in (template, own):
        assert migrated_workflow(tmp_path, current) == {}
