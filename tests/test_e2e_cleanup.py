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


def _repo_with_files(root: Path, files: dict[str, str]) -> Path:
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
    for rel, content in files.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)
    return root


def _hosted_workflow(steps: str, extra: str = "") -> str:
    return (
        "name: Staging E2E\n"
        "on: [workflow_dispatch]\n"
        "jobs:\n"
        "  staging-e2e:\n"
        "    runs-on: ubuntu-latest\n"
        "    env:\n"
        "      E2E_BASE_URL: https://staging.example.test\n"
        "    steps:\n"
        "      - run: npx playwright test\n"
        f"{steps}{extra}"
    )


HOSTED_CLEAN_WORKFLOW = _hosted_workflow(
    "      - if: always()\n        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
)


@pytest.mark.parametrize(
    ("rel", "content"),
    [
        (
            "playwright.config.ts",
            (
                'import { defineConfig } from "@playwright/test";\n'
                "export default defineConfig({\n"
                '  webServer: { command: "npm run dev", url: "http://localhost:3000" },\n'
                "});\n"
            ),
        ),
        (
            "playwright.config.ts",
            (
                'import { defineConfig } from "@playwright/test";\n'
                "export default defineConfig({\n"
                '  webServer: { command: "npm run dev", port: 4173 },\n'
                "});\n"
            ),
        ),
        (
            "cypress.config.ts",
            (
                'import { defineConfig } from "cypress";\n'
                'export default defineConfig({ e2e: { baseUrl: "http://127.0.0.1:3000" } });\n'
            ),
        ),
        (
            "scripts/e2e.sh",
            "#!/bin/sh\nPORT=3000 npm run dev &\nwait-on http://localhost:3000\n",
        ),
        (
            "package.json",
            json.dumps(
                {
                    "name": "app",
                    "scripts": {"test:e2e": "vite --port 5173 & playwright test"},
                }
            ),
        ),
    ],
    ids=[
        "playwright-url",
        "playwright-port",
        "cypress-url",
        "shell-script",
        "package-script",
    ],
)
def test_local_e2e_config_with_hardcoded_port_fails(
    tmp_path: Path, rel: str, content: str
) -> None:
    root = _repo_with_files(tmp_path / "fixed", {rel: content})
    with pytest.raises(ValueError, match="E2E-PORTS"):
        validate_whole_project(root)


