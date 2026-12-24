"""Tests for property-based test and formal-prover anti-weakening, gate auto-detection, and test recognition."""

import json
from pathlib import Path

import comments
import formal_gates
import pbt_guards
import plan_tests
import pytest
import removed_tests
import requirement_registry
import whole_project
from conftest import SOURCE, seed_repo


def _repo(tmp_path: Path, name: str, files: dict[str, str]) -> Path:
    return seed_repo(tmp_path, files, name)


@pytest.mark.parametrize(
    ("rel", "bad_code"),
    [
        (
            "tests/test_calc.py",
            "from hypothesis import settings\n@settings(max_examples=0)\ndef test_a(): pass\n",
        ),
        (
            "tests/test_calc.py",
            "from hypothesis import settings\n@settings(max_examples=4)\ndef test_a(): pass\n",
        ),
        (
            "tests/test_calc.py",
            "from hypothesis import settings\n@settings(stateful_step_count=0)\nclass M: pass\n",
        ),
        (
            "tests/test_calc.py",
            "from hypothesis import settings\n@settings(stateful_step_count=1)\nclass M: pass\n",
        ),
        (
            "tests/test_calc.py",
            "from hypothesis import settings\n@settings(phases=())\ndef test_a(): pass\n",
        ),
        (
            "tests/test_calc.py",
            "from hypothesis import settings\n@settings(phases=[])\ndef test_a(): pass\n",
        ),
        (
            "tests/test_calc.py",
            "from hypothesis import Phase, settings\n@settings(phases=[Phase.explicit])\ndef test_a(): pass\n",
        ),
        (
            "tests/test_calc.py",
            "from hypothesis import Phase, settings\n@settings(phases=[Phase.explicit, Phase.generate])\ndef test_a(): pass\n",
        ),
        (
            "tests/test_calc.py",
            "from hypothesis import Phase, settings\n@settings(phases=[Phase.explicit, Phase.shrink])\ndef test_a(): pass\n",
        ),
        (
            "tests/test_calc.py",
            "from hypothesis import HealthCheck, settings\n@settings(suppress_health_check=list(HealthCheck))\ndef test_a(): pass\n",
        ),
        (
            "tests/test_calc.py",
            "from hypothesis import HealthCheck, settings\n@settings(suppress_health_check=HealthCheck.all())\ndef test_a(): pass\n",
        ),
        (".github/workflows/ci.yml", "env:\n  HYPOTHESIS_MAX_EXAMPLES: 2\n"),
        (".env", "HYPOTHESIS_MAX_EXAMPLES=0\n"),
        (
            "src/calc.test.ts",
            "fc.assert(fc.property(fc.integer(), () => true), { numRuns: 0 });\n",
        ),
        (
            "src/calc.test.ts",
            "fc.assert(fc.property(fc.integer(), () => true), { numRuns: 4 });\n",
        ),
        (
            "src/calc.test.ts",
            "fc.assert(fc.property(fc.integer(), () => true), { endOnFailure: true });\n",
        ),
        (
            "src/calc.test.ts",
            "fc.assert(fc.property(fc.integer(), () => true), { interruptAfterTimeLimit: 0 });\n",
        ),
        (
            "src/calc.test.ts",
            "fc.assert(fc.property(fc.integer(), () => true), { skipAllAfterTimeLimit: 0 });\n",
        ),
        ("src/calc.test.ts", "fc.configureGlobal({ numRuns: 2 });\n"),
        ("src/calc.test.ts", "fc.commands([cmd], { maxCommands: 0 });\n"),
        ("src/calc.test.ts", "fc.commands([cmd], { maxCommands: 1 });\n"),
        (
            "src/calc.test.ts",
            "test.prop([fc.integer()], { numRuns: 3 })('ok', () => {});\n",
        ),
        ("tests/props.rs", "let cfg = ProptestConfig::with_cases(0);\n"),
        ("tests/props.rs", "let cfg = ProptestConfig::with_cases(4);\n"),
        (
            "tests/props.rs",
            "let cfg = ProptestConfig { cases: 2, ..ProptestConfig::default() };\n",
        ),
        (
            "tests/props.rs",
            "let cfg = ProptestConfig { max_shrink_iters: 0, ..ProptestConfig::default() };\n",
        ),
        (
            "tests/props.rs",
            "let cfg = ProptestConfig { max_shrink_time: 0, ..ProptestConfig::default() };\n",
        ),
        (
            "tests/props.rs",
            "QuickCheck::new().tests(3).quickcheck(prop as fn(i32) -> bool);\n",
        ),
        (".github/workflows/ci.yml", "env:\n  PROPTEST_CASES: 4\n"),
        ("test/calc_test.dart", "final cfg = ExploreConfig(numRuns: 2);\n"),
        ("test/calc_test.dart", "final cfg = ExploreConfig(maxExamples: 4);\n"),
        ("test/calc_test.dart", "final cfg = ExploreConfig(shrink: false);\n"),
        ("test/calc_test.dart", "final cfg = ExploreConfig(maxShrinks: 0);\n"),
        (
            "test/calc_test.dart",
            "import 'package:kiri_check/kiri_check.dart';\nvoid main() { KiriCheck.maxExamples = 2; }\n",
        ),
        ("src/kani_proof.rs", "#[kani::proof]\n#[kani::unwind(0)]\nfn p() {}\n"),
        ("src/kani_proof.rs", "#[kani::proof]\n#[kani::unwind(1)]\nfn p() {}\n"),
        (
            "src/kani_proof.rs",
            "fn p(x: u32) { kani::assume(false); assert!(x < 10); }\n",
        ),
        (
            "src/kani_proof.rs",
            "fn p(x: u32) {\n  #[cfg(not(kani))]\n  assert!(x < 10);\n}\n",
        ),
        (
            "src/kani_proof.rs",
            "fn p(x: u32) {\n  #[cfg(not(kani))]\n  { debug_assert!(x < 10); }\n}\n",
        ),
        (".github/workflows/kani.yml", "run: cargo kani --no-unwinding-assertions\n"),
        (".github/workflows/kani.yml", "run: cargo kani --no-assertion-reach-checks\n"),
        (".github/workflows/kani.yml", "run: cargo kani --no-overflow-checks\n"),
        (".github/workflows/kani.yml", "run: cargo kani --no-memory-safety-checks\n"),
        ("src/model.py", "# crosshair: off\ndef f(x: int) -> int:\n    return x\n"),
        (
            "hard-eng.gates.json",
            '{"shared":[{"name":"ch","command":["crosshair","check","--per_condition_timeout=0","src"]}]}\n',
        ),
        (
            "hard-eng.gates.json",
            '{"shared":[{"name":"ch","command":["crosshair","check","--per_path_timeout","0","src"]}]}\n',
        ),
        (
            "hard-eng.gates.json",
            '{"shared":[{"name":"ch","command":["crosshair","check","--max_iterations=1","src"]}]}\n',
        ),
        ("pyproject.toml", "[tool.crosshair]\nper_condition_timeout = 0\n"),
        (".github/workflows/spec.yml", "run: quint run --max-samples=1 spec.qnt\n"),
        (".github/workflows/spec.yml", "run: quint verify --max-steps=0 spec.qnt\n"),
        (".github/workflows/spec.yml", "run: quint run --max-steps=1 spec.qnt\n"),
    ],
)
def test_pbt_and_formal_anti_weakening_rejects_weak_configs(
    tmp_path: Path, rel: str, bad_code: str
) -> None:
    """HE-NO-SWITCH-OFF: reject weakened property-test and formal-prover settings in whole-project and diff checks."""
    hits = pbt_guards.pbt_file_hits(rel, bad_code, "holds")
    assert hits, f"Expected hit for {rel}: {bad_code!r}"

    root = _repo(tmp_path, "base", {"README.md": "ok\n"})
    target = root / rel
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(bad_code)
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        comments.validate_suppressions(root, "HEAD", screens=False, full=False)
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        whole_project.validate_whole_project(root)


