"""A test file that reads the real clock with no fake clock fails the full check; a fixed time passed to the code reads no clock."""

from pathlib import Path

import pytest
from conftest import seed_repo
from whole_project import validate_whole_project

REAL = {
    "test/expiry_test.dart": """import 'package:test/test.dart';

void main() {
  test('expires', () {
    final made = DateTime.now();
    expect(made.isBefore(DateTime(2100)), isTrue);
  });
}
""",
    "src/expiry.test.ts": """import { expect, test } from "vitest";

test("expires", () => {
  const made = new Date();
  expect(Date.now() >= made.getTime()).toBe(true);
});
""",
    "web/stamp.spec.js": """test("stamp", () => {
  expect(new Date).toBeTruthy();
});
""",
    "tests/test_expiry.py": """from datetime import date, datetime, timezone


def test_expires() -> None:
    assert datetime.now(timezone.utc).year > 2000
    assert date.today().year > 2000
""",
    "tests/helpers.py": """import time

STARTED = time.time()
""",
    "tests/test_mixed.py": """from datetime import UTC, datetime

from app import expires


def test_injected() -> None:
    assert expires(now=datetime(2026, 1, 1, tzinfo=UTC))


def test_real() -> None:
    assert expires(now=datetime.now(UTC))
""",
    "test/async_test.dart": """import 'package:clock/clock.dart';
import 'package:fake_async/fake_async.dart';

void main() {
  withClock(Clock.fixed(DateTime(2026)), () {
    fakeAsync((async) => DateTime.now());
  });
}
""",
    "tests/test_imported.py": """from datetime import datetime

from freezegun import freeze_time


@freeze_time("2026-01-01")
def test_frozen() -> None:
    assert datetime.now().year == 2026


def test_open() -> None:
    assert datetime.now().year > 2000
""",
    "tests/test_late.py": """import time


def test_late(monkeypatch) -> None:
    started = time.time()
    monkeypatch.setattr(time, "time", lambda: 5.0)
    assert started > 0
""",
    "tests/test_stamp.py": """import time


def test_stamp() -> None:
    assert time.strftime("%H,%M")
    assert time.asctime()
""",
    "src/sibling.test.ts": """import { expect, it, vi } from "vitest";

it("fakes", () => {
  vi.useFakeTimers();
  expect(Date.now()).toBe(0);
});

it("reads", () => {
  expect(Date.now()).toBeGreaterThan(0);
});
""",
    "src/hooks.test.ts": """import { beforeEach, describe, expect, it, vi } from "vitest";

describe("faked", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  it("is faked", () => expect(Date.now()).toBe(0));
});

describe("open", () => {
  it("reads", () => expect(Date.now()).toBeGreaterThan(0));
});
""",
    "src/imported.test.js": """import MockDate from "mockdate";

test("reads", () => {
  expect(new Date()).toBeTruthy();
});
""",
}


def test_real_clock_reads_without_a_fake_fail_in_dart_typescript_and_python(
    tmp_path: Path,
) -> None:
    root = seed_repo(tmp_path, REAL)
    with pytest.raises(ValueError, match="Clock in tests") as caught:
        validate_whole_project(root)
    found = str(caught.value)
    for miss in (
        "tests/test_imported.py:8",
        "src/sibling.test.ts:5",
        "src/hooks.test.ts:7",
    ):
        assert miss not in found
    for hit in (
        "test/expiry_test.dart:5 reads the real clock (DateTime.now)",
        "src/expiry.test.ts:4 reads the real clock (new Date)",
        "src/expiry.test.ts:5 reads the real clock (Date.now)",
        "web/stamp.spec.js:2 reads the real clock (new Date)",
        "tests/test_expiry.py:5 reads the real clock (datetime.now)",
        "tests/test_expiry.py:6 reads the real clock (date.today)",
        "tests/helpers.py:3 reads the real clock (time.time)",
        "tests/test_mixed.py:11 reads the real clock (datetime.now)",
        "tests/test_imported.py:12 reads the real clock (datetime.now)",
        "tests/test_late.py:5 reads the real clock (time.time)",
        "tests/test_stamp.py:5 reads the real clock (time.strftime)",
        "tests/test_stamp.py:6 reads the real clock (time.asctime)",
        "src/sibling.test.ts:9 reads the real clock (Date.now)",
        "src/hooks.test.ts:11 reads the real clock (Date.now)",
        "src/imported.test.js:4 reads the real clock (new Date)",
        (
            "test/async_test.dart:6 reads the real clock (DateTime.now); "
            "`withClock` and `fakeAsync` never change it"
        ),
    ):
        assert hit in found


