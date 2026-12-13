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
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: bash scripts/run-browser-tests.sh\n"
                    "      - run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
                "scripts/run-browser-tests.sh": "#!/usr/bin/env bash\nnpx playwright test\n",
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        run: |\n"
                    "          run_cleanup() {\n"
                    "            python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "          }\n"
                    "          echo done\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup 2>&1 | tee cleanup.log\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        continue-on-error: true\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "  cleanup:\n"
                    "    needs: e2e\n"
                    "    if: always()\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - uses: actions/checkout@v4\n"
                    "      - uses: actions/download-artifact@v4\n"
                    "      - run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        run: |\n"
                    "          cd -- apps/staff\n"
                    "          python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        run: uv run --project apps/staff python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\n"
                    "env:\n"
                    "  HARD_ENG_E2E_RUN_ID: staff-${{ github.run_id }}\n"
                    "jobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    '        run: python3 .hooks/hard-eng.py e2e-cleanup --run-id "${{ github.run_id }}"\n'
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "      HARD_ENG_E2E_RUN_ID: base-${{ github.run_id }}\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "        env:\n"
                    "          HARD_ENG_E2E_RUN_ID: staff-${{ github.run_id }}\n"
                    "      - if: always()\n"
                    '        run: python3 .hooks/hard-eng.py e2e-cleanup --run-id "base-${{ github.run_id }}"\n'
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\n"
                    "env:\n"
                    "  HARD_ENG_E2E_RUN_ID: staff-${{ github.run_id }}\n"
                    "jobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "  cleanup:\n"
                    "    needs: e2e\n"
                    "    if: always()\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - uses: actions/checkout@v4\n"
                    "      - run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "      HARD_ENG_E2E_RUN_ID: staff-${{ github.run_id }}\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "  cleanup:\n"
                    "    needs: e2e\n"
                    "    if: always()\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - uses: actions/checkout@v4\n"
                    "      - run: |\n"
                    "          python3 .hooks/hard-eng.py e2e-cleanup\n"
                    '          export HARD_ENG_E2E_RUN_ID="staff-${{ github.run_id }}"\n'
                    "          echo done\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: npm run browser:qa\n"
                ),
                "package.json": '{"scripts": {"browser:qa": "E2E_BASE_URL=https://qa.example.test playwright test"}}\n',
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: |\n"
                    "          E2E_BASE_URL=https://qa.example.test npx playwright test\n"
                    "          E2E_BASE_URL=http://localhost:3000 npx playwright test\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: npx cypress run --config baseUrl=https://qa.example.test\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: npm --prefix apps/staff run browser:run\n"
                ),
                "apps/staff/package.json": '{"scripts": {"browser:run": "playwright test"}}\n',
                "apps/staff/playwright.config.ts": 'export default { use: { baseURL: "https://staging.example.test" } };\n',
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                ),
                "playwright.config.ts": "export default { use: { baseURL: `http://127.0.0.1:${process.env.E2E_PORT ?? 3000}` } };\n",
                "playwright.staging.config.ts": 'export default { testDir: "e2e/staging", use: { baseURL: "https://staging.example.test" } };\n',
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
                "playwright.config.ts": 'export default { testDir: "e2e/staging", use: { baseURL: "https://staging.example.test" } };\n',
                "e2e/staging/smoke.spec.ts": 'import { test } from "@playwright/test";\ntest("ok", async () => {});\n',
                "e2e/local/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("local", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npm run browser:run -- e2e/staging\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
                "package.json": '{"scripts": {"browser:run": "npm run browser:inner", "browser:inner": "playwright test"}}\n',
                "e2e/staging/smoke.spec.ts": 'import { test } from "@playwright/test";\ntest("ok", async () => {});\n',
                "e2e/local/password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("local", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test --config playwright.config.ts admin\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                ),
                "playwright.config.ts": (
                    "export default {\n"
                    "  projects: [\n"
                    '    { name: "a", testDir: "e2e/a" },\n'
                    '    { name: "b", testDir: "e2e/b" },\n'
                    "  ],\n"
                    "};\n"
                ),
                "e2e/a/admin/smoke.spec.ts": 'import { test } from "@playwright/test";\ntest("ok", async () => {});\n',
                "e2e/b/admin/staff.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("mutates", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n"
                    "      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "      - run: npm run e2e:report\n"
                    "      - run: npx cypress cache list\n"
                    "      - run: npx vitest run\n"
                ),
                "package.json": '{"scripts": {"e2e:report": "tar -czf report.tar.gz playwright-report"}}\n',
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: npx playwright test --config playwright.config.ts --project local\n"
                ),
                "playwright.config.ts": (
                    "export default {\n"
                    '  use: { baseURL: "https://staging.example.test" },\n'
                    "  projects: [\n"
                    '    { name: "local", testDir: "e2e/local", use: { baseURL: `http://127.0.0.1:${process.env.E2E_PORT ?? 3000}` } },\n'
                    '    { name: "staging", testDir: "e2e/staging" },\n'
                    "  ],\n"
                    "};\n"
                ),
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
        "fail-custom-shell-script-cleanup-no-always",
        "fail-cleanup-in-uncalled-shell-function",
        "fail-cleanup-piped-to-tee-without-pipefail",
        "fail-cleanup-step-continue-on-error",
        "fail-downstream-download-before-unguarded-cleanup",
        "fail-cd-double-dash-before-cleanup",
        "ok-uv-run-project-from-root",
        "fail-workflow-env-run-id-mismatch",
        "fail-step-override-run-id-mismatch",
        "ok-downstream-inherits-workflow-run-id",
        "fail-export-run-id-after-cleanup",
        "fail-npm-script-inline-hosted-url",
        "fail-hosted-then-local-inline-same-step",
        "fail-cypress-config-flag-hosted-baseurl",
        "fail-npm-prefix-hosted-default-config",
        "ok-local-default-config-beside-staging-variant",
        "ok-default-config-testdir-scopes-hosted-specs",
        "ok-npm-script-forwarded-filter-and-alias-scope",
        "fail-playwright-filter-matches-two-projects",
        "ok-post-cleanup-report-script-cypress-cache-vitest",
        "ok-workflow-project-flag-selects-local-project",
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


