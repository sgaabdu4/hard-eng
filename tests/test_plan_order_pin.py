"""Pin order, inline test boundaries, grouped titles, paths with spaces, and pre-push isolation (#1106)."""

import sys
from pathlib import Path

import change_size
import plan_order
import pytest
import regression_red
from conftest import commit, git
from test_plan_order import FIX, PLAN, TEST, fix_plan, pin_plan, write


def test_push_cache_does_not_hide_late_pin_and_mutation_still_enforces(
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
    monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/fix/pin")
    change_size.judged_stage(repository, base, "Ready", quick=False)

    monkeypatch.delenv("HARD_ENG_PUSH_REF")
    with pytest.raises(ValueError, match=f"pin first — `{TEST}::test_tax_pin`"):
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

    git(repository, "switch", "-q", "-c", "rust-tokio-and-import", base)
    write(repository, PLAN, pin_plan(rust_pin))
    commit(repository, "plan rust tokio")
    write(
        repository,
        "src/lib.rs",
        "pub fn tax(x: u32) -> u32 {\n    x\n}\n\n"
        "pub fn other() -> u32 {\n    0\n}\n\n"
        "#[tokio::test]\nasync fn test_pin() { assert_eq!(tax(1), 1); }\n\n"
        "#[cfg(test)]\nmod tests {\n    use super::{other, tax};\n\n"
        "    #[test]\n    fn test_old() { assert_eq!(other(), 0); }\n}\n",
    )
    commit(repository, "add tokio test and update test import")
    write(
        repository,
        "src/lib.rs",
        "pub fn tax(x: u32) -> u32 {\n    x * 1\n}\n\n"
        "pub fn other() -> u32 {\n    0\n}\n\n"
        "#[tokio::test]\nasync fn test_pin() { assert_eq!(tax(1), 1); }\n\n"
        "#[cfg(test)]\nmod tests {\n    use super::{other, tax};\n\n"
        "    #[test]\n    fn test_old() { assert_eq!(other(), 0); }\n}\n",
    )
    commit(repository, "rust refactor after tokio pin")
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


def test_grouped_concurrent_braces_spaces_and_no_before_update_on_pin(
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
        'describe("member", () => {\n'
        '  test("parses }", () => { expect("}").toBe("}"); });\n'
        '  test.concurrent("shows total", () => {});\n'
        "});\n",
    )
    commit(repository, "late concurrent member test after brace literal")

    def forbid_before_update(self: plan_order.Branch, index: int) -> bool:
        del self, index
        raise AssertionError("Pin must never call before_update git log")

    monkeypatch.setattr(plan_order.Branch, "before_update", forbid_before_update)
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
    plan_order.order_problem(repository, base)


def test_full_pytest_identity_for_param_and_class_and_push_skips_blob_reads(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, FIX, "TOTAL = 0\n")
    write(
        repository,
        TEST,
        "import pytest\n\n"
        "@pytest.mark.parametrize('x', [pytest.param(1, id='one')])\n"
        "def test_total(x: int) -> None:\n    assert x == 1\n\n"
        "class TestA:\n    def test_tax(self) -> None:\n        assert True\n",
    )
    base = commit(repository, "existing param and TestA")

    param_row = f"- [ ] Regression: zero param; `{FIX}` → `{TEST}::test_total[zero]`"
    write(repository, PLAN, fix_plan(param_row))
    commit(repository, "plan param")
    write(
        repository,
        TEST,
        "import pytest\n\n"
        "@pytest.mark.parametrize('x', [pytest.param(1, id='one'), pytest.param(0, id='zero')])\n"
        "def test_total(x: int) -> None:\n    assert x == 1\n\n"
        "class TestA:\n    def test_tax(self) -> None:\n        assert True\n",
    )
    commit(repository, "add zero param before fix")
    write(repository, FIX, "TOTAL = 1\n")
    fix_sha = commit(repository, "fix zero")
    candidates = regression_red.regression_candidates(repository, base)
    assert [(c.path, c.node, c.fix_sha) for c in candidates] == [
        (TEST, "test_total[zero]", fix_sha)
    ]

    git(repository, "switch", "-q", "-c", "other-class-late", base)
    cls_pin = f"- [ ] Pin: TestB; `{FIX}` → `{TEST}::TestB::test_tax`"
    write(repository, PLAN, pin_plan(cls_pin))
    commit(repository, "plan TestB")
    write(repository, FIX, "TOTAL = 2\n")
    commit(repository, "refactor before TestB")
    write(
        repository,
        TEST,
        "class TestA:\n    def test_tax(self) -> None:\n        assert True\n\n"
        "class TestB:\n    def test_tax(self) -> None:\n        assert True\n",
    )
    commit(repository, "late TestB::test_tax")
    with pytest.raises(ValueError, match=f"pin first — `{TEST}::TestB::test_tax`"):
        plan_order.order_problem(repository, base)

    git(repository, "switch", "-q", "-c", "push-no-grouped-blobs", base)
    write(repository, "src/cart.ts", "export const x = 0;\n")
    ts_base = commit(repository, "ts base")
    reg_row = "- [ ] Regression: grouped; `src/cart.ts` → `tests/cart.test.ts::cart > adds tax`"
    write(repository, PLAN, fix_plan(reg_row))
    commit(repository, "plan grouped reg")
    write(
        repository,
        "tests/cart.test.ts",
        'describe("cart", () => {\n  test("adds tax", () => {});\n});\n',
    )
    commit(repository, "grouped test")
    write(repository, "src/cart.ts", "export const x = 1;\n")
    commit(repository, "grouped fix")
    saved = sys.modules.pop("test_boundaries", None)
    try:
        monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/fix/reg")
        plan_order.order_problem(repository, ts_base)
        assert "test_boundaries" not in sys.modules
    finally:
        if saved is not None:
            sys.modules["test_boundaries"] = saved


def test_push_skips_inline_test_boundaries_and_blob_reads(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, "src/lib.rs", "pub fn tax(v: i32) -> i32 { v }\n")
    base = commit(repository, "rust base")
    row = "- [ ] Regression: tax; `src/lib.rs` → `src/lib.rs::test_tax`"
    write(repository, PLAN, fix_plan(row))
    commit(repository, "plan inline reg")
    write(
        repository,
        "src/lib.rs",
        "pub fn tax(v: i32) -> i32 { v }\n#[test]\nfn test_tax() { assert_eq!(tax(1), 2); }\n",
    )
    commit(repository, "inline rust reg test")
    write(
        repository,
        "src/lib.rs",
        "pub fn tax(v: i32) -> i32 { v + 1 }\n#[test]\nfn test_tax() { assert_eq!(tax(1), 2); }\n",
    )
    commit(repository, "fix inline rust bug")

    def forbid_held(root: Path, point: str, name: str) -> str | None:
        raise AssertionError(f"push must not read blobs: {root} {point}:{name}")

    saved = sys.modules.pop("test_boundaries", None)
    try:
        monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/fix/inline")
        monkeypatch.setattr(plan_order, "_held", forbid_held)
        plan_order.order_problem(repository, base)
        assert "test_boundaries" not in sys.modules
    finally:
        if saved is not None:
            sys.modules["test_boundaries"] = saved


def test_implicit_param_regex_brace_dart_template_and_rust_attr_stack(
    repository: Path,
) -> None:
    write(repository, FIX, "TOTAL = 0\n")
    write(
        repository,
        TEST,
        "import pytest\n\n"
        '@pytest.mark.parametrize("a,b", [(1, 1)])\n'
        "def test_total(a: int, b: int) -> None:\n    assert a == b\n",
    )
    write(
        repository,
        "tests/regex.test.ts",
        'describe("a", () => {\n  test("re", () => { /\\}/.test("}"); });\n});\n',
    )
    write(repository, "src/re.ts", "export const x = 0;\n")
    write(repository, "lib/view.dart", "const v = 0;\n")
    write(repository, "src/lib.rs", "pub fn val() -> i32 { 1 }\n")
    base = commit(repository, "round4 base")

    row = f"- [ ] Regression: implicit pair; `{FIX}` → `{TEST}::test_total[0-0]`"
    write(repository, PLAN, fix_plan(row))
    commit(repository, "plan implicit param")
    write(
        repository,
        TEST,
        "import pytest\n\n"
        '@pytest.mark.parametrize("a,b", [(1, 1), (0, 0)])\n'
        "def test_total(a: int, b: int) -> None:\n    assert a == b\n",
    )
    commit(repository, "add (0, 0) case")
    write(repository, FIX, "TOTAL = 1\n")
    fix_sha = commit(repository, "fix implicit case")
    candidates = regression_red.regression_candidates(repository, base)
    assert [(c.path, c.node, c.fix_sha) for c in candidates] == [
        (TEST, "test_total[0-0]", fix_sha)
    ]

    git(repository, "switch", "-q", "-c", "js-regex-brace", base)
    js_pin = "- [ ] Pin: second; `src/re.ts` → `tests/regex.test.ts::a > second`"
    write(repository, PLAN, pin_plan(js_pin))
    commit(repository, "plan regex brace")
    write(repository, "src/re.ts", "export const x = 1;\n")
    commit(repository, "refactor before regex second test")
    write(
        repository,
        "tests/regex.test.ts",
        'describe("a", () => {\n'
        '  test("re", () => { /\\}/.test("}"); });\n'
        '  test("second", () => {});\n'
        "});\n",
    )
    commit(repository, "late second test after regex brace")
    with pytest.raises(
        ValueError, match="pin first — `tests/regex.test.ts::a > second`"
    ):
        plan_order.order_problem(repository, base)

    git(repository, "switch", "-q", "-c", "dart-template-pin", base)
    dart_pin = (
        "- [ ] Pin: loading; `lib/view.dart` → `test/view_test.dart::shows loading`"
    )
    write(repository, PLAN, pin_plan(dart_pin))
    commit(repository, "plan dart template")
    write(repository, "lib/view.dart", "const v = 1;\n")
    commit(repository, "refactor before dart template test")
    write(
        repository,
        "test/view_test.dart",
        "void main() {\n  for (final s in ['loading']) {\n    test('shows ${s}', () {});\n  }\n}\n",
    )
    commit(repository, "late dart interpolated test")
    with pytest.raises(
        ValueError, match="pin first — `test/view_test.dart::shows loading`"
    ):
        plan_order.order_problem(repository, base)

    git(repository, "switch", "-q", "-c", "rust-attr-stack", base)
    rs_pin = "- [ ] Pin: unix; `src/lib.rs` → `src/lib.rs::test_unix_pin`"
    write(repository, PLAN, pin_plan(rs_pin))
    commit(repository, "plan rust attr stack")
    write(
        repository,
        "src/lib.rs",
        "pub fn val() -> i32 { 1 }\n#[cfg(unix)]\n#[test]\nfn test_unix_pin() { assert_eq!(val(), 1); }\n",
    )
    commit(repository, "pin with preceding cfg(unix) attribute")
    write(
        repository,
        "src/lib.rs",
        "pub fn val() -> i32 { 2 - 1 }\n#[cfg(unix)]\n#[test]\nfn test_unix_pin() { assert_eq!(val(), 1); }\n",
    )
    commit(repository, "refactor rust body after pin")
    plan_order.order_problem(repository, base)


def test_round5_branch_cache_substring_title_module_cases_and_rust_prior_test(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import branch_cache

    write(repository, FIX, "TOTAL = 0\n")
    write(
        repository,
        TEST,
        'import pytest\nCASES = [(1, 1)]\n\n@pytest.mark.parametrize("a,b", CASES)\n'
        "def test_total(a: int, b: int) -> None:\n    assert a == b\n",
    )
    write(
        repository,
        "tests/sub.test.ts",
        'describe("member", () => { test("x ${v}", () => {}); });\n'
        'describe("guest", () => { test("adds tax with a coupon", () => {}); test("shows total", () => {}); });\n',
    )
    write(repository, "src/sub.ts", "export const x = 0;\n")
    write(
        repository,
        "src/lib.rs",
        "pub fn val() -> i32 { 1 }\n#[cfg(test)]\nmod tests { #[test] fn old() { assert_eq!(super::val(), 1); } }\n",
    )
    base = commit(repository, "round5 base")

    # 1. Full branch_cache pass satisfies push, while push-only does not satisfy full
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    full_key = branch_cache.state_key(repository, base, [])
    assert full_key is not None
    branch_cache.remember(full_key)
    monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/fix/a")
    push_key = branch_cache.state_key(repository, base, [])
    assert branch_cache.passed(push_key) is True
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)

    # 2. Module-level CASES variable in parametrize
    row = f"- [ ] Regression: cases var; `{FIX}` → `{TEST}::test_total[0-0]`"
    write(repository, PLAN, fix_plan(row))
    commit(repository, "plan cases var")
    write(
        repository,
        TEST,
        'import pytest\nCASES = [(1, 1), (0, 0)]\n\n@pytest.mark.parametrize("a,b", CASES)\n'
        "def test_total(a: int, b: int) -> None:\n    assert a == b\n",
    )
    commit(repository, "add (0, 0) to CASES")
    write(repository, FIX, "TOTAL = 1\n")
    fix_sha = commit(repository, "fix cases")
    cands = regression_red.regression_candidates(repository, base)
    assert [(c.path, c.node, c.fix_sha) for c in cands] == [
        (TEST, "test_total[0-0]", fix_sha)
    ]

    # 3. Substring title ("adds tax" vs "adds tax with a coupon") & wrong group with template
    git(repository, "switch", "-q", "-c", "sub-title-pin", base)
    sub_pin = (
        "- [ ] Pin: exact; `src/sub.ts` → `tests/sub.test.ts::adds tax`\n"
        "- [ ] Pin: grouped; `src/sub.ts` → `tests/sub.test.ts::member > shows total`"
    )
    write(repository, PLAN, pin_plan(sub_pin))
    commit(repository, "plan substring pin")
    write(repository, "src/sub.ts", "export const x = 1;\n")
    commit(repository, "refactor before both pins")
    write(
        repository,
        "tests/sub.test.ts",
        'describe("member", () => { test("x ${v}", () => {}); test("shows total", () => {}); });\n'
        'describe("guest", () => { test("adds tax with a coupon", () => {}); test("adds tax", () => {}); test("shows total", () => {}); });\n',
    )
    commit(repository, "add late exact and grouped pins")
    with pytest.raises(ValueError) as exc_info:
        plan_order.order_problem(repository, base)
    assert "tests/sub.test.ts::adds tax" in str(exc_info.value)
    assert "tests/sub.test.ts::member > shows total" in str(exc_info.value)

    # 4. Rust earlier #[cfg(test)] edit before inline Pin commit does not count as refactor
    git(repository, "switch", "-q", "-c", "rust-prior-test", base)
    rs_pin = "- [ ] Pin: new; `src/lib.rs` → `src/lib.rs::test_new`"
    write(repository, PLAN, pin_plan(rs_pin))
    commit(repository, "plan rust prior test")
    write(
        repository,
        "src/lib.rs",
        "pub fn val() -> i32 { 1 }\n#[cfg(test)]\nmod tests { #[test] fn old() { assert_eq!(super::val(), 1 + 0); } }\n",
    )
    commit(repository, "update existing rust test")
    write(
        repository,
        "src/lib.rs",
        "pub fn val() -> i32 { 1 }\n#[cfg(test)]\nmod tests {\n  #[test] fn old() { assert_eq!(super::val(), 1 + 0); }\n  #[test] fn test_new() { assert_eq!(super::val(), 1); }\n}\n",
    )
    commit(repository, "add named rust pin")
    write(
        repository,
        "src/lib.rs",
        "pub fn val() -> i32 { 2 - 1 }\n#[cfg(test)]\nmod tests {\n  #[test] fn old() { assert_eq!(super::val(), 1 + 0); }\n  #[test] fn test_new() { assert_eq!(super::val(), 1); }\n}\n",
    )
    commit(repository, "refactor rust prod")
    plan_order.order_problem(repository, base)