@pytest.mark.parametrize(
    ("rel", "good_code"),
    [
        (
            "tests/test_ok.py",
            (
                "from hypothesis import HealthCheck, Phase, settings\n"
                "@settings(deadline=None, derandomize=True, max_examples=50, stateful_step_count=10,\n"
                "          phases=[Phase.explicit, Phase.reuse, Phase.generate, Phase.shrink],\n"
                "          suppress_health_check=[HealthCheck.too_slow])\n"
                "def test_ok(): pass\n"
            ),
        ),
        (
            "tests/test_comments_ok.py",
            (
                'DOC = "@settings(max_examples=0) # crosshair: off"\n'
                "# @settings(max_examples=1)\n"
                "def test_ok(): pass\n"
            ),
        ),
        (
            "src/ok.test.ts",
            (
                "fc.assert(fc.property(fc.integer(), () => true), { numRuns: 100, endOnFailure: false, interruptAfterTimeLimit: 5000 });\n"
                "fc.commands([cmd], { maxCommands: 20 });\n"
                "// fc.assert(prop, { numRuns: 1 });\n"
                'const note = "numRuns: 0";\n'
            ),
        ),
        (
            "tests/ok.rs",
            (
                "let cfg = ProptestConfig::with_cases(64);\n"
                "let cfg2 = ProptestConfig { cases: 10, max_shrink_iters: 100, max_shrink_time: 1000, ..ProptestConfig::default() };\n"
                "QuickCheck::new().tests(100);\n"
                "#[kani::unwind(4)]\n"
                'fn ok(x: u32) { kani::assume(x < 10); #[cfg(not(kani))] println!("{}", x); }\n'
            ),
        ),
        (
            "test/ok_test.dart",
            (
                "final cfg = ExploreConfig(numRuns: 100, maxShrinks: 50);\n"
                "// ExploreConfig(numRuns: 1, shrink: false);\n"
            ),
        ),
        (
            ".github/workflows/ci.yml",
            (
                "env:\n  HYPOTHESIS_MAX_EXAMPLES: 100\n  PROPTEST_CASES: 256\n"
                "# quint run --max-samples=1 spec.qnt\n"
                "run: quint run --max-samples=100 --max-steps=20 spec.qnt\n"
            ),
        ),
        (
            "hard-eng.gates.json",
            '{"shared":[{"name":"ch","command":["crosshair","check","--per_condition_timeout=10","--max_iterations=50","src"]}]}\n',
        ),
    ],
)
def test_valid_pbt_and_formal_configs_and_ci_flags_pass(
    rel: str, good_code: str
) -> None:
    """Allow deadline=None, derandomize=True, valid budgets, comments, and string literals."""
    assert pbt_guards.pbt_file_hits(rel, good_code, "holds") == []


