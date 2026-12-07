"""E2E cleanup: run-id tagging helper, leftovers command check, and hosted E2E CI job gate."""

import json
import sys
from pathlib import Path

import pytest
from conftest import init
from whole_project import validate_whole_project


def test_run_tag_and_older_tag_helper() -> None:
    from e2e_cleanup import is_older_tag, run_tag

    tag = run_tag("12345")
    assert tag == "he-e2e-12345"
    assert is_older_tag("he-e2e-12340", "12345") is True
    assert is_older_tag("he-e2e-12345", "12345") is False
    assert is_older_tag("real-user-row", "12345") is False


def test_leftovers_check_fails_with_table_and_count_and_passes_on_zero(
    tmp_path: Path,
) -> None:
    from e2e_cleanup import check_leftovers

    script_dirty = tmp_path / "dirty.py"
    script_dirty.write_text('print(\'{"alerts": 3, "areas": 1}\')\n')
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps({"e2e": {"leftovers": [sys.executable, str(script_dirty)]}})
    )
    findings = check_leftovers(tmp_path, run_id="999")
    assert len(findings) == 1
    assert "alerts" in findings[0] and "3" in findings[0]
    assert "areas" in findings[0] and "1" in findings[0]

    script_clean = tmp_path / "clean.py"
    script_clean.write_text("print('0')\n")
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps({"e2e": {"leftovers": [sys.executable, str(script_clean)]}})
    )
    assert check_leftovers(tmp_path, run_id="999") == []


def test_hosted_e2e_job_without_leftovers_config_or_step_fails(
    tmp_path: Path,
) -> None:
    root = tmp_path / "hosted"
    init(root)
    (root / "README.md").write_text("app\n")
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": []})
    )
    wf = root / ".github/workflows/e2e.yml"
    wf.parent.mkdir(parents=True)
    wf.write_text(
        "name: Staging E2E\n"
        "on: [workflow_dispatch]\n"
        "jobs:\n"
        "  staging-e2e:\n"
        "    runs-on: ubuntu-latest\n"
        "    env:\n"
        "      E2E_BASE_URL: https://staging.example.test\n"
        "    steps:\n"
        "      - run: npx playwright test\n"
    )
    with pytest.raises(ValueError) as err:
        validate_whole_project(root)
    msg = str(err.value)
    assert "e2e.leftovers" in msg
    assert "e2e-cleanup" in msg


def test_hosted_e2e_job_with_leftovers_and_cleanup_step_and_local_e2e_pass(
    tmp_path: Path,
) -> None:
    root = tmp_path / "hosted-ok"
    init(root)
    (root / "README.md").write_text("app\n")
    (root / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [],
                "shared": [],
                "e2e": {"leftovers": ["python3", "scripts/leftovers.py"]},
            }
        )
    )
    wf = root / ".github/workflows/e2e.yml"
    wf.parent.mkdir(parents=True)
    wf.write_text(
        "name: Staging E2E\n"
        "on: [workflow_dispatch]\n"
        "jobs:\n"
        "  staging-e2e:\n"
        "    runs-on: ubuntu-latest\n"
        "    env:\n"
        "      E2E_BASE_URL: https://staging.example.test\n"
        "    steps:\n"
        "      - run: npx playwright test\n"
        "      - if: always()\n"
        "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
    )
    validate_whole_project(root)

    local = tmp_path / "local-e2e"
    init(local)
    (local / "README.md").write_text("app\n")
    (local / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": []})
    )
    lwf = local / ".github/workflows/e2e.yml"
    lwf.parent.mkdir(parents=True)
    lwf.write_text(
        "name: Local E2E\n"
        "on: [pull_request]\n"
        "jobs:\n"
        "  e2e:\n"
        "    runs-on: ubuntu-latest\n"
        "    env:\n"
        "      BASE_URL: http://127.0.0.1:3000\n"
        "    steps:\n"
        "      - run: npx playwright test\n"
    )
    validate_whole_project(local)


def _workflow_project(root: Path, workflow: str) -> Path:
    init(root)
    (root / "README.md").write_text("app\n")
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": []})
    )
    path = root / ".github/workflows/e2e.yml"
    path.parent.mkdir(parents=True)
    path.write_text(workflow)
    return root


def test_only_the_test_target_makes_an_e2e_job_hosted(tmp_path: Path) -> None:
    local = _workflow_project(
        tmp_path / "local",
        "name: E2E\n"
        "on: [pull_request]\n"
        "jobs:\n"
        "  local-stack:\n"
        "    runs-on: ubuntu-latest\n"
        "    env:\n"
        "      NODE_ENV: production\n"
        "    steps:\n"
        "      - run: curl -fsSL https://bun.sh/install | bash\n"
        "      - run: npx playwright install --with-deps chromium\n"
        "      - run: sh scripts/local-stack.sh e2e\n",
    )
    validate_whole_project(local)
    hosted = _workflow_project(
        tmp_path / "hosted",
        "name: E2E\n"
        "on: [workflow_dispatch]\n"
        "jobs:\n"
        "  e2e:\n"
        "    runs-on: ubuntu-latest\n"
        "    steps:\n"
        "      - run: npx playwright test\n"
        "        env:\n"
        "          PLAYWRIGHT_BASE_URL: ${{ secrets.STAGING_URL }}\n",
    )
    with pytest.raises(ValueError, match="e2e-cleanup"):
        validate_whole_project(hosted)
