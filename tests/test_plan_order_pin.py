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
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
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
    assert regression_red.check_regressions(repository, base, [], [], None) is True
    assert f"pin first — `{TEST}::test_tax_pin`" in capsys.readouterr().out
    with pytest.raises(ValueError, match=f"pin first — `{TEST}::test_tax_pin`"):
        plan_order.order_problem(repository, base)

    monkeypatch.delenv("HARD_ENG_ONE_COMMIT")
    with pytest.raises(ValueError, match=f"pin first — `{TEST}::test_tax_pin`"):
        plan_order.order_problem(repository, base)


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


def _ordered_candidates(root: Path, point: str) -> list[plan_order.RegressionCandidate]:
    from project_files import keeping

    with keeping("references"):
        plan_order.order_problem(root, point)
        return regression_red.regression_candidates(root, point)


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
    candidates = _ordered_candidates(repository, base)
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
    candidates = _ordered_candidates(repository, base)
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

    # 1. Push-only branch_cache pass triggers full order check and writes .full cache in regression_red
    import regression_red

    full_key = branch_cache.state_key(repository, base, [])
    assert full_key is not None
    branch_cache.remember(full_key)
    assert branch_cache.passed(full_key) is True
    full_marker = full_key[0].with_name(full_key[1] + ".full")
    assert not full_marker.exists()
    cands, err = regression_red._full_order_candidates(repository, base)
    assert cands == [] and err is None and full_marker.is_file()
    assert branch_cache.passed(full_key) is True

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
    cands = _ordered_candidates(repository, base)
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


def test_round6_template_vs_literal_class_cases_and_multiline_class_setup(
    repository: Path,
) -> None:
    write(repository, "src/tax.ts", "export const x = 0;\n")
    write(
        repository,
        "tests/tax.test.ts",
        'const kind = "coupon";\ntest(`adds tax with ${kind}`, () => {});\n',
    )
    write(repository, FIX, "TOTAL = 0\n")
    write(
        repository,
        TEST,
        "import pytest\n\nclass TestTotals:\n    CASES = [(1, 1)]\n"
        '    @pytest.mark.parametrize("a,b", CASES)\n'
        "    def test_total(self, a: int, b: int) -> None:\n        assert a == b\n",
    )
    base = commit(repository, "round6 base")

    # 1. Earlier template `adds tax with ${kind}` must not credit a later literal `adds tax with cash`
    pin_row = "- [ ] Pin: cash; `src/tax.ts` → `tests/tax.test.ts::adds tax with cash`"
    write(repository, PLAN, pin_plan(pin_row))
    commit(repository, "plan cash pin")
    write(repository, "src/tax.ts", "export const x = 1;\n")
    commit(repository, "refactor tax before cash pin")
    write(
        repository,
        "tests/tax.test.ts",
        'const kind = "coupon";\ntest(`adds tax with ${kind}`, () => {});\n'
        'test("adds tax with cash", () => {});\n',
    )
    commit(repository, "late literal cash pin")
    with pytest.raises(
        ValueError, match="pin first — `tests/tax.test.ts::adds tax with cash`"
    ):
        plan_order.order_problem(repository, base)

    # 2. Class-body CASES in @pytest.mark.parametrize
    git(repository, "switch", "-q", "-c", "cls-cases", base)
    reg_row = (
        f"- [ ] Regression: cls cases; `{FIX}` → `{TEST}::TestTotals::test_total[0-0]`"
    )
    write(repository, PLAN, fix_plan(reg_row))
    commit(repository, "plan cls cases")
    write(
        repository,
        TEST,
        "import pytest\n\nclass TestTotals:\n    CASES = [(1, 1), (0, 0)]\n"
        '    @pytest.mark.parametrize("a,b", CASES)\n'
        "    def test_total(self, a: int, b: int) -> None:\n        assert a == b\n",
    )
    commit(repository, "add (0, 0) to class CASES")
    write(repository, FIX, "TOTAL = 1\n")
    fix_sha = commit(repository, "fix cls cases")
    cands = _ordered_candidates(repository, base)
    assert [(c.path, c.node, c.fix_sha) for c in cands] == [
        (TEST, "TestTotals::test_total[0-0]", fix_sha)
    ]

    # 3. Multiline class header splice keeps valid Python syntax
    pre_ml = (
        "class BaseA:\n    pass\n\n"
        "class TestTotals(\n    BaseA,\n):\n"
        "    def test_tax(self) -> None:\n        assert True\n"
    )
    head_ml = (
        "class BaseA:\n    pass\n\n"
        "class TestTotals(\n    BaseA,\n):\n"
        "    def setup_method(self) -> None:\n        self.v = 1\n"
        "    def test_tax(self) -> None:\n        assert self.v == 1\n"
    )
    import py_test_splice

    spliced = py_test_splice.splice_python_tests(
        pre_ml, head_ml, {"TestTotals::test_tax"}
    )
    assert spliced is not None
    compile(spliced, "<spliced>", "exec")
    assert "def setup_method" in spliced