def test_formal_prover_auto_detection_requires_matching_gates(tmp_path: Path) -> None:
    """Require hard-eng.gates.json gates when Kani, CrossHair, Quint, or TLA+ specs exist."""
    base_gates = json.dumps({"version": 1, "packages": [], "shared": []}) + "\n"

    kani_repo = _repo(
        tmp_path,
        "kani",
        {
            "src/lib.rs": "#[kani::proof]\n#[kani::unwind(4)]\nfn check() {}\n",
            "hard-eng.gates.json": base_gates,
        },
    )
    with pytest.raises(ValueError, match="cargo kani"):
        whole_project.validate_whole_project(kani_repo)
    (kani_repo / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "version": 1,
                "packages": [],
                "shared": [{"name": "kani", "command": ["cargo", "kani"]}],
            }
        )
    )
    whole_project.validate_whole_project(kani_repo)

    ch_repo = _repo(
        tmp_path,
        "crosshair",
        {
            "pyproject.toml": '[project]\nname = "x"\ndependencies = ["crosshair-tool>=0.0.70"]\n',
            "hard-eng.gates.json": base_gates,
        },
    )
    with pytest.raises(ValueError, match="crosshair check"):
        whole_project.validate_whole_project(ch_repo)
    (ch_repo / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "version": 1,
                "packages": [],
                "shared": [
                    {
                        "name": "crosshair",
                        "command": ["uv", "run", "crosshair", "check", "src"],
                    }
                ],
            }
        )
    )
    whole_project.validate_whole_project(ch_repo)

    qnt_repo = _repo(
        tmp_path,
        "quint",
        {"specs/ledger.qnt": "module ledger {}\n", "hard-eng.gates.json": base_gates},
    )
    with pytest.raises(ValueError, match="quint verify"):
        whole_project.validate_whole_project(qnt_repo)
    (qnt_repo / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "version": 1,
                "packages": [],
                "shared": [
                    {
                        "name": "quint",
                        "command": ["quint", "verify", "specs/ledger.qnt"],
                    }
                ],
            }
        )
    )
    whole_project.validate_whole_project(qnt_repo)

    tla_repo = _repo(
        tmp_path,
        "tla",
        {
            "specs/Lock.tla": "---- MODULE Lock ----\n====\n",
            "specs/Lock.cfg": "SPECIFICATION Spec\n",
            "hard-eng.gates.json": base_gates,
        },
    )
    with pytest.raises(ValueError, match="tlc"):
        whole_project.validate_whole_project(tla_repo)
    (tla_repo / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "version": 1,
                "packages": [],
                "shared": [
                    {
                        "name": "tla",
                        "command": ["java", "-jar", "tla2tools.jar", "specs/Lock.tla"],
                    }
                ],
            }
        )
    )
    whole_project.validate_whole_project(tla_repo)

    fixture_only = _repo(
        tmp_path,
        "fixture-only",
        {
            "tests/fixtures/spec.qnt": "module f {}\n",
            "tests/fixtures/Spec.tla": "---- MODULE Spec ----\n====\n",
            "tests/fixtures/Spec.cfg": "SPECIFICATION Spec\n",
            "hard-eng.gates.json": base_gates,
        },
    )
    whole_project.validate_whole_project(fixture_only)