FAKED = {
    "test/expiry_test.dart": """import 'package:clock/clock.dart';
import 'package:test/test.dart';

void main() {
  test('expires', () {
    withClock(Clock.fixed(DateTime(2026, 1, 1)), () {
      expect(clock.now().year, greaterThan(2000));
    });
  });
}
""",
    "src/expiry.test.ts": """import { expect, test, vi } from "vitest";

test("expires", () => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date(2026, 0, 1));
  expect(Date.now()).toBeGreaterThan(0);
});
""",
    "src/spy.test.ts": """test("spy", () => {
  jest.spyOn(Date, "now").mockReturnValue(5);
  expect(Date.now()).toBe(5);
});
""",
    "tests/test_frozen.py": """from datetime import datetime

from freezegun import freeze_time


@freeze_time("2026-01-01")
def test_frozen() -> None:
    assert datetime.now().year == 2026
""",
    "tests/test_patched.py": """import time


def test_patched(monkeypatch) -> None:
    monkeypatch.setattr(time, "time", lambda: 5.0)
    assert time.time() == 5.0
""",
    "tests/test_injected.py": """from datetime import UTC, datetime

from app import expires


def test_injected() -> None:
    assert expires(now=datetime(2026, 1, 1, tzinfo=UTC))
""",
    "tests/conftest.py": """import time

import pytest


@pytest.fixture
def frozen(monkeypatch):
    monkeypatch.setattr(time, "time", lambda: 5.0)
""",
    "tests/test_shared_fixture.py": """import time


def test_shared(frozen) -> None:
    assert time.time() == 5.0
""",
    "tests/test_local_fixture.py": """from datetime import datetime

import pytest
from freezegun import freeze_time


@pytest.fixture
def clock():
    with freeze_time("2026-01-01"):
        yield


@pytest.fixture
def later(clock):
    return None


def test_named(clock) -> None:
    assert datetime.now().year == 2026


def test_chained(later) -> None:
    assert datetime.now().year == 2026


@pytest.mark.usefixtures("clock")
def test_marked() -> None:
    assert datetime.now().year == 2026
""",
    "tests/test_autouse.py": """import time

import pytest


@pytest.fixture(autouse=True)
def frozen(monkeypatch):
    monkeypatch.setattr(time, "time", lambda: 5.0)


def test_auto() -> None:
    assert time.time() == 5.0
""",
    "tests/test_classes.py": """import time
import unittest
from datetime import datetime

from freezegun import freeze_time


@freeze_time("2026-01-01")
class TestFrozen:
    def test_year(self) -> None:
        assert datetime.now().year == 2026


class TestSetUp(unittest.TestCase):
    def setUp(self) -> None:
        patcher = unittest.mock.patch.object(time, "time", return_value=5.0)
        patcher.start()

    def test_time(self) -> None:
        assert time.time() == 5.0
""",
    "src/shared.test.ts": """import { beforeEach, describe, expect, it, vi } from "vitest";

describe("faked", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  describe("inner", () => {
    it("is faked", () => expect(Date.now()).toBe(0));
  });
});
""",
    "src/top.test.ts": """import { expect, test, vi } from "vitest";

vi.useFakeTimers();

test("is faked", () => {
  expect(Date.now()).toBe(0);
});
""",
}