@pytest.mark.parametrize(
    ("rel", "content", "should_pass"),
    [
        (
            "playwright.config.ts",
            (
                "const port = Number(process.env.E2E_PORT ?? 3000);\n"
                "export default {\n"
                "  use: { baseURL: `http://127.0.0.1:${port}` },\n"
                "  webServer: { command: `PORT=${port} npm run dev`, url: `http://127.0.0.1:${port}` },\n"
                "};\n"
            ),
            True,
        ),
        (
            "playwright.config.ts",
            (
                "const DEFAULT_PORT = 3000;\n"
                "const port = Number(process.env.E2E_PORT ?? DEFAULT_PORT);\n"
                "export default {\n"
                "  webServer: { command: `PORT=${port} npm run dev`, port },\n"
                "};\n"
            ),
            True,
        ),
        (
            "playwright.config.ts",
            (
                "export default {\n"
                "  use: {\n"
                "    baseURL:\n"
                "      process.env.PLAYWRIGHT_BASE_URL ||\n"
                '      "http://localhost:3000",\n'
                "  },\n"
                "};\n"
            ),
            True,
        ),
        (
            "playwright.config.ts",
            (
                "const port = await getPort({ port: 3000 });\n"
                "export default {\n"
                "  webServer: { command: `PORT=${port} npm run dev`, port },\n"
                "};\n"
            ),
            True,
        ),
        (
            "playwright.config.ts",
            (
                "export default {\n"
                '  webServer: { command: "npm run dev", port: 0 },\n'
                "};\n"
            ),
            True,
        ),
        (
            "cypress.config.ts",
            (
                "export default {\n"
                '  e2e: { baseUrl: process.env.CYPRESS_BASE_URL || "http://localhost:3000" },\n'
                "};\n"
            ),
            True,
        ),
        (
            "scripts/e2e.sh",
            (
                "#!/bin/sh\n"
                'PORT="${E2E_PORT:-3000}"\n'
                'BASE_URL="${E2E_BASE_URL:-http://localhost:3000}"\n'
                'npm run dev -- --port "$PORT" &\n'
            ),
            True,
        ),
        (
            "scripts/e2e.sh",
            (
                "#!/bin/sh\n"
                "PORT=$(python3 -c 'import socket; s=socket.socket(); s.bind((\"127.0.0.1\",0)); print(s.getsockname()[1]); s.close()')\n"
                'PORT="$PORT" npm run dev &\n'
            ),
            True,
        ),
        (
            "playwright.config.ts",
            (
                "export default {\n"
                '  // url: "http://localhost:3000"\n'
                '  use: { baseURL: "https://staging.example.test" },\n'
                "};\n"
            ),
            True,
        ),
        (
            "playwright.config.ts",
            (
                "export default {\n"
                "  workers: process.env.CI ? 1 : undefined,\n"
                '  webServer: { command: "npm run dev", url: "http://localhost:3000" },\n'
                "};\n"
            ),
            False,
        ),
        (
            "playwright.config.ts",
            (
                "export default {\n"
                '  use: { baseURL: process.env.BASE_URL ?? "http://localhost:3000" },\n'
                '  webServer: { command: "npm run dev", url: "http://localhost:3000" },\n'
                "};\n"
            ),
            False,
        ),
        (
            "playwright.config.ts",
            (
                "const port = Number(process.env.E2E_PORT ?? 3000);\n"
                "export default {\n"
                '  webServer: { command: "vite --port 3000", url: `http://localhost:${port}` },\n'
                "};\n"
            ),
            False,
        ),
        (
            "playwright.config.ts",
            (
                "const PORT = 3000;\n"
                "export default {\n"
                "  use: { baseURL: `http://localhost:${PORT}` },\n"
                "  webServer: { command: `PORT=${PORT} npm run dev`, port: PORT },\n"
                "};\n"
            ),
            False,
        ),
        (
            "playwright.config.ts",
            (
                "export default {\n"
                '  webServer: { command: "npm run dev", port: process.env.CI ? 4173 : 3000 },\n'
                "};\n"
            ),
            False,
        ),
        (
            "playwright.config.ts",
            (
                "const unused = await getFreePort();\n"
                "export default {\n"
                '  webServer: { command: "npm run dev", port: 3000 },\n'
                "};\n"
            ),
            False,
        ),
    ],
    ids=[
        "ok-env-port",
        "ok-default-const-with-env",
        "ok-multiline-env-fallback",
        "ok-getport-hint",
        "ok-ephemeral-zero",
        "ok-cypress-env",
        "ok-shell-env",
        "ok-shell-free-port",
        "ok-hosted-and-comment",
        "miss-ci-env-only",
        "miss-partial-webserver-url",
        "miss-command-port-flag",
        "miss-const-port-no-env",
        "miss-ci-ternary-port",
        "miss-unused-free-port-helper",
    ],
)
def test_local_e2e_port_env_and_free_port_forms_and_near_misses(
    tmp_path: Path, rel: str, content: str, should_pass: bool
) -> None:
    root = _repo_with_files(tmp_path / "case", {rel: content})
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match="E2E-PORTS"):
            validate_whole_project(root)