def test_property_tests_are_recognized_as_real_tests(tmp_path: Path) -> None:
    """Recognize test.prop, it.prop, Glados.test, and Rust proptest! across comments, registry, and plan_tests."""
    req = "REQ"
    math_id = f"{req}-MATH-ADD commutes"
    str_id = f"{req}-STR-TRIM idempotent"
    dart_id = f"{req}-DART-INV holds"
    rust_id = f"{req}-RUST-INV commutes"
    ts_block = [
        (1, f"test.prop([fc.integer()])('{math_id}', (a) => {{"),
        (2, "  expect(a + 0).toBe(a);"),
        (3, "});"),
    ]
    it_block = [
        (1, f'it.prop([fc.string()])("{str_id}", (s) => {{'),
        (2, "  expect(s.trim()).toBe(s.trim().trim());"),
        (3, "});"),
    ]
    dart_block = [
        (1, f"Glados<int>().test('{dart_id}', (n) {{"),
        (2, "  expect(n - n, 0);"),
        (3, "});"),
    ]
    rust_block = [
        (1, "    fn commutes(a in 0..100i32) {"),
        (2, "        prop_assert_eq!(a + 0, a);"),
        (3, "    }"),
    ]

    assert removed_tests.test_name(ts_block) == math_id
    assert removed_tests.test_name(it_block) == str_id
    assert removed_tests.test_name(dart_block) == dart_id
    assert removed_tests.test_name(rust_block) == "commutes"

    root = _repo(
        tmp_path,
        "recog",
        {
            "src/math.test.ts": (
                "\n".join(t for _, t in ts_block)
                + "\n"
                + "\n".join(t for _, t in it_block)
                + "\n"
            ),
            "test/inv_test.dart": "\n".join(t for _, t in dart_block) + "\n",
            "tests/props.rs": (
                "proptest! {\n"
                f"    /// {rust_id}\n"
                "    #[test]\n"
                "    fn commutes(a in 0..100i32) {\n"
                "        prop_assert_eq!(a + 0, a);\n"
                "    }\n"
                "}\n"
                "#[proptest]\n"
                "fn strategy_prop(x: i32) { prop_assert_eq!(x, x); }\n"
            ),
        },
    )
    assert (
        requirement_registry.covering_test(root, "src/math.test.ts", 1, ts_block[0][1])
        == math_id
    )
    assert (
        requirement_registry.covering_test(root, "src/math.test.ts", 4, it_block[0][1])
        == str_id
    )
    assert (
        requirement_registry.covering_test(
            root, "test/inv_test.dart", 1, dart_block[0][1]
        )
        == dart_id
    )
    assert (
        requirement_registry.covering_test(
            root, "tests/props.rs", 2, f"    /// {rust_id}"
        )
        == "commutes"
    )
    assert (
        plan_tests.missing_tests(
            root,
            [
                ("src/math.test.ts", math_id),
                ("src/math.test.ts", str_id),
                ("test/inv_test.dart", dart_id),
                ("tests/props.rs", "commutes"),
                ("tests/props.rs", "strategy_prop"),
            ],
        )
        == []
    )