def test_round6_shell_quoting_cfg_cd_routing_pbxgroup_untracked_and_push_partial(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from typing import cast

    import regression_commands
    from gate_config import Gate, Group

    monkeypatch.delenv("CI", raising=False)
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)

    root, work = tmp_path / "r6", tmp_path / "w6"
    for d in (root, work):
        (d / "app/tests/integration").mkdir(parents=True)
        (d / "config").mkdir(parents=True)
        (d / "App.xcodeproj").mkdir(parents=True)
    (work / "config/pytest.cfg").write_text(
        "[tool:pytest]\naddopts = -p pytester --cov=app\n"
    )
    (root / ".venv-check/lib/python3.12/site-packages").mkdir(parents=True)

    py_group = cast(Group, {"path": ".", "language": "python", "checks": []})
    u_gate = cast(
        Gate,
        {
            "name": "unit",
            "role": "tests",
            "command": ["sh", "-c", "cd app && pytest tests/unit"],
        },
    )
    i_gate = cast(
        Gate,
        {
            "name": "int",
            "role": "tests",
            "command": ["sh", "-c", "cd app && pytest tests/integration"],
        },
    )
    multi = cast(Group, {"path": ".", "language": "python", "checks": [u_gate, i_gate]})
    owned = regression_red._ranked_owners(
        "app/tests/integration/test_a.py", [(multi, u_gate), (multi, i_gate)], root
    )
    assert owned and owned[0][1]["name"] == "int"

    cfg_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["pytest", "-c", "config/pytest.cfg"],
        },
    )
    cfg_built = regression_commands.build_run(
        root, work, py_group, cfg_gate, "tests/t.py", "test_x", "test_x"
    )
    assert (
        cfg_built is not None
        and "-p pytester" in cfg_built[0][cfg_built[0].index("-o") + 1]
    )

    dyn_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'export TEST_ROOT="$PWD/tests"; PYTHONPATH="$PWD/src" UV_PROJECT_ENVIRONMENT=.venv-check APP_CONFIG="$PWD/c.toml" uv run pytest --confcutdir "$TEST_ROOT"',
            ],
        },
    )
    dyn_built = regression_commands.build_run(
        root, work, py_group, dyn_gate, "tests/t.py", "test_x", "test_x"
    )
    assert dyn_built is not None
    script = dyn_built[0][2]
    assert '"$TEST_ROOT"' in script and "'$TEST_ROOT'" not in script
    assert "UV_PROJECT_ENVIRONMENT=.venv-check" not in script
    assert dyn_built[1]["UV_PROJECT_ENVIRONMENT"] == str(
        (root / ".venv-check").resolve()
    )
    assert "_he_py" in script