@pytest.mark.parametrize(
    ("rel", "content", "should_pass"),
    [
        ("scripts/e2e.sh", "#!/bin/sh\npkill -f vite\n", False),
        ("scripts/e2e.sh", "#!/bin/sh\nkillall node\n", False),
        ("scripts/e2e.sh", "#!/bin/sh\nfuser -k 3000/tcp\n", False),
        ("scripts/e2e.sh", '#!/bin/sh\nlsof -ti:"$PORT" | xargs kill -9\n', False),
        ("scripts/e2e.sh", "#!/bin/sh\nkill -9 $(lsof -t -i:3000)\n", False),
        ("scripts/e2e.sh", "#!/bin/sh\nnpx kill-port 3000\n", False),
        ("scripts/e2e.sh", "#!/bin/sh\npgrep -f next | xargs kill\n", False),
        ("scripts/e2e.sh", "#!/bin/sh\ntaskkill /F /IM node.exe\n", False),
        (
            "e2e/global-teardown.ts",
            (
                'import { execSync } from "node:child_process";\n'
                'export default function teardown() { execSync("pkill -f next"); }\n'
            ),
            False,
        ),
        (
            "e2e/global-teardown.ts",
            (
                'import killPort from "kill-port";\n'
                "export default async function teardown() { await killPort(Number(process.env.E2E_PORT)); }\n"
            ),
            False,
        ),
        (
            "package.json",
            json.dumps({"name": "app", "scripts": {"e2e:stop": "fuser -k 3000/tcp"}}),
            False,
        ),
        (
            "scripts/e2e.sh",
            (
                '#!/bin/sh\nPORT="${E2E_PORT:-3000}"\nnpm run dev -- --port "$PORT" &\n'
                "SERVER_PID=$!\ntrap 'kill \"$SERVER_PID\"' EXIT\n"
            ),
            True,
        ),
        (
            "scripts/e2e.sh",
            (
                '#!/bin/sh\n# Do not run pkill -f vite\nlsof -i :"$PORT" >/dev/null 2>&1 || true\n'
                'taskkill /PID "$SERVER_PID" /T /F\n'
            ),
            True,
        ),
        (
            "e2e/global-teardown.ts",
            'export default function teardown(pid: number) { process.kill(pid, "SIGTERM"); }\n',
            True,
        ),
    ],
    ids=[
        "fail-pkill",
        "fail-killall",
        "fail-fuser",
        "fail-lsof-xargs-kill",
        "fail-kill-lsof-subshell",
        "fail-kill-port-cli",
        "fail-pgrep-kill",
        "fail-taskkill-image",
        "fail-ts-pkill",
        "fail-ts-killport",
        "fail-pkg-fuser",
        "ok-own-pid-trap",
        "ok-lsof-probe-and-taskkill-pid",
        "ok-ts-process-kill",
    ],
)
def test_e2e_teardown_killing_by_port_or_name_fails_and_own_pid_passes(
    tmp_path: Path, rel: str, content: str, should_pass: bool
) -> None:
    root = _repo_with_files(tmp_path / "teardown", {rel: content})
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match="E2E-PORTS"):
            validate_whole_project(root)


@pytest.mark.parametrize(
    ("workflow", "should_pass"),
    [
        (
            _hosted_workflow("      - run: python3 .hooks/hard-eng.py e2e-cleanup\n"),
            False,
        ),
        (
            _hosted_workflow(
                "      - if: failure()\n        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
            ),
            False,
        ),
        (
            _hosted_workflow(
                "",
                "  cleanup:\n"
                "    needs: staging-e2e\n"
                "    runs-on: ubuntu-latest\n"
                "    steps:\n"
                "      - run: python3 .hooks/hard-eng.py e2e-cleanup\n",
            ),
            False,
        ),
        (
            _hosted_workflow(
                "      - if: ${{ always() }}\n        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
            ),
            True,
        ),
        (
            _hosted_workflow(
                "",
                "  cleanup:\n"
                "    needs: staging-e2e\n"
                "    if: always()\n"
                "    runs-on: ubuntu-latest\n"
                "    steps:\n"
                "      - run: python3 .hooks/hard-eng.py e2e-cleanup\n",
            ),
            True,
        ),
    ],
    ids=[
        "fail-missing-if",
        "fail-failure-only",
        "fail-needs-job-without-always",
        "ok-expr-always",
        "ok-needs-job-with-always",
    ],
)
def test_hosted_e2e_cleanup_step_requires_if_always(
    tmp_path: Path, workflow: str, should_pass: bool
) -> None:
    root = _repo_with_files(tmp_path / "ci", {".github/workflows/e2e.yml": workflow})
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match=r"always\(\)"):
            validate_whole_project(root)


