"""Regression tests for Deno jscpd ignore rules, negated exclude globs, inline specs, and test switch-offs."""

import json
from datetime import UTC, datetime
from pathlib import Path

import comments
import deno_setup
import gate_config
import pytest
import reports
from test_deno_guards import _seed

JSCPD_BASE = [
    "jscpd",
    "--threshold",
    "0",
    "--max-size",
    "100mb",
    "--max-lines",
    "1000000",
]


def test_deno_negated_glob_exclude_and_jscpd_ancestor_and_root_relative_ignores(
    tmp_path: Path,
) -> None:
    """Negated globs in exclude do not restore dropped files, and jscpd catches ancestor dir ignores and scan-root-relative --ignore."""
    repo = _seed(
        tmp_path / "r9-excludes",
        {
            "deno.json": json.dumps(
                {
                    "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
                    "exclude": ["src/*", "!src/*.ts"],
                }
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "src/original.ts": "export const value = 1;\n",
            "src/copies/copy.ts": "export const value = 1;\n",
        },
    )
    assert deno_setup.deno_settings_switch_offs(
        repo, "deno.json", (repo / "deno.json").read_text(encoding="utf-8")
    )
    exact_restore = json.dumps(
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "exclude": ["src/original.ts", "!src/original.ts"],
        }
    )
    assert not deno_setup.deno_settings_switch_offs(repo, "deno.json", exact_restore)

    prod = {repo / "src/original.ts", repo / "src/copies/copy.ts"}
    group = {"name": "app", "path": ".", "language": "deno", "checks": []}
    with pytest.raises(ValueError, match="excludes production source"):
        deno_setup.validate_deno_jscpd(
            repo,
            group,
            [*JSCPD_BASE, "--ignore", "copies/copy.ts", "src"],
            prod,
        )

    (repo / ".ignore").write_text(
        "src/copies/\n!src/copies/copy.ts\n", encoding="utf-8"
    )
    with pytest.raises(ValueError, match=r"ignored by .*\.ignore"):
        deno_setup.validate_deno_jscpd(repo, group, [*JSCPD_BASE, "src"], prod)


