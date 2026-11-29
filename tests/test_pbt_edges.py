"""Edge-case and linear-scaling regression tests for PBT guards and requirement registry."""

import time
from pathlib import Path

import comments
import pbt_guards
import pytest
import requirement_registry
from test_pbt_guards import _repo


def test_changed_exported_fast_check_helper_caught_in_diff_check(
    tmp_path: Path,
) -> None:
    """Catch weakening an exported shared fast-check options module even when the test file is untouched."""
    root = _repo(
        tmp_path,
        "fc-shared-edit",
        {
            "src/helper.ts": "export const opts = { numRuns: 100 };\n",
            "src/unused.ts": "export const fixture = { numRuns: 100 };\n",
            "src/calc.test.ts": (
                'import { assert, property, integer } from "fast-check";\n'
                'import { opts } from "./helper";\n'
                "assert(property(integer(), (n) => n === n), opts);\n"
            ),
        },
    )
    (root / "src/unused.ts").write_text("export const fixture = { numRuns: 1 };\n")
    comments.validate_suppressions(root, "HEAD", screens=False, full=False)

    (root / "src/helper.ts").write_text("export const opts = { numRuns: 2 };\n")
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        comments.validate_suppressions(root, "HEAD", screens=False, full=False)

    idx_root = _repo(
        tmp_path,
        "fc-direct-index",
        {
            ".gitignore": "scratch/\n",
            "src/shared/index.ts": "export const opts = { numRuns: 100 };\n",
            "src/shared/calc.test.ts": (
                'import fc, { assert as fcAssert } from "fast-check";\n'
                'import { opts } from "./index";\n'
                "fcAssert(fc.property(fc.integer(), (n) => n === n), opts);\n"
            ),
            "src/only_ignored.ts": "export const scratchOpts = { numRuns: 100 };\n",
        },
    )
    (idx_root / "scratch").mkdir()
    (idx_root / "scratch/tmp.test.ts").write_text(
        'import fc from "fast-check";\n'
        'import { scratchOpts } from "../src/only_ignored";\n'
        "fc.assert(fc.property(fc.integer(), (n) => n === n), scratchOpts);\n"
    )
    (idx_root / "src/only_ignored.ts").write_text(
        "export const scratchOpts = { numRuns: 1 };\n"
    )
    comments.validate_suppressions(idx_root, "HEAD", screens=False, full=False)

    (idx_root / "src/shared/index.ts").write_text(
        "export const opts = { numRuns: 2 };\n"
    )
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        comments.validate_suppressions(idx_root, "HEAD", screens=False, full=False)

    for idx, (test_rel, spec) in enumerate(
        (
            ("src/shared/calc.test.ts", '"./"'),
            ("src/shared/calc.test.ts", "'.'"),
            ("src/shared/tests/calc.test.ts", '"../"'),
            ("src/shared/tests/calc.test.ts", '".."'),
            ("src/shared/a/b/calc.test.ts", '"../../"'),
        )
    ):
        dot_root = _repo(
            tmp_path,
            f"fc-dot-{idx}",
            {
                "src/shared/index.ts": "export const opts = { numRuns: 100 };\n",
                test_rel: (
                    'import fc from "fast-check";\n'
                    f"import {{ opts }} from {spec};\n"
                    "fc.assert(fc.property(fc.integer(), (n) => n === n), opts);\n"
                ),
            },
        )
        (dot_root / "src/shared/index.ts").write_text(
            "export const opts = { numRuns: 1 };\n"
        )
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            comments.validate_suppressions(dot_root, "HEAD", screens=False, full=False)


def test_fast_check_named_aliased_imports_and_options_arg_scoping() -> None:
    """Support named/aliased/combined fast-check imports, trailing commas, and options-arg-only scoping."""
    for bad in (
        'import { assert, property, integer } from "fast-check";\nassert(property(integer(), () => true), { numRuns: 2 });\n',
        'import { assert as fcAssert, property, integer } from "fast-check";\nconst o = { endOnFailure: true };\nfcAssert(property(integer(), () => true), o);\n',
        'import myFc, { assert as fcAssert } from "fast-check";\nmyFc.assert(myFc.property(myFc.integer(), () => true), { numRuns: 2 });\n',
        'import myFc, { assert as fcAssert } from "fast-check";\nfcAssert(myFc.property(myFc.integer(), () => true), { endOnFailure: true });\n',
        'import * as myFc from "fast-check";\nmyFc.configureGlobal({ numRuns: 3 });\n',
        'const { commands } = require("fast-check");\ncommands([cmd], { maxCommands: 1 });\n',
        'test.prop([fc.integer()], { numRuns: 1 },)("trailing comma", () => {});\n',
        'test.prop([fc.integer()], "direct ok", () => {}, { numRuns: 2 });\n',
    ):
        assert pbt_guards.pbt_file_hits("src/a.test.ts", bad, "holds"), (
            f"Expected hit for {bad!r}"
        )

    for ok in (
        'import fc from "fast-check";\nfc.assert(fc.property(fc.constant({ numRuns: 1 }), () => true));\n',
        'import { assert, property, constant } from "fast-check";\nassert(property(constant({ numRuns: 1 }), () => true), { numRuns: 50 });\n',
        'test.prop([fc.constant({ numRuns: 1 })])("fixture arb", () => {});\n',
        'test.prop([fc.constant({ numRuns: 1 })], "fixture direct", () => {});\n',
    ):
        assert pbt_guards.pbt_file_hits("src/ok.test.ts", ok, "holds") == [], (
            f"Unexpected hit for {ok!r}"
        )


def test_quint_shell_splitter_handles_background_amp_and_redirections() -> None:
    """Split background `&` into separate commands while keeping `2>&1` and `&>` redirections intact."""
    for ok in (
        "run: quint run spec.qnt & python train.py --max-steps=1; wait\n",
        "run: quint run spec.qnt 2>&1 && python train.py --max-steps=1\n",
    ):
        assert pbt_guards.pbt_file_hits(".github/workflows/ci.yml", ok, "holds") == []

    for bad in (
        "run: quint run --max-steps=1 spec.qnt 2>&1\n",
        "run: quint run --max-steps=1 spec.qnt &> out.log\n",
    ):
        assert pbt_guards.pbt_file_hits(".github/workflows/ci.yml", bad, "holds")


def test_requirement_registry_ignores_template_fixtures_and_scales_linearly(
    tmp_path: Path,
) -> None:
    """Ignore test.prop inside template/string literals and scan 400 requirements in one O(N) pass."""
    req = "REQ"
    body = [
        f'const tpl = `test.prop([fc.integer()])("{req}-TPL-000", () => {{}})`;',
        f"const str = \"test.prop([fc.integer()])('{req}-STR-000', () => {{}})\";",
    ]
    for idx in range(400):
        body.append(
            f'test.prop([fc.integer()])("{req}-SCALE-{idx:03d} holds", (n) => expect(n).toBe(n));'
        )
    root = _repo(tmp_path, "req-scale", {"src/scale.test.ts": "\n".join(body) + "\n"})

    start = time.monotonic()
    found = requirement_registry.requirement_tests(root)
    elapsed = time.monotonic() - start

    assert f"{req}-TPL-000" not in found
    assert f"{req}-STR-000" not in found
    assert len(found) == 400
    assert elapsed < 0.5, f"Expected O(N) single-pass scan, took {elapsed:.3f}s"