@pytest.mark.parametrize(
    ("files", "expected_kind"),
    [
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/staff-password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("staff changes password", async () => {\n'
                    '  await auth.updatePassword("old", "temp-pass");\n'
                    "});\n"
                ),
            },
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/staff-ui-password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("staff updates password in UI", async ({ page }) => {\n'
                    '  await page.getByLabel("New password").fill("Temp123!");\n'
                    '  await page.getByRole("button", { name: "Change password" }).click();\n'
                    "});\n"
                ),
            },
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/staff-role.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("promotes staff member", async () => {\n'
                    '  await db.from("profiles").update({ role: "admin" });\n'
                    "});\n"
                ),
            },
            "role",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/staff-session.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("revokes all sessions", async () => {\n'
                    '  await supabase.auth.signOut({ scope: "global" });\n'
                    "});\n"
                ),
            },
            "session",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_staff_password.py": (
                    "def test_staff_password() -> None:\n"
                    '    auth.update_password("staff", "temp")\n'
                ),
            },
            "password",
        ),
        (
            {
                "playwright.staging.config.ts": (
                    'export default { use: { baseURL: "https://staging.example.test" } };\n'
                ),
                "e2e/roles.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("changes role", async ({ request }) => {\n'
                    '  await request.patch("/api/users/1/role", { data: { role: "admin" } });\n'
                    "});\n"
                ),
            },
            "role",
        ),
    ],
    ids=[
        "password-sdk",
        "password-ui",
        "role-db-update",
        "session-global-signout",
        "python-password",
        "hosted-config-no-workflow",
    ],
)
def test_hosted_e2e_spec_mutating_account_state_requires_always_run_restore(
    tmp_path: Path, files: dict[str, str], expected_kind: str
) -> None:
    from e2e_cleanup import e2e_cleanup_hits

    root = _repo_with_files(tmp_path / "hosted-spec", files)
    hits = e2e_cleanup_hits(root, files)
    assert any(expected_kind in hit for hit in hits), hits
    with pytest.raises(ValueError, match=expected_kind):
        validate_whole_project(root)


@pytest.mark.parametrize(
    ("files", "should_pass", "match"),
    [
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/staff-password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("restores password in finally", async () => {\n'
                    "  try {\n"
                    '    await supabase.auth.admin.updateUserById(id, { password: "tmp" });\n'
                    "  } finally {\n"
                    '    await supabase.auth.admin.updateUserById(id, { password: "orig" });\n'
                    "  }\n"
                    "});\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/staff-role.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test.afterAll(async () => { await updateRole(id, "staff"); });\n'
                    'test("changes role", async () => { await updateRole(id, "admin"); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "cypress/e2e/role.cy.ts": (
                    'describe("staff role", () => {\n'
                    '  after(() => { cy.request("PATCH", "/api/users/1/role", { role: "staff" }); });\n'
                    '  it("updates role", () => { cy.request("PATCH", "/api/users/1/role", { role: "admin" }); });\n'
                    "});\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/session.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    "test.afterEach(async () => { await signInAsStaff(); });\n"
                    'test("revokes sessions", async () => { await account.deleteSessions(); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_staff.py": (
                    "def test_password_reset() -> None:\n"
                    "    try:\n"
                    '        auth.update_password("staff", "tmp")\n'
                    "    finally:\n"
                    '        auth.update_password("staff", "orig")\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/login.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    "test.beforeEach(async ({ request }) => {\n"
                    '  await request.post("/account/sessions/email", { data: { email, password } });\n'
                    "});\n"
                    'test("normal sign in", async ({ page }) => {\n'
                    '  await page.getByLabel("Password").fill(process.env.STAFF_PW!);\n'
                    '  await page.getByRole("button", { name: "Sign in" }).click();\n'
                    "  await supabase.auth.signInWithPassword({ email, password });\n"
                    "  // await auth.updatePassword(oldPw, newPw);\n"
                    "});\n"
                ),
            },
            True,
            "",
        ),
        (
            {
                "e2e/local-password.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("local password", async () => { await auth.updatePassword("a", "b"); });\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/inline-restore.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("inline restore", async () => {\n'
                    '  await auth.updatePassword("orig", "tmp");\n'
                    '  await auth.updatePassword("tmp", "orig");\n'
                    "});\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/catch-only.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("catch only", async () => {\n'
                    '  try { await auth.updatePassword("orig", "tmp"); }\n'
                    '  catch { await auth.updatePassword("tmp", "orig"); }\n'
                    "});\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/unrelated-finally.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("unrelated finally", async ({ page }) => {\n'
                    '  try { await auth.updatePassword("orig", "tmp"); }\n'
                    "  finally { await page.close(); }\n"
                    "});\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/sibling-describe.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test.describe("other", () => {\n'
                    "  test.afterAll(async () => { await restorePassword(); });\n"
                    '  test("noop", async () => {});\n'
                    "});\n"
                    'test.describe("mutates", () => {\n'
                    '  test("changes password", async () => { await auth.updatePassword("a", "b"); });\n'
                    "});\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/after-try.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("mutates after try", async () => {\n'
                    "  try { await checkBanner(); }\n"
                    "  finally { await restorePassword(); }\n"
                    '  await auth.updatePassword("a", "b");\n'
                    "});\n"
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/partial-restore.spec.ts": (
                    'import { test } from "@playwright/test";\n'
                    'test("restores only password", async () => {\n'
                    "  try {\n"
                    '    await auth.updatePassword("orig", "tmp");\n'
                    '    await updateRole(id, "admin");\n'
                    "  } finally {\n"
                    '    await auth.updatePassword("tmp", "orig");\n'
                    "  }\n"
                    "});\n"
                ),
            },
            False,
            "role",
        ),
    ],
    ids=[
        "ok-finally-password",
        "ok-afterall-role",
        "ok-cypress-after-role",
        "ok-aftereach-session",
        "ok-python-finally",
        "ok-normal-login-and-comment",
        "ok-local-only-suite",
        "miss-inline-restore",
        "miss-catch-only",
        "miss-unrelated-finally",
        "miss-sibling-describe",
        "miss-mutates-after-try",
        "miss-partial-restore",
    ],
)
def test_hosted_e2e_account_restore_valid_forms_and_near_misses(
    tmp_path: Path, files: dict[str, str], should_pass: bool, match: str
) -> None:
    from e2e_cleanup import check_leftovers

    root = _repo_with_files(tmp_path / "restore-case", files)
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match=match):
            validate_whole_project(root)

    if "e2e/staff-password.spec.ts" in files:
        script = tmp_path / "account_leftovers.py"
        script.write_text('print(\'{"rows": 0, "staff_passwords": 1}\')\n')
        (root / "hard-eng.gates.json").write_text(
            json.dumps({"e2e": {"leftovers": [sys.executable, str(script)]}})
        )
        findings = check_leftovers(root, run_id="100")
        assert findings == ["e2e leftovers remain: staff_passwords: 1"]