def test_hard_eng_self_check_has_zero_pbt_or_formal_findings() -> None:
    """Running pbt_guards on Hard Eng itself produces zero findings and zero formal-prover detections."""
    texts = whole_project.text_files(SOURCE)
    from project_files import UNOWNED

    owned = [name for name in texts if not name.startswith(UNOWNED)]
    pbt_hits = [
        hit
        for name in owned
        for hit in pbt_guards.pbt_file_hits(name, texts[name], "holds")
    ]
    assert pbt_hits == []
    assert formal_gates.formal_prover_gate_hits(SOURCE, texts) == []


def test_tla_gate_rejects_sany_and_unrelated_cfg_files(tmp_path: Path) -> None:
    """Reject SANY syntax-only gates and ignore unrelated .cfg files such as setup.cfg."""
    base_gates = json.dumps({"version": 1, "packages": [], "shared": []}) + "\n"

    unrelated_cfg = _repo(
        tmp_path,
        "unrelated-cfg",
        {
            "specs/Lock.tla": "---- MODULE Lock ----\n====\n",
            "setup.cfg": "[metadata]\nname = demo\n",
            "specs/setup.cfg": "[flake8]\nmax-line-length = 100\n",
            "specs/other.cfg": "foo = bar\n",
            "hard-eng.gates.json": base_gates,
        },
    )
    whole_project.validate_whole_project(unrelated_cfg)

    ini_same_stem = _repo(
        tmp_path,
        "tla-ini-other-dir",
        {
            "specs/Lock.tla": "---- MODULE Lock ----\n====\n",
            "device/Lock.cfg": "[connection]\nhost = 127.0.0.1\n",
            "hard-eng.gates.json": base_gates,
        },
    )
    whole_project.validate_whole_project(ini_same_stem)

    stem_subdir = _repo(
        tmp_path,
        "tla-stem-subdir",
        {
            "specs/Lock.tla": "---- MODULE Lock ----\n====\n",
            "specs/configs/Lock.cfg": "INIT Init\n",
            "hard-eng.gates.json": base_gates,
        },
    )
    with pytest.raises(ValueError, match="tlc"):
        whole_project.validate_whole_project(stem_subdir)

    tla_repo = _repo(
        tmp_path,
        "tla-checkers",
        {
            "specs/Lock.tla": "---- MODULE Lock ----\n====\n",
            "specs/configs/MC_Lock.cfg": "SPECIFICATION Spec\n",
            "hard-eng.gates.json": json.dumps(
                {
                    "version": 1,
                    "packages": [],
                    "shared": [
                        {
                            "name": "sany",
                            "command": [
                                "java",
                                "-cp",
                                "tla2tools.jar",
                                "tla2sany.SANY",
                                "specs/Lock.tla",
                            ],
                        }
                    ],
                }
            ),
        },
    )
    with pytest.raises(ValueError, match="tlc"):
        whole_project.validate_whole_project(tla_repo)

    for cmd in (
        ["java", "-cp", "tla2tools.jar", "tlc2.TLC", "specs/Lock.tla"],
        ["tlc", "specs/Lock.tla"],
        ["apalache-mc", "check", "specs/Lock.tla"],
        ["sh", "-c", "java -cp /opt/tla2tools.jar tlc2.TLC specs/Lock.tla"],
    ):
        (tla_repo / "hard-eng.gates.json").write_text(
            json.dumps(
                {
                    "version": 1,
                    "packages": [],
                    "shared": [{"name": "tla", "command": cmd}],
                }
            )
        )
        whole_project.validate_whole_project(tla_repo)


def test_deletion_only_pbt_weakening_caught_without_flagging_untouched_legacy(
    tmp_path: Path,
) -> None:
    """Catch deletion-only weakening like dropping Phase.shrink while ignoring untouched legacy violations."""
    initial = (
        "from hypothesis import Phase, settings\n"
        "@settings(max_examples=2)\n"
        "def test_legacy() -> None:\n"
        "    assert True\n\n"
        "@settings(\n"
        "    phases=[\n"
        "        Phase.explicit,\n"
        "        Phase.generate,\n"
        "        Phase.shrink,\n"
        "    ]\n"
        ")\n"
        "def test_active() -> None:\n"
        "    assert True\n"
    )
    root = _repo(tmp_path, "del-weak", {"tests/test_props.py": initial})
    target = root / "tests/test_props.py"

    target.write_text(initial + "\ndef helper() -> int:\n    return 1\n")
    comments.validate_suppressions(root, "HEAD", screens=False, full=False)

    target.write_text(initial.replace("        Phase.shrink,\n", ""))
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        comments.validate_suppressions(root, "HEAD", screens=False, full=False)