NEAR_MISSES = {
    "test/fixed_test.dart": """void main() {
  final made = DateTime(2026, 1, 1);
  final label = 'DateTime.now()';
  // DateTime.now() would read the real clock
  print('$made $label');
}
""",
    "src/fixed.test.ts": """test("fixed", () => {
  const made = new Date(2026, 0, 1);
  const parsed = new Date("2026-01-01T00:00:00Z");
  const text = "Date.now() and new Date()";
  // new Date() reads the real clock
  const span = performance.now();
  expect([made, parsed, text, span]).toBeTruthy();
});
""",
    "tests/test_fixed.py": """import time
from datetime import UTC, datetime

from app import Slot


def test_fixed() -> None:
    made = datetime(2026, 1, 1, tzinfo=UTC)
    stamp = time.localtime(1_700_000_000)
    note = "datetime.now() reads the real clock"  # time.time() too
    spent = time.monotonic()
    label = time.strftime("%H,%M", time.gmtime(0))
    slot = Slot(time=made.time())
    shown = slot.time.strftime("%H:%M")
    assert made and stamp and note and spent >= 0 and label and shown
""",
    "app/clock.py": """from datetime import datetime


def now() -> datetime:
    return datetime.now()
""",
    "lib/clock.dart": """DateTime now() => DateTime.now();
""",
    "src/clock.ts": """export const now = () => Date.now();
""",
}


def test_fake_clocks_and_injected_fixed_times_pass(tmp_path: Path) -> None:
    validate_whole_project(seed_repo(tmp_path, {**FAKED, **NEAR_MISSES}))


QUIET_CONFTEST = '''import pytest


@pytest.fixture(autouse=True)
def quiet(monkeypatch):
    """Each test passes its own time; nothing here is a freeze_time."""
    # monkeypatch.setattr(time, "time", ...) lived here before
    monkeypatch.setenv("TZ", "UTC")
'''
FAKING_CONFTEST = """import time

import pytest


@pytest.fixture(autouse=True)
def frozen(monkeypatch):
    monkeypatch.setattr(time, "time", lambda: 5.0)
"""
READER = """import time


def test_expiry() -> None:
    assert time.time() > 0
"""


def test_a_conftest_that_only_mentions_a_fake_clock_excuses_no_read() -> None:
    from real_clock import real_clock_kinds

    reader = "tests/test_expiry.py"
    quiet = {"tests/conftest.py": QUIET_CONFTEST, reader: READER}
    found = [
        line for _, lines in real_clock_kinds(quiet, list(quiet)) for line in lines
    ]
    assert any(line.startswith(f"{reader}:5 reads the real clock") for line in found)
    faking = {"tests/conftest.py": FAKING_CONFTEST, reader: READER}
    assert real_clock_kinds(faking, list(faking)) == []


FIXED_WAITS = {
    "e2e/home.spec.ts": """import { expect, test } from "@playwright/test";

test("home", async ({ page }) => {
  await page.goto("/");
  await page.waitForTimeout(400);
  await page.getByRole("main").page().waitForTimeout(250);
  await expect(page.getByRole("main")).toBeVisible();
});
""",
    "src/panel.test.tsx": """import { render } from "@testing-library/react";

import { Panel } from "./panel";

it("opens", async () => {
  render(<Panel />);
  await new Promise((resolve) => setTimeout(resolve, 50));
});
""",
    "src/list.test.ts": """import { act } from "react";

const settle = () =>
  act(
    () =>
      new Promise<void>((done) => {
        window.setTimeout(done, 60);
      }),
  );

it("lists", async () => {
  await settle();
});
""",
    "src/hook.test.ts": """import { renderHook } from "@testing-library/react";

it("loads", async () => {
  renderHook(() => useLoad());
  await new Promise((resolve) => setTimeout(resolve, 40));
});
""",
    "src/menu.test.tsx": """import { sleep } from "./support";

it("opens the menu", async () => {
  await sleep(300);
});
""",
    "e2e/support/pace.ts": """import { setTimeout } from "node:timers/promises";

export async function pace() {
  await setTimeout(200);
}
""",
    "integration_test/app_test.dart": """import 'package:flutter_test/flutter_test.dart';

void main() {
  testWidgets('opens', (tester) async {
    await tester.pump(const Duration(seconds: 2));
  });
}
""",
    "test/live_test.dart": """import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  testWidgets('loads', (tester) async {
    await tester.pump(Duration(milliseconds: 500));
    sleep(const Duration(seconds: 1));
  });
}
""",
    "tests/e2e/test_sign_in.py": """import time


def test_sign_in(page) -> None:
    page.goto("/")
    time.sleep(2)
""",
    "tests/test_page.py": """from time import sleep

from playwright.sync_api import Page


def test_page(page: Page) -> None:
    page.wait_for_timeout(500)
    sleep(1)
""",
    "integration_test/delay_test.dart": """import 'package:flutter_test/flutter_test.dart';

void main() {
  testWidgets('saves', (tester) async {
    await Future.delayed(const Duration(seconds: 2));
    await Future<void>.delayed(Duration(milliseconds: 300));
  });
}
""",
    "tests/e2e/test_async.py": """import asyncio


async def test_async(page) -> None:
    await page.goto("/")
    await asyncio.sleep(1)
""",
}