@pytest.mark.parametrize(
    ("files", "should_pass", "match"),
    [
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_yield.py": (
                    "import pytest\n"
                    "@pytest.fixture\n"
                    "def staff_password():\n"
                    "    yield\n"
                    '    auth.update_password("staff", "orig")\n'
                    "def test_change(staff_password) -> None:\n"
                    '    auth.update_password("staff", "tmp")\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/conftest.py": (
                    "import pytest\n"
                    "@pytest.fixture(autouse=True)\n"
                    "def restore_staff():\n"
                    "    yield\n"
                    '    auth.update_password("staff", "orig")\n'
                ),
                "e2e/test_conftest.py": (
                    "def test_change() -> None:\n"
                    '    auth.update_password("staff", "tmp")\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/conftest.py": (
                    "import pytest\n"
                    "@pytest.fixture\n"
                    "def role_guard():\n"
                    "    yield\n"
                    '    update_role("staff", "member")\n'
                ),
                "e2e/test_conftest_param.py": (
                    "def test_role(role_guard) -> None:\n"
                    '    update_role("staff", "admin")\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_finalizer.py": (
                    "def _restore() -> None:\n"
                    '    auth.update_password("staff", "orig")\n'
                    "def test_change(request) -> None:\n"
                    "    request.addfinalizer(_restore)\n"
                    '    auth.update_password("staff", "tmp")\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_addcleanup.py": (
                    "import unittest\n"
                    "class StaffCase(unittest.TestCase):\n"
                    "    def test_change(self) -> None:\n"
                    '        self.addCleanup(auth.update_password, "staff", "orig")\n'
                    '        auth.update_password("staff", "tmp")\n'
                ),
            },
            True,
            "",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_unused_fixture.py": (
                    "import pytest\n"
                    "@pytest.fixture\n"
                    "def staff_password():\n"
                    "    yield\n"
                    '    auth.update_password("staff", "orig")\n'
                    "def test_change() -> None:\n"
                    '    auth.update_password("staff", "tmp")\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_setup_only_yield.py": (
                    "import pytest\n"
                    "@pytest.fixture\n"
                    "def staff_password():\n"
                    '    auth.update_password("staff", "orig")\n'
                    "    yield\n"
                    "    page.close()\n"
                    "def test_change(staff_password) -> None:\n"
                    '    auth.update_password("staff", "tmp")\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_unrelated_finalizer.py": (
                    "def test_change(request) -> None:\n"
                    "    request.addfinalizer(page.close)\n"
                    '    auth.update_password("staff", "tmp")\n'
                ),
            },
            False,
            "password",
        ),
        (
            {
                ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
                "e2e/test_unrelated_addcleanup.py": (
                    "import unittest\n"
                    "class StaffCase(unittest.TestCase):\n"
                    "    def test_change(self) -> None:\n"
                    "        self.addCleanup(page.close)\n"
                    '        auth.update_password("staff", "tmp")\n'
                ),
            },
            False,
            "password",
        ),
    ],
    ids=[
        "ok-yield-fixture",
        "ok-conftest-autouse",
        "ok-conftest-param",
        "ok-request-addfinalizer",
        "ok-unittest-addcleanup",
        "miss-unused-yield-fixture",
        "miss-setup-only-yield-fixture",
        "miss-unrelated-finalizer",
        "miss-unrelated-addcleanup",
    ],
)
def test_hosted_python_e2e_accepts_pytest_yield_finalizer_addcleanup_and_conftest(
    tmp_path: Path, files: dict[str, str], should_pass: bool, match: str
) -> None:
    root = _repo_with_files(tmp_path / "py-teardown", files)
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match=match):
            validate_whole_project(root)


