"""Regression tests for Deno jscpd ignore rules, negated exclude globs, inline specs, and test switch-offs."""

import json
from datetime import UTC, datetime
from pathlib import Path

import comments
import deno_setup
import pytest
import reports
from conftest import commit, init


def _seed(directory: Path, files: dict[str, str]) -> Path:
    init(directory)
    for rel_path, content in files.items():
        dest = directory / rel_path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(content, encoding="utf-8")
    commit(directory, "seed")
    return directory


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
            ["jscpd", "--ignore", "copies/copy.ts", "src"],
            prod,
        )

    (repo / ".ignore").write_text(
        "src/copies/\n!src/copies/copy.ts\n", encoding="utf-8"
    )
    with pytest.raises(ValueError, match=r"ignored by .*\.ignore"):
        deno_setup.validate_deno_jscpd(repo, group, ["jscpd", "src"], prod)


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
                "jscpd",
                "--ignore",
                "internal/core.ts",
                "src/internal/core.ts",
                "src/copy.ts",
            ],
            prod,
        )

    (repo / ".ignore").write_text("src/internal/*\n", encoding="utf-8")
    (repo / "src/internal/.ignore").write_text("!core.ts\n", encoding="utf-8")
    deno_setup.validate_deno_jscpd(repo, group, ["jscpd", "src"], prod)

    (repo / ".ignore").write_text("src/internal/\n", encoding="utf-8")
    with pytest.raises(ValueError, match=r"ignored by .*\.ignore"):
        deno_setup.validate_deno_jscpd(repo, group, ["jscpd", "src"], prod)