LIVE_PUMP = "pump(Duration) on the live binding"
WAIT_HITS = {
    "e2e/home.spec.ts": ((5, "waitForTimeout"), (6, "waitForTimeout")),
    "src/panel.test.tsx": ((7, "setTimeout in a Promise"),),
    "src/list.test.ts": ((7, "setTimeout in a Promise"),),
    "src/hook.test.ts": ((5, "setTimeout in a Promise"),),
    "src/menu.test.tsx": ((4, "sleep"),),
    "e2e/support/pace.ts": ((4, "await setTimeout"),),
    "integration_test/app_test.dart": ((5, LIVE_PUMP),),
    "test/live_test.dart": ((9, LIVE_PUMP), (10, "sleep")),
    "tests/e2e/test_sign_in.py": ((6, "time.sleep"),),
    "tests/test_page.py": ((7, "wait_for_timeout"), (8, "sleep")),
    "integration_test/delay_test.dart": (
        (5, "Future.delayed on the live binding"),
        (6, "Future.delayed on the live binding"),
    ),
    "tests/e2e/test_async.py": ((6, "asyncio.sleep"),),
}
PLAYWRIGHT_TAIL = (
    "wait for the element, the network call or the state instead; "
    "for a set length, install a fake clock (`page.clock.install()`, then `page.clock.{}(ms)`)"
)
TIMERS_TAIL = (
    "wait for the element, the network call or the state instead; "
    "for a set length, use the test runner's fake timers ({})"
)
BOTH_TIMERS = TIMERS_TAIL.format(
    "`vi.useFakeTimers()` or `jest.useFakeTimers()`, then that runner's `advanceTimersByTime(ms)`"
)
WAIT_TAILS = {
    ".ts": PLAYWRIGHT_TAIL.format("runFor"),
    ".tsx": BOTH_TIMERS,
    ".py": PLAYWRIGHT_TAIL.format("run_for"),
    ".dart": (
        "wait for the element or the state instead (`pumpAndSettle` or a finder wait); "
        "for a set length, use `fakeAsync` or the widget test binding"
    ),
    "src/list.test.ts": BOTH_TIMERS,
    "src/hook.test.ts": BOTH_TIMERS,
}


@pytest.mark.parametrize("name", list(FIXED_WAITS))
def test_each_fixed_wait_form_in_a_ui_or_e2e_test_fails(
    tmp_path: Path, name: str
) -> None:
    root = seed_repo(tmp_path, {name: FIXED_WAITS[name]})
    with pytest.raises(ValueError, match="Fixed waits in tests") as caught:
        validate_whole_project(root)
    header, *lines = str(caught.value).splitlines()
    assert "a fake answers at once or on the fake clock" in header
    tail = WAIT_TAILS.get(name, WAIT_TAILS[Path(name).suffix])
    assert [line.strip() for line in lines] == [
        f"{name}:{line} waits a fixed time ({label}); {tail}"
        for line, label in WAIT_HITS[name]
    ]