@pytest.mark.parametrize(
    ("content", "should_pass"),
    [
        (
            (
                "const FALLBACK_PORT = 3000;\n"
                "server.listen({ port: 0 });\n"
                "export default { webServer: { command: `PORT=${port} npm run dev`, port } };\n"
            ),
            True,
        ),
        (
            (
                "const FALLBACK_PORT = 3000;\n"
                "const options = { host: '127.0.0.1', port: 0 };\n"
                "export default { webServer: { command: `PORT=${port} npm run dev`, port: 0 } };\n"
            ),
            True,
        ),
        (
            (
                "const baseURL = server.listen({ port: 0 }) ? dynamicUrl : 'http://localhost:3000';\n"
                "export default { use: { baseURL } };\n"
            ),
            True,
        ),
        (
            (
                "const FALLBACK_PORT = 3000;\n"
                "server.listen({ port: 0 });\n"
                'export default { webServer: { command: "npm run dev", port: 3000 } };\n'
            ),
            False,
        ),
    ],
    ids=[
        "ok-listen-port-zero",
        "ok-port-zero-with-fallback-const",
        "ok-listen-port-zero-guard-url",
        "miss-port-zero-beside-fixed-webserver-port",
    ],
)
def test_port_zero_and_listen_port_zero_count_as_free_port_helpers(
    tmp_path: Path, content: str, should_pass: bool
) -> None:
    root = _repo_with_files(tmp_path / "port0", {"playwright.config.ts": content})
    if should_pass:
        validate_whole_project(root)
    else:
        with pytest.raises(ValueError, match="E2E-PORTS"):
            validate_whole_project(root)


def test_check_leftovers_refusal_names_accounts_and_tagged_rows(
    tmp_path: Path,
) -> None:
    from e2e_cleanup import check_leftovers

    missing = check_leftovers(tmp_path)
    assert len(missing) == 1
    assert "tagged" in missing[0] and "account" in missing[0]

    script = tmp_path / "nonzero.py"
    script.write_text("print('2')\n")
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps({"e2e": {"leftovers": [sys.executable, str(script)]}})
    )
    nonzero = check_leftovers(tmp_path, run_id="101")
    assert len(nonzero) == 1
    assert "tagged rows" in nonzero[0] and "account" in nonzero[0]
