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


def test_an_unchanged_journey_is_not_judged(tmp_path: Path) -> None:
    files = {"e2e/orders.spec.ts": JOURNEY, "e2e/list.spec.ts": READ}
    validate_whole_project(seed_repo(tmp_path, files), {"e2e/list.spec.ts"})