CONDITION_WAITS = {
    "e2e/wait.spec.ts": """import { expect, test } from "@playwright/test";

test("saves", async ({ page }) => {
  test.setTimeout(30_000);
  await page.locator("#done").waitFor();
  await page.waitForResponse("**/api/save");
  await expect(page.getByText("Saved")).toBeVisible();
  await expect.poll(() => page.title()).toBe("Saved");
  const note = "await page.waitForTimeout(400)";
  // never page.waitForTimeout(400) or sleep(300) here
  expect(note).toBeTruthy();
});
""",
    "src/timer.test.tsx": """import { render } from "@testing-library/react";
import { vi } from "vitest";

import { Timer } from "./timer";

it("ticks", async () => {
  vi.useFakeTimers();
  render(<Timer />);
  vi.advanceTimersByTime(500);
  jest.advanceTimersByTime(500);
  await new Promise((resolve) => setTimeout(resolve, 0));
  await new Promise((resolve) => setTimeout(resolve));
  await clock.sleep(500);
  await sleep(0);
});
""",
    "test/screen_test.dart": """import 'package:fake_async/fake_async.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  testWidgets('animates', (tester) async {
    await tester.pump();
    await tester.pump(Duration.zero);
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pumpAndSettle();
    await Future.delayed(const Duration(seconds: 1));
  });
  test('retries', () {
    fakeAsync((async) {
      async.elapse(const Duration(seconds: 1));
    });
  });
}
""",
    "src/limit.test.ts": """import { mapLimit } from "./limit";

it("keeps the limit", async () => {
  await mapLimit([5, 1], 1, async (ms) => {
    await new Promise((resolve) => setTimeout(resolve, ms));
  });
});
""",
    "tests/test_retry.py": """import time


def test_retry() -> None:
    time.sleep(0.01)
""",
    "src/pause.ts": """export const pause = () => new Promise((resolve) => setTimeout(resolve, 500));
""",
    "lib/retry.dart": """import 'dart:io';

void retry() => sleep(const Duration(seconds: 1));

Future<void> later() => Future.delayed(const Duration(seconds: 1));
""",
    "tests/e2e/test_yield.py": """import asyncio
from time import sleep


async def test_yield(page) -> None:
    await page.goto("/")
    await asyncio.sleep(0)
    await asyncio.sleep(0.0)
    sleep(0)
""",
    "app/worker.py": """import time


def work() -> None:
    time.sleep(2)
""",
}


def test_waits_for_a_condition_fake_clock_advances_and_app_timers_pass(
    tmp_path: Path,
) -> None:
    validate_whole_project(seed_repo(tmp_path, CONDITION_WAITS))