def test_proptest_test_runner_config_and_fast_check_options_by_reference(
    tmp_path: Path,
) -> None:
    """Catch proptest::test_runner::Config, local and 1-hop imported fast-check options, without flagging unused fixtures."""
    for rel, bad in (
        (
            "tests/props.rs",
            "let c = proptest::test_runner::Config { cases: 2, ..Default::default() };\n",
        ),
        (
            "tests/props.rs",
            "let c = test_runner::Config::with_cases(3);\n",
        ),
        (
            "tests/props.rs",
            "use proptest::test_runner::Config;\nlet c = Config { cases: 1, ..Config::default() };\n",
        ),
        (
            "tests/props.rs",
            "use proptest::test_runner::Config;\nlet mut c = Config::default();\nc.cases = 2;\n",
        ),
        (
            "src/calc.test.ts",
            'import fc from "fast-check";\nconst opts = { numRuns: 2 };\nfc.assert(prop, opts);\n',
        ),
        (
            "src/calc.test.ts",
            'import fc from "fast-check";\nconst cfg = { opts: { endOnFailure: true } };\nfc.assert(prop, cfg.opts);\n',
        ),
        (
            "src/calc.test.ts",
            'const fc = require("fast-check");\nconst opts = { maxCommands: 1 };\nfc.commands([cmd], opts);\n',
        ),
    ):
        assert pbt_guards.pbt_file_hits(rel, bad, "holds"), f"Expected hit for {bad!r}"

    for rel, ok in (
        ("src/unrelated.ts", "export const opts = { numRuns: 2 };\n"),
        (
            "src/calc.test.ts",
            'import fc from "fast-check";\nconst fixture = { numRuns: 1 };\nfc.assert(fc.property(fc.integer(), () => true));\n',
        ),
    ):
        assert pbt_guards.pbt_file_hits(rel, ok, "holds") == []

    cross = _repo(
        tmp_path,
        "fc-1hop",
        {
            "src/helper.ts": "export const weakOpts = { numRuns: 2 };\n",
            "src/cjs_helper.js": "module.exports = { opts: { maxCommands: 1 } };\n",
            "src/calc.test.ts": (
                'import fc from "fast-check";\n'
                'import { weakOpts } from "./helper";\n'
                "fc.assert(fc.property(fc.integer(), () => true), weakOpts);\n"
            ),
        },
    )
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        whole_project.validate_whole_project(cross)

    (cross / "src/cjs.test.js").write_text(
        'const fc = require("fast-check");\n'
        'const { opts } = require("./cjs_helper");\n'
        "fc.commands([cmd], opts);\n"
    )
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        comments.validate_suppressions(cross, "HEAD", screens=False, full=False)


