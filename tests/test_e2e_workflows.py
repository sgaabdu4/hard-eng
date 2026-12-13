"""Regression tests for hosted E2E workflow cleanup, run-ID matching and step scoping."""

from pathlib import Path

import pytest
from e2e_cleanup_cases import hosted_workflow, repo_with_files
from whole_project import validate_whole_project

_ROOT_HOSTED_PLAYWRIGHT = (
    'export default { use: { baseURL: "https://staging.example.test" } };\n'
)


@pytest.mark.parametrize(
    ("files", "should_pass", "match"),
    [
        (
            {
                ".github/workflows/e2e.yml": hosted_workflow(
                    "      - if: always()\n"
                    "        run: |\n"
                    '          if [ "${{ steps.e2e.outcome }}" = "success" ]; then\n'
                    "            python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "          fi\n"
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": hosted_workflow(
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup || true\n"
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": hosted_workflow(
                    "      - if: always()\n"
                    "        run: |\n"
                    "          cat <<'EOF' >> \"$GITHUB_STEP_SUMMARY\"\n"
                    "          Don't forget to check the report\n"
                    "          EOF\n"
                    "          python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": hosted_workflow(
                    "      - if: always()\n"
                    "        run: |\n"
                    "          cd apps/staff\n"
                    "          python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": hosted_workflow(
                    "      - if: always()\n"
                    "        run: uv run --directory apps/staff python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - if: always()\n"
                    '        run: bash -c "python3 .hooks/hard-eng.py e2e-cleanup && npx playwright test"\n'
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "  cleanup:\n"
                    "    needs: staging-e2e\n"
                    "    if: always()\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "      HARD_ENG_E2E_RUN_ID: staff-${{ github.run_id }}\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "  cleanup:\n"
                    "    needs: staging-e2e\n"
                    "    if: always()\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    '      - run: python3 .hooks/hard-eng.py e2e-cleanup --run-id "${{ github.run_id }}"\n'
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "      HARD_ENG_E2E_RUN_ID: staff-${{ github.run_id }}\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    '        run: python3 .hooks/hard-eng.py e2e-cleanup --run-id "${{ github.run_id }}"\n'
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                "apps/staff/package.json": '{"name":"staff","scripts":{"browser:run":"playwright test"}}\n',
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npm test\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "      - run: npm --prefix apps/staff run browser:run\n"
                ),
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                "package.json": (
                    '{"name":"app","scripts":{'
                    '"browser:run":"playwright install && playwright test",'
                    '"archive:report":"tar -czf report.tar.gz playwright-report"'
                    "}}\n"
                ),
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npm run browser:run\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "      - run: npm run archive:report\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                "package.json": (
                    '{"name":"app","scripts":{'
                    '"browser:staging":"playwright test --config playwright.config.ts e2e/staging"'
                    "}}\n"
                ),
                "playwright.config.ts": 'export default { testDir: "e2e" };\n',
                "e2e/staging/smoke.spec.ts": 'import { test } from "@playwright/test";\ntest("ok", async () => {});\n',
                "e2e/local/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("local", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npm run browser:staging\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                "playwright.config.ts": 'export default { testDir: "apps/staff/e2e" };\n',
                "e2e/readme.txt": "placeholder\n",
                "apps/staff/e2e/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("staff", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test --config playwright.config.ts e2e\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                "playwright.config.ts": _ROOT_HOSTED_PLAYWRIGHT,
                ".github/workflows/e2e.yml": (
                    "name: Staging E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  staging-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                ),
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: QA E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  qa-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: E2E_BASE_URL=https://qa.example.test npx playwright test\n"
                )
            },
            False,
            "e2e-cleanup",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: Mixed E2E\n"
                    "on: [workflow_dispatch]\n"
                    "jobs:\n"
                    "  mixed-e2e:\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: npx playwright test e2e/local\n"
                    "        env:\n"
                    "          E2E_BASE_URL: http://127.0.0.1:3000\n"
                    "      - run: npx playwright test e2e/staging\n"
                    "        env:\n"
                    "          E2E_BASE_URL: https://staging.example.test\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
                "e2e/staging/smoke.spec.ts": 'import { test } from "@playwright/test";\ntest("ok", async () => {});\n',
                "e2e/local/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("local", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            True,
            "",
        ),
    ],
    ids=[
        "fail-shell-if-guarded-cleanup",
        "fail-cleanup-or-true-swallows-exit",
        "ok-heredoc-apostrophe-before-cleanup",
        "fail-cd-subdir-before-cleanup",
        "fail-uv-run-directory-subdir-cleanup",
        "fail-bash-c-cleanup-then-playwright",
        "ok-downstream-cleanup-job-with-hosted-base-url",
        "fail-downstream-cleanup-mismatched-run-id",
        "fail-same-job-cleanup-mismatched-run-id",
        "fail-cleanup-before-npm-prefix-browser-run",
        "ok-package-script-install-and-test-before-archive-script",
        "ok-package-script-selector-narrows-hosted-scope",
        "fail-root-dir-does-not-hijack-testdir-selector",
        "fail-workflow-using-hosted-playwright-config-needs-cleanup",
        "fail-inline-hosted-env-override-needs-cleanup",
        "ok-mixed-job-keeps-local-step-specs-local",
    ],
)
def test_hosted_e2e_workflow_round5_cases(
    tmp_path: Path, files: dict[str, str], should_pass: bool, match: str
) -> None:
    root = repo_with_files(tmp_path / "wf-r5", files)
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match=match):
            validate_whole_project(root)