POLL_LOOPS = {
    "e2e/count.spec.ts": """import { expect, test } from "@playwright/test";

test("counts once", async ({ page }) => {
  let count = 0;
  page.on("request", () => {
    count += 1;
  });
  await page.goto("/");
  const started = Date.now();
  while (Date.now() - started < 25_000) {
    if (count === 1) break;
    await page.waitForTimeout(500);
  }
  expect(count).toBe(1);
});
""",
    "src/driver.test.tsx": """import { render } from "@testing-library/react";

const settle = async (ready: () => boolean, end: number) => {
  while (!ready() && Date.now() < end) {
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
};

it("shows the title", async () => {
  render(<App />);
  const end = Date.now() + 2_000;
  while (!document.querySelector("h1") && Date.now() < end) await new Promise((resolve) => setTimeout(resolve, 30));
  await settle(() => true, end);
});
""",
    "src/article.test.tsx": """import { act } from "react";

const until = async (done: () => boolean) => {
  for (let at = 0; at < 200 && !done(); at += 1) {
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 25));
    });
  }
};
""",
    "e2e/journey.ts": """export const waitForRow = async (id: string) => {
  for (let tries = 0; tries < 20; tries += 1) {
    const row = await store.read(id);
    if (row.done) return;
    await new Promise((later) => setTimeout(later, 1000));
  }
  throw new Error("the row never finished");
};
""",
    "src/store.test.ts": """import { render } from "@testing-library/react";

const held = async (deadline: number) => {
  while (true) {
    if (done) {
      return;
    }
    if (Date.now() > deadline) throw new Error("late");
    await new Promise((resolve) => setTimeout(resolve, 1));
  }
};
""",
    "e2e/queue.spec.ts": """import { expect, test } from "@playwright/test";

test("shows the new row", async ({ page }) => {
  const row = page.locator("[data-row]");
  let seen = false;
  for (let at = 0; at < 50; at += 1) {
    if ((await row.count()) === 1) {
      seen = true;
      break;
    }
    await page.waitForTimeout(500);
  }
  expect(seen).toBe(true);
});
""",
    "e2e/state.spec.ts": """import { expect, test } from "@playwright/test";

test("lists the items", async ({ page }) => {
  const items: string[] = [];
  const rows: string[] = [];
  const row = page.locator("[data-row]");
  const end = Date.now() + 5_000;
  while (Date.now() < end) {
    if (items.length > 0) break;
    await page.waitForTimeout(200);
  }
  for (let i = 0; i < 50; i += 1) {
    const count = await row.count();
    if (count >= 1) break;
    await page.waitForTimeout(500);
  }
  while (rows.length < 2 && Date.now() < end) {
    await page.waitForTimeout(100);
  }
  expect(items).toHaveLength(1);
});
""",
    "src/saved.test.tsx": """import { screen } from "@testing-library/react";

it("saves", async () => {
  do {
    await new Promise((resolve) => setTimeout(resolve, 10));
  } while (!screen.queryByText("Saved"));
});
""",
    "integration_test/journey_test.dart": """import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

Future<void> pumpUntil(WidgetTester tester, bool Function() done) async {
  final end = DateTime.now().add(const Duration(seconds: 10));
  while (!done()) {
    if (DateTime.now().isAfter(end)) fail('timed out waiting');
    await tester.pump(const Duration(milliseconds: 500));
  }
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  testWidgets('settles', (tester) async {
    var status = 'open';
    final end = DateTime.now().add(const Duration(seconds: 30));
    while (!settled.contains(status) && DateTime.now().isBefore(end)) {
      await tester.pump(const Duration(seconds: 2));
      status = await read();
    }
  });
}
""",
}


@pytest.mark.parametrize("name", list(POLL_LOOPS))
def test_a_poll_loop_interval_passes(name: str) -> None:
    from real_clock import wait_hits

    assert wait_hits(name, POLL_LOOPS[name]) == []


LOOPS_OF_WAITS = {
    "e2e/counter.spec.ts": """import { test } from "@playwright/test";

test("waits", async ({ page }) => {
  for (let at = 0; at < 3; at += 1) await page.waitForTimeout(500);
  const end = Date.now() + 2_000;
  while (Date.now() < end) {
    await page.waitForTimeout(100);
  }
  while (true) {
    if (Date.now() > end) break;
    await page.waitForTimeout(100);
  }
});
""",
    "e2e/login.spec.ts": """import { test } from "@playwright/test";

test("signs in", async ({ page }) => {
  for (let attempt = 0; attempt < 3; attempt += 1) {
    const result = await signIn(page);
    if (result.ok) break;
    await page.waitForTimeout((result.retryAfter + 1) * 1_000);
  }
});
""",
    "e2e/links.ts": """export const check = async (page, url) => {
  for (const wait of [FIRST_MS, SECOND_MS]) {
    await page.waitForTimeout(wait);
    const reply = await fetchLink(page, url);
    if (reply.ok) return reply;
  }
};
""",
    "e2e/rows.spec.ts": """import { test } from "@playwright/test";

test("walks the rows", async ({ page }) => {
  const rows = page.locator("[data-row]");
  for (let at = 0; at < (await rows.count()); at += 1) {
    await page.waitForTimeout(200);
  }
  for (let at = 0; at !== 3; at += 1) await page.waitForTimeout(200);
});
""",
    "e2e/tabs.spec.ts": """import { test } from "@playwright/test";

test("opens the tab", async ({ page }) => {
  for (const tab of tabs) {
    if (tab.active) {
      await tab.click();
      await page.waitForTimeout(500);
      break;
    }
  }
  for (let i = 0; i < 3; i += 1) {
    const r = await signIn(page);
    if (!r.ok) {
      await page.waitForTimeout(2000);
      if (i === 2) break;
    }
  }
});
""",
    "e2e/stepped.spec.ts": """import { test } from "@playwright/test";

test("steps", async ({ page }) => {
  let i = 0;
  while (i < 5) {
    i++;
    await page.waitForTimeout(100);
  }
  let left = 3;
  while (left > 0) {
    left--;
    await page.waitForTimeout(100);
  }
  let tries = 0;
  while (true) {
    tries += 1;
    if (tries >= 3) break;
    await page.waitForTimeout(100);
  }
  const started = performance.now();
  const deadline = Date.now() + 1_000;
  while (true) {
    const waited = performance.now() - started;
    if (waited > 900) break;
    if (deadline < Date.now()) break;
    await page.waitForTimeout(100);
  }
});
""",
    "e2e/settle.spec.ts": """import { test } from "@playwright/test";

test("signs in", async ({ page }) => {
  for (let attempt = 0; attempt < 3; attempt += 1) {
    await page.waitForTimeout(2_000);
    const result = await signIn(page);
    if (result.ok) break;
  }
});
""",
    "e2e/hero.spec.ts": """import { test } from "@playwright/test";

for (const width of [390, 1280]) {
  test(`hero at ${width}`, async ({ page }) => {
    await page.goto("/");
    if (width === 390) return;
    await page.waitForTimeout(2200);
  });
}
""",
}


