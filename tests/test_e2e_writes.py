"""#1116: a Playwright journey that writes through the backend after its first UI step fails the full check; setup hooks, fixture files and reads pass."""

from pathlib import Path

import pytest
from conftest import seed_repo
from whole_project import validate_whole_project

JOURNEY = """import { expect, test } from "@playwright/test";

test("first order", async ({ page, request }) => {
  await page.goto("/orders");
  await request.post("/api/orders", { data: { item: "tea" } });
  await expect(page.getByText("tea")).toBeVisible();
});
"""
SETUP = """import { expect, test } from "@playwright/test";

test.beforeEach(async ({ request }) => {
  await request.post("/api/orders", { data: { item: "tea" } });
});

test("orders list", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByText("tea")).toBeVisible();
});
"""
FIXTURE = """import { test as base } from "@playwright/test";

export const test = base.extend({
  order: async ({ page, request }, use) => {
    await page.goto("/");
    await use(await request.post("/api/orders", { data: { item: "tea" } }));
  },
});
"""
READ = """import { expect, test } from "@playwright/test";

test("orders list", async ({ page, request }) => {
  await page.goto("/orders");
  const reply = await request.get("/api/orders");
  // request.delete("/api/orders/1") is not run here
  await expect(page.getByText("request.put(")).toBeVisible();
  expect(reply.ok()).toBeTruthy();
});
"""
FOUND = "writes through the backend inside the journey: drive this step in the UI, or move it to a setup fixture."


def test_a_journey_with_a_ui_step_and_then_a_backend_write_fails(
    tmp_path: Path,
) -> None:
    root = seed_repo(tmp_path, {"e2e/orders.spec.ts": JOURNEY})
    with pytest.raises(ValueError) as caught:
        validate_whole_project(root)
    assert f"e2e/orders.spec.ts:5 {FOUND}" in str(caught.value)
    assert "only Playwright tests are read" in str(caught.value)


def test_the_same_write_in_a_before_each_hook_or_a_fixture_file_passes(
    tmp_path: Path,
) -> None:
    files = {"e2e/orders.spec.ts": SETUP, "e2e/fixtures.ts": FIXTURE}
    validate_whole_project(seed_repo(tmp_path, files))


def test_a_read_call_after_a_ui_step_passes(tmp_path: Path) -> None:
    validate_whole_project(seed_repo(tmp_path, {"e2e/orders.spec.ts": READ}))


def test_a_local_check_judges_only_changed_journeys_and_ci_judges_every_one(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    monkeypatch.delenv("GITLAB_CI", raising=False)
    files = {"e2e/orders.spec.ts": JOURNEY, "e2e/list.spec.ts": READ}
    root = seed_repo(tmp_path, files)
    validate_whole_project(root, {"e2e/list.spec.ts"})
    monkeypatch.setenv("CI", "true")
    with pytest.raises(ValueError, match="e2e/orders.spec.ts:5"):
        validate_whole_project(root, {"e2e/list.spec.ts"})


def test_a_write_after_a_block_comment_is_named_on_its_own_line(
    tmp_path: Path,
) -> None:
    commented = JOURNEY.replace(
        '  await page.goto("/orders");\n',
        '  await page.goto("/orders");\n  /*\n   * add the order\n   */\n',
    )
    root = seed_repo(tmp_path, {"e2e/orders.spec.ts": commented})
    with pytest.raises(ValueError) as caught:
        validate_whole_project(root)
    assert f"e2e/orders.spec.ts:8 {FOUND}" in str(caught.value)


def test_a_test_that_only_names_playwright_in_a_string_is_not_read(
    tmp_path: Path,
) -> None:
    other = JOURNEY.replace(
        'import { expect, test } from "@playwright/test";',
        'import { expect, test } from "bun:test";\nconst runner = "@playwright/test";\n'
        '// was: import { test } from "@playwright/test";\n'
        "const starter = 'import { test } from \"@playwright/test\";';",
    )
    validate_whole_project(seed_repo(tmp_path, {"e2e/orders.test.ts": other}))