def test_round6_pbxgroup_untracked_bunfig_and_offline_pods(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from typing import cast

    import regression_swift
    from gate_config import Gate, Group

    base = git(repository, "rev-parse", "HEAD")
    root, work = tmp_path / "r6b", tmp_path / "w6b"
    for d in (root, work):
        (d / "App.xcodeproj").mkdir(parents=True)
        (d / "ios").mkdir(parents=True)
    base_pbx = (
        "/* Begin PBXBuildFile section */\n"
        "\t\tBF01 = {isa = PBXBuildFile; fileRef = FR01; };\n"
        "/* End PBXBuildFile section */\n"
        "/* Begin PBXFileReference section */\n"
        '\t\tFR01 = {isa = PBXFileReference; path = TaxTests.swift; sourceTree = "<group>"; };\n'
        "/* End PBXFileReference section */\n"
        "/* Begin PBXGroup section */\n"
        '\t\tGR01 = {isa = PBXGroup; children = (\n\t\t\tFR01,\n\t\t); path = RunnerTests; sourceTree = "<group>"; };\n'
        "/* End PBXGroup section */\n"
        "/* Begin PBXNativeTarget section */\n"
        '\t\tNT01 = {isa = PBXNativeTarget; buildPhases = (BP01,); name = RunnerTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
        "/* End PBXNativeTarget section */\n"
        "/* Begin PBXSourcesBuildPhase section */\n"
        "\t\tBP01 = {isa = PBXSourcesBuildPhase; files = (\n\t\t\tBF01,\n\t\t); };\n"
        "/* End PBXSourcesBuildPhase section */\n"
    )
    head_pbx = (
        base_pbx.replace(
            "/* End PBXBuildFile section */",
            "\t\tBF02 = {isa = PBXBuildFile; fileRef = FR02; };\n/* End PBXBuildFile section */",
        )
        .replace(
            "/* End PBXFileReference section */",
            '\t\tFR02 = {isa = PBXFileReference; path = Fixture.swift; sourceTree = "<group>"; };\n/* End PBXFileReference section */',
        )
        .replace("\t\t\tFR01,\n", "\t\t\tFR01,\n\t\t\tFR02,\n")
        .replace("\t\t\tBF01,\n", "\t\t\tBF01,\n\t\t\tBF02,\n")
    )
    (work / "App.xcodeproj/project.pbxproj").write_text(base_pbx)
    (root / "App.xcodeproj/project.pbxproj").write_text(head_pbx)
    regression_swift.sync_xcode_test_sources(
        root, work, {"RunnerTests/Fixture.swift"}, set()
    )
    synced = (work / "App.xcodeproj/project.pbxproj").read_text()
    assert "\t\t\tFR02,\n" in synced.split("PBXGroup section")[1]

    write(repository, "bunfig.toml", '[test]\npreload = ["./local_preload.ts"]\n')
    write(repository, "local_preload.ts", "export const x = 1;\n")
    tree = tmp_path / "tree_untracked"
    tree.mkdir()
    js_g = cast(Group, {"path": ".", "language": "javascript", "checks": []})
    js_gt = cast(Gate, {"name": "tests", "role": "tests", "command": ["bun", "test"]})
    regression_red._overlay_tests(
        repository,
        tree,
        base,
        [
            regression_red.Target(
                "tests/a.test.ts", "t", "t", frozenset(), base, js_g, js_gt
            )
        ],
    )
    assert not (tree / "bunfig.toml").exists()
    assert not (tree / "local_preload.ts").exists()

    (root / "ios/Pods").mkdir()
    (root / "ios/Podfile.lock").write_text("PODS:\n  - A (2.0)\n")
    (work / "ios/Podfile.lock").write_text("PODS:\n  - A (1.0)\n")
    pod_calls: list[list[str]] = []

    def forbid_pod(cmd: list[str], **_kw: object) -> None:
        pod_calls.append(cmd)

    monkeypatch.setattr(regression_red, "run_in_group", forbid_pod)
    sw_g = cast(Group, {"path": "ios", "language": "swift", "checks": []})
    sw_gt = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["xcodebuild", "test"]}
    )
    regression_red.prepare_deps(root, work, sw_g, sw_gt, 60.0)
    assert pod_calls == []
    assert (work / "ios/Pods").is_symlink()
    assert (work / "ios/Podfile.lock").read_text() == "PODS:\n  - A (2.0)\n"