def test_deno_custom_test_path_template_key_switch_off_and_unversioned_inline_spec(
    tmp_path: Path,
) -> None:
    """Catch Deno.test skips in non-standard included paths and template-literal keys, and resolve unversioned inline specs."""
    repo = _seed(
        tmp_path / "r9-skip-inline",
        {
            "deno.json": json.dumps(
                {
                    "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
                    "test": {"include": ["checks/scenario.ts"]},
                }
            )
            + "\n",
            "deno.lock": json.dumps(
                {
                    "version": "5",
                    "specifiers": {"npm:is-number@*": "6.0.0"},
                }
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "checks/scenario.ts": 'Deno.test({ name: "s", [`ignore`]: true, fn() {} });\n',
            "src/app.ts": 'import isNumber from "npm:is-number";\nexport const ok = isNumber(1);\n',
            "src/doc.ts": "export const example = 'import \"npm:is-number@6.0.0\";';\n",
        },
    )
    hits = comments.marks_in_file(
        repo,
        "checks/scenario.ts",
        [(1, 'Deno.test({ name: "s", [`ignore`]: true, fn() {} });')],
        "adds",
    )
    assert any("checks/scenario.ts:1" in hit for hit in hits)

    assert deno_setup.inline_external_files(repo) == ["src/app.ts"]
    assert deno_setup.deno_inline_specs(repo) == [("npm:is-number", "6.0.0")]
    stale = deno_setup.deno_stale(
        "",
        lambda _url: {
            "versions": {"6.0.0": {}, "7.0.0": {}},
            "time": {
                "6.0.0": "2020-01-01T00:00:00.000Z",
                "7.0.0": "2020-02-01T00:00:00.000Z",
            },
        },
        datetime(2026, 1, 1, tzinfo=UTC),
        directory=repo,
    )
    assert stale == [("npm:is-number", "6.0.0", "7.0.0")]


def test_deno_all_inline_entrypoints_in_repair_and_audit_jsr_scope_note(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """Repair hints include every inline entrypoint (4+ files) and deno audit prints an explicit scope note when JSR deps exist."""
    repo = _seed(
        tmp_path / "r9-four-entries",
        {
            "deno.json": "{}\n",
            "a.ts": 'import "npm:is-number@6.0.0";\n',
            "b.ts": 'import "npm:is-number@6.0.0";\n',
            "c.ts": 'import "npm:is-number@6.0.0";\n',
            "d.ts": 'import "npm:is-number@6.0.0";\n',
            "string_only.ts": 'export const text = `import "npm:left-pad@1.0.0";`;\n',
        },
    )
    assert deno_setup.inline_external_files(repo) == ["a.ts", "b.ts", "c.ts", "d.ts"]
    with pytest.raises(ValueError) as exc:
        deno_setup.deno_dependency(repo)
    assert (
        "--entrypoint a.ts --entrypoint b.ts --entrypoint c.ts --entrypoint d.ts"
        in str(exc.value)
    )

    step = deno_setup.deno_freshness_step(
        repo, ["deno", "outdated", "--latest"], [("npm:is-number", "6.0.0", "7.0.0")]
    )
    assert "--entrypoint d.ts" in step

    jsr_repo = _seed(
        tmp_path / "r9-jsr-audit",
        {
            "deno.json": json.dumps(
                {"imports": {"@std/assert": "jsr:@std/assert@1.0.0"}}
            )
            + "\n",
            "deno.lock": json.dumps(
                {
                    "version": "5",
                    "specifiers": {"jsr:@std/assert@1.0.0": "1.0.0"},
                    "jsr": {"@std/assert@1.0.0": {"integrity": "abc"}},
                }
            )
            + "\n",
        },
    )
    audit_report = jsr_repo / "audit.txt"
    audit_report.write_text("No known vulnerabilities found\n", encoding="utf-8")
    reports.validate_deno_audit(audit_report, jsr_repo)
    assert "JSR packages" in capsys.readouterr().out


def test_deno_round10_import_map_types_hijack_and_test_scope_and_bracket_skip(
    tmp_path: Path,
) -> None:
    """Block import-map remapping of untrusted-input.d.ts, test.exclude on included smoke tests, and Deno['test'] skips."""
    repo = _seed(
        tmp_path / "r10-types-and-test",
        {
            "deno.json": json.dumps(
                {
                    "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
                    "imports": {"./.hooks/untrusted-input.d.ts": "./empty.d.ts"},
                }
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "empty.d.ts": "export {};\n",
            "src/app.ts": "export const x = 1;\n",
            "tests/app_test.ts": 'Deno.test("ok", () => {});\n',
            "tests/smoke.ts": 'Deno["test"]({ name: "regression", ignore: true, fn() {} });\n',
            "tests/helper.ts": "export const helper = 1;\n",
        },
    )
    with pytest.raises(ValueError, match="remaps .hooks/untrusted-input.d.ts"):
        deno_setup.validate_deno_config(repo, repo)
    assert deno_setup.deno_settings_switch_offs(
        repo, "deno.json", (repo / "deno.json").read_text(encoding="utf-8")
    )

    smoke_cfg = json.dumps(
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "test": {
                "include": ["tests/*_test.ts", "tests/smoke.ts"],
                "exclude": ["tests/smoke.ts"],
            },
        }
    )
    assert deno_setup.deno_settings_switch_offs(repo, "deno.json", smoke_cfg)
    helper_cfg = json.dumps(
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "test": {"include": ["tests"], "exclude": ["tests/helper.ts"]},
        }
    )
    assert not deno_setup.deno_settings_switch_offs(repo, "deno.json", helper_cfg)

    hits = comments.marks_in_file(
        repo,
        "tests/smoke.ts",
        [(1, 'Deno["test"]({ name: "regression", ignore: true, fn() {} });')],
        "adds",
    )
    assert any("tests/smoke.ts:1" in hit for hit in hits)

    (repo / "tests/prop_skip.ts").write_text(
        'Deno["test"]["ignore"]("prop", () => {});\n', encoding="utf-8"
    )
    prop_hits = comments.marks_in_file(
        repo,
        "tests/prop_skip.ts",
        [(1, 'Deno["test"]["ignore"]("prop", () => {});')],
        "adds",
    )
    assert any("tests/prop_skip.ts:1" in hit for hit in prop_hits)


def test_deno_round10_escaped_inline_imports_negated_glob_and_jscpd_file_root_and_nested_ignore(
    tmp_path: Path,
) -> None:
    """Decode escaped inline imports, allow negated glob restoring exact file exclude, and catch file-root --ignore & nested .ignore."""
    repo = _seed(
        tmp_path / "r10-escaped-jscpd",
        {
            "deno.json": json.dumps(
                {
                    "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
                    "exclude": ["b.ts", "!b*.ts"],
                }
            )
            + "\n",
            "deno.lock": json.dumps(
                {
                    "version": "5",
                    "specifiers": {"npm:picocolors@1.0.0": "1.0.0"},
                }
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "b.ts": 'import pc from "\\u006epm:picocolors@1.0.0";\nexport const ok = pc;\n',
            "src/internal/core.ts": "export const core = 1;\n",
            "src/copy.ts": "export const copy = 1;\n",
        },
    )
    assert not deno_setup.deno_settings_switch_offs(
        repo, "deno.json", (repo / "deno.json").read_text(encoding="utf-8")
    )
    assert deno_setup.inline_external_files(repo) == ["b.ts"]
    assert deno_setup.deno_inline_specs(repo) == [("npm:picocolors", "1.0.0")]
    prepared = deno_setup.prepare_deno_command(
        repo, ["deno", "install", "--frozen"], "lockfiles"
    )
    assert prepared == ["deno", "install", "--frozen", "--entrypoint", "b.ts"]

    prod = {repo / "src/internal/core.ts", repo / "src/copy.ts"}
    group = {"name": "app", "path": ".", "language": "deno", "checks": []}
    with pytest.raises(ValueError, match="excludes production source"):
        deno_setup.validate_deno_jscpd(
            repo,
            group,
            [
                *JSCPD_BASE,
                "--ignore",
                "internal/core.ts",
                "src/internal/core.ts",
                "src/copy.ts",
            ],
            prod,
        )

    (repo / ".ignore").write_text("src/internal/*\n", encoding="utf-8")
    (repo / "src/internal/.ignore").write_text("!core.ts\n", encoding="utf-8")
    deno_setup.validate_deno_jscpd(repo, group, [*JSCPD_BASE, "src"], prod)

    (repo / ".ignore").write_text("src/internal/\n", encoding="utf-8")
    with pytest.raises(ValueError, match=r"ignored by .*\.ignore"):
        deno_setup.validate_deno_jscpd(repo, group, [*JSCPD_BASE, "src"], prod)


def test_deno_round11_file_importmap_absolute_excludes_line_sep_and_escaped_tests(
    tmp_path: Path,
) -> None:
    """Catch file:// importMap hijacks, abs/rooted excludes, U+2028/U+2029 continuations, and escaped Deno test keys."""
    repo = _seed(
        tmp_path / "r11-guards",
        {
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "pkg/empty.d.ts": "export {};\n",
            "pkg/map.json": json.dumps(
                {"imports": {"../.hooks/untrusted-input.d.ts": "./empty.d.ts"}}
            )
            + "\n",
            "pkg/deno.json": json.dumps(
                {
                    "compilerOptions": {"types": ["../.hooks/untrusted-input.d.ts"]},
                    "importMap": (tmp_path / "r11-guards/pkg/map.json")
                    .resolve()
                    .as_uri(),
                }
            )
            + "\n",
            "pkg/src/bad.ts": "export const bad = 1;\n",
            "pkg/src/cont.ts": 'import pc from "n\\\u2028pm:picocolors@1.0.0";\nimport p2 from "n\\\u2029pm:is-number@6.0.0";\nexport const ok = [pc, p2];\n',
            "pkg/checks/esc.ts": (
                'Deno["te\\u0073t"]({ name: "a", ignore: true, fn() {} });\n'
                'Deno["test"]({ name: "b", ["ign\\u006fre"]: true, fn() {} });\n'
                'Deno.te\\u0073t({ name: "c", ign\\u006fre: true, fn() {} });\n'
            ),
        },
    )
    pkg = repo / "pkg"
    with pytest.raises(ValueError, match="remaps .hooks/untrusted-input.d.ts"):
        deno_setup.validate_deno_config(pkg, repo)

    for pat in (str((pkg / "src/bad.ts").resolve()), "/src/**"):
        cfg = json.dumps(
            {
                "compilerOptions": {"types": ["../.hooks/untrusted-input.d.ts"]},
                "exclude": [pat],
            }
        )
        assert deno_setup.deno_settings_switch_offs(repo, "pkg/deno.json", cfg), pat

    assert deno_setup.inline_external_files(pkg) == ["src/cont.ts"]
    assert deno_setup.deno_inline_specs(pkg) == [
        ("npm:picocolors", "1.0.0"),
        ("npm:is-number", "6.0.0"),
    ]
    assert deno_setup.has_deno_test_call(pkg / "checks/esc.ts")
    esc_lines = (pkg / "checks/esc.ts").read_text(encoding="utf-8").splitlines()
    hits = comments.marks_in_file(
        repo,
        "pkg/checks/esc.ts",
        [(idx + 1, line) for idx, line in enumerate(esc_lines)],
        "adds",
    )
    assert len(hits) == 3


def test_deno_round11_jscpd_wrappers_leading_slash_limits_and_biome_typing_style(
    tmp_path: Path,
) -> None:
    """Reject env jscpd, /src/team/** ignore, missing jscpd limits, --ignore-unfixable, and isolate Deno Biome cast checks."""
    import shutil
    import subprocess

    repo = _seed(
        tmp_path / "r11-jscpd-biome",
        {
            "biome.json": json.dumps({"files": {"includes": ["**", "!fn/**"]}}) + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "fn/deno.json": json.dumps(
                {"compilerOptions": {"types": ["../.hooks/untrusted-input.d.ts"]}}
            )
            + "\n",
            "fn/src/team/copy.ts": 'export const x = (JSON.parse("{}") as { owner: string }).owner;\n',
            "fn/src/ok.ts": "export const ok = { a: 1 } as const;\n",
        },
    )
    fn = repo / "fn"
    prod = {(fn / "src/team/copy.ts").resolve(), (fn / "src/ok.ts").resolve()}
    group = {"name": "fn", "path": "fn", "language": "deno", "checks": []}

    for bad_cmd, role in (
        (["env", "jscpd", "src", "--ignore", "**/team/**"], "duplicates"),
        (["jscpd", "src", "--threshold", "0", "--max-lines", "1000000"], "duplicates"),
        (["jscpd", "src", "--threshold", "0", "--max-size", "100mb"], "duplicates"),
        (
            ["jscpd", "src", "--max-size", "100mb", "--max-lines", "1000000"],
            "duplicates",
        ),
        (
            [
                "env",
                "biome",
                "lint",
                "--only=nursery/noUnsafeTypeAssertion",
                "--error-on-warnings",
                ".",
            ],
            "typing-style",
        ),
        (["biome", "lint", "--error-on-warnings", "."], "typing-style"),
        (["deno", "audit", "--ignore-unfixable"], "vulnerabilities"),
    ):
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            deno_setup.validate_deno_command(bad_cmd, role, fn, "deno")

    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        deno_setup.prepare_deno_command(
            fn, ["env", "jscpd", "src"], "duplicates", group
        )
    with pytest.raises(ValueError, match="excludes production source"):
        deno_setup.validate_deno_jscpd(
            fn, group, [*JSCPD_BASE, "--ignore", "/src/team/**", "src"], prod
        )

    typing_cmd = [
        "biome",
        "lint",
        "--only=nursery/noUnsafeTypeAssertion",
        "--error-on-warnings",
        ".",
    ]
    deno_setup.validate_deno_command(typing_cmd, "typing-style", fn, "deno")
    prepared = deno_setup.prepare_deno_command(fn, typing_cmd, "typing-style", group)
    assert any(arg.startswith("--config-path=") for arg in prepared)
    if biome := shutil.which("biome"):
        run_cmd = [biome, *prepared[1:-1], "src/team/copy.ts", "src/ok.ts"]
        done = subprocess.run(
            run_cmd, cwd=fn, capture_output=True, text=True, check=False
        )
        assert done.returncode != 0
        assert "noUnsafeTypeAssertion" in (done.stdout + done.stderr)


def test_deno_round12_local_binaries_encoded_importmap_braces_test_drop_and_type_refs(
    tmp_path: Path,
) -> None:
    """Reject ./biome & ./deno & ./jscpd, percent/query/file:/ importMaps, unmatched jscpd braces, dropped tests, optional/escaped Deno calls, and /// reference types."""
    repo = _seed(
        tmp_path / "r12-guards",
        {
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "pkg/empty.d.ts": "export {};\n",
            "pkg/maps/map.json": json.dumps(
                {"imports": {"../../.hooks/untrusted-input.d.ts": "../empty.d.ts"}}
            )
            + "\n",
            "pkg/deno.json": json.dumps(
                {"compilerOptions": {"types": ["../.hooks/untrusted-input.d.ts"]}}
            )
            + "\n",
            "pkg/mod.ts": '/// <reference types="npm:@types/node@22.13.1" />\nexport const x = 1;\n',
            "pkg/smoke.ts": 'Deno.test?.({ name: "s", ignore: true, fn() {} });\n',
            "pkg/checks.ts": 'D\\u0065no.test({ name: "c", ignore: true, fn() {} });\n',
            "pkg/src/copy-a.ts": "export const a = 1;\n",
            "pkg/src/copy-b.ts": "export const b = 1;\n",
        },
    )
    pkg = repo / "pkg"
    for bad_cmd, role in (
        (
            [
                "./biome",
                "lint",
                "--only=nursery/noUnsafeTypeAssertion",
                "--error-on-warnings",
                ".",
            ],
            "typing-style",
        ),
        (["./deno", "check"], "types"),
        (["./jscpd", *JSCPD_BASE[1:], "src"], "duplicates"),
    ):
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            deno_setup.validate_deno_command(bad_cmd, role, pkg, "deno")
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            deno_setup.prepare_deno_command(
                pkg,
                bad_cmd,
                role,
                {"name": "p", "path": "pkg", "language": "deno", "checks": []},
            )

    file_single_slash = "file:" + str((pkg / "maps/map.json").resolve())
    for imp_map in ("maps/%6dap.json", "maps/map.json?x=1", file_single_slash):
        (pkg / "deno.json").write_text(
            json.dumps(
                {
                    "compilerOptions": {"types": ["../.hooks/untrusted-input.d.ts"]},
                    "importMap": imp_map,
                }
            )
            + "\n"
        )
        with pytest.raises(ValueError, match="remaps .hooks/untrusted-input.d.ts"):
            deno_setup.validate_deno_config(pkg, repo)

    prod = {(pkg / "src/copy-a.ts").resolve(), (pkg / "src/copy-b.ts").resolve()}
    grp = {"name": "p", "path": "pkg", "language": "deno", "checks": []}
    with pytest.raises(ValueError, match="excludes production source"):
        deno_setup.validate_deno_jscpd(
            pkg,
            grp,
            [*JSCPD_BASE, "--ignore", "broken{,**/copy-a.ts,**/copy-b.ts", "src"],
            prod,
        )

    dropped_cfg = json.dumps(
        {
            "compilerOptions": {"types": ["../.hooks/untrusted-input.d.ts"]},
            "test": {"include": ["smoke.ts"]},
        }
    )
    assert deno_setup.deno_settings_switch_offs(repo, "pkg/deno.json", dropped_cfg)
    slash_cfg = json.dumps(
        {
            "compilerOptions": {"types": ["../.hooks/untrusted-input.d.ts"]},
            "lint": {"exclude": ["/mod.ts"]},
        }
    )
    assert not deno_setup.deno_settings_switch_offs(repo, "pkg/deno.json", slash_cfg)

    for rel in ("pkg/smoke.ts", "pkg/checks.ts"):
        line = (repo / rel).read_text(encoding="utf-8").strip()
        assert comments.marks_in_file(repo, rel, [(1, line)], "adds"), rel
    assert deno_setup.inline_external_files(pkg) == ["mod.ts"]
    assert deno_setup.deno_inline_specs(pkg) == [("npm:@types/node", "22.13.1")]

    (pkg / "mod.ts").write_text(
        '/// <reference resolution-mode="import" types="npm:@types/node@22.13.1" />\n'
        '// @deno-types="npm:@types/lodash@4.17.20"\n'
        "export const x = 1;\n",
        encoding="utf-8",
    )
    assert deno_setup.deno_inline_specs(pkg) == [
        ("npm:@types/node", "22.13.1"),
        ("npm:@types/lodash", "4.17.20"),
    ]
    unrelated_scope_cfg = json.dumps(
        {
            "compilerOptions": {"types": ["../.hooks/untrusted-input.d.ts"]},
            "scopes": {"./other/": {"../.hooks/untrusted-input.d.ts": "./empty.d.ts"}},
        }
    )
    assert not deno_setup.deno_settings_switch_offs(
        repo, "pkg/deno.json", unrelated_scope_cfg
    )
    manifest_scope_cfg = json.dumps(
        {
            "compilerOptions": {"types": ["../.hooks/untrusted-input.d.ts"]},
            "scopes": {
                "./deno.json": {"../.hooks/untrusted-input.d.ts": "./empty.d.ts"}
            },
        }
    )
    assert deno_setup.deno_settings_switch_offs(
        repo, "pkg/deno.json", manifest_scope_cfg
    )


def test_deno_round12_nested_python_biome_children_and_deno_shared_roles(
    tmp_path: Path,
) -> None:
    """Keep nested Python folders inside Deno typing-style Biome scan, and refuse unrelated root shared roles for Deno."""
    import dependency_graph
    import gate_config

    root = _seed(
        tmp_path / "r12-py-shared",
        {
            "pyproject.toml": '[project]\nname = "root"\nversion = "0.1.0"\n',
            "uv.lock": "version = 1\n",
            "src/app.py": "x = 1\n",
            "fn/deno.json": "{}\n",
            "fn/deno.lock": '{"version": "5"}\n',
            "fn/src/a.ts": "export const a = 1;\n",
            "fn/side/pyproject.toml": '[project]\nname = "side"\nversion = "0.1.0"\n',
            "fn/side/cast.ts": "export const c = 1;\n",
        },
    )
    fn_grp: gate_config.Group = {
        "name": "fn",
        "path": "fn",
        "language": "deno",
        "sources": ["src"],
        "checks": [
            {
                "name": "typing-style",
                "role": "typing-style",
                "command": [
                    "biome",
                    "lint",
                    "--only=nursery/noUnsafeTypeAssertion",
                    "--error-on-warnings",
                    ".",
                ],
            }
        ],
    }
    py_child: gate_config.Group = {
        "name": "side",
        "path": "fn/side",
        "language": "python",
        "sources": ["."],
        "checks": [],
    }
    assert (
        dependency_graph.biome_children(
            root, fn_grp, fn_grp["checks"][0], [fn_grp, py_child], [fn_grp, py_child]
        )
        == ()
    )

    with pytest.raises(ValueError, match="lockfiles"):
        gate_config.validate_package_services(
            root,
            fn_grp,
            {},
            {"fn": "deno"},
            {"lockfiles", "vulnerabilities", "freshness", "security"},
            [fn_grp],
            deno_shared_roles=set(),
        )


def test_deno_round13_compiler_types_dep_and_ignored_test_step(tmp_path: Path) -> None:
    """Lock and freshness-check compilerOptions.types deps, and catch ignored t.step(...) substeps."""
    repo = _seed(
        tmp_path / "r13-types-step",
        {
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "deno.json": json.dumps(
                {
                    "compilerOptions": {
                        "types": [
                            "./.hooks/untrusted-input.d.ts",
                            "npm:@types/node@22.13.1",
                        ]
                    }
                }
            )
            + "\n",
            "src/mod.ts": "export const ok = 1;\n",
            "src/mod_test.ts": (
                'Deno.test("suite", async (t) => {\n'
                '  await t.step({ name: "skip", ignore: true, fn() {} });\n'
                '  await t["st\\u0065p"]({ name: "esc", ["ignore"]: true, fn() {} });\n'
                "});\n"
            ),
        },
    )
    assert deno_setup.has_deno_dependencies(repo)
    assert deno_setup.inline_external_files(repo) == ["src/mod.ts"]
    assert deno_setup.deno_inline_specs(repo) == [("npm:@types/node", "22.13.1")]
    prepared = deno_setup.prepare_deno_command(
        repo, ["deno", "install", "--frozen"], "lockfiles"
    )
    assert prepared == ["deno", "install", "--frozen", "--entrypoint", "src/mod.ts"]

    lines = (repo / "src/mod_test.ts").read_text(encoding="utf-8").splitlines()
    hits = comments.marks_in_file(
        repo,
        "src/mod_test.ts",
        [(idx + 1, line) for idx, line in enumerate(lines)],
        "adds",
    )
    assert len(hits) == 2


def test_deno_workspace_member_inherits_root_compiler_options(tmp_path: Path) -> None:
    """Keep compilerOptions on workspace root only, while blocking member overrides."""
    import gate_config

    repo = _seed(
        tmp_path / "ws-member-opts",
        {
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "supabase/functions/deno.json": json.dumps({"workspace": ["./echo-auth"]})
            + "\n",
            "supabase/functions/echo-auth/deno.json": json.dumps({"imports": {}})
            + "\n",
            "supabase/functions/echo-auth/index.ts": "export const ok = 1;\n",
            "supabase/functions/echo-auth/helper.js": "export const h = 1;\n",
        },
    )
    ws = repo / "supabase/functions"
    pkg: gate_config.Group = {
        "name": "supabase/functions",
        "path": "supabase/functions",
        "language": "deno",
        "sources": ["echo-auth"],
        "checks": [],
    }
    changes: dict[str, str] = {}
    deno_setup.configure_deno(repo, ws, pkg, [pkg], changes)
    assert "supabase/functions/deno.json" in changes
    assert "supabase/functions/echo-auth/deno.json" not in changes
    (ws / "deno.json").write_text(
        changes["supabase/functions/deno.json"], encoding="utf-8"
    )
    deno_setup.validate_deno_config(ws, repo)

    member_manifest = ws / "echo-auth/deno.json"
    member_manifest.write_text(
        json.dumps({"compilerOptions": {"types": []}}) + "\n", encoding="utf-8"
    )
    with pytest.raises(ValueError, match="HE-UNTRUSTED-JSON"):
        deno_setup.validate_deno_config(ws, repo)

    member_manifest.write_text(
        json.dumps({"compilerOptions": {"checkJs": False}}) + "\n", encoding="utf-8"
    )
    with pytest.raises(ValueError, match="checkJs"):
        deno_setup.validate_deno_config(ws, repo)


def test_advisor_review_fixes_m1_to_m6_and_minors(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Verify M1-M6 and minor advisor fixes: SQL policy lifecycle, MCP isolation, Deno skips, _shared layout, wrappers, and flags."""
    import mcp_setup
    import supabase_rls
    import supabase_setup

    # M5: policy fixed by later ALTER POLICY, DROP POLICY, or DROP TABLE clears historical hit
    m1 = 'CREATE POLICY "p" ON public.items FOR SELECT TO authenticated USING (user_id = auth.uid());\n'
    m2_alter = (
        'ALTER POLICY "p" ON public.items USING (user_id = (SELECT auth.uid()));\n'
    )
    assert supabase_rls.rls_hits_for_files([("01.sql", m1), ("02.sql", m2_alter)]) == []
    m2_drop = 'DROP POLICY "p" ON public.items;\n'
    assert supabase_rls.rls_hits_for_files([("01.sql", m1), ("02.sql", m2_drop)]) == []
    m2_drop_tbl = "DROP TABLE public.items;\n"
    assert (
        supabase_rls.rls_hits_for_files([("01.sql", m1), ("02.sql", m2_drop_tbl)]) == []
    )
    m2_role_only = 'ALTER POLICY "p" ON public.items TO authenticated;\n'
    assert (
        len(supabase_rls.rls_hits_for_files([("01.sql", m1), ("02.sql", m2_role_only)]))
        == 1
    )

    # M2: non-Supabase mirroring ignores legacy stdio; Supabase allows env headers and localhost MCP.
    plain = _seed(tmp_path / "plain-js", {"package.json": '{"name":"plain"}\n'})
    legacy: gate_config.JsonObject = {
        "supabase": {
            "command": "npx",
            "args": ["-y", "@supabase/mcp-server-supabase"],
            "env": {"SUPABASE_ACCESS_TOKEN": "${SUPABASE_ACCESS_TOKEN}"},
        }
    }
    changes: dict[str, str] = {}
    mcp_setup.configure_agy_mcp(plain, changes, {}, legacy, "")

    sb = _seed(tmp_path / "sb-mcp", {"supabase/config.toml": 'project_id = "demo"\n'})
    (sb / ".mcp.json").write_text(
        json.dumps(
            {
                "mcpServers": {
                    "supabase": {
                        "type": "http",
                        "url": "https://mcp.supabase.com/mcp?project_ref=abcdefghijklmnopqrst&read_only=true",
                        "headers": {"Authorization": "Bearer ${SUPABASE_ACCESS_TOKEN}"},
                    }
                }
            }
        )
        + "\n",
        encoding="utf-8",
    )
    monkeypatch.setenv("SUPABASE_URL", "http://127.0.0.1:54321")
    monkeypatch.setenv("SUPABASE_PROJECT_REF", "abcdefghijklmnopqrst")
    monkeypatch.delenv("SUPABASE_MCP_URL", raising=False)
    resolved = supabase_setup.supabase_server(sb)
    assert resolved is not None and "project_ref=abcdefghijklmnopqrst" in str(
        resolved.get("url")
    )
    (sb / ".mcp.json").write_text(
        json.dumps({"mcpServers": {"supabase": {"url": "http://localhost:54321/mcp"}}})
        + "\n",
        encoding="utf-8",
    )
    monkeypatch.delenv("SUPABASE_PROJECT_REF", raising=False)
    assert supabase_setup.supabase_server(sb) == {"url": "http://localhost:54321/mcp"}

    # M3 + Minor: BDD ignore, coverage-ignore, truthy ignore (!0 / Boolean(1)), and non-Deno step isolation
    deno_repo = _seed(
        tmp_path / "deno-skips",
        {
            "deno.json": "{}\n",
            "app_test.ts": (
                "it.ignore('a', () => {});\n"
                "describe.ignore('b', () => {});\n"
                "test.ignore('c', () => {});\n"
                "it({ name: 'd', ignore: !0, fn() {} });\n"
                "Deno.test({ name: 'e', ignore: Boolean(1), fn() {} });\n"
                "// deno-coverage-ignore-start\n"
                "export const x = 1;\n"
                "// deno-coverage-ignore-stop\n"
            ),
        },
    )
    raw_lines = (deno_repo / "app_test.ts").read_text(encoding="utf-8").splitlines()
    hits = comments.pattern_switch_offs(
        deno_repo,
        "app_test.ts",
        [(idx + 1, line) for idx, line in enumerate(raw_lines)],
        "adds",
    )
    assert len(hits) == 7

    vitest_repo = _seed(
        tmp_path / "vitest-repo",
        {
            "package.json": '{"name":"web"}\n',
            "flow.test.ts": 'machine.step("x", { only: false });\n',
        },
    )
    assert (
        deno_setup.deno_test_switch_offs(
            vitest_repo,
            "flow.test.ts",
            [(1, 'machine.step("x", { only: false });')],
            "adds",
        )
        == []
    )

    # M4: supabase/functions/<fn>/deno.json + unowned _shared/db.ts raises actionable error
    unowned = _seed(
        tmp_path / "sb-shared",
        {
            "supabase/functions/hello/deno.json": "{}\n",
            "supabase/functions/hello/index.ts": "export const ok = 1;\n",
            "supabase/functions/_shared/db.ts": "export const db = 1;\n",
        },
    )
    with pytest.raises(ValueError, match="supabase/functions/deno.json"):
        deno_setup.filter_deno_manifests(
            [unowned / "supabase/functions/hello/deno.json"], unowned
        )

    # Minor: wrapped deno command rejected, --unstable-* allowed
    with pytest.raises(ValueError, match="invoke `deno` directly"):
        deno_setup.validate_deno_command(
            ["sh", "-c", "deno lint supabase/functions"],
            "lint",
            deno_repo,
            "javascript",
        )
    deno_setup.validate_deno_command(
        ["deno", "check", "--unstable-kv"], "types", deno_repo, "deno"
    )


def test_challenge_round_fixes_mcp_conflict_freshness_rls_audit_shared_and_biome(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Fix all 6 code findings from Codex challenge review on rebased PR #759."""
    from datetime import UTC, datetime

    import dependency_graph
    import freshness
    import supabase_rls
    import supabase_setup
    import tool_setup

    # 1. Existing Claude local MCP URL conflicts with Cloud env target.
    sb = _seed(
        tmp_path / "sb-conflict",
        {
            "supabase/config.toml": 'project_id = "demo"\n',
            ".mcp.json": json.dumps(
                {"mcpServers": {"supabase": {"url": "http://localhost:54321/mcp"}}}
            )
            + "\n",
        },
    )
    monkeypatch.setenv("SUPABASE_PROJECT_REF", "abcdefghijklmnopqrst")
    with pytest.raises(ValueError, match="local MCP conflicts with Cloud OAuth"):
        supabase_setup.supabase_server(sb)
    monkeypatch.delenv("SUPABASE_PROJECT_REF", raising=False)

    # 2. Empty `deno outdated` stdout with declared manifest deps fails when registry is unreachable.
    dn = _seed(
        tmp_path / "dn-offline",
        {
            "deno.json": json.dumps(
                {"imports": {"@std/assert": "jsr:@std/assert@1.0.0"}}
            )
            + "\n",
            "coverage/freshness-deno.txt": "",
        },
    )

    def offline_fetch(_url: str) -> object:
        raise OSError("network unreachable")

    with pytest.raises(ValueError, match="Registry unreachable"):
        freshness.validate_freshness(
            dn / "coverage/freshness-deno.txt",
            {
                "name": "freshness",
                "role": "freshness",
                "command": ["deno", "outdated", "--latest"],
            },
            fetch=offline_fetch,
            now=datetime(2026, 11, 28, tzinfo=UTC),
            directory=dn,
        )

    # 3. Sibling Supabase projects replay RLS policies in isolated scopes.
    rls_hits = supabase_rls.rls_hits_for_files(
        [
            (
                "apps/a/supabase/migrations/01.sql",
                (
                    "CREATE TABLE public.notes (user_id uuid);\n"
                    "CREATE POLICY p ON public.notes FOR SELECT USING (user_id = auth.uid());\n"
                ),
            ),
            (
                "apps/b/supabase/migrations/01.sql",
                (
                    "CREATE TABLE public.notes (user_id uuid);\n"
                    "CREATE POLICY p ON public.notes FOR SELECT USING (user_id = (SELECT auth.uid()));\n"
                ),
            ),
        ]
    )
    assert any(path == "apps/a/supabase/migrations/01.sql" for path, _, _ in rls_hits)

    # 4. Shared `deno audit` gate selects `deno-audit` scanner.
    assert (
        tool_setup.gate_scanner(
            {"path": ".", "checks": []},
            {
                "name": "vulnerabilities",
                "role": "vulnerabilities",
                "command": ["deno", "audit"],
            },
            None,
        )
        == "deno-audit"
    )

    # 5. Nested `apps/api/supabase/functions/_shared` without workspace manifest is refused.
    nested = _seed(
        tmp_path / "nested-sb",
        {
            "apps/api/supabase/functions/fn1/deno.json": "{}\n",
            "apps/api/supabase/functions/fn1/index.ts": "export const ok = 1;\n",
            "apps/api/supabase/functions/_shared/util.ts": "export const u = 1;\n",
        },
    )
    with pytest.raises(ValueError, match="apps/api/supabase/functions/deno.json"):
        deno_setup.filter_deno_manifests(
            [nested / "apps/api/supabase/functions/fn1/deno.json"], nested
        )

    # 6. Non-root JS group (`apps/web`) excludes nested child Deno group from Biome.
    import gate_config

    biome_gate: gate_config.Gate = {
        "name": "biome",
        "role": "format-lint",
        "command": ["biome", "ci", "."],
    }
    web_group: gate_config.Group = {
        "name": "web",
        "path": "apps/web",
        "language": "javascript",
        "checks": [biome_gate],
    }
    deno_child: gate_config.Group = {
        "name": "fn",
        "path": "apps/web/supabase/functions",
        "language": "deno",
        "checks": [],
    }
    excluded = dependency_graph.biome_children(
        nested,
        web_group,
        biome_gate,
        [web_group, deno_child],
        [web_group, deno_child],
    )
    assert excluded == (nested / "apps/web/supabase/functions",)
