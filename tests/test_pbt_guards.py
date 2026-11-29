"""Tests for property-based test and formal-prover anti-weakening, gate auto-detection, and test recognition."""

import json
from pathlib import Path

import comments
import pbt_guards
import plan_tests
import pytest
import requirement_registry
import whole_project
from conftest import SOURCE, commit, init


def _repo(tmp_path: Path, name: str, files: dict[str, str]) -> Path:
    root = tmp_path / name
    init(root)
    for rel, content in files.items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content)
    commit(root, "seed")
    return root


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

    assert comments.test_name(ts_block) == math_id
    assert comments.test_name(it_block) == str_id
    assert comments.test_name(dart_block) == dart_id
    assert comments.test_name(rust_block) == "commutes"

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
    owned = [name for name in texts if not name.startswith(pbt_guards.UNOWNED)]
    pbt_hits = [
        hit
        for name in owned
        for hit in pbt_guards.pbt_file_hits(name, texts[name], "holds")
    ]
    assert pbt_hits == []
    assert pbt_guards.formal_prover_gate_hits(SOURCE, texts) == []
