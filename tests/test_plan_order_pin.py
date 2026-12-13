"""Pin order, inline test boundaries, grouped titles, paths with spaces, and snapshot caching (#1106)."""

from pathlib import Path

import change_size
import plan_order
import pytest
from conftest import commit, git
from test_plan_order import FIX, PLAN, TEST, pin_plan, write


def test_snapshot_cache_does_not_hide_late_pin_from_full_check(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, FIX, "TOTAL = 0\n")
    base = commit(repository, "start")
    write(repository, PLAN, pin_plan())
    commit(repository, "plan first")
    write(repository, FIX, "TOTAL = 1\n")
    commit(repository, "refactor before pin")
    write(repository, TEST, "def test_tax_pin():\n    assert True\n")
    commit(repository, "late pin test")

    monkeypatch.setenv("HARD_ENG_ONE_COMMIT", str(repository))
    change_size.judged_stage(repository, base, "Ready", quick=False)

    monkeypatch.delenv("HARD_ENG_ONE_COMMIT")
    with pytest.raises(ValueError, match=f"pin first — `{TEST}::test_tax_pin`"):
        change_size.judged_stage(repository, base, "Ready", quick=False)


def test_inline_rust_and_python_test_boundaries(repository: Path) -> None:
    write(
        repository,
        "src/lib.rs",
        "pub fn tax(x: u32) -> u32 {\n    x\n}\n\n"
        "pub fn other() -> u32 {\n    0\n}\n\n"
        "#[cfg(test)]\nmod tests {\n    use super::other;\n\n"
        "    #[test]\n    fn test_old() { assert_eq!(other(), 0); }\n}\n",
    )
    write(
        repository,
        "tests/inline_pin.py",
        "from math import floor\n\ndef helper(x: int) -> int:\n    return floor(x)\n",
    )
    base = commit(repository, "base inline files")

    rust_pin = "- [ ] Pin: rust tax → `src/lib.rs` → `src/lib.rs::test_pin`"
    write(repository, PLAN, pin_plan(rust_pin))
    commit(repository, "plan rust")
    write(
        repository,
        "src/lib.rs",
        "pub fn tax(x: u32) -> u32 {\n    x + 1\n}\n\n"
        "pub fn other() -> u32 {\n    0\n}\n\n"
        "#[cfg(test)]\nmod tests {\n    use super::other;\n\n"
        "    #[test]\n    fn test_old() { assert_eq!(other(), 0); }\n"
        "    #[test]\n    fn test_pin() {}\n}\n",
    )
    commit(repository, "production guard and inline pin in separate hunks")
    write(
        repository,
        "src/lib.rs",
        "pub fn tax(x: u32) -> u32 {\n    x + 2\n}\n\n"
        "pub fn other() -> u32 {\n    0\n}\n\n"
        "#[cfg(test)]\nmod tests {\n    use super::other;\n\n"
        "    #[test]\n    fn test_old() { assert_eq!(other(), 0); }\n"
        "    #[test]\n    fn test_pin() {}\n}\n",
    )
    commit(repository, "later rust edit")
    with pytest.raises(ValueError, match="pin first — `src/lib.rs::test_pin`"):
        plan_order.order_problem(repository, base)

    git(repository, "switch", "-q", "-c", "rust-import-in-test-mod", base)
    write(repository, PLAN, pin_plan(rust_pin))
    commit(repository, "plan rust import")
    write(
        repository,
        "src/lib.rs",
        "pub fn tax(x: u32) -> u32 {\n    x\n}\n\n"
        "pub fn other() -> u32 {\n    0\n}\n\n"
        "#[cfg(test)]\nmod tests {\n    use super::{other, tax};\n\n"
        "    #[test]\n    fn test_old() { assert_eq!(other(), 0); }\n"
        "    #[test]\n    fn test_pin() { assert_eq!(tax(1), 1); }\n}\n",
    )
    commit(repository, "replace test module import and add pin")
    write(
        repository,
        "src/lib.rs",
        "pub fn tax(x: u32) -> u32 {\n    x * 1\n}\n\n"
        "pub fn other() -> u32 {\n    0\n}\n\n"
        "#[cfg(test)]\nmod tests {\n    use super::{other, tax};\n\n"
        "    #[test]\n    fn test_old() { assert_eq!(other(), 0); }\n"
        "    #[test]\n    fn test_pin() { assert_eq!(tax(1), 1); }\n}\n",
    )
    commit(repository, "rust refactor after pin")
    plan_order.order_problem(repository, base)

    git(repository, "switch", "-q", "-c", "py-inline-import", base)
    py_pin = (
        "- [ ] Pin: py helper → `tests/inline_pin.py` → `tests/inline_pin.py::test_pin`"
    )
    write(repository, PLAN, pin_plan(py_pin))
    commit(repository, "plan py")
    write(
        repository,
        "tests/inline_pin.py",
        "from math import ceil, floor\n\n"
        "def helper(x: int) -> int:\n    return floor(x)\n\n"
        "def test_pin() -> None:\n    assert helper(1) == ceil(1)\n",
    )
    commit(repository, "replace import for test and add pin")
    write(
        repository,
        "tests/inline_pin.py",
        "from math import ceil, floor\n\n"
        "def helper(x: int) -> int:\n    return int(floor(x))\n\n"
        "def test_pin() -> None:\n    assert helper(1) == ceil(1)\n",
    )
    commit(repository, "refactor helper after pin")
    plan_order.order_problem(repository, base)