def test_cfg_not_kani_and_quint_flags_are_scoped_to_prover_code(
    tmp_path: Path,
) -> None:
    """Scope #[cfg(not(kani))] and quint flags to prover segments, and honor generated .sh/.yml marks."""
    for rel, ok in (
        (
            "src/lib.rs",
            "#[cfg(not(kani))]\nmod tests {\n  #[test]\n  fn ok() { assert!(true); }\n}\n",
        ),
        (
            "src/lib.rs",
            "#[cfg(not(kani))]\n#[test]\nfn ok() { assert!(true); }\n",
        ),
        (
            "package.json",
            json.dumps(
                {
                    "scripts": {
                        "train": "python train.py --max-steps=1",
                        "bench": "bench --max-samples=1",
                        "spec": "quint verify specs/ledger.qnt",
                        "both": "quint run specs/ledger.qnt && python train.py --max-steps=1",
                    }
                }
            )
            + "\n",
        ),
        (
            ".github/workflows/ci.yml",
            (
                "run: python train.py --max-steps=1\n"
                "run: quint verify specs/ledger.qnt && python train.py --max-steps=1\n"
            ),
        ),
    ):
        assert pbt_guards.pbt_file_hits(rel, ok, "holds") == [], (
            f"Unexpected hit for {rel}"
        )

    for rel, bad in (
        (
            "src/lib.rs",
            "#[kani::proof]\nfn p(x: u32) {\n  #[cfg(not(kani))]\n  if x > 0 { assert!(x < 10); }\n}\n",
        ),
        (
            "package.json",
            json.dumps({"scripts": {"spec": "quint run --max-steps=1 spec.qnt"}})
            + "\n",
        ),
        (
            ".github/workflows/ci.yml",
            "run: quint run --max-steps=1 spec.qnt && python train.py\n",
        ),
        (
            "hard-eng.gates.json",
            json.dumps(
                {
                    "shared": [
                        {
                            "name": "quint",
                            "command": [
                                "quint",
                                "run",
                                "--max-samples",
                                "1",
                                "spec.qnt",
                            ],
                        }
                    ]
                }
            )
            + "\n",
        ),
    ):
        assert pbt_guards.pbt_file_hits(rel, bad, "holds"), f"Expected hit for {rel}"

    gen_repo = _repo(
        tmp_path,
        "gen-sh-yml",
        {
            ".gitattributes": (
                "scripts/gen.sh linguist-generated=true\n"
                ".github/workflows/gen.yml linguist-generated=true\n"
            ),
        },
    )
    (gen_repo / "scripts").mkdir()
    (gen_repo / ".github/workflows").mkdir(parents=True)
    (gen_repo / "scripts/gen.sh").write_text("quint run --max-steps=1 spec.qnt\n")
    (gen_repo / ".github/workflows/gen.yml").write_text(
        "env:\n  HYPOTHESIS_MAX_EXAMPLES: 1\n"
    )
    comments.validate_suppressions(gen_repo, "HEAD", screens=False, full=False)
    whole_project.validate_whole_project(gen_repo)

    (gen_repo / "scripts/run.sh").write_text("quint run --max-steps=1 spec.qnt\n")
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        comments.validate_suppressions(gen_repo, "HEAD", screens=False, full=False)