@pytest.mark.parametrize("name", list(LOOPS_OF_WAITS))
def test_a_loop_of_fixed_waits_with_no_check_or_a_computed_wait_still_fails(
    name: str,
) -> None:
    from real_clock import wait_hits

    text = LOOPS_OF_WAITS[name]
    waits = [
        f"{name}:{number} waits a fixed time (waitForTimeout)"
        for number, line in enumerate(text.splitlines(), 1)
        if "waitForTimeout(" in line
    ]
    assert [hit.partition(";")[0] for hit in wait_hits(name, text)] == waits


RUNNER_WAIT = """{}

it("opens", async () => {{
  render(<Panel />);
  await new Promise((resolve) => setTimeout(resolve, 50));
}});
"""
RUNNER_FILES = {
    "src/vitest.test.tsx": (
        'import { render } from "@testing-library/react";\nimport { it } from "vitest";',
        TIMERS_TAIL.format("`vi.useFakeTimers()`, then `vi.advanceTimersByTime(ms)`"),
    ),
    "src/bun.test.tsx": (
        'import { render } from "@testing-library/react";\nimport { it } from "bun:test";',
        TIMERS_TAIL.format(
            "`jest.useFakeTimers()`, then `jest.advanceTimersByTime(ms)`"
        ),
    ),
    "src/jest.test.tsx": (
        'import { render } from "@testing-library/react";\nimport { it } from "@jest/globals";',
        TIMERS_TAIL.format(
            "`jest.useFakeTimers()`, then `jest.advanceTimersByTime(ms)`"
        ),
    ),
    "src/plain.test.tsx": (
        'import { render } from "@testing-library/react";\n',
        BOTH_TIMERS,
    ),
    "tests/page.spec.ts": (
        'import { test as it } from "@playwright/test";\nconst render = (_: unknown) => _;',
        PLAYWRIGHT_TAIL.format("runFor"),
    ),
}


@pytest.mark.parametrize("name", list(RUNNER_FILES))
def test_the_message_names_the_fake_clock_of_the_file_test_runner(name: str) -> None:
    from real_clock import wait_hits

    imports, tail = RUNNER_FILES[name]
    hits = wait_hits(name, RUNNER_WAIT.format(imports))
    assert [hit.partition("); ")[2] for hit in hits] == [tail]


def test_a_fixed_wait_after_a_do_loop_with_no_semicolon_still_fails() -> None:
    from real_clock import wait_hits

    text = """import { test } from "@playwright/test";

test("saves", async ({ page }) => {
  do {
    await page.waitForTimeout(10)
  } while (!(await page.getByText("Saved").isVisible()))
  await page.waitForTimeout(2000)
})
"""
    hits = [hit.partition(";")[0] for hit in wait_hits("e2e/saves.spec.ts", text)]
    assert hits == ["e2e/saves.spec.ts:7 waits a fixed time (waitForTimeout)"]