def test_grouped_titles_spaces_and_no_extra_git_log_on_passing_pin(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, "src/cart.ts", "export const x = 0;\n")
    write(repository, "Shopping Cart/Tax.swift", "let tax = 0\n")
    write(repository, "Sources/Receipt.swift", "let receipt = 0\n")
    base = commit(repository, "base files")

    grouped_pin = "- [ ] Pin: member total; `src/cart.ts` → `tests/cart.test.ts::member > shows total`"
    write(repository, PLAN, pin_plan(grouped_pin))
    commit(repository, "plan grouped")
    write(
        repository,
        "tests/cart.test.ts",
        'describe("guest", () => {\n  test("shows total", () => {});\n});\n',
    )
    commit(repository, "guest test first")
    write(repository, "src/cart.ts", "export const x = 1;\n")
    commit(repository, "refactor cart before member test")
    write(
        repository,
        "tests/cart.test.ts",
        'describe("guest", () => {\n  test("shows total", () => {});\n});\n'
        'describe("member", () => {\n  test("shows total", () => {});\n});\n',
    )
    commit(repository, "late member test")
    with pytest.raises(
        ValueError, match="pin first — `tests/cart.test.ts::member > shows total`"
    ):
        plan_order.order_problem(repository, base)

    git(repository, "switch", "-q", "-c", "pin-space-path", base)
    space_pin = (
        "- [ ] Pin: tax; `Shopping Cart/Tax.swift`, `Sources/Receipt.swift` → "
        "`Tests/TaxTests.swift::testTax`"
    )
    write(repository, PLAN, pin_plan(space_pin))
    commit(repository, "plan space path")
    write(repository, "Shopping Cart/Tax.swift", "let tax = 1\n")
    commit(repository, "refactor file with space first")
    write(repository, "Tests/TaxTests.swift", "func testTax() {}\n")
    commit(repository, "late pin test")
    write(repository, "Sources/Receipt.swift", "let receipt = 1\n")
    commit(repository, "later receipt change")
    with pytest.raises(ValueError, match="pin first — `Tests/TaxTests.swift::testTax`"):
        plan_order.order_problem(repository, base)

    git(repository, "switch", "-q", "-c", "pin-no-extra-log", base)
    write(repository, PLAN, pin_plan())
    commit(repository, "plan passing pin")
    write(repository, TEST, "def test_tax_pin():\n    assert True\n")
    commit(repository, "pin before refactor")
    write(repository, FIX, "TOTAL = 1\n")
    commit(repository, "refactor after pin")

    def forbid_before_update(self: plan_order.Branch, index: int) -> bool:
        del self, index
        raise AssertionError("passing Pin must not call before_update git log")

    monkeypatch.setattr(plan_order.Branch, "before_update", forbid_before_update)
    plan_order.order_problem(repository, base)