def test_requirement_registry_excludes_rust_helpers_and_matches_multiline_prop(
    tmp_path: Path,
) -> None:
    """Require a Rust test attribute for /// REQ docs and match multiline test.prop / it.prop / Glados calls."""
    req = "REQ"
    root = _repo(
        tmp_path,
        "reg-edge",
        {
            "tests/props.rs": (
                f"/// {req}-RUST-01 helper\n"
                "fn helper() -> i32 { 1 }\n\n"
                f"/// {req}-RUST-02 helper2\n"
                "#[inline]\n"
                "fn helper2() -> i32 { 2 }\n\n"
                "#[test]\n"
                f"/// {req}-RUST-03 attr first\n"
                "fn attr_first() {}\n\n"
                f"/// {req}-RUST-04 async\n"
                "#[tokio::test]\n"
                "async fn async_test() {}\n\n"
                f"/// {req}-RUST-05 kani\n"
                "#[kani::proof]\n"
                "fn kani_test() {}\n"
            ),
            "src/multi.test.ts": (
                "test.prop(\n"
                "  [fc.integer()],\n"
                f'  "{req}-JS-01 direct",\n'
                "  (n) => expect(n).toBe(n),\n"
                ");\n"
                "it.concurrent.prop(\n"
                "  [fc.record({ a: fc.integer() })],\n"
                "  { numRuns: 50 },\n"
                ")(\n"
                f'  "{req}-JS-02 curried",\n'
                "  (x) => expect(x).toBe(x),\n"
                ");\n"
                'test.prop([fc.integer()])("other", (n) => {\n'
                f'  const note = "{req}-JS-03 body";\n'
                "});\n"
                "test.prop(\n"
                f'  [fc.constant("{req}-JS-04 arb")],\n'
                '  "other",\n'
                "  (s) => expect(s).toBe(s),\n"
                ");\n"
            ),
            "test/multi_test.dart": (
                "Glados<int>().test(\n"
                f'  "{req}-DART-01 multi",\n'
                "  (n) { expect(n, n); },\n"
                ");\n"
            ),
        },
    )
    assert (
        requirement_registry.covering_test(
            root, "tests/props.rs", 1, f"/// {req}-RUST-01 helper"
        )
        is None
    )
    assert (
        requirement_registry.covering_test(
            root, "tests/props.rs", 4, f"/// {req}-RUST-02 helper2"
        )
        is None
    )
    assert (
        requirement_registry.covering_test(
            root, "tests/props.rs", 9, f"/// {req}-RUST-03 attr first"
        )
        == "attr_first"
    )
    assert (
        requirement_registry.covering_test(
            root, "tests/props.rs", 12, f"/// {req}-RUST-04 async"
        )
        == "async_test"
    )
    assert (
        requirement_registry.covering_test(
            root, "tests/props.rs", 16, f"/// {req}-RUST-05 kani"
        )
        == "kani_test"
    )
    assert (
        requirement_registry.covering_test(
            root, "src/multi.test.ts", 3, f'  "{req}-JS-01 direct",'
        )
        == f"{req}-JS-01 direct"
    )
    assert (
        requirement_registry.covering_test(
            root, "src/multi.test.ts", 10, f'  "{req}-JS-02 curried",'
        )
        == f"{req}-JS-02 curried"
    )
    assert (
        requirement_registry.covering_test(
            root, "src/multi.test.ts", 14, f'  const note = "{req}-JS-03 body";'
        )
        is None
    )
    assert (
        requirement_registry.covering_test(
            root, "src/multi.test.ts", 17, f'  [fc.constant("{req}-JS-04 arb")],'
        )
        is None
    )
    assert (
        requirement_registry.covering_test(
            root, "test/multi_test.dart", 2, f'  "{req}-DART-01 multi",'
        )
        == f"{req}-DART-01 multi"
    )

    long_fields = "".join(f"    f{i}: fc.integer(),\n" for i in range(16))
    comment_root = _repo(
        tmp_path,
        "reg-comments-long",
        {
            "src/long.test.ts": (
                "/*\n"
                f'test.prop([fc.integer()])("{req}-CMT-01", (n) => expect(n).toBe(n));\n'
                "*/\n"
                f'// test("{req}-CMT-02", () => {{}});\n'
                "test.prop([\n"
                "  fc.record({\n" + long_fields + "  }),\n"
                "])(\n"
                f'  "{req}-LONG-01",\n'
                "  (x) => expect(x).toBeDefined(),\n"
                ");\n"
            ),
            "tests/block.rs": (
                f"/*\n/// {req}-CMT-03\n#[test]\nfn commented_out() {{}}\n*/\n"
            ),
        },
    )
    assert (
        requirement_registry.covering_test(
            comment_root,
            "src/long.test.ts",
            2,
            f'test.prop([fc.integer()])("{req}-CMT-01", (n) => expect(n).toBe(n));',
        )
        is None
    )
    assert (
        requirement_registry.covering_test(
            comment_root, "src/long.test.ts", 4, f'// test("{req}-CMT-02", () => {{}});'
        )
        is None
    )
    assert (
        requirement_registry.covering_test(
            comment_root, "src/long.test.ts", 25, f'  "{req}-LONG-01",'
        )
        == f"{req}-LONG-01"
    )
    assert (
        requirement_registry.covering_test(
            comment_root, "tests/block.rs", 2, f"/// {req}-CMT-03"
        )
        is None
    )


def test_the_property_scan_reads_the_script_files_of_the_project_list(
    tmp_path: Path,
) -> None:
    """Every script that the project list names is read, tracked or not; an ignored file, a link and another file type are not."""
    word = "import { fc } from 'fast-check'; import { runs } from './helper';\n"
    names = ["app.ts", "web/deep/a.test.tsx", "web/b.mjs", "z.js"]
    root = _repo(
        tmp_path,
        "listed",
        dict.fromkeys(names, word)
        | {".gitignore": "built/\n", "notes.md": word, "one.py": word},
    )
    for name in ("built/skipped.js", "new/c.jsx"):
        (root / name).parent.mkdir()
        (root / name).write_text(word)
    (root / "link.js").symlink_to("app.ts")
    read = [name for name, _ in pbt_guards._walk_js_consumers(root, ("helper",), set())]
    listed = [
        name
        for name in whole_project.tracked_files(root)
        if Path(name).suffix in pbt_guards.JAVASCRIPT
    ]
    assert sorted(read) == listed == sorted([*names, "new/c.jsx"])
