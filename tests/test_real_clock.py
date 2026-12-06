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