@pytest.mark.parametrize(
    ("files", "should_pass", "match"),
    [
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup |& tee cleanup.log\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        shell: bash\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup 2>&1 | tee cleanup.log\n"
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        continue-on-error: ${{ inputs.allow_failure }}\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "  cleanup:\n"
                    "    needs: e2e\n"
                    "    if: always()\n"
                    "    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - uses: actions/checkout@v4\n"
                    "      - uses: actions/cache@v4\n"
                    "        with:\n          fail-on-cache-miss: true\n"
                    "      - run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        run: |\n"
                    "          mkdir -p reports && cd apps/staff\n"
                    "          python3 .hooks/hard-eng.py e2e-cleanup\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - env:\n          HARD_ENG_E2E_RUN_ID: staff-42\n"
                    "        run: HARD_ENG_E2E_RUN_ID=staging-42 npx playwright test\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup --run-id staff-42\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "      HARD_ENG_E2E_RUN_ID: staff-42\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    '        run: python3 .hooks/hard-eng.py e2e-cleanup --run-id "$HARD_ENG_E2E_RUN_ID"\n'
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "      - run: bash scripts/run-browser-tests.sh\n"
                ),
                "scripts/run-browser-tests.sh": "#!/usr/bin/env bash\nnpx playwright test\n",
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "      - run: pytest tests/unit\n"
                    "      - run: make e2e-report\n"
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: scripts/local-stack.sh e2e\n"
                    "      - run: npx playwright test\n"
                    "        env:\n          E2E_BASE_URL: https://staging.example.test\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: npx playwright test\n"
                    "  cleanup:\n"
                    "    needs: e2e\n"
                    "    if: always()\n"
                    "    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - uses: actions/checkout@v4\n"
                    "      - run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "      - run: echo done >> $GITHUB_STEP_SUMMARY\n"
                )
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/browser.yml": (
                    "name: Browser tests\non: push\njobs:\n  browser:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - run: pytest tests/browser\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: env E2E_BASE_URL=https://qa.example.test npx playwright test\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    steps:\n"
                    "      - run: npx cypress run --config-file cypress.qa.config.ts\n"
                ),
                "cypress.qa.config.ts": 'export default { e2e: { baseUrl: "https://qa.example.test" } };\n',
            },
            False,
            r"if: always\(\)",
        ),
        (
            {
                ".github/workflows/e2e.yml": (
                    "name: e2e\non: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n"
                    "    env:\n      E2E_BASE_URL: https://staging.example.test\n"
                    "    steps:\n"
                    "      - if: always()\n"
                    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
                    "      - run: npm exec -- playwright test\n"
                )
            },
            False,
            r"if: always\(\)",
        ),
    ],
    ids=[
        "fail-cleanup-pipe-ampersand-tee",
        "ok-cleanup-piped-to-tee-under-shell-bash",
        "fail-cleanup-step-continue-on-error-expr",
        "fail-downstream-cache-before-unguarded-cleanup",
        "fail-chained-cd-before-cleanup",
        "fail-step-env-overridden-by-inline-run-id",
        "ok-cleanup-run-id-shell-var-expansion",
        "fail-cleanup-before-custom-shell-wrapper",
        "ok-post-cleanup-unit-pytest-and-make-report",
        "fail-local-stack-step-beside-hosted-playwright",
        "ok-downstream-cleanup-with-summary-run-step-after",
        "fail-browser-tests-pytest-with-e2e-base-url",
        "fail-env-prefix-hosted-url",
        "fail-cypress-config-file-hosted",
        "fail-npm-exec-double-dash-after-cleanup",
    ],
)
def test_hosted_e2e_workflow_round7_cases(
    tmp_path: Path, files: dict[str, str], should_pass: bool, match: str
) -> None:
    root = repo_with_files(tmp_path / "wf-r7", files)
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match=match):
            validate_whole_project(root)
